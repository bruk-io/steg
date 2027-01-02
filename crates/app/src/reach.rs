//! How far a word or a line runs over rows that wrap, and the rows the window has to fetch to
//! know (`copy-a-wrapped-line-as-one-line` R4 to R6). No gpui type appears here.
//!
//! [`reach`] is the whole reading. [`Gathered`] holds the rows one gesture has, and what it is
//! asking the server for; [`Pending`] is a press that cannot select until more rows arrive.

use std::collections::{BTreeMap, BTreeSet};

use steg_sdk::{MAX_PAGE_ROWS, Page, Row, RowId};

use crate::selection::{
    CellPoint, Granularity, ScreenRows, Selection, Span, is_word_at, text_in, unit_at,
};

/// What is known of one row.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Read<'a> {
    /// The row, with the columns its line runs to if it wraps.
    Row(&'a Row, Option<u16>),
    /// Not held, but the server may have it.
    Unheld,
    /// Not to be had, so a line or word ends before it (R6).
    Gone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reach {
    Span(Span),
    /// The next row that has to be read before the span is known.
    Needs(RowId),
}

/// The whole unit under `at`, across the rows that wrap into it and out of it. `floor` is the
/// first row there is.
pub(crate) fn reach<'a>(
    at: CellPoint,
    granularity: Granularity,
    floor: RowId,
    read: impl Fn(RowId) -> Read<'a>,
) -> Reach {
    let Read::Row(pressed, wraps) = read(at.row) else {
        return Reach::Needs(at.row);
    };
    let unit = unit_at(pressed, at.column, granularity);
    let mut span = Span::on_row(at.row, unit.clone());
    let is_word = match granularity {
        Granularity::Cell => return Reach::Span(span),
        Granularity::Word if !is_word_at(pressed, at.column) => return Reach::Span(span),
        Granularity::Word => true,
        Granularity::Line => false,
    };

    // Backwards: whether the row above wraps into this one, and for a word whether it was in it.
    let mut first = at.row;
    while first > floor && (!is_word || span.start.column == 0) {
        let Some(offset) = first.offset.checked_sub(1) else {
            break;
        };
        let above = RowId { offset, ..first };
        match read(above) {
            Read::Unheld => return Reach::Needs(above),
            Read::Row(row, Some(columns)) => {
                let last = columns.saturating_sub(1);
                if is_word && !is_word_at(row, last) {
                    break;
                }
                let column = if is_word {
                    unit_at(row, last, granularity).start
                } else {
                    0
                };
                span.start = CellPoint { row: above, column };
                first = above;
            }
            Read::Row(_, None) | Read::Gone => break,
        }
    }

    // Forwards: only a row that wraps has anything after it.
    let (mut last, mut wraps, mut end) = (at.row, wraps, unit.end);
    while let Some(columns) = wraps {
        // A word short of the wrap stops at the blanks that fill the row.
        if is_word && end < columns {
            break;
        }
        let below = RowId {
            offset: last.offset + 1,
            ..last
        };
        match read(below) {
            Read::Unheld => return Reach::Needs(below),
            Read::Row(row, next_wraps) => {
                if is_word && !is_word_at(row, 0) {
                    break;
                }
                end = unit_at(row, 0, granularity).end;
                span.end = CellPoint {
                    row: below,
                    column: end,
                };
                (last, wraps) = (below, next_wraps);
            }
            Read::Gone => break,
        }
    }
    Reach::Span(span)
}

/// One request for rows that has not been answered.
#[derive(Debug, Clone, Copy)]
struct Asked {
    tag: u64,
    first: RowId,
    last: RowId,
}

/// The rows one gesture holds itself, and what it still has to fetch. A request is forgotten
/// with the gesture, so that its answer then matches nothing.
#[derive(Debug, Default)]
pub(crate) struct Gathered {
    /// Rows copied off the screen or fetched, with the columns each runs to if it wraps.
    pub(crate) rows: BTreeMap<RowId, (Row, Option<u16>)>,
    /// Rows the server was asked for and did not send.
    gone: BTreeSet<RowId>,
    /// The row wanted, and whether it is above what was pressed.
    wanted: Option<(RowId, bool)>,
    /// Where to go on from after a short page that stopped below `wanted`.
    resume: Option<RowId>,
    asked: Option<Asked>,
    refused: bool,
}

impl Gathered {
    pub(crate) fn read<'a>(&'a self, screen: &ScreenRows<'a>, id: RowId) -> Read<'a> {
        if let Some((row, wraps)) = screen.row(id) {
            return Read::Row(row, wraps);
        }
        match self.rows.get(&id) {
            Some((row, wraps)) => Read::Row(row, *wraps),
            None if self.gone.contains(&id)
                || id < screen.floor()
                || screen.is_past_the_grid(id) =>
            {
                Read::Gone
            }
            None => Read::Unheld,
        }
    }

    /// Brings the copy of `id` up to date if the row can be read. Returns whether there is a
    /// copy at all.
    pub(crate) fn remember(&mut self, id: RowId, screen: &ScreenRows<'_>) -> bool {
        match screen.row(id) {
            Some(row) => {
                self.refresh(id, row);
                true
            }
            None => self.rows.contains_key(&id),
        }
    }

    pub(crate) fn refresh(&mut self, id: RowId, (row, wraps): (&Row, Option<u16>)) {
        match self.rows.get_mut(&id) {
            Some((copy, copy_wraps)) => {
                *copy_wraps = wraps;
                if copy != row {
                    copy.clone_from(row);
                }
            }
            None => {
                self.rows.insert(id, (row.clone(), wraps));
            }
        }
    }

    /// Says which row is wanted, above what was pressed or below it, or that none is.
    pub(crate) fn want(&mut self, wanted: Option<(RowId, bool)>) {
        if self.wanted != wanted {
            self.wanted = wanted;
            self.resume = None;
        }
    }

    pub(crate) fn is_wanting(&self) -> bool {
        self.wanted.is_some() && !self.refused
    }

    /// The page to ask for now, as its first row and how many, if one is wanted and none is on
    /// its way.
    pub(crate) fn next_request(&self, screen: &ScreenRows<'_>) -> Option<(RowId, u16)> {
        let (wanted, upwards) = self.wanted.filter(|_| !self.refused)?;
        if self.asked.is_some() || !matches!(self.read(screen, wanted), Read::Unheld) {
            return None;
        }
        let most = u64::from(MAX_PAGE_ROWS) - 1;
        let (first, last) = if upwards {
            let from = self.resume.map_or_else(
                || {
                    wanted
                        .offset
                        .saturating_sub(most)
                        .max(screen.floor().offset)
                },
                |row| row.offset,
            );
            (from, wanted.offset)
        } else {
            (wanted.offset, wanted.offset.saturating_add(most))
        };
        let count = u16::try_from(last.saturating_sub(first) + 1).unwrap_or(MAX_PAGE_ROWS);
        let first = RowId {
            offset: first,
            ..wanted
        };
        Some((first, count.min(MAX_PAGE_ROWS)))
    }

    pub(crate) fn asked(&mut self, tag: u64, first: RowId, count: u16) {
        let last = RowId {
            offset: first.offset + u64::from(count.saturating_sub(1)),
            ..first
        };
        self.asked = Some(Asked { tag, first, last });
    }

    pub(crate) fn is_waiting_for(&self, tag: u64) -> bool {
        self.asked.is_some_and(|asked| asked.tag == tag)
    }

    /// Gives up the request on its way without an answer.
    pub(crate) fn forget_request(&mut self) {
        self.asked = None;
    }

    /// The request was refused: nothing more is asked for until something else is wanted.
    pub(crate) fn refused(&mut self) {
        self.asked = None;
        self.refused = true;
    }

    /// A new end of the gesture may be asked about, whatever was refused before.
    pub(crate) fn try_again(&mut self) {
        self.refused = false;
    }

    pub(crate) fn landed(&mut self, page: Page, screen: &ScreenRows<'_>) {
        let Some(asked) = self.asked.take() else {
            return;
        };
        let newest = page.rows.last().map(|(id, _)| *id);
        let wraps: BTreeMap<RowId, u16> = page.wraps.into_iter().collect();
        for (id, row) in page.rows {
            self.rows.insert(id, (row, wraps.get(&id).copied()));
        }
        self.resume = None;
        match newest.filter(|newest| *newest >= asked.first) {
            // Rows now below the floor are gone, which the next reading sees for itself.
            None if asked.first < screen.floor() => {}
            None => {
                let none = (asked.first.offset..=asked.last.offset).map(|offset| RowId {
                    offset,
                    ..asked.first
                });
                self.gone.extend(none);
            }
            Some(newest) => {
                let Some((wanted, upwards)) = self.wanted else {
                    return;
                };
                if upwards && newest < wanted {
                    self.resume = Some(RowId {
                        offset: newest.offset + 1,
                        ..newest
                    });
                } else if wanted >= asked.first
                    && newest >= wanted
                    && !self.rows.contains_key(&wanted)
                {
                    // Only a row the request covered: the want may have moved since.
                    self.gone.insert(wanted);
                }
            }
        }
    }
}

/// A double-click or triple-click that waits for rows. Nothing is selected until it resolves.
/// Whether the button is still down is the pointer capture's to say.
#[derive(Debug)]
pub(crate) struct Pending {
    at: CellPoint,
    granularity: Granularity,
    /// The cell the pointer last reached.
    pub(crate) target: CellPoint,
    alternate_screen: bool,
    pub(crate) gathered: Gathered,
}

impl Pending {
    /// A press on a row that can be read, before anything is known of the rows around it.
    pub(crate) fn new(
        at: CellPoint,
        granularity: Granularity,
        screen: &ScreenRows<'_>,
    ) -> Option<Self> {
        let pressed = screen.row(at.row)?;
        let mut gathered = Gathered::default();
        for (id, row) in screen.live_rows() {
            gathered.refresh(id, row);
        }
        gathered.refresh(at.row, pressed);
        Some(Self {
            at,
            granularity,
            target: at,
            alternate_screen: screen.alternate_screen,
            gathered,
        })
    }

    /// Folds in a changed screen or a landed page of history. `false` means the press no longer
    /// stands and the caller must drop it.
    pub(crate) fn observe(&mut self, screen: &ScreenRows<'_>) -> bool {
        if self.at.row.epoch != screen.top_row.epoch
            || self.alternate_screen != screen.alternate_screen
            || self.at.row < screen.oldest_row
            || screen.is_past_the_grid(self.at.row)
        {
            return false;
        }
        if let (Some((now, _)), Some((copy, _))) = (
            screen.row(self.at.row),
            self.gathered.rows.get(&self.at.row),
        ) && text_in(now, 0..u16::MAX) != text_in(copy, 0..u16::MAX)
        {
            return false;
        }
        for (id, row) in screen.live_rows() {
            self.gathered.refresh(id, row);
        }
        self.gathered.rows = self.gathered.rows.split_off(&screen.oldest_row);
        true
    }

    /// The selection, once every row it needs is held. Until then, notes which one is wanted.
    pub(crate) fn resolve(&mut self, screen: &ScreenRows<'_>) -> Option<Selection> {
        let found = reach(self.at, self.granularity, screen.floor(), |id| {
            self.gathered.read(screen, id)
        });
        match found {
            Reach::Needs(row) => {
                self.gathered.want(Some((row, row < self.at.row)));
                None
            }
            Reach::Span(origin) => {
                let mut gathered = std::mem::take(&mut self.gathered);
                gathered.want(None);
                gathered.forget_request();
                let mut selection = Selection::of(
                    origin,
                    self.granularity,
                    self.at,
                    self.alternate_screen,
                    gathered,
                    screen,
                );
                selection.extend(self.target, screen);
                Some(selection)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use steg_sdk::{CellStyle, Run, Underline, Wide};

    use super::*;
    use crate::scrollback::Scrollback;

    fn id(offset: u64) -> RowId {
        RowId { epoch: 0, offset }
    }

    fn row(text: &str) -> Row {
        vec![Run {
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
                wide: Wide::Narrow,
                link: false,
                fg_ansi: None,
                bg_ansi: None,
                underline_ansi: None,
            },
        }]
    }

    /// Rows held by offset, each with whether it wraps; every other row from 0 is unheld.
    struct Rows(BTreeMap<RowId, (Row, Option<u16>)>);

    impl Rows {
        fn new(rows: &[(u64, &str, bool)]) -> Self {
            Self(
                rows.iter()
                    .map(|(offset, text, wraps)| (id(*offset), (row(text), wraps.then_some(10))))
                    .collect(),
            )
        }

        fn reach(&self, offset: u64, column: u16, granularity: Granularity, floor: u64) -> Reach {
            let at = CellPoint {
                row: id(offset),
                column,
            };
            reach(at, granularity, id(floor), |wanted| {
                self.0
                    .get(&wanted)
                    .map_or(Read::Unheld, |(row, wraps)| Read::Row(row, *wraps))
            })
        }
    }

    fn span(start: (u64, u16), end: (u64, u16)) -> Reach {
        let point = |(offset, column)| CellPoint {
            row: id(offset),
            column,
        };
        Reach::Span(Span {
            start: point(start),
            end: point(end),
        })
    }

    #[test]
    fn a_line_asks_for_the_row_above_and_then_the_rows_below() {
        let line = [
            (10, "abcdefghij", true),
            (11, "klmnopqrst", true),
            (12, "uv", false),
        ];
        let only_middle = Rows::new(&line[1..2]);
        assert_eq!(
            only_middle.reach(11, 3, Granularity::Line, 0),
            Reach::Needs(id(10))
        );
        let no_end = Rows::new(&[(9, "x", false), line[0], line[1]]);
        assert_eq!(
            no_end.reach(11, 3, Granularity::Line, 0),
            Reach::Needs(id(12))
        );
        let all = Rows::new(&[(9, "x", false), line[0], line[1], line[2]]);
        for offset in 10..13 {
            assert_eq!(
                all.reach(offset, 0, Granularity::Line, 0),
                span((10, 0), (12, u16::MAX))
            );
        }
    }

    #[test]
    fn nothing_above_the_oldest_row_is_asked_for_and_a_row_gone_keeps_the_break() {
        let rows = Rows::new(&[(10, "abcdefghij", true), (11, "kl", false)]);
        assert_eq!(
            rows.reach(11, 0, Granularity::Line, 10),
            span((10, 0), (11, u16::MAX))
        );
        assert_eq!(
            rows.reach(11, 0, Granularity::Line, 11),
            span((11, 0), (11, u16::MAX))
        );
    }

    #[test]
    fn rows_with_no_entries_are_lines_of_their_own() {
        let rows = Rows::new(&[
            (9, "x", false),
            (10, "abcdefghij", false),
            (11, "kl", false),
        ]);
        assert_eq!(
            rows.reach(10, 0, Granularity::Line, 0),
            span((10, 0), (10, u16::MAX))
        );
    }

    #[test]
    fn a_word_runs_over_wraps_and_stops_at_a_delimiter_or_a_filled_blank() {
        let address = Rows::new(&[
            (9, "x", false),
            (10, "see /usr/l", true),
            (11, "ocal/share", true),
            (12, "/bin a b", false),
        ]);
        for (offset, column) in [(10, 5), (11, 0), (12, 2)] {
            assert_eq!(
                address.reach(offset, column, Granularity::Word, 0),
                span((10, 4), (12, 4)),
                "row {offset} column {column}"
            );
        }
        let blank = Rows::new(&[(9, "x", false), (10, "abc", true), (11, "def", false)]);
        assert_eq!(
            blank.reach(10, 0, Granularity::Word, 0),
            span((10, 0), (10, 3))
        );
        assert_eq!(
            blank.reach(11, 0, Granularity::Word, 0),
            span((11, 0), (11, 3))
        );
        assert_eq!(
            blank.reach(10, 7, Granularity::Word, 0),
            span((10, 7), (10, 8))
        );
    }

    fn page(rows: &[(u64, &str)]) -> Page {
        Page {
            wraps: Vec::new(),
            rows: rows
                .iter()
                .map(|(offset, text)| (id(*offset), row(text)))
                .collect(),
        }
    }

    /// A screen whose top row is 1000, over history from `oldest`.
    fn over_history<'a>(held: &'a Scrollback, live: &'a [Row], oldest: u64) -> ScreenRows<'a> {
        ScreenRows {
            top_row: id(1000),
            oldest_row: id(oldest),
            alternate_screen: false,
            live,
            live_wraps: &[],
            held,
        }
    }

    /// What is asked for, answered with each of `pages` in turn.
    fn requests(wanted: (u64, bool), pages: &[&[(u64, &str)]]) -> Vec<Option<(u64, u16)>> {
        let (held, live) = (Scrollback::new(), vec![row("live")]);
        let screen = over_history(&held, &live, 0);
        let mut gathered = Gathered::default();
        gathered.want(Some((id(wanted.0), wanted.1)));
        let mut seen = Vec::new();
        for answer in pages {
            let request = gathered.next_request(&screen);
            seen.push(request.map(|(first, count)| (first.offset, count)));
            let Some((first, count)) = request else {
                break;
            };
            gathered.asked(1, first, count);
            assert_eq!(gathered.next_request(&screen), None, "one at a time");
            gathered.landed(page(answer), &screen);
        }
        let last = gathered.next_request(&screen);
        seen.push(last.map(|(first, count)| (first.offset, count)));
        seen
    }

    #[test]
    fn a_page_ends_at_the_row_wanted_above_and_starts_at_one_wanted_below() {
        assert_eq!(requests((500, true), &[]), [Some((373, 128))]);
        assert_eq!(requests((50, true), &[]), [Some((0, 51))]);
        assert_eq!(requests((500, false), &[]), [Some((500, 128))]);
    }

    #[test]
    fn a_short_page_is_gone_on_from_its_last_row() {
        let short: &[(u64, &str)] = &[(373, "a"), (374, "b")];
        let rest: &[(u64, &str)] = &[(375, "c"), (500, "d")];
        assert_eq!(
            requests((500, true), &[short, rest]),
            [Some((373, 128)), Some((375, 126)), None]
        );
    }

    #[test]
    fn a_page_does_not_say_a_row_it_was_not_asked_for_is_gone() {
        let (held, live) = (Scrollback::new(), vec![row("live")]);
        let screen = over_history(&held, &live, 0);
        let mut gathered = Gathered::default();
        gathered.want(Some((id(800), false)));
        let (first, count) = gathered.next_request(&screen).expect("a request");
        gathered.asked(1, first, count);
        // The pointer has moved above the rows on their way.
        gathered.want(Some((id(500), true)));
        gathered.landed(page(&[(800, "a"), (801, "b")]), &screen);
        assert!(matches!(gathered.read(&screen, id(500)), Read::Unheld));
        let next = gathered.next_request(&screen);
        assert_eq!(
            next.map(|(first, count)| (first.offset, count)),
            Some((373, 128))
        );
    }

    #[test]
    fn an_empty_page_is_not_asked_for_again() {
        assert_eq!(requests((500, true), &[&[]]), [Some((373, 128)), None]);
    }

    #[test]
    fn an_empty_page_for_rows_the_floor_has_passed_is_read_as_the_floor() {
        let (held, live) = (Scrollback::new(), vec![row("live")]);
        let mut gathered = Gathered::default();
        gathered.want(Some((id(999), true)));
        let (first, count) = gathered
            .next_request(&over_history(&held, &live, 0))
            .expect("a request");
        gathered.asked(1, first, count);
        let moved = over_history(&held, &live, 1000);
        gathered.landed(page(&[]), &moved);
        assert!(matches!(gathered.read(&moved, id(999)), Read::Gone));
        assert_eq!(gathered.next_request(&moved), None);
    }
}
