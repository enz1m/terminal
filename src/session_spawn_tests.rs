//! Opening a local tab must not wait for its shell.
//!
//! The PTY spawn does filesystem and process work, so it runs on a worker and
//! the tab is published first. Each spawn
//! here is held on a gate the test releases: had the spawn run inline, the
//! held closure would still be parked inside `new_local_session_in_background`
//! when the assertions after it run.

use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::Duration;

const GATE: Duration = Duration::from_secs(5);

struct HeldSpawn {
    release: mpsc::Sender<()>,
    entered: mpsc::Receiver<()>,
    spawned: Arc<AtomicBool>,
}

/// Open a tab whose spawn waits for the test, then runs `spawn`.
fn open_held_tab<F>(app: &mut App, spawn: F) -> (Task<Message>, String, HeldSpawn)
where
    F: FnOnce(String, Option<&str>) -> session_spawn::LocalSpawnResult + Send + 'static,
{
    let (release, gate) = mpsc::channel();
    let (entered_tx, entered) = mpsc::channel();
    let spawned = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&spawned);
    let before = app.sessions.len();
    let task = app.new_local_session_in_background(move |id, cwd| {
        let _ = entered_tx.send(());
        let _ = gate.recv_timeout(GATE);
        let result = spawn(id, cwd);
        flag.store(result.is_ok(), Ordering::Release);
        result
    });
    assert_eq!(
        app.sessions.len(),
        before + 1,
        "the tab is published at once"
    );
    assert_eq!(app.active, before, "the new tab is activated at once");
    let pid = app.sessions[before].panes[0].id.clone();
    (
        task,
        pid,
        HeldSpawn {
            release,
            entered,
            spawned,
        },
    )
}

fn pane_text(app: &App, pid: &str) -> String {
    app.sessions
        .iter()
        .flat_map(|session| &session.panes)
        .find(|pane| pane.id == pid)
        .map(|pane| {
            pane.transcript
                .iter()
                .map(|row| row.text.as_str())
                .collect::<Vec<_>>()
                .join("|")
        })
        .unwrap_or_default()
}

/// A tab closed while its shell was starting must not orphan the child, nor
/// attach it to whichever pane now holds the focus.
#[test]
fn a_spawn_finishing_after_its_tab_closed_is_retired() {
    let mut app = App::session_fixture();
    let (task, pid, held) = open_held_tab(&mut app, pty::PtySession::spawn_shell_at);
    let _ = app.update(Message::CloseActive);
    assert!(
        app.sessions
            .iter()
            .all(|session| session.panes.iter().all(|pane| pane.id != pid)),
        "precondition: the tab closed before its shell started"
    );

    held.release.send(()).expect("release the spawn");
    app.settle_for_test(task);
    assert!(!app.ptys.contains_key(&pid));
    if held.spawned.load(Ordering::Acquire) {
        assert!(
            app.teardown_debts.iter().any(|debt| debt.pane == pid),
            "the orphaned shell must leave by the teardown owner route"
        );
    }
}

/// Closing a tab whose shell is running a command asks first: cancelling keeps
/// the tab and its shell, confirming closes it.
#[test]
fn closing_a_tab_with_a_running_command_asks_first() {
    use enzui_core::modal::DismissCause;
    use enzui_widgets::confirm_dialog::ConfirmDialogEvent;

    let mut app = App::session_fixture();
    let (task, pid, held) = open_held_tab(&mut app, pty::PtySession::spawn_shell_at);
    held.release.send(()).expect("release the spawn");
    app.settle_for_test(task);
    if !app.ptys.contains_key(&pid) {
        eprintln!("cannot spawn a real PTY here; the close guard was not checked");
        return;
    }
    let tab = app.sessions[app.active].id.clone();
    let open = |app: &App| app.sessions.iter().any(|session| session.id == tab);
    app.sessions[app.active].panes[0].status = SessionStatus::Running;

    let _ = app.update(Message::CloseActive);
    assert!(open(&app) && app.ptys.contains_key(&pid));
    assert!(app.pending_running_close.is_some());
    let _ = app.update(Message::RunningCloseEvent(ConfirmDialogEvent::Resolved(
        DismissCause::Escape,
    )));
    assert!(open(&app) && app.ptys.contains_key(&pid));
    assert!(app.pending_running_close.is_none());

    let _ = app.update(Message::CloseActive);
    let _ = app.update(Message::RunningCloseEvent(ConfirmDialogEvent::Resolved(
        DismissCause::DefaultAction,
    )));
    assert!(!open(&app) && !app.ptys.contains_key(&pid));
    assert!(app.pending_running_close.is_none());
}
