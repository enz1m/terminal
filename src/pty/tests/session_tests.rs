//! Session teardown.

use super::*;

/// A replacement root is a hard stop before `/proc` membership can authorize
/// a numeric SID. This deterministic state seam models PID/SID reuse after the
/// original leader was reaped and proves the replacement has no signal path.
#[test]
#[cfg(target_os = "linux")]
fn reused_session_number_cannot_authorize_signals() {
    let identity = LinuxProcessIdentity::capture(std::process::id(), None)
        .expect("the test process must have a pidfd and proc stat");
    let signals = AtomicU64::new(0);
    let state = identity.state_with(|_| Ok(identity.start_ticks.saturating_add(1)));
    let emitted = identity
        .signal_session_with(state, true, &mut Vec::new(), |_| {
            signals.fetch_add(1, Ordering::Relaxed);
            true
        })
        .expect("a replacement is rejected before enumeration");
    assert_eq!(state, LeaderIdentityState::Replaced);
    assert_eq!(emitted, 0);
    assert_eq!(signals.load(Ordering::Relaxed), 0);
}

/// Dropping a live PTY hangs up its leader and foreground job, escalating
/// only for those that outlive SIGHUP, and joins both worker threads. Background
/// jobs, HUP-ignoring children, `setsid()` descendants and an unrelated opener
/// of the slave keep running.
#[test]
#[cfg(target_os = "linux")]
fn dropping_live_session_closes_foreground_work_and_spares_detached_processes() {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let marker = format!(
        "enzui-pty-drop-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let _cleanup = MarkedProcessCleanup(marker.clone());
    let mut session = PtySession::spawn_shutdown_probe("drop-probe", &marker)
        .expect("the real PTY shutdown probe must spawn");
    let leader = session.process_id().expect("Unix PTY child has a pid");
    let witnesses = session.worker_witnesses();

    let named = |suffix: &str| {
        let wanted = format!("{marker}-{suffix}");
        all_marked_pids(&marker).into_iter().find(|pid| {
            std::fs::read(format!("/proc/{pid}/cmdline"))
                .is_ok_and(|cmdline| String::from_utf8_lossy(&cmdline).contains(&wanted))
        })
    };
    let live_deadline = Instant::now() + Duration::from_secs(2);
    let [foreground, plain, nohup, background, escaped] = loop {
        let found = ["foreground", "plain", "nohup", "background", "scrubbed"].map(named);
        if let [Some(a), Some(b), Some(c), Some(d), Some(e)] = found {
            break [a, b, c, d, e];
        }
        assert!(
            Instant::now() < live_deadline,
            "fixture must expose every child; got {found:?}"
        );
        thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(process_group_of(leader), Some(leader));
    for pid in [foreground, plain, nohup, background] {
        assert_eq!(process_session_of(pid), Some(leader));
    }
    assert_eq!(process_group_of(plain), Some(leader));
    assert_eq!(process_group_of(nohup), Some(leader));
    assert_ne!(process_group_of(foreground), Some(leader));
    assert_ne!(process_group_of(background), Some(leader));
    assert_ne!(process_session_of(escaped), Some(leader));
    let foreground_group = session
        .master
        .as_ref()
        .and_then(|master| master.process_group_leader())
        .and_then(|pid| u32::try_from(pid).ok());
    assert_eq!(foreground_group, process_group_of(foreground));

    let tty = session
        .tty_name_for_tests()
        .expect("Linux PTY must expose its slave path");
    let mut unrelated =
        UnrelatedPtyHolder::spawn(&tty, &marker).expect("spawn unrelated same-user PTY holder");
    assert!(
        process_has_open_path(unrelated.pid(), &tty),
        "unrelated process never opened the PTY slave"
    );

    let owned = session.owned_process_ids();
    for (kind, pid) in [
        ("leader", leader),
        ("foreground", foreground),
        ("plain", plain),
    ] {
        assert!(owned.contains(&pid), "{kind} {pid} missing from {owned:?}");
    }
    for (kind, pid) in [
        ("nohup", nohup),
        ("background", background),
        ("setsid", escaped),
        ("unrelated", unrelated.pid()),
    ] {
        assert!(!owned.contains(&pid), "{kind} {pid} owned: {owned:?}");
    }

    let token = session.teardown_token();
    let started = Instant::now();
    drop(session);
    let submitted = started.elapsed();
    // Drop may run on the reducer, so it hands exact custody over instead of
    // signalling, waiting and joining in place.
    assert!(
        submitted <= Duration::from_millis(250),
        "a fallback drop must transfer custody rather than tear down in place: {submitted:?}"
    );

    // Shared with every parallel test's teardown, each allowed its grace.
    let settle_deadline = Instant::now() + Duration::from_secs(30);
    while teardown_supervisor().holds_token(token) && Instant::now() < settle_deadline {
        thread::sleep(Duration::from_millis(10));
    }
    assert!(
        !teardown_supervisor().holds_token(token),
        "the executor must settle the transferred owner"
    );
    let elapsed = started.elapsed();

    let alive = |pid: u32| std::path::Path::new(&format!("/proc/{pid}")).exists();
    let gone_deadline = Instant::now() + Duration::from_secs(1);
    while [leader, foreground, plain].into_iter().any(alive) && Instant::now() < gone_deadline {
        thread::sleep(Duration::from_millis(10));
    }
    for (kind, pid) in [
        ("leader", leader),
        ("foreground", foreground),
        ("plain", plain),
    ] {
        assert!(!alive(pid), "the {kind} {pid} survived its PTY session");
    }
    for (kind, pid) in [
        ("nohup", nohup),
        ("background", background),
        ("setsid", escaped),
    ] {
        assert!(
            alive(pid),
            "closing the PTY killed the {kind} process {pid}"
        );
    }
    assert!(
        unrelated.is_alive(),
        "closing the PTY killed an unrelated same-user slave-fd holder"
    );
    assert!(
        elapsed <= Duration::from_secs(12),
        "owned shutdown exceeded its measured ceiling: {elapsed:?}"
    );
    assert!(witnesses.exit_waiter_completed(), "waiter did not complete");
    assert!(witnesses.reader_completed(), "reader did not complete");
    assert!(witnesses.exit_waiter_joined(), "waiter was left detached");
    assert!(witnesses.reader_joined(), "reader was left detached");
    assert!(
        witnesses.final_freeze_scans() >= 2,
        "final pre-KILL freeze did not rescan to a stable snapshot"
    );
    assert!(
        witnesses.final_freeze_reached_stability(),
        "final pre-KILL freeze ran out of deadline instead of observing two \
         consecutive empty snapshots"
    );
}
