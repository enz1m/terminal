//! SSH preflights.

use super::*;

/// The preflight refuses a `-f` path that does not name the retained object.
/// A path pointing at a DIFFERENT descriptor of this process is openable and
/// readable, so only the `(dev,ino)` identity comparison can reject it — a
/// mere "can I open it" check would pass and hand sshpass a foreign object.
/// This is exactly the fd-number-reuse hazard in static form.
///
/// Sabotage: delete the `(dev,ino)` comparison in `preflight` (or delete the
/// whole preflight call) → the foreign path is accepted → the `unwrap_err`
/// reddens.
#[test]
#[cfg(target_os = "linux")]
fn ssh_2511_preflight_refuses_path_naming_a_foreign_object() {
    let dir = ssh_2511_tmp_dir("preflight-mismatch");
    std::fs::create_dir_all(&dir).unwrap();
    let foreign = dir.join("foreign");
    std::fs::write(&foreign, b"S3NT-INEL\n").unwrap();
    // A real, open, readable descriptor of THIS process that is not the memfd.
    let held = std::fs::File::open(&foreign).expect("open foreign file");
    let foreign_fd_path = PathBuf::from(format!(
        "/proc/{}/fd/{}",
        std::process::id(),
        std::os::fd::AsRawFd::as_raw_fd(&held)
    ));
    // Control: that path really is openable and yields the same bytes, so the
    // refusal below cannot be explained by it being unreadable.
    assert_eq!(
        std::fs::read(&foreign_fd_path).expect("the foreign fd path must be readable"),
        b"S3NT-INEL\n",
        "control: the foreign path is openable and content-identical"
    );

    let err = PasswordSecret::create_with(
        "S3NT-INEL",
        |flags| rustix::fs::memfd_create("enzui-pty-data", flags).map_err(std::io::Error::from),
        |_memfd| foreign_fd_path.clone(),
    )
    .unwrap_err();
    assert_eq!(
        err.kind(),
        std::io::ErrorKind::InvalidInput,
        "a path naming a foreign object must be refused by identity, got {err:?}"
    );
    drop(held);
    let _ = std::fs::remove_dir_all(&dir);
}
