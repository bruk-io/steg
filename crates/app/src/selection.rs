//! What text is selected in one pane: how a selection grows, when it is dropped, and the
//! text it copies (task a-terminal-to-use-every-day/11-app-selection-and-copy). No gpui type
//! appears here, so all of it is tested without a window.
//!
//! A selection is anchored to [`RowId`]s, not to positions on screen, so it stays on its text
//! while output scrolls, and one mechanism serves the live screen and scrollback.
//!
//! Rows that wrap are copied as one line (`copy-a-wrapped-line-as-one-line` R1 to R3).
//!
//! It keeps its own copy of the rows it covers. A view following the live screen never
//! fetches scrollback, so a selected row that scrolls off could not be read again. The
//! highlight and the copied text both come from that copy, so they cannot disagree.

use std::ops::Range;

use steg_sdk::{Row, RowId};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::model::{Model, columns_per_grapheme, run_columns};
use crate::reach::{Gathered, Pending, Reach, Read, reach};
use crate::scrollback::Scrollback;

/// The characters that end a word, besides whitespace and box drawing.
const WORD_DELIMITERS: &str = "'\"`|:;,()[]{}<>$";

/// One cell, named by its row's own identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct CellPoint {
    pub(crate) row: RowId,
    pub(crate) column: u16,
}

/// The unit a selection grows by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Granularity {
    Cell,
    Word,
    Line,
}

impl Granularity {
    pub(crate) fn from_click_count(count: usize) -> Self {
        match count {
            0 | 1 => Self::Cell,
            2 => Self::Word,
            _ => Self::Line,
        }
    }
}

/// A stretch of cells across one or more rows. `end.row` is the last row in it, and
/// `end.column` is exclusive; `u16::MAX` there means "to the end of the row".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    pub(crate) start: CellPoint,
    pub(crate) end: CellPoint,
}

impl Span {
    pub(crate) fn on_row(row: RowId, columns: Range<u16>) -> Self {
        Self {
            start: CellPoint {
                row,
                column: columns.start,
            },
            end: CellPoint {
                row,
                column: columns.end,
            },
        }
    }

    fn joined_with(self, other: Self) -> Self {
        Self {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }

    /// The columns this covers on `row`, or `None` if it does not reach that row.
    fn columns_on(&self, row: RowId) -> Option<Range<u16>> {
        if row < self.start.row || row > self.end.row {
            return None;
        }
        let start = if row == self.start.row {
            self.start.column
        } else {
            0
        };
        let end = if row == self.end.row {
            self.end.column
        } else {
            u16::MAX
        };
        Some(start..end)
    }
}

/// Every row that can be read right now: the live grid, and the scrollback held above it.
pub(crate) struct ScreenRows<'a> {
    pub(crate) top_row: RowId,
    pub(crate) oldest_row: RowId,
    pub(crate) alternate_screen: bool,
    pub(crate) live: &'a [Row],
    /// The rows of `live` that wrap ([`Model::wraps`]).
    pub(crate) live_wraps: &'a [(u16, u16)],
    pub(crate) held: &'a Scrollback,
}

impl<'a> ScreenRows<'a> {
    pub(crate) fn new(model: &'a Model, held: &'a Scrollback) -> Self {
        Self {
            top_row: model.top_row(),
            oldest_row: model.oldest_row(),
            alternate_screen: model.alternate_screen(),
            live: model.rows(),
            live_wraps: model.wraps(),
            held,
        }
    }

    /// The row `id` names, with the columns its line runs to if it wraps.
    pub(crate) fn row(&self, id: RowId) -> Option<(&'a Row, Option<u16>)> {
        let row = self.held.row_at(id, self.top_row, self.live)?;
        Some((row, self.held.wraps_at(id, self.top_row, self.live_wraps)))
    }

    pub(crate) fn live_rows(&self) -> impl Iterator<Item = (RowId, (&'a Row, Option<u16>))> {
        let top_row = self.top_row;
        (top_row.offset..)
            .zip(self.live)
            .filter_map(move |(offset, _)| {
                let id = RowId { offset, ..top_row };
                Some((id, self.row(id)?))
            })
    }

    /// The first row there is to read: the alternate screen has no history.
    pub(crate) fn floor(&self) -> RowId {
        if self.alternate_screen {
            self.top_row
        } else {
            self.oldest_row
        }
    }

    /// Whether `id` belongs on the live grid but past its end.
    pub(crate) fn is_past_the_grid(&self, id: RowId) -> bool {
        id >= self.top_row && self.row(id).is_none()
    }
}

/// One pane's selection.
pub(crate) struct Selection {
    granularity: Granularity,
    /// The unit under the press. It stays selected however far the pointer goes.
    origin: Span,
    /// The cell the pointer last asked to reach, which `range` may stop short of.
    target: CellPoint,
    /// What is really selected.
    range: Span,
    /// Whether the pointer has ever taken `range` past `origin`. A plain click has not, and
    /// so selects nothing.
    dragged: bool,
    alternate_screen: bool,
    /// Holds every row in `range`, with the columns its line runs to if it wraps. During a
    /// drag, also every live row seen since the press, so the pointer can still reach the ones
    /// that have scrolled off. A word or line drag fetches through it.
    pub(crate) gathered: Gathered,
}

/// What a press starts.
pub(crate) enum Begun {
    Selected(Selection),
    /// The word or line may run into rows not held yet (R4, R5).
    Waiting(Pending),
}

impl Selection {
    /// The selection a press makes at once: `None` if the pressed row cannot be read, or rows
    /// around it are needed first.
    #[cfg(test)]
    pub(crate) fn begin(
        at: CellPoint,
        granularity: Granularity,
        screen: &ScreenRows<'_>,
    ) -> Option<Self> {
        match Self::start(at, granularity, screen)? {
            Begun::Selected(selection) => Some(selection),
            Begun::Waiting(_) => None,
        }
    }

    /// Starts a selection at a press. `None` if the pressed row cannot be read.
    pub(crate) fn start(
        at: CellPoint,
        granularity: Granularity,
        screen: &ScreenRows<'_>,
    ) -> Option<Begun> {
        let mut pending = Pending::new(at, granularity, screen)?;
        Some(match pending.resolve(screen) {
            Some(selection) => Begun::Selected(selection),
            None => Begun::Waiting(pending),
        })
    }

    /// The selection of the unit `origin`, pressed at `at`, whose rows can all be read.
    pub(crate) fn of(
        origin: Span,
        granularity: Granularity,
        at: CellPoint,
        alternate_screen: bool,
        gathered: Gathered,
        screen: &ScreenRows<'_>,
    ) -> Self {
        let mut selection = Self {
            granularity,
            origin,
            target: at,
            range: origin,
            dragged: false,
            alternate_screen,
            gathered,
        };
        selection.remember_range(screen);
        selection
    }

    /// Moves the end to the cell the pointer reached. Returns whether what is selected
    /// changed.
    pub(crate) fn extend(&mut self, to: CellPoint, screen: &ScreenRows<'_>) -> bool {
        let before = (self.range, self.dragged);
        if self.target != to {
            self.gathered.try_again();
        }
        self.target = to;
        self.reach_for_target(screen);
        self.dragged |= self.range != self.origin;
        (self.range, self.dragged) != before
    }

    /// Folds in a changed screen or a landed page. `false` means the selection is over and
    /// the caller must drop it.
    pub(crate) fn observe(&mut self, screen: &ScreenRows<'_>, dragging: bool) -> bool {
        if self.range.start.row.epoch != screen.top_row.epoch
            || self.alternate_screen != screen.alternate_screen
            || self.range.start.row < screen.oldest_row
            || screen.is_past_the_grid(self.range.end.row)
        {
            return false;
        }
        if dragging {
            for (id, row) in screen.live_rows() {
                self.gathered.refresh(id, row);
            }
            self.gathered.rows = self.gathered.rows.split_off(&screen.oldest_row);
            // The target is an absolute row, so output scrolling under a still pointer does
            // not move the end, and a hole that has since filled is crossed.
            self.reach_for_target(screen);
            return true;
        }
        if !self.is_selecting() || !self.selected_text_is_unchanged(screen) {
            return false;
        }
        // Let go of while rows were on their way: the range still reaches them when they land.
        if self.gathered.is_wanting() {
            self.extend(self.target, screen);
        }
        if !self.gathered.is_wanting() {
            let range = self.range;
            self.gathered
                .rows
                .retain(|id, _| range.columns_on(*id).is_some());
        }
        true
    }

    /// The columns to highlight on `row`, if any of it is selected.
    pub(crate) fn columns_on(&self, row: RowId) -> Option<Range<u16>> {
        if !self.is_selecting() {
            return None;
        }
        let columns = self.range.columns_on(row)?;
        Some(whole_cells(&self.gathered.rows.get(&row)?.0, columns))
    }

    /// The text to copy, or `None` when there is nothing but blanks to copy.
    pub(crate) fn text(&self) -> Option<String> {
        if !self.is_selecting() {
            return None;
        }
        let mut lines = Vec::new();
        let mut line = String::new();
        for (id, (row, wraps)) in &self.gathered.rows {
            let Some(columns) = self.range.columns_on(*id) else {
                continue;
            };
            line.push_str(&part_of_line(row, columns, *wraps));
            if wraps.is_none() || *id == self.range.end.row {
                line.truncate(line.trim_end().len());
                lines.push(std::mem::take(&mut line));
            }
        }
        lines
            .iter()
            .any(|line| !line.trim().is_empty())
            .then(|| lines.join("\n"))
    }

    fn is_selecting(&self) -> bool {
        self.dragged || self.granularity != Granularity::Cell
    }

    /// A finished selection lasts while its own text does. Only that text is
    /// compared, so a new colour, or an edit beside it on the same row, does not end it.
    fn selected_text_is_unchanged(&mut self, screen: &ScreenRows<'_>) -> bool {
        let range = self.range;
        for (id, (copy, copy_wraps)) in &mut self.gathered.rows {
            let Some((now, wraps)) = screen.row(*id) else {
                continue;
            };
            // A wrap mark is no part of the text, so a change to it alone ends nothing.
            *copy_wraps = wraps;
            // Whole rows first: almost always equal, and it builds no strings.
            if now != copy
                && let Some(columns) = range.columns_on(*id)
            {
                if text_in(now, columns.clone()) != text_in(copy, columns) {
                    return false;
                }
                copy.clone_from(now);
            }
        }
        true
    }

    /// Sets `range` from `origin` towards `target`. A drag by cell stops at the first row
    /// that can be neither read nor remembered: going on past it would copy text with a line
    /// missing. A drag by word or line leaves the range as it was until every row of it is
    /// held, and notes which one is wanted.
    fn reach_for_target(&mut self, screen: &ScreenRows<'_>) {
        let from = self.origin.start.row;
        let to = self.target.row;
        if from.epoch != to.epoch {
            return;
        }
        // From whichever end of the unit pressed is nearer the target.
        let mut reached = if to > from {
            self.origin.end.row.min(to)
        } else {
            from
        };
        self.gathered.remember(reached, screen);
        while reached != to {
            let offset = if to > reached {
                reached.offset + 1
            } else {
                reached.offset - 1
            };
            let next = RowId { offset, ..reached };
            if !self.gathered.remember(next, screen) {
                break;
            }
            reached = next;
        }
        let target_unit = if self.granularity == Granularity::Cell {
            let columns = match self.gathered.rows.get(&reached) {
                Some((row, _)) if reached == to => {
                    unit_at(row, self.target.column, self.granularity)
                }
                // Stopped short: take the rest of the last row reached, down to its end or up
                // to its first column.
                _ if to > reached => 0..u16::MAX,
                _ => 0..1,
            };
            Span::on_row(reached, columns)
        } else {
            let mut wanted = Some(RowId {
                offset: if to > reached {
                    reached.offset + 1
                } else {
                    reached.offset.saturating_sub(1)
                },
                ..reached
            });
            if reached == to {
                let found = reach(self.target, self.granularity, screen.floor(), |id| {
                    self.gathered.read(screen, id)
                });
                wanted = match found {
                    Reach::Needs(row) => Some(row),
                    Reach::Span(unit) => {
                        self.gathered.want(None);
                        self.range = self.origin.joined_with(unit);
                        self.remember_range(screen);
                        return;
                    }
                };
            }
            // A row that is not to be had is not waited for: output must not extend a
            // selection later.
            let wanted = wanted
                .filter(|row| matches!(self.gathered.read(screen, *row), Read::Unheld))
                .map(|row| (row, row < self.origin.start.row));
            self.gathered.want(wanted);
            return;
        };
        self.range = self.origin.joined_with(target_unit);
    }

    fn remember_range(&mut self, screen: &ScreenRows<'_>) {
        for offset in self.range.start.row.offset..=self.range.end.row.offset {
            let id = RowId {
                offset,
                ..self.range.start.row
            };
            self.gathered.remember(id, screen);
        }
    }
}

/// Each grapheme of `row` with the columns it covers, counted the way the painter counts them.
fn cells(row: &Row) -> impl Iterator<Item = (Range<u16>, &str)> {
    let mut run_start = 0_u16;
    row.iter().flat_map(move |run| {
        let width = columns_per_grapheme(run);
        let mut start = run_start;
        run_start = run_start.saturating_add(run_columns(run));
        run.text.graphemes(true).map(move |grapheme| {
            let columns = start..start.saturating_add(width);
            start = columns.end;
            (columns, grapheme)
        })
    })
}

fn overlap(a: &Range<u16>, b: &Range<u16>) -> bool {
    a.start < b.end && b.start < a.end
}

/// `columns`, widened so that neither end cuts a wide character in half.
fn whole_cells(row: &Row, columns: Range<u16>) -> Range<u16> {
    cells(row)
        .filter(|(cell, _)| overlap(cell, &columns))
        .fold(columns.clone(), |whole, (cell, _)| {
            whole.start.min(cell.start)..whole.end.max(cell.end)
        })
}

/// The columns of the unit under `column`. A delimiter, a blank or a cell past the end of the
/// text is a unit by itself.
pub(crate) fn unit_at(row: &Row, column: u16, granularity: Granularity) -> Range<u16> {
    let cell = whole_cells(row, column..column.saturating_add(1));
    match granularity {
        Granularity::Cell => cell,
        Granularity::Line => 0..u16::MAX,
        Granularity::Word => {
            let mut word: Option<Range<u16>> = None;
            for (columns, grapheme) in cells(row) {
                if is_in_a_word(grapheme) {
                    let start = word.map_or(columns.start, |word| word.start);
                    word = Some(start..columns.end);
                } else if word.as_ref().is_some_and(|word| overlap(word, &cell)) {
                    break;
                } else {
                    word = None;
                }
            }
            word.filter(|word| overlap(word, &cell)).unwrap_or(cell)
        }
    }
}

/// Whether the cell at `column` holds a character of a word.
pub(crate) fn is_word_at(row: &Row, column: u16) -> bool {
    let cell = column..column.saturating_add(1);
    cells(row).any(|(columns, grapheme)| overlap(&columns, &cell) && is_in_a_word(grapheme))
}

fn is_in_a_word(grapheme: &str) -> bool {
    !grapheme.chars().any(|character| {
        character.is_whitespace()
            || ('\u{2500}'..='\u{257f}').contains(&character)
            || WORD_DELIMITERS.contains(character)
    })
}

/// The text of every character `columns` touches.
fn characters_in(row: &Row, columns: &Range<u16>) -> String {
    cells(row)
        .filter(|(cell, _)| overlap(cell, columns))
        .map(|(_, grapheme)| grapheme)
        .collect()
}

/// What `columns` of `row` put in their line. Where the row wraps, each cell up to `wraps`
/// that its runs do not reach is a space of the line: trailing blanks are not sent.
fn part_of_line(row: &Row, columns: Range<u16>, wraps: Option<u16>) -> String {
    let mut text = characters_in(row, &columns);
    if let Some(wraps) = wraps {
        let written = row.iter().map(run_columns).fold(0, u16::saturating_add);
        let blanks = wraps
            .min(columns.end)
            .saturating_sub(written.max(columns.start));
        text.extend(std::iter::repeat_n(' ', usize::from(blanks)));
    }
    text
}

/// The text of every character `columns` touches, without trailing blanks: a terminal row does
/// not say whether those were ever written.
pub(crate) fn text_in(row: &Row, columns: Range<u16>) -> String {
    let mut text = characters_in(row, &columns);
    text.truncate(text.trim_end().len());
    text
}

#[cfg(test)]
mod tests {
    use steg_sdk::{CellStyle, Page, Rgb, Run, Underline, Wide};

    use super::*;

    const TOP: u64 = 100;

    fn id(offset: u64) -> RowId {
        RowId { epoch: 0, offset }
    }

    fn at(offset: u64, column: u16) -> CellPoint {
        CellPoint {
            row: id(offset),
            column,
        }
    }

    fn run(text: &str, wide: Wide) -> Run {
        Run {
            text: text.to_owned(),
            style: CellStyle {
                fg: None,
                bg: None,
                bold: false,
                italic: false,
                faint: false,
                blink: false,
                inverse: false,
                invisible: false,
                strikethrough: false,
                overline: false,
                underline: Underline::None,
                underline_colour: None,
                wide,
                link: false,
                fg_ansi: None,
                bg_ansi: None,
                underline_ansi: None,
            },
        }
    }

    fn row(text: &str) -> Row {
        vec![run(text, Wide::Narrow)]
    }

    /// `a好b`: `好` covers columns 1 and 2.
    fn wide_row() -> Row {
        vec![
            run("a", Wide::Narrow),
            run("好", Wide::Wide),
            run("b", Wide::Narrow),
        ]
    }

    /// A pane as the window sees it, with a real [`Scrollback`] behind it.
    struct Pane {
        top_row: RowId,
        oldest_row: RowId,
        alternate_screen: bool,
        live: Vec<Row>,
        live_wraps: Vec<(u16, u16)>,
        held: Scrollback,
    }

    impl Pane {
        fn new(live: Vec<Row>) -> Self {
            let mut held = Scrollback::new();
            held.observe_screen(id(TOP), id(0), false);
            Self {
                top_row: id(TOP),
                oldest_row: id(0),
                alternate_screen: false,
                live,
                live_wraps: Vec::new(),
                held,
            }
        }

        fn showing(lines: &[&str]) -> Self {
            Self::new(lines.iter().map(|line| row(line)).collect())
        }

        fn rows(&self) -> ScreenRows<'_> {
            ScreenRows {
                top_row: self.top_row,
                oldest_row: self.oldest_row,
                alternate_screen: self.alternate_screen,
                live: &self.live,
                live_wraps: &self.live_wraps,
                held: &self.held,
            }
        }

        /// The live screen's rows at `wraps` run on into the next, the screen being 10 wide.
        fn wrapping(mut self, wraps: &[(u16, u16)]) -> Self {
            self.live_wraps = wraps.to_vec();
            self
        }

        /// One update that prints `lines` at the bottom, moving everything up.
        fn print(&mut self, lines: &[&str]) {
            let height = self.live.len();
            self.live.extend(lines.iter().map(|line| row(line)));
            self.live.drain(..self.live.len() - height);
            self.top_row.offset += u64::try_from(lines.len()).unwrap();
            self.held
                .observe_screen(self.top_row, self.oldest_row, self.alternate_screen);
        }

        /// A page of history lands, starting at `first`.
        fn land_page(&mut self, first: u64, lines: &[&str]) {
            self.land_wrapping_page(first, lines, &[]);
        }

        /// [`Pane::land_page`], where the rows at `wraps` run on into the next.
        fn land_wrapping_page(&mut self, first: u64, lines: &[&str], wraps: &[(u64, u16)]) {
            self.held
                .begin_fetch(id(first), u16::try_from(lines.len()).unwrap());
            let rows = (first..)
                .map(id)
                .zip(lines.iter().map(|line| row(line)))
                .collect();
            let wraps = wraps
                .iter()
                .map(|(offset, columns)| (id(*offset), *columns))
                .collect();
            self.held.apply_page(Page { wraps, rows }, 24);
        }

        fn press(&self, at: CellPoint, clicks: usize) -> Selection {
            let granularity = Granularity::from_click_count(clicks);
            match Selection::start(at, granularity, &self.rows()).unwrap() {
                Begun::Selected(selection) => selection,
                Begun::Waiting(_) => panic!("the press needs rows not held"),
            }
        }

        /// A whole gesture: press, move, and the release that ends the drag.
        fn drag(&self, from: CellPoint, to: CellPoint, clicks: usize) -> Selection {
            let mut selection = self.press(from, clicks);
            selection.extend(to, &self.rows());
            assert!(selection.observe(&self.rows(), false));
            selection
        }

        fn dragged_text(&self, from: CellPoint, to: CellPoint, clicks: usize) -> String {
            self.drag(from, to, clicks).text().unwrap()
        }
    }

    /// Each highlighted row in `offsets`, with the columns the painter is given for it.
    fn highlighted(selection: &Selection, offsets: Range<u64>) -> Vec<(u64, Range<u16>)> {
        offsets
            .filter_map(|offset| Some((offset, selection.columns_on(id(offset))?)))
            .collect()
    }

    // --- Gestures ----------------------------------------------------------------------------

    #[test]
    fn click_counts_choose_the_cell_the_word_or_the_line() {
        let chosen = [0, 1, 2, 3, 4].map(Granularity::from_click_count);
        assert_eq!(
            chosen,
            [
                Granularity::Cell,
                Granularity::Cell,
                Granularity::Word,
                Granularity::Line,
                Granularity::Line,
            ]
        );
    }

    #[test]
    fn a_drag_covers_both_end_cells_in_either_direction() {
        let pane = Pane::showing(&["hello", "world"]);
        assert_eq!(pane.dragged_text(at(100, 1), at(100, 3), 1), "ell");
        assert_eq!(pane.dragged_text(at(100, 3), at(100, 1), 1), "ell");
        assert_eq!(pane.dragged_text(at(100, 3), at(101, 1), 1), "lo\nwo");
        assert_eq!(pane.dragged_text(at(101, 1), at(100, 3), 1), "lo\nwo");
    }

    #[test]
    fn dragging_back_to_the_press_leaves_its_cell_selected() {
        let pane = Pane::showing(&["hello"]);
        let mut selection = pane.press(at(100, 1), 1);
        assert!(selection.extend(at(100, 3), &pane.rows()));
        assert!(selection.extend(at(100, 1), &pane.rows()));
        assert_eq!(selection.text().as_deref(), Some("e"));
        assert!(
            !selection.extend(at(100, 1), &pane.rows()),
            "nothing changed, so nothing needs repainting"
        );
    }

    #[test]
    fn a_press_with_no_move_selects_nothing_and_ends_on_release() {
        let pane = Pane::showing(&["hello"]);
        let mut selection = pane.press(at(100, 1), 1);
        assert_eq!(selection.text(), None);
        assert_eq!(selection.columns_on(id(100)), None);
        assert!(selection.observe(&pane.rows(), true), "the button is held");
        assert_eq!(selection.text(), None);
        assert!(!selection.observe(&pane.rows(), false));
    }

    #[test]
    fn a_press_on_a_row_that_cannot_be_read_starts_nothing() {
        let pane = Pane::showing(&["hello"]);
        for offset in [99, 101] {
            assert!(Selection::begin(at(offset, 0), Granularity::Cell, &pane.rows()).is_none());
        }
    }

    #[test]
    fn rows_are_trimmed_and_joined_and_a_blank_row_between_them_is_kept() {
        let pane = Pane::new(vec![row("ab   "), Vec::new(), row("cd")]);
        let selection = pane.drag(at(100, 1), at(102, 0), 1);
        assert_eq!(selection.text().as_deref(), Some("b\n\nc"));
        assert_eq!(
            highlighted(&selection, 99..104),
            [(100, 1..u16::MAX), (101, 0..u16::MAX), (102, 0..1)]
        );
    }

    #[test]
    fn a_selection_of_blanks_has_no_text_to_copy() {
        let pane = Pane::new(vec![row("a    b"), Vec::new()]);
        assert_eq!(pane.drag(at(100, 1), at(100, 3), 1).text(), None);
        assert_eq!(pane.drag(at(101, 0), at(101, 9), 1).text(), None);
    }

    #[test]
    fn a_wide_character_is_taken_whole_and_once_from_either_half() {
        let pane = Pane::new(vec![wide_row()]);
        for half in [1, 2] {
            let ending = pane.drag(at(100, 0), at(100, half), 1);
            assert_eq!(ending.text().as_deref(), Some("a好"));
            assert_eq!(ending.columns_on(id(100)), Some(0..3));

            let starting = pane.drag(at(100, half), at(100, 3), 1);
            assert_eq!(starting.text().as_deref(), Some("好b"));
            assert_eq!(starting.columns_on(id(100)), Some(1..4));
        }
        assert_eq!(pane.dragged_text(at(100, 3), at(100, 4), 1), "b");
    }

    #[test]
    fn a_double_click_takes_the_word_or_the_one_cell_that_is_not_in_a_word() {
        let line = row("ls src/a-b.rs:12");
        for (column, unit) in [
            (0, 0..2),
            (1, 0..2),
            (2, 2..3),
            (3, 3..13),
            (8, 3..13),
            (12, 3..13),
            (13, 13..14),
            (14, 14..16),
            (15, 14..16),
            (16, 16..17),
            (40, 40..41),
        ] {
            assert_eq!(
                unit_at(&line, column, Granularity::Word),
                unit,
                "column {column}"
            );
        }
        assert_eq!(unit_at(&Vec::new(), 3, Granularity::Word), 3..4);
        assert_eq!(unit_at(&wide_row(), 2, Granularity::Word), 0..4);
    }

    #[test]
    fn every_delimiter_and_box_drawing_character_ends_a_word() {
        for delimiter in WORD_DELIMITERS
            .chars()
            .chain(['\u{2500}', '\u{257f}', '\t'])
        {
            let line = row(&format!("a{delimiter}b"));
            assert_eq!(
                unit_at(&line, 0, Granularity::Word),
                0..1,
                "{delimiter:?} did not end the word"
            );
        }
        for inside in "-_./~@#%&=+*?!\\".chars() {
            let line = row(&format!("a{inside}b"));
            assert_eq!(
                unit_at(&line, 0, Granularity::Word),
                0..3,
                "{inside:?} ended the word"
            );
        }
    }

    #[test]
    fn a_double_click_dragged_either_way_keeps_both_words_whole() {
        let mut pane = Pane::showing(&["one two three"]);
        pane.oldest_row = id(TOP);
        let selection = pane.drag(at(100, 5), at(100, 1), 2);
        assert_eq!(selection.text().as_deref(), Some("one two"));
        assert_eq!(pane.dragged_text(at(100, 5), at(100, 9), 2), "two three");
    }

    #[test]
    fn a_triple_click_takes_the_row_and_dragging_adds_whole_rows() {
        let mut pane = Pane::showing(&["one", "two", "three"]);
        pane.oldest_row = id(TOP);
        let mut selection = pane.press(at(101, 1), 3);
        assert_eq!(selection.text().as_deref(), Some("two"));
        assert_eq!(selection.columns_on(id(101)), Some(0..u16::MAX));
        selection.extend(at(100, 2), &pane.rows());
        assert_eq!(selection.text().as_deref(), Some("one\ntwo"));
        selection.extend(at(102, 0), &pane.rows());
        assert_eq!(selection.text().as_deref(), Some("two\nthree"));
    }

    // --- A finished selection ----------------------------------------------------------------

    #[test]
    fn a_finished_selection_follows_its_text_when_output_scrolls() {
        let mut pane = Pane::showing(&["0", "1", "2", "3", "4", "5", "pick me", "7"]);
        let mut selection = pane.drag(at(106, 0), at(106, 3), 1);
        pane.print(&["8", "9", "10", "11", "12"]);
        assert!(selection.observe(&pane.rows(), false));
        assert_eq!(selection.text().as_deref(), Some("pick"));
        assert_eq!(highlighted(&selection, 100..115), [(106, 0..4)]);
    }

    #[test]
    fn a_finished_selection_that_scrolled_off_still_has_its_text() {
        let mut pane = Pane::showing(&["pick me", "1"]);
        let mut selection = pane.drag(at(100, 0), at(101, 0), 1);
        pane.print(&["2", "3", "4"]);
        assert!(
            pane.rows().row(id(100)).is_none(),
            "it cannot be read again"
        );
        assert!(selection.observe(&pane.rows(), false));
        assert_eq!(selection.text().as_deref(), Some("pick me\n1"));
    }

    #[test]
    fn a_finished_selection_survives_changes_that_leave_its_text_alone() {
        let mut pane = Pane::showing(&["pick me", "other"]);
        let mut selection = pane.drag(at(100, 0), at(100, 3), 1);

        pane.live[0] = row("pick me now");
        pane.live[1] = row("changed");
        assert!(selection.observe(&pane.rows(), false), "text beside it");

        let mut coloured = run("pi", Wide::Narrow);
        coloured.style.fg = Some(Rgb { r: 255, g: 0, b: 0 });
        pane.live[0] = vec![coloured, run("ck me", Wide::Narrow)];
        assert!(selection.observe(&pane.rows(), false), "only a colour");
        assert_eq!(selection.text().as_deref(), Some("pick"));
    }

    #[test]
    fn text_added_past_the_blank_end_of_a_selection_leaves_it() {
        // The kernel sends no trailing blanks, so the new text turns them into real spaces.
        let mut pane = Pane::showing(&["ab"]);
        let mut selection = pane.drag(at(100, 0), at(100, 5), 1);
        pane.live[0] = row("ab        x");
        assert!(selection.observe(&pane.rows(), false));
        assert_eq!(selection.text().as_deref(), Some("ab"));
    }

    #[test]
    fn a_changed_letter_ends_a_finished_selection_and_refreshes_a_held_one() {
        let mut pane = Pane::showing(&["pick me"]);
        let mut finished = pane.drag(at(100, 0), at(100, 3), 1);
        let mut held = pane.drag(at(100, 0), at(100, 3), 1);
        pane.live[0] = row("pack me");
        assert!(!finished.observe(&pane.rows(), false));
        assert!(held.observe(&pane.rows(), true));
        assert_eq!(held.text().as_deref(), Some("pack"));
    }

    #[test]
    fn a_page_that_brings_different_text_ends_a_finished_selection() {
        let mut pane = Pane::showing(&["pick me", "1"]);
        let mut selection = pane.drag(at(100, 0), at(100, 3), 1);
        pane.print(&["2"]);
        pane.land_page(100, &["pick me"]);
        assert!(selection.observe(&pane.rows(), false), "the same text");
        pane.land_page(100, &["pack me"]);
        assert!(!selection.observe(&pane.rows(), false));
    }

    // --- What always ends one ----------------------------------------------------------------

    #[test]
    fn a_selection_whose_rows_are_gone_ends_whether_or_not_it_is_being_dragged() {
        type Change = fn(&mut Pane);
        let cases: [(&str, Change); 4] = [
            ("a new epoch", |pane| {
                pane.top_row.epoch = 1;
                pane.oldest_row.epoch = 1;
            }),
            ("the alternate screen", |pane| pane.alternate_screen = true),
            ("its first row pruned", |pane| pane.oldest_row = id(101)),
            ("the grid ends above its last row", |pane| {
                pane.live.truncate(1);
            }),
        ];
        for dragging in [false, true] {
            for (what, change) in cases {
                let mut pane = Pane::showing(&["one", "two", "three"]);
                let mut selection = pane.drag(at(100, 0), at(101, 1), 1);
                assert!(selection.observe(&pane.rows(), dragging));
                change(&mut pane);
                assert!(
                    !selection.observe(&pane.rows(), dragging),
                    "{what}, dragging: {dragging}"
                );
            }
        }
    }

    // --- Drags across history and output -----------------------------------------------------

    #[test]
    fn a_drag_from_the_live_screen_into_scrollback_takes_both() {
        let mut pane = Pane::showing(&["live 0", "live 1"]);
        pane.land_page(97, &["held 7", "held 8", "held 9"]);
        let text = "8\nheld 9\nlive";
        assert_eq!(pane.dragged_text(at(100, 3), at(98, 5), 1), text);
        assert_eq!(pane.dragged_text(at(98, 5), at(100, 3), 1), text);
    }

    #[test]
    fn a_drag_up_to_a_hole_stops_at_the_start_of_the_row_below_it() {
        let mut pane = Pane::showing(&["live 0"]);
        pane.land_page(99, &["held 9"]);
        let selection = pane.drag(at(100, 3), at(90, 5), 1);
        assert_eq!(selection.text().as_deref(), Some("held 9\nlive"));
    }

    #[test]
    fn rows_that_scroll_past_during_a_drag_are_all_selected() {
        let mut pane = Pane::showing(&["0", "1", "2"]);
        let mut selection = pane.press(at(100, 0), 1);
        for lines in [["3", "4"], ["5", "6"]] {
            pane.print(&lines);
            assert!(selection.observe(&pane.rows(), true));
            assert_eq!(selection.text(), None, "the pointer has not moved");
        }
        selection.extend(at(106, 0), &pane.rows());
        assert_eq!(selection.text().as_deref(), Some("0\n1\n2\n3\n4\n5\n6"));
    }

    #[test]
    fn a_drag_stops_at_a_hole_and_goes_on_by_itself_once_history_fills_it() {
        let mut pane = Pane::showing(&["0", "1"]);
        let mut selection = pane.press(at(100, 0), 1);
        // One update skips rows 102 and 103 entirely.
        pane.print(&["2", "3", "4", "5"]);
        assert!(selection.observe(&pane.rows(), true));

        selection.extend(at(105, 0), &pane.rows());
        assert_eq!(selection.text().as_deref(), Some("0\n1"));
        assert_eq!(
            highlighted(&selection, 99..107),
            [(100, 0..u16::MAX), (101, 0..u16::MAX)],
            "the highlight ends where the text does"
        );

        pane.land_page(102, &["2", "3"]);
        assert!(selection.observe(&pane.rows(), true));
        assert_eq!(selection.text().as_deref(), Some("0\n1\n2\n3\n4\n5"));
    }

    // --- Wrapped lines ------------------------------------------------------------------------

    /// One of the cases the kernel's `--unwrap` tests print on a screen 10 wide, as the server
    /// sends its rows: the rows, which of them wrap, the text, and the text where that is unknown.
    struct Wrapped {
        case: &'static str,
        rows: Vec<Row>,
        wraps: &'static [(u16, u16)],
        joined: &'static str,
        unjoined: &'static str,
    }

    fn wrapped_cases() -> Vec<Wrapped> {
        let case = |case, rows: Vec<Row>, wraps, joined, unjoined| Wrapped {
            case,
            rows,
            wraps,
            joined,
            unjoined,
        };
        let rows = |lines: &[&str]| lines.iter().map(|line| row(line)).collect::<Vec<_>>();
        let then_wide = |before: &str| {
            vec![
                row(before),
                vec![run("\u{4e16}", Wide::Wide), run("x", Wide::Narrow)],
            ]
        };
        vec![
            case(
                "a line over two rows",
                rows(&["abcdefghij", "klmno"]),
                &[(0, 10)],
                "abcdefghijklmno",
                "abcdefghij\nklmno",
            ),
            case(
                "a line over three rows",
                rows(&["abcdefghij", "klmnopqrst", "uvw"]),
                &[(0, 10), (1, 10)],
                "abcdefghijklmnopqrstuvw",
                "abcdefghij\nklmnopqrst\nuvw",
            ),
            case(
                "a space ends a wrapping row",
                rows(&["abcdefghi ", "jk"]),
                &[(0, 10)],
                "abcdefghi jk",
                "abcdefghi\njk",
            ),
            case(
                "spaces written after a gap end a wrapping row",
                rows(&["abc       ", "kl"]),
                &[(0, 10)],
                "abc       kl",
                "abc\nkl",
            ),
            case(
                "unwritten cells end a wrapping row",
                rows(&["abc", "kl"]),
                &[(0, 10)],
                "abc       kl",
                "abc\nkl",
            ),
            case(
                "a wide character did not fit",
                then_wide("abcdefghi"),
                &[(0, 9)],
                "abcdefghi\u{4e16}x",
                "abcdefghi\n\u{4e16}x",
            ),
            case(
                "a space before the gap left by a wide character",
                then_wide("abcdefgh "),
                &[(0, 9)],
                "abcdefgh \u{4e16}x",
                "abcdefgh\n\u{4e16}x",
            ),
            case(
                "a combined character at the wrap",
                rows(&["abcdefghie\u{301}", "kl"]),
                &[(0, 10)],
                "abcdefghie\u{301}kl",
                "abcdefghie\u{301}\nkl",
            ),
            case(
                "a space with a combining mark ends a wrapping row",
                rows(&["abcdefghi \u{301}", "kl"]),
                &[(0, 10)],
                "abcdefghi \u{301}kl",
                "abcdefghi \u{301}\nkl",
            ),
            case(
                "a line exactly the width ended by a newline",
                rows(&["abcdefghij", "kl"]),
                &[],
                "abcdefghij\nkl",
                "abcdefghij\nkl",
            ),
            case(
                "rows placed one at a time with the cursor",
                rows(&["abcd", "klmno"]),
                &[],
                "abcd\nklmno",
                "abcd\nklmno",
            ),
            case(
                "blanks are trimmed from the line formed, not from each row",
                rows(&["ab", "", "cd"]),
                &[(0, 10)],
                "ab\ncd",
                "ab\n\ncd",
            ),
        ]
    }

    fn whole_screen(pane: &Pane) -> String {
        let last = TOP + u64::try_from(pane.live.len()).unwrap() - 1;
        pane.dragged_text(at(TOP, 0), at(last, 9), 1)
    }

    #[test]
    fn a_drag_over_wrapped_rows_copies_one_line() {
        for case in wrapped_cases() {
            let pane = Pane::new(case.rows).wrapping(case.wraps);
            assert_eq!(whole_screen(&pane), case.joined, "{}", case.case);
        }
    }

    #[test]
    fn a_drag_where_no_row_is_known_to_wrap_keeps_every_break() {
        for case in wrapped_cases() {
            let pane = Pane::new(case.rows);
            assert_eq!(whole_screen(&pane), case.unjoined, "{}", case.case);
        }
    }

    #[test]
    fn a_drag_joins_only_from_where_it_starts_to_where_it_ends() {
        let pane = Pane::showing(&["ab", "cd"]).wrapping(&[(0, 10)]);
        assert_eq!(pane.dragged_text(at(100, 5), at(101, 1), 1), "     cd");
        assert_eq!(pane.dragged_text(at(101, 1), at(100, 1), 1), "b        cd");
        assert_eq!(pane.dragged_text(at(100, 0), at(100, 7), 1), "ab");
    }

    #[test]
    fn wrapped_rows_in_scrollback_and_across_into_the_screen_are_one_line() {
        let mut pane = Pane::showing(&["klmnopqrst", "uv", "next"]).wrapping(&[(0, 10)]);
        pane.land_wrapping_page(
            97,
            &["0123456789", "AB", "abcdefghij"],
            &[(97, 10), (99, 10)],
        );

        assert_eq!(pane.dragged_text(at(97, 0), at(98, 9), 1), "0123456789AB");
        assert_eq!(
            pane.dragged_text(at(97, 0), at(102, 9), 1),
            "0123456789AB\nabcdefghijklmnopqrstuv\nnext"
        );
        assert_eq!(
            pane.dragged_text(at(99, 8), at(100, 1), 1),
            "ijkl",
            "the last row of history wraps into the first row of the screen"
        );
    }

    #[test]
    fn a_row_that_scrolls_off_keeps_whether_it_wraps() {
        for during_the_drag in [false, true] {
            let mut pane = Pane::showing(&["abcdefghij", "klm", "x"]).wrapping(&[(0, 10)]);
            let mut selection = pane.press(at(100, 0), 1);
            selection.extend(at(101, 9), &pane.rows());
            assert!(selection.observe(&pane.rows(), during_the_drag));

            pane.live_wraps.clear();
            pane.print(&["y", "z", "w"]);
            assert!(selection.observe(&pane.rows(), during_the_drag));
            assert_eq!(selection.text().as_deref(), Some("abcdefghijklm"));
        }
    }

    #[test]
    fn a_wrap_mark_that_changes_alone_ends_nothing_and_is_followed() {
        for dragging in [false, true] {
            let mut pane = Pane::showing(&["abcdefghij", "klm"]);
            let mut selection = pane.drag(at(100, 0), at(101, 9), 1);
            assert_eq!(selection.text().as_deref(), Some("abcdefghij\nklm"));

            pane.live_wraps = vec![(0, 10)];
            assert!(selection.observe(&pane.rows(), dragging));
            assert_eq!(selection.text().as_deref(), Some("abcdefghijklm"));

            pane.live_wraps.clear();
            assert!(selection.observe(&pane.rows(), dragging));
            assert_eq!(selection.text().as_deref(), Some("abcdefghij\nklm"));
        }
    }
}
