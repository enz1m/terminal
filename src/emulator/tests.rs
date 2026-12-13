use super::*;

/// The cached [`Screen::project`] must equal a from-scratch projection of the
/// same state, row for row and cell for cell.
fn assert_equivalent(screen: &mut Screen, sid: &str) {
    let fast = screen.project(sid);
    let reference = screen.project_deep_reference(sid);
    assert_eq!(fast.len(), reference.len(), "row count differs");
    for (i, (f, r)) in fast.iter().zip(reference.iter()).enumerate() {
        assert_eq!(
            **f, *r,
            "row {i} differs between cached and fresh projection"
        );
    }
}

#[path = "tests/deferred_tests.rs"]
mod deferred_tests;

#[path = "tests/osc_tests.rs"]
mod osc_tests;

#[path = "tests/scrollback_tests.rs"]
mod scrollback_tests;

fn screen(rows: usize, cols: usize) -> Screen {
    let mut screen = Screen::new(Arc::new(AtomicU64::new(0)));
    screen.resize(rows, cols);
    screen
}

/// Long runs of text that wrap past the bottom of the screen keep the same
/// scrollback and screen whether written a row at a time or a character at
/// a time.
///
/// Sabotage: in `Hooked::input_ascii`, skip `keep_top` before a wrapping
/// row. The rows that wrapped off the top are then lost from the scrollback.
#[test]
fn wrapped_runs_reach_the_scrollback_as_single_characters_do() {
    let mut text = Vec::new();
    for i in 0..60 {
        text.extend(format!("{i}: ").as_bytes());
        text.extend(std::iter::repeat_n(b'a' + (i % 26) as u8, (i * 7) % 41));
        // Repeat the last character (REP), sometimes past the row's end.
        text.extend(format!("\x1b[{}b", (i * 13) % 57).as_bytes());
        text.extend(if i % 5 == 0 {
            &b"\x1b[31mred\x1b[m\r\n"[..]
        } else if i % 3 == 0 {
            &b"\r\n"[..]
        } else {
            &b" "[..]
        });
    }
    let shown = |single: bool| {
        handler::SINGLE_CHARACTERS.with(|flag| flag.set(single));
        let mut screen = Screen::new(Arc::new(AtomicU64::new(0)));
        screen.resize(5, 11);
        screen.process(&text);
        let rows = screen
            .project("s")
            .into_iter()
            .map(|row| format!("{:?}", *row))
            .collect::<Vec<_>>();
        handler::SINGLE_CHARACTERS.with(|flag| flag.set(false));
        rows
    };
    let whole = shown(false);
    assert!(whole.len() > 5, "rows scrolled off");
    assert_eq!(whole, shown(true));
}
