//! Scrollback bounds.
use super::*;

#[test]
fn retained_rows_preserve_selection_and_link_ranges_after_eviction() {
    let stream = concat!(
        "one\r\ntwo\r\nthree\r\nfour\r\nshort\r\n",
        "a plain line longer than twenty-four bytes\r\n",
        "\x1b[31m界\x1b[0me\u{301} \x1b]8;;https://example.org/\x1b\\link\x1b]8;;\x07\r\n",
        "visible\r\n"
    );
    for chunk in [stream.len(), 1, 7] {
        let mut s = screen(2, 48);
        s.set_max_scrollback(3);
        for bytes in stream.as_bytes().chunks(chunk) {
            s.process(bytes);
        }
        let rows = s.project("s");
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0].id, "scrollback-5");
        let range = crate::selection::SelectionRange::from_anchor_focus((0, 0), (2, 7), false);
        assert_eq!(
            range.selected_text(&rows),
            "short\na plain line longer than twenty-four bytes\n界e\u{301} link"
        );
        let links = &rows[2].hyperlinks;
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].uri, "https://example.org/");
        assert_eq!((links[0].start_col, links[0].end_col), (4, 8));
        s.process(b"\x1b[3J");
        assert_eq!(s.scrollback_len(), 0);
        assert_eq!(rows[0].text, "short");
    }
}
