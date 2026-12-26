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

fn screen(rows: usize, cols: usize) -> Screen {
    let mut screen = Screen::new(Arc::new(AtomicU64::new(0)));
    screen.resize(rows, cols);
    screen
}
