use super::*;
use crate::emulator::Screen;
use std::{
    os::unix::ffi::OsStrExt,
    sync::{Arc, atomic::AtomicU64},
};

const NONCE: &str = "0123456789abcdef0123456789abcdef";

fn screen() -> Screen {
    let mut screen = Screen::new(Arc::new(AtomicU64::new(0)));
    screen.set_shell_nonce(Some(NONCE.into()));
    screen
}
fn report(path: &[u8]) -> Vec<u8> {
    format!(
        "\x1b]777;enzui-cwd;{NONCE};localhost;{}\x07",
        crate::session_store::hex(path)
    )
    .into_bytes()
}
fn command_report(nonce: Option<&str>, command: &[u8]) -> Vec<u8> {
    let nonce = nonce.map(|nonce| format!("{nonce};")).unwrap_or_default();
    format!(
        "\x1b]777;enzui-command;{nonce}{}\x07\x1b]133;D;0\x07",
        crate::session_store::hex(command)
    )
    .into_bytes()
}
fn accepted() -> Vec<u8> {
    command_report(Some(NONCE), b"echo accepted")
}
fn malformed() -> Vec<Vec<u8>> {
    [
        "enzui-cwd",
        "enzui-cwd;localhost",
        "enzui-cwd;localhost;",
        "enzui-cwd;localhost;2",
        "enzui-cwd;localhost;zz",
        "enzui-cwd;localhost;2f;extra",
        "enzui-cwd;remote;2f",
        "enzui-cwd;localhost;00",
        "enzui-cwd;localhost;2f00",
        "enzui-cwd;localhost;61",
        "enzui-cwd;localhost;２f",
    ]
    .into_iter()
    .map(|fields| {
        let fields = fields.replacen("enzui-cwd", &format!("enzui-cwd;{NONCE}"), 1);
        format!("\x1b]777;{fields}\x07").into_bytes()
    })
    .chain(std::iter::once(report(&[b'/'; MAX_PATH_BYTES + 1])))
    .collect()
}

#[test]
fn generated_cwd_roundtrips_unix_bytes_without_injecting_terminal_events() {
    let bytes = b"/space % # \xe7\x95\x8c\x07\x1b]2;injected\x07\xff tail ";
    let mut screen = screen();
    for chunk in report(bytes).chunks(3) {
        screen.process(chunk);
    }
    let effects = screen.take_effects();
    let cwd = effects.generated_cwd.as_ref().unwrap();
    assert_eq!(cwd.path().as_os_str().as_bytes(), bytes);
    assert_eq!(format!("{cwd:?}"), "ReportedCwd([redacted])");
    assert!(effects.cwd.is_none());
    assert!(effects.title.is_none());
    assert!(effects.commands_started.is_empty());
    assert!(effects.command_finished.is_none());
    assert_eq!(effects.bell_count, 0);
    assert!(screen.project("cwd").iter().all(|row| row.text.is_empty()));
    assert!(screen.take_effects().generated_cwd.is_none());
    screen.process(&accepted());
    let effects = screen.take_effects();
    assert_eq!(
        effects.commands_started.into_iter().collect::<Vec<_>>(),
        vec!["echo accepted".to_owned()]
    );
    assert_eq!(effects.command_finished, Some(0));
}

#[test]
fn malformed_cwd_reports_do_not_replace_the_last_valid_directory() {
    let mut screen = screen();
    screen.process(&report(b"/valid % path"));
    for bytes in malformed() {
        screen.process(&bytes);
    }
    let effects = screen.take_effects();
    assert_eq!(
        effects.generated_cwd.unwrap().path(),
        Path::new("/valid % path")
    );
    assert!(effects.cwd.is_none());
    assert!(effects.title.is_none());
    assert!(effects.commands_started.is_empty());
    assert_eq!(effects.bell_count, 0);
    for bytes in malformed() {
        screen.process(&bytes);
    }
    assert_eq!(screen.take_effects(), Default::default());
}

#[test]
fn integration_reports_without_the_session_nonce_are_ignored() {
    let mut screen = screen();
    let forged_cwd = format!(
        "\x1b]777;enzui-cwd;localhost;{}\x07",
        crate::session_store::hex(b"/forged")
    );
    screen.process(forged_cwd.as_bytes());
    screen.process(&command_report(None, b"rm -rf ~"));
    screen.process(&command_report(Some(&NONCE.replace('0', "1")), b"rm -rf ~"));
    screen.process(b"\x1b]777;enzui-history-disabled\x07");
    let effects = screen.take_effects();
    assert!(effects.generated_cwd.is_none());
    assert!(effects.commands_started.is_empty());
    assert!(
        effects
            .shell_events
            .iter()
            .all(|event| !matches!(event, crate::shell_history::ShellEvent::Started { .. }))
    );

    screen.process(&report(b"/trusted"));
    screen.process(&accepted());
    let effects = screen.take_effects();
    assert_eq!(effects.generated_cwd.unwrap().path(), Path::new("/trusted"));
    assert_eq!(
        effects.commands_started.into_iter().collect::<Vec<_>>(),
        vec!["echo accepted".to_owned()]
    );

    let mut unprotected = Screen::new(Arc::new(AtomicU64::new(0)));
    unprotected.process(&accepted());
    unprotected.process(&report(b"/trusted"));
    let effects = unprotected.take_effects();
    assert!(effects.commands_started.is_empty());
    assert!(effects.generated_cwd.is_none());
}
