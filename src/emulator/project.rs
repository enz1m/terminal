//! Emulator rows as app-side `TranscriptLine`s.
//!
//! One function projects both the visible rows and the rows retained in
//! scrollback, so the two have identical shapes: same cell padding, same run
//! coalescing, same trailing-blank trim, same tone tally.

use std::num::NonZeroU64;

use alacritty_terminal::grid::Row;
use alacritty_terminal::index::Column;
use alacritty_terminal::term::cell::{Cell, Flags, Hyperlink};
use alacritty_terminal::vte::ansi::{Color, NamedColor};
use enzui_core::grapheme_cell::InlineGrapheme;

use crate::escape_policy;
use crate::model::{
    CellInk, LineTone, TranscriptCell, TranscriptHyperlink, TranscriptLine, TranscriptRun,
    cell_attr,
};

/// A cell colour as a colour **source** ([`CellInk`]), not a resolved RGB:
/// the view resolves it against the active scheme on each paint, so a scheme
/// change recolours text already on screen.
pub(crate) fn ink(color: Color) -> CellInk {
    match color {
        Color::Spec(rgb) => CellInk::TrueColor(rgb.r, rgb.g, rgb.b),
        Color::Indexed(i) => CellInk::Indexed(i),
        Color::Named(named) => match palette_index(named) {
            Some(i) => CellInk::Indexed(i),
            None => CellInk::Default,
        },
    }
}

/// The palette slot of a named colour; `None` for the default colours.
fn palette_index(named: NamedColor) -> Option<u8> {
    let index = named as usize;
    if index < 16 {
        return Some(index as u8);
    }
    match named {
        NamedColor::DimBlack
        | NamedColor::DimRed
        | NamedColor::DimGreen
        | NamedColor::DimYellow
        | NamedColor::DimBlue
        | NamedColor::DimMagenta
        | NamedColor::DimCyan
        | NamedColor::DimWhite => Some((index - NamedColor::DimBlack as usize) as u8),
        _ => None,
    }
}

/// Foreground of a reverse-video cell: its background. A default background
/// reverses to the scheme's canvas, so the glyph reads as a hole in the block.
fn ink_fg_reversed(bg: Color) -> CellInk {
    match ink(bg) {
        CellInk::Default => CellInk::SchemeBackground,
        other => other,
    }
}

/// Background of a reverse-video cell: its foreground. A default foreground
/// reverses to the scheme's ink, so the cell is a filled block.
fn ink_bg_reversed(fg: Color) -> CellInk {
    match ink(fg) {
        CellInk::Default => CellInk::SchemeForeground,
        other => other,
    }
}

/// The semantic tone of a cell's foreground. Faint (SGR 2) is Subtle whatever
/// the colour, as before.
pub(crate) fn tone_for(fg: Color, flags: Flags) -> LineTone {
    if flags.contains(Flags::DIM) {
        return LineTone::Subtle;
    }
    match ink(fg) {
        CellInk::Indexed(i) => tone_from_ansi_index(i),
        CellInk::TrueColor(r, g, b) => tone_from_rgb(r, g, b),
        _ => LineTone::Default,
    }
}

pub(crate) fn tone_from_ansi_index(i: u8) -> LineTone {
    match i % 16 {
        0 => LineTone::Muted,
        1 | 9 => LineTone::Error,
        2 | 10 => LineTone::Success,
        3 | 11 => LineTone::Warning,
        4 | 12 | 6 | 14 | 5 | 13 => LineTone::Accent,
        _ => LineTone::Default,
    }
}

pub(crate) fn tone_from_rgb(r: u8, g: u8, b: u8) -> LineTone {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max.saturating_sub(min) < 32 {
        return if max < 80 {
            LineTone::Muted
        } else {
            LineTone::Default
        };
    }
    if r >= g && r >= b {
        if g >= 150 && b < 100 {
            LineTone::Warning
        } else {
            LineTone::Error
        }
    } else if g >= r && g >= b {
        LineTone::Success
    } else {
        LineTone::Accent
    }
}

fn tone_index(t: LineTone) -> usize {
    match t {
        LineTone::Default => 0,
        LineTone::Muted => 1,
        LineTone::Subtle => 2,
        LineTone::Accent => 3,
        LineTone::Success => 4,
        LineTone::Warning => 5,
        LineTone::Error => 6,
    }
}

fn tone_from_index(i: usize) -> LineTone {
    match i {
        1 => LineTone::Muted,
        2 => LineTone::Subtle,
        3 => LineTone::Accent,
        4 => LineTone::Success,
        5 => LineTone::Warning,
        6 => LineTone::Error,
        _ => LineTone::Default,
    }
}

/// The SGR attributes of a cell, as [`cell_attr`] bits.
pub(crate) fn attrs_of(flags: Flags) -> u8 {
    let mut attrs = 0;
    for (flag, bit) in [
        (Flags::ITALIC, cell_attr::ITALIC),
        (Flags::UNDERLINE, cell_attr::UNDERLINE),
        (Flags::DOUBLE_UNDERLINE, cell_attr::DOUBLE_UNDERLINE),
        (Flags::UNDERCURL, cell_attr::CURLY_UNDERLINE),
        (Flags::DOTTED_UNDERLINE, cell_attr::DOTTED_UNDERLINE),
        (Flags::DASHED_UNDERLINE, cell_attr::DASHED_UNDERLINE),
        (Flags::STRIKEOUT, cell_attr::STRIKETHROUGH),
        (Flags::HIDDEN, cell_attr::HIDDEN),
    ] {
        if flags.contains(flag) {
            attrs |= bit;
        }
    }
    attrs
}

fn blank_cell() -> TranscriptCell {
    TranscriptCell {
        text: InlineGrapheme::new(" "),
        tone: LineTone::Default,
        bold: false,
        blank: true,
        fg: CellInk::Default,
        bg: CellInk::Default,
        attrs: 0,
    }
}

/// A row of `cols` blank cells (a row the emulator has not drawn yet).
#[cfg(test)]
pub(crate) fn blank_line(
    id: String,
    is_prompt: bool,
    cursor_col: usize,
    cols: usize,
) -> TranscriptLine {
    TranscriptLine {
        id,
        text: String::new(),
        hyperlinks: Vec::new(),
        tone: LineTone::Default,
        runs: Vec::new(),
        cells: (0..cols).map(|_| blank_cell()).collect(),
        is_prompt,
        cursor_col: if is_prompt { cursor_col as i32 } else { 0 },
    }
}

/// One cell as the projection reads it, from a visible row or a retained one.
pub(crate) struct CellView<'a> {
    pub c: char,
    pub zerowidth: &'a [char],
    pub fg: Color,
    pub bg: Color,
    pub flags: Flags,
    pub link: Option<Hyperlink>,
}

impl<'a> CellView<'a> {
    pub(crate) fn of(cell: &'a Cell) -> Self {
        Self {
            c: cell.c,
            zerowidth: cell.zerowidth().unwrap_or_default(),
            fg: cell.fg,
            bg: cell.bg,
            flags: cell.flags,
            link: if cell.extra.is_some() {
                cell.hyperlink()
            } else {
                None
            },
        }
    }
}

/// One visible emulator row as a `TranscriptLine` of `cols` cells.
pub(crate) fn project_cells(
    cells: &[Cell],
    id: &str,
    is_prompt: bool,
    cursor_col: usize,
    cols: usize,
    link_generation: Option<NonZeroU64>,
) -> TranscriptLine {
    project_row(
        cells.iter().map(CellView::of),
        id,
        is_prompt,
        cursor_col,
        cols,
        link_generation,
    )
}

/// Projects one row, `cells` (at most `cols` long; a retained row drops its
/// trailing default blanks), into a `TranscriptLine` of `cols` cells.
///
/// `link_generation` is the authority the row's OSC 8 ranges are stamped
/// with; `None` projects no ranges at all.
pub(crate) fn project_row<'a>(
    cells: impl Iterator<Item = CellView<'a>>,
    id: &str,
    is_prompt: bool,
    cursor_col: usize,
    cols: usize,
    link_generation: Option<NonZeroU64>,
) -> TranscriptLine {
    project_row_impl::<false>(cells, id, is_prompt, cursor_col, cols, link_generation)
}

fn project_row_impl<'a, const TEXT_ONLY: bool>(
    cells: impl Iterator<Item = CellView<'a>>,
    id: &str,
    is_prompt: bool,
    cursor_col: usize,
    cols: usize,
    link_generation: Option<NonZeroU64>,
) -> TranscriptLine {
    let mut text = String::new();
    let mut runs: Vec<TranscriptRun> = Vec::new();
    let mut out: Vec<TranscriptCell> = if TEXT_ONLY {
        Vec::new()
    } else {
        Vec::with_capacity(cols)
    };
    let mut hyperlinks: Vec<TranscriptHyperlink> = Vec::new();
    let mut pending_text = String::new();
    let mut pending_tone = LineTone::Default;
    let mut pending_bold = false;
    let mut pending_start_col = 0usize;
    let mut have_pending = false;
    let mut hits = [0u32; 7];
    let mut bold_default_hits = 0u32;
    let mut grapheme = String::new();

    let mut cells = cells.take(cols).enumerate().peekable();
    while let Some((col, cell)) = cells.next() {
        let mut flags = cell.flags;
        if flags.contains(Flags::WIDE_CHAR_SPACER) {
            // The second column of the wide glyph before it.
            continue;
        }
        // A wide glyph whose second column was edited away is broken: it
        // shows as a blank, as in xterm.
        let broken = flags.contains(Flags::WIDE_CHAR)
            && !cells
                .peek()
                .is_some_and(|(_, next)| next.flags.contains(Flags::WIDE_CHAR_SPACER));
        if broken {
            flags.remove(Flags::WIDE_CHAR);
        }
        grapheme.clear();
        if broken
            || flags.contains(Flags::LEADING_WIDE_CHAR_SPACER)
            || cell.c == '\0'
            || cell.c == '\t'
        {
            grapheme.push(' ');
        } else {
            grapheme.push(cell.c);
            grapheme.extend(cell.zerowidth);
        }
        let s = grapheme.as_str();
        let bold = flags.contains(Flags::BOLD);
        let tone = tone_for(cell.fg, flags);
        if !TEXT_ONLY {
            let width = if flags.contains(Flags::WIDE_CHAR) {
                2
            } else {
                1
            };
            if let Some(generation) = link_generation
                && let Some(link) = &cell.link
                && escape_policy::link_is_openable(link.uri())
            {
                let uri = link.uri();
                if let Some(previous) = hyperlinks.last_mut()
                    && previous.uri == uri
                    && previous.end_col == col
                {
                    previous.end_col = col + width;
                } else if hyperlinks.len() < escape_policy::MAX_LINE_HYPERLINKS {
                    hyperlinks.push(TranscriptHyperlink {
                        start_col: col,
                        end_col: col + width,
                        uri: uri.to_owned(),
                        generation: generation.get(),
                    });
                }
            }
            let (fg, bg) = if flags.contains(Flags::INVERSE) {
                (ink_fg_reversed(cell.bg), ink_bg_reversed(cell.fg))
            } else {
                (ink(cell.fg), ink(cell.bg))
            };
            let blank = s.trim().is_empty();
            if !blank {
                if matches!(tone, LineTone::Default) && bold {
                    bold_default_hits += 1;
                } else {
                    hits[tone_index(tone)] += 1;
                }
            }
            while out.len() < col {
                out.push(blank_cell());
            }
            let attrs = attrs_of(flags);
            out.push(TranscriptCell {
                text: InlineGrapheme::new(s),
                tone,
                bold,
                blank,
                fg,
                bg,
                attrs,
            });
            if width == 2 && out.len() < cols {
                out.push(TranscriptCell {
                    text: InlineGrapheme::new(" "),
                    tone,
                    bold,
                    blank: true,
                    fg,
                    bg,
                    attrs,
                });
            }
        }
        if have_pending && (tone != pending_tone || bold != pending_bold) {
            runs.push(TranscriptRun {
                text: std::mem::take(&mut pending_text),
                tone: pending_tone,
                bold: pending_bold,
                start_col: pending_start_col as i32,
            });
            pending_start_col = col;
        }
        if !have_pending {
            pending_start_col = col;
        }
        pending_text.push_str(s);
        pending_tone = tone;
        pending_bold = bold;
        have_pending = true;
        text.push_str(s);
    }
    if !TEXT_ONLY {
        while out.len() < cols {
            out.push(blank_cell());
        }
    }
    if have_pending && !pending_text.is_empty() {
        runs.push(TranscriptRun {
            text: pending_text,
            tone: pending_tone,
            bold: pending_bold,
            start_col: pending_start_col as i32,
        });
    }
    while runs
        .last()
        .is_some_and(|r| r.text.trim().is_empty() && matches!(r.tone, LineTone::Default) && !r.bold)
    {
        let dropped = runs.pop().unwrap();
        let cut = text.len().saturating_sub(dropped.text.len());
        text.truncate(cut);
    }
    while text.ends_with(' ') {
        text.pop();
        if let Some(last) = runs.last_mut()
            && last.text.ends_with(' ')
        {
            last.text.pop();
        }
    }
    if runs.last().is_some_and(|r| r.text.is_empty()) {
        runs.pop();
    }
    let mut best_idx = 0usize;
    let mut best_hits = 0u32;
    for (i, &h) in hits.iter().enumerate().skip(1) {
        if h > best_hits {
            best_hits = h;
            best_idx = i;
        }
    }
    let tone = if best_hits > 0 {
        tone_from_index(best_idx)
    } else if bold_default_hits > 0 {
        LineTone::Accent
    } else {
        LineTone::Default
    };
    TranscriptLine {
        id: if TEXT_ONLY {
            String::new()
        } else {
            id.to_owned()
        },
        text,
        hyperlinks,
        tone,
        runs,
        cells: out,
        is_prompt,
        cursor_col: if is_prompt { cursor_col as i32 } else { 0 },
    }
}

type RetainedExtra = (Box<[char]>, Option<Hyperlink>);
const INLINE_BYTES: usize = 24;

pub(crate) struct RetainedRow(RowStorage);

enum RowStorage {
    Short {
        bytes: [u8; INLINE_BYTES],
        len: u8,
    },
    Plain(Box<[u8]>),
    Styled {
        cells: Box<[RetainedCell]>,
        extras: Box<[RetainedExtra]>,
    },
}

#[derive(Clone, Copy)]
struct RetainedCell {
    c: char,
    fg: Color,
    bg: Color,
    flags: Flags,
    /// 0, or 1 + the index of this cell's entry in `extras`.
    extra: u16,
}

impl RetainedRow {
    /// [`RetainedRow::copy`] of an emulator row. Cells the emulator has not
    /// written since it last reset the row are blanks with the last cell's
    /// background, so when that is the default the search for the last kept
    /// cell starts at the end of the written ones. A 200-column screen of
    /// short lines otherwise looked at every trailing blank of every row.
    pub(crate) fn copy_row(row: &Row<Cell>) -> Self {
        let cells = &row[Column(0)..];
        let written = match cells.last() {
            Some(last) if last.bg == Cell::default().bg => row.occupied(),
            _ => cells.len(),
        };
        Self::copy(&cells[..written])
    }

    /// Copies `cells` up to the last one that is not a default blank. Most
    /// rows end in blanks, so the end is found from the right first and only
    /// the kept cells are copied.
    pub(crate) fn copy(cells: &[Cell]) -> Self {
        let blank = Cell::default();
        let keep = cells
            .iter()
            .rposition(|cell| {
                cell.c != ' '
                    || cell.extra.is_some()
                    || cell.flags != blank.flags
                    || cell.bg != blank.bg
                    || cell.fg != blank.fg
            })
            .map_or(0, |last| last + 1);
        let cells = &cells[..keep];
        if cells.iter().all(|cell| {
            cell.c.is_ascii()
                && cell.extra.is_none()
                && cell.flags == blank.flags
                && cell.fg == blank.fg
                && cell.bg == blank.bg
        }) {
            let mut bytes = [0; INLINE_BYTES];
            if keep <= bytes.len() {
                for (byte, cell) in bytes.iter_mut().zip(cells) {
                    *byte = cell.c as u8;
                }
                return Self(RowStorage::Short {
                    bytes,
                    len: keep as u8,
                });
            }
            return Self(RowStorage::Plain(
                cells.iter().map(|cell| cell.c as u8).collect(),
            ));
        }
        let mut extras = Vec::new();
        let cells = cells
            .iter()
            .map(|cell| {
                let mut extra = 0;
                if cell.extra.is_some() && extras.len() < usize::from(u16::MAX) {
                    extras.push((
                        cell.zerowidth().unwrap_or_default().into(),
                        cell.hyperlink(),
                    ));
                    extra = extras.len() as u16;
                }
                RetainedCell {
                    c: cell.c,
                    fg: cell.fg,
                    bg: cell.bg,
                    flags: cell.flags,
                    extra,
                }
            })
            .collect();
        Self(RowStorage::Styled {
            cells,
            extras: extras.into_boxed_slice(),
        })
    }

    pub(crate) fn project_text(&self, cols: usize) -> String {
        project_row_impl::<true>(self.views(), "", false, 0, cols, None).text
    }

    pub(crate) fn views(&self) -> impl Iterator<Item = CellView<'_>> {
        let (plain, cells, extras): (&[u8], &[RetainedCell], &[RetainedExtra]) = match &self.0 {
            RowStorage::Short { bytes, len } => (&bytes[..usize::from(*len)], &[], &[]),
            RowStorage::Plain(bytes) => (bytes, &[], &[]),
            RowStorage::Styled { cells, extras } => (&[], cells, extras),
        };
        let blank = Cell::default();
        plain
            .iter()
            .map(move |&byte| CellView {
                c: char::from(byte),
                zerowidth: &[],
                fg: blank.fg,
                bg: blank.bg,
                flags: blank.flags,
                link: None,
            })
            .chain(cells.iter().map(move |cell| {
                let (zerowidth, link) = match cell.extra {
                    0 => (&[][..], None),
                    n => {
                        let (zerowidth, link) = &extras[usize::from(n) - 1];
                        (&zerowidth[..], link.clone())
                    }
                };
                CellView {
                    c: cell.c,
                    zerowidth,
                    fg: cell.fg,
                    bg: cell.bg,
                    flags: cell.flags,
                    link,
                }
            }))
    }

    /// The same row with its links dropped.
    pub(crate) fn without_links(&self) -> Self {
        Self(match &self.0 {
            RowStorage::Short { bytes, len } => RowStorage::Short {
                bytes: *bytes,
                len: *len,
            },
            RowStorage::Plain(bytes) => RowStorage::Plain(bytes.clone()),
            RowStorage::Styled { cells, extras } => RowStorage::Styled {
                cells: cells.clone(),
                extras: extras
                    .iter()
                    .map(|(zerowidth, _)| (zerowidth.clone(), None))
                    .collect(),
            },
        })
    }
}

/// One visible row straight to the view's cells, for a live pane: the same
/// cells as [`project_cells`] followed by `terminal_view::row_cells` with no
/// overlays (a test holds the two equal), without building the transcript
/// line in between.
pub(crate) fn live_row(cells: &[Cell], cols: usize) -> Vec<enzui_terminal::Cell> {
    view_row(cells.iter(), cols)
}

/// What [`view_row`] reads of a cell: an emulator cell on screen, or a
/// scrollback row's retained one.
pub(crate) trait ViewSource {
    fn c(&self) -> char;
    fn zerowidth(&self) -> &[char];
    fn fg(&self) -> Color;
    fn bg(&self) -> Color;
    fn flags(&self) -> Flags;
}

impl ViewSource for &Cell {
    fn c(&self) -> char {
        self.c
    }
    fn zerowidth(&self) -> &[char] {
        Cell::zerowidth(self).unwrap_or_default()
    }
    fn fg(&self) -> Color {
        self.fg
    }
    fn bg(&self) -> Color {
        self.bg
    }
    fn flags(&self) -> Flags {
        self.flags
    }
}

impl ViewSource for CellView<'_> {
    fn c(&self) -> char {
        self.c
    }
    fn zerowidth(&self) -> &[char] {
        self.zerowidth
    }
    fn fg(&self) -> Color {
        self.fg
    }
    fn bg(&self) -> Color {
        self.bg
    }
    fn flags(&self) -> Flags {
        self.flags
    }
}

impl RetainedRow {
    /// This row straight to the view's cells, padded to `cols`, as
    /// [`live_row`] converts a row on screen.
    pub(crate) fn view_row(&self, cols: usize) -> Vec<enzui_terminal::Cell> {
        view_row(self.views(), cols)
    }
}

/// [`live_row`] over any row of cells.
fn view_row<C: ViewSource>(
    cells: impl Iterator<Item = C>,
    cols: usize,
) -> Vec<enzui_terminal::Cell> {
    use crate::terminal_view::CellAppearance;
    use enzui_terminal::CellFlags as View;
    let blank = || {
        CellAppearance::new(
            false,
            LineTone::Default,
            CellInk::Default,
            CellInk::Default,
            0,
        )
        .cell(' ', "", true, || false)
        .0
    };
    let mut out: Vec<enzui_terminal::Cell> = Vec::with_capacity(cols);
    let mut grapheme = String::new();
    let mut last_appearance = None;
    // Whether the last cell pushed was a wide glyph (its next blank is its
    // second column).
    let mut spacer = false;
    let mut push =
        |out: &mut Vec<enzui_terminal::Cell>, mut cell: enzui_terminal::Cell, blank: bool| {
            if spacer && blank {
                cell.flags |= View::WIDE_SPACER;
            }
            spacer = cell.flags.contains(View::WIDE);
            out.push(cell);
        };
    let mut cells = cells.take(cols).enumerate().peekable();
    while let Some((col, cell)) = cells.next() {
        let mut flags = cell.flags();
        if flags.contains(Flags::WIDE_CHAR_SPACER) {
            continue;
        }
        let broken = flags.contains(Flags::WIDE_CHAR)
            && !cells
                .peek()
                .is_some_and(|(_, next)| next.flags().contains(Flags::WIDE_CHAR_SPACER));
        if broken {
            flags.remove(Flags::WIDE_CHAR);
        }
        let (first, marks) = if broken
            || flags.contains(Flags::LEADING_WIDE_CHAR_SPACER)
            || cell.c() == '\0'
            || cell.c() == '\t'
        {
            (' ', &[][..])
        } else {
            (cell.c(), cell.zerowidth())
        };
        let combining = if marks.is_empty() {
            ""
        } else {
            grapheme.clear();
            grapheme.push(first);
            grapheme.extend(marks.iter().copied());
            &grapheme[first.len_utf8()..]
        };
        let key = (cell.fg(), cell.bg(), flags);
        let appearance = match last_appearance {
            Some((previous, appearance)) if key == previous => appearance,
            _ => {
                let (fg, bg) = if flags.contains(Flags::INVERSE) {
                    (ink_fg_reversed(key.1), ink_bg_reversed(key.0))
                } else {
                    (ink(key.0), ink(key.1))
                };
                let appearance = CellAppearance::new(
                    flags.contains(Flags::BOLD),
                    tone_for(key.0, flags),
                    fg,
                    bg,
                    attrs_of(flags),
                );
                last_appearance = Some((key, appearance));
                appearance
            }
        };
        let is_blank = first.is_whitespace() && marks.iter().copied().all(char::is_whitespace);
        while out.len() < col {
            push(&mut out, blank(), true);
        }
        let (view, _) = appearance.cell(first, combining, is_blank, || {
            let mut bytes = [0; 4];
            let text: &str = if combining.is_empty() {
                first.encode_utf8(&mut bytes)
            } else {
                &grapheme
            };
            termwiz::cell::unicode_column_width(text, None) > 1
        });
        push(&mut out, view, is_blank);
        if flags.contains(Flags::WIDE_CHAR) && out.len() < cols {
            let (view, _) = appearance.cell(' ', "", true, || false);
            push(&mut out, view, true);
        }
    }
    while out.len() < cols {
        push(&mut out, blank(), true);
    }
    out
}
