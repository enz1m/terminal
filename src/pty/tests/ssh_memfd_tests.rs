//! SSH memfd descriptors.

use super::*;

/// Direct controls for the descriptor itself, not inferred from successful
/// delivery: FD_CLOEXEC is set, the kernel-visible name is neutral, and the
/// complete seal set is exactly WRITE|GROW|SHRINK|SEAL plus EXEC iff creation
/// used `MFD_NOEXEC_SEAL`.
///
/// Sabotage controls (independent assertions): remove CLOEXEC → fd-flags red;
/// restore a credential-bearing memfd name → neutral-name red; omit or add any
/// seal → exact-set red; stop requesting NOEXEC on a supporting kernel → the
/// EXEC/noexec correspondence reds.
#[test]
#[cfg(target_os = "linux")]
fn ssh_2511_memfd_has_cloexec_neutral_name_and_exact_seals() {
    let secret = PasswordSecret::create("S3NT-INEL").expect("create production memfd");
    let fd_flags = rustix::io::fcntl_getfd(&secret._memfd).expect("read fd flags");
    assert!(
        fd_flags.contains(rustix::io::FdFlags::CLOEXEC),
        "the retained password descriptor must be FD_CLOEXEC: {fd_flags:?}"
    );

    let target = std::fs::read_link(secret.proc_path())
        .expect("read the memfd magic-link target")
        .to_string_lossy()
        .into_owned();
    assert!(
        target.contains("memfd:enzui-pty-data")
            && !target.to_ascii_lowercase().contains("password")
            && !target.to_ascii_lowercase().contains("secret")
            && !target.to_ascii_lowercase().contains("ssh"),
        "the kernel-visible memfd name must be neutral: {target:?}"
    );

    let mut expected = rustix::fs::SealFlags::WRITE
        | rustix::fs::SealFlags::GROW
        | rustix::fs::SealFlags::SHRINK
        | rustix::fs::SealFlags::SEAL;
    if secret._used_noexec_seal {
        expected |= rustix::fs::SealFlags::EXEC;
    }
    let actual = rustix::fs::fcntl_get_seals(&secret._memfd).expect("read memfd seals");
    assert_eq!(
        actual, expected,
        "seal set must be exact; NOEXEC path must carry EXEC and fallback must not"
    );
}
