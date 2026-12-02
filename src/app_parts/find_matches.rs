//! Terminal find-match methods.

use super::*;

impl App {
    /// Resolve the pane's [`FindState`] hits to cell-space highlights against
    /// the visible window `[win_start, win_end)`.
    ///
    /// Hits use lowercase byte offsets. Forward cursors convert each match
    /// boundary to cells using the same byte lengths as the search.
    pub(crate) fn find_matches_for_window(
        &self,
        pane: &model::Pane,
        win_start: usize,
        win_end: usize,
    ) -> Vec<grid_view::MatchHighlight> {
        if self.find_owner.as_deref().is_some_and(|id| id != pane.id) {
            return Vec::new();
        }
        Self::find_matches_for_state(&self.find, pane, win_start, win_end)
    }

    pub(crate) fn find_matches_for_state(
        find: &FindState,
        pane: &model::Pane,
        win_start: usize,
        win_end: usize,
    ) -> Vec<grid_view::MatchHighlight> {
        if !find.open || find.matches.is_empty() || win_start >= win_end {
            return Vec::new();
        }
        let active = find.active_match();
        let start = find.matches.partition_point(|hit| hit.row < win_start);
        let end = find.matches.partition_point(|hit| hit.row < win_end);
        let mut out = Vec::new();
        for hits in find.matches[start..end].chunk_by(|a, b| a.row == b.row) {
            let row = hits[0].row;
            let Some(line) = pane.transcript.get(row) else {
                continue;
            };
            let cells = selection::grapheme_columns(&line.cells)
                .scan(0usize, |offset, (cols, text)| {
                    let start_byte = *offset;
                    let lowercase_len = if text.is_ascii() {
                        text.len()
                    } else {
                        // Context changes Greek sigma's lowercase form but preserves its byte length.
                        text.chars()
                            .flat_map(char::to_lowercase)
                            .map(char::len_utf8)
                            .sum()
                    };
                    *offset = offset.saturating_add(lowercase_len);
                    Some((cols, start_byte..*offset))
                })
                .peekable();
            // Hits are ordered by row and column and share one byte length, so
            // both cursors only move forward.
            let mut starts = cells.clone();
            let mut ends = cells;
            let mut end_cell = 0;
            for hit in hits {
                let hit_end_byte = hit.col.saturating_add(hit.len);
                while starts.peek().is_some_and(|(_, bytes)| bytes.end <= hit.col) {
                    starts.next();
                }
                let Some((cols, _)) = starts.peek() else {
                    break;
                };
                let start_cell = cols.start;
                while ends
                    .peek()
                    .is_some_and(|(_, bytes)| bytes.start < hit_end_byte)
                {
                    end_cell = ends.next().expect("peeked cell").0.end;
                }
                if end_cell > start_cell {
                    out.push(grid_view::MatchHighlight {
                        row: row - win_start,
                        start_cell,
                        end_cell,
                        active: active == Some(hit),
                    });
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid_view::MatchHighlight;

    #[test]
    fn clips_rows_and_preserves_overlapping_wide_matches() {
        let (mut app, _) = App::new(true);
        let pane = app.active_pane_mut().expect("active pane");
        pane.transcript = ["aaa", "e\u{301} 界aaa", "aa"]
            .into_iter()
            .enumerate()
            .map(|(index, text)| {
                TranscriptRow::new(TranscriptLine::monochrome(
                    index.to_string(),
                    text,
                    model::LineTone::Default,
                    false,
                ))
            })
            .collect();
        let mut find = FindState::default();
        find.open();
        find.set_query("aa".to_owned());
        find.search(&pane.transcript);
        find.next_match();
        find.next_match();

        assert_eq!(
            App::find_matches_for_state(&find, pane, 1, 2),
            [
                MatchHighlight {
                    row: 0,
                    start_cell: 4,
                    end_cell: 6,
                    active: true
                },
                MatchHighlight {
                    row: 0,
                    start_cell: 5,
                    end_cell: 7,
                    active: false
                },
            ]
        );
    }

    #[test]
    fn finds_repeated_unicode_matches_and_highlights_their_cells() {
        let (mut app, _) = App::new(true);
        let pane = app.active_pane_mut().expect("active pane");
        pane.transcript = [
            "aÉééZ",
            "a界界z界",
            "a🙂x🙂z",
            "ae\u{301}xe\u{301}z",
            "aİxİz",
            "aİİKxKkz",
            "aKkz",
        ]
        .into_iter()
        .enumerate()
        .map(|(index, text)| {
            TranscriptRow::new(TranscriptLine::monochrome(
                index.to_string(),
                text,
                model::LineTone::Default,
                false,
            ))
        })
        .collect();
        let mut find = FindState::default();
        find.open();
        let cases: [(&str, &[_]); 7] = [
            ("Éé", &[(0, 1, 3), (0, 2, 4)]),
            ("界", &[(1, 1, 3), (1, 3, 5), (1, 6, 8)]),
            ("🙂", &[(2, 1, 3), (2, 4, 6)]),
            ("\u{301}", &[(3, 1, 2), (3, 3, 4)]),
            ("İ", &[(4, 1, 2), (4, 3, 4), (5, 1, 2), (5, 2, 3)]),
            ("\u{307}", &[(4, 1, 2), (4, 3, 4), (5, 1, 2), (5, 2, 3)]),
            (
                "k",
                &[(5, 3, 4), (5, 5, 6), (5, 6, 7), (6, 1, 2), (6, 2, 3)],
            ),
        ];
        for (query, expected) in cases {
            find.set_query(query.to_owned());
            find.search(&pane.transcript);
            assert_eq!(find.matches.len(), expected.len(), "query {query:?}");
            let highlights: Vec<_> =
                App::find_matches_for_state(&find, pane, 0, pane.transcript.len())
                    .into_iter()
                    .map(|hit| (hit.row, hit.start_cell, hit.end_cell))
                    .collect();
            assert_eq!(highlights, expected, "query {query:?}");
        }
    }
}
