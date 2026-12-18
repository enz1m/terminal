//! Start time identity.

use super::*;

/// A child discovered after STOP resets stability: final teardown must scan
/// again and then observe two consecutive empty snapshots before KILL. This is
/// the deterministic seam for a process already crossing `fork` as STOP lands.
#[test]
#[cfg(target_os = "linux")]
fn final_freeze_rescans_after_a_late_fork_until_stable() {
    let discoveries = [1, 1, 0, 0, 0];
    let mut index = 0;
    let outcome = rescan_until_stable(
        Instant::now() + Duration::from_secs(1),
        || {
            let discovered = discoveries[index];
            index += 1;
            discovered
        },
        || {},
    );
    assert_eq!(
        outcome.scans, 4,
        "late discoveries must reset the stable scan count"
    );
    assert!(
        outcome.reached_stability,
        "two consecutive empty snapshots are the stable state"
    );
    assert_eq!(index, 4, "KILL may follow only two stable snapshots");
    let exhausted = rescan_until_stable(Instant::now(), || 0, || {});
    assert_eq!(exhausted.scans, 0);
    assert!(
        !exhausted.reached_stability,
        "a sweep that ran out of deadline has not proved the fork window closed"
    );
}
