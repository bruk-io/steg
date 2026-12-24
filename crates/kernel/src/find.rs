//! Finding text in a terminal, scrollback included, a part at a time (`a-window-to-work-in`
//! R43, R44).
//!
//! A part is read backwards, from its newer end towards older rows, by a matcher that takes
//! the text from its last character to its first. So each cell is compared once however the
//! text repeats itself, and matches come out newest first.

use std::collections::VecDeque;

use ghostty_vt::Terminal as Engine;
use ghostty_vt::screen::{CellContentTag, CellWide, RowRef};
use ghostty_vt::terminal::{Point, PointCoordinate};
use steg_sdk::{FindMatch, FindPosition, Found, MAX_FIND_MATCHES, RowId};

use crate::error::Error;
use crate::terminal::graphemes_at;

/// How many cells one part reads.
///
/// More than the widest row has (`u16::MAX`), so a part that starts inside a row always
/// reaches its beginning, also when it had to look along the rest of that row first
/// ([`Search::text_follows`]).
pub(crate) const PART_CELLS: usize = 65_536;

/// Searches one part of `engine` for `text`, from `before` towards older rows, or from the
/// newest row without one. `oldest` is the identity of the oldest row kept.
///
/// The caller has checked that the alternate screen is not up.
pub(crate) fn find_part(
    engine: &Engine,
    oldest: RowId,
    text: &str,
    before: Option<FindPosition>,
    part_cells: usize,
) -> Result<Part, Error> {
    let total = engine.total_rows().map_err(Error::Engine)?;
    let mut search = Search {
        engine,
        oldest,
        cols: engine.cols().map_err(Error::Engine)?,
        total: u32::try_from(total).unwrap_or(u32::MAX),
        read: 0,
    };
    let newest_edge = Edge {
        row: search.total,
        column: 0,
    };
    let before = match before {
        None => newest_edge,
        Some(position) => {
            if position.row.epoch != oldest.epoch || position.row.offset < oldest.offset {
                return Ok(Part {
                    found: Found::Gone,
                    read: 0,
                });
            }
            // A row that is not there yet has every row before it.
            u32::try_from(position.row.offset - oldest.offset)
                .ok()
                .filter(|&row| row < search.total)
                .map_or(newest_edge, |row| Edge {
                    row,
                    column: position.column.min(search.cols),
                })
        }
    };
    let found = search.part(&mut Matcher::new(text), before, part_cells)?;
    Ok(Part {
        found,
        read: search.read,
    })
}

/// What [`find_part`] found, and what it took.
#[derive(Debug)]
pub(crate) struct Part {
    pub(crate) found: Found,
    /// How many cells were read.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the tests of the limit read it")
    )]
    pub(crate) read: usize,
}

/// A [`FindPosition`] with its row counted from the oldest row kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Edge {
    row: u32,
    column: u16,
}

/// What a cell holds, for the search.
enum Content {
    /// Nothing was written here.
    Blank,
    /// One character, and whatever combines with it. `u16` is its width in columns.
    Text(CellText, u16),
    /// Part of a wide character that is elsewhere: its second half, or the gap left at the
    /// end of a row it did not fit on.
    Spacer,
}

enum CellText {
    One(char),
    Several(String),
}

struct Search<'t> {
    engine: &'t Engine,
    oldest: RowId,
    cols: u16,
    total: u32,
    read: usize,
}

impl<'t> Search<'t> {
    fn part(
        &mut self,
        matcher: &mut Matcher,
        before: Edge,
        part_cells: usize,
    ) -> Result<Found, Error> {
        let mut matches = Vec::new();
        // The edge at the start of a row is the one at the end of the row above.
        let before = match before {
            Edge { row: 0, column: 0 } => {
                return Ok(Found::Matches {
                    matches,
                    next: None,
                });
            }
            Edge { row, column: 0 } => Edge {
                row: row - 1,
                column: self.cols,
            },
            edge => edge,
        };

        // A match that begins in this part can end after it.
        let newer_end = self.reach(before, matcher.text.len() - 1)?;
        // Those cells are read twice: just now, and again as they are matched.
        let limit = part_cells + 2 * self.read;

        let mut any_begun = false;
        for row in (0..=newer_end.row).rev() {
            let (cells, wraps) = self.row(row)?;
            let from = if row == newer_end.row {
                newer_end.column
            } else {
                self.cols
            };
            // Blank cells are spaces up to the row's last text. A row that wraps has no end of
            // its own: a gap in a line is still a gap when the line is wrapped inside it.
            let mut in_text = wraps;
            if !wraps {
                matcher.start_line();
                if from < self.cols && matcher.ends_in_a_space() {
                    in_text = self.text_follows(&cells, from)?;
                }
            }
            for column in (0..from).rev() {
                let here = Edge { row, column };
                let begins_here = here < before;
                if begins_here && any_begun && self.read >= limit {
                    return Ok(Found::Matches {
                        matches,
                        next: Some(self.position(Edge {
                            row,
                            column: column + 1,
                        })),
                    });
                }
                any_begun |= begins_here;
                let end = match self.content(&cells, column)? {
                    Content::Spacer => continue,
                    Content::Blank if !in_text => continue,
                    Content::Blank => matcher.cell(
                        std::iter::once(' '),
                        Edge {
                            row,
                            column: column + 1,
                        },
                    ),
                    Content::Text(text, width) => {
                        in_text = true;
                        let end = Edge {
                            row,
                            column: column.saturating_add(width).min(self.cols),
                        };
                        match text {
                            CellText::One(one) => matcher.cell(one.to_lowercase().rev(), end),
                            CellText::Several(all) => matcher
                                .cell(all.chars().rev().flat_map(|c| c.to_lowercase().rev()), end),
                        }
                    }
                };
                if let Some(end) = end
                    && begins_here
                {
                    matches.push(FindMatch {
                        start: self.position(here),
                        end: self.position(end),
                    });
                    if matches.len() == MAX_FIND_MATCHES {
                        let next =
                            (here != Edge { row: 0, column: 0 }).then(|| self.position(here));
                        return Ok(Found::Matches { matches, next });
                    }
                }
            }
        }
        Ok(Found::Matches {
            matches,
            next: None,
        })
    }

    /// The edge `characters` further on than `from`, or the end of the line if that is nearer.
    /// Each cell passed holds at least one character.
    fn reach(&mut self, from: Edge, mut characters: usize) -> Result<Edge, Error> {
        let mut at = from;
        while characters > 0 {
            let (cells, wraps) = self.row(at.row)?;
            while characters > 0 && at.column < self.cols {
                if !matches!(self.content(&cells, at.column)?, Content::Spacer) {
                    characters -= 1;
                }
                at.column += 1;
            }
            if characters == 0 || !wraps || at.row + 1 >= self.total {
                break;
            }
            at = Edge {
                row: at.row + 1,
                column: 0,
            };
        }
        Ok(at)
    }

    /// Whether the row has text at or after `column`, which decides whether the blank cells
    /// before it are spaces.
    fn text_follows(&mut self, cells: &RowRef<'t>, column: u16) -> Result<bool, Error> {
        for column in (column..self.cols).rev() {
            if matches!(self.content(cells, column)?, Content::Text(..)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The row's cells, and whether it runs on into the next row.
    fn row(&self, row: u32) -> Result<(RowRef<'t>, bool), Error> {
        let point = Point::Screen(PointCoordinate { x: 0, y: row });
        let cells = RowRef::new(self.engine, point).map_err(Error::Engine)?;
        let wraps = cells
            .at_column(0)
            .and_then(|cell| cell.row())
            .and_then(ghostty_vt::screen::Row::is_wrapped)
            .map_err(Error::Engine)?;
        Ok((cells, wraps))
    }

    fn content(&mut self, cells: &RowRef<'t>, column: u16) -> Result<Content, Error> {
        self.read += 1;
        let at = cells.at_column(column).map_err(Error::Engine)?;
        let cell = at.cell().map_err(Error::Engine)?;
        let width = match cell.wide().map_err(Error::Engine)? {
            CellWide::Narrow => 1,
            CellWide::Wide => 2,
            CellWide::SpacerTail | CellWide::SpacerHead => return Ok(Content::Spacer),
        };
        let codepoint = cell.codepoint().map_err(Error::Engine)?;
        if codepoint == 0 {
            return Ok(Content::Blank);
        }
        let text = match cell.content_tag().map_err(Error::Engine)? {
            CellContentTag::CodepointGrapheme => CellText::Several(graphemes_at(&at)?),
            CellContentTag::Codepoint
            | CellContentTag::BgColorPalette
            | CellContentTag::BgColorRgb => {
                CellText::One(char::from_u32(codepoint).unwrap_or(char::REPLACEMENT_CHARACTER))
            }
        };
        Ok(Content::Text(text, width))
    }

    fn position(&self, edge: Edge) -> FindPosition {
        FindPosition {
            row: RowId {
                epoch: self.oldest.epoch,
                offset: self.oldest.offset + u64::from(edge.row),
            },
            column: edge.column,
        }
    }
}

/// Finds the text in a line given a cell at a time, from its last cell to its first
/// (Knuth, Morris and Pratt's algorithm, on both turned round).
struct Matcher {
    /// The text in lower case, its last character first. Never empty.
    text: Vec<char>,
    /// For each number of characters matched, how many still are when the next one does not
    /// follow.
    fallback: Vec<usize>,
    matched: usize,
    /// For the characters last given, the newest first and as many as the text has, the end of
    /// the cell each one is the last of.
    ends: VecDeque<Option<Edge>>,
}

impl Matcher {
    fn new(text: &str) -> Self {
        let mut text: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
        text.reverse();
        let mut fallback = vec![0; text.len() + 1];
        let mut matched = 0;
        for index in 1..text.len() {
            while matched > 0 && text[index] != text[matched] {
                matched = fallback[matched];
            }
            if text[index] == text[matched] {
                matched += 1;
            }
            fallback[index + 1] = matched;
        }
        Self {
            text,
            fallback,
            matched: 0,
            ends: VecDeque::new(),
        }
    }

    fn ends_in_a_space(&self) -> bool {
        self.text[0] == ' '
    }

    /// Nothing given before this is on the same line as what follows.
    fn start_line(&mut self) {
        self.matched = 0;
    }

    /// Takes the next cell: its characters in lower case, the last first, and its right edge.
    /// Answers the right edge of the match that begins at this cell, if one does. A match that
    /// would begin or end inside a cell is none.
    fn cell(&mut self, characters: impl Iterator<Item = char>, end: Edge) -> Option<Edge> {
        let mut found = None;
        let mut cell_end = Some(end);
        for character in characters {
            self.ends.push_front(cell_end.take());
            self.ends.truncate(self.text.len());
            if self.matched == self.text.len() {
                self.matched = self.fallback[self.matched];
            }
            while self.matched > 0 && character != self.text[self.matched] {
                self.matched = self.fallback[self.matched];
            }
            if character == self.text[self.matched] {
                self.matched += 1;
            }
            // Overwritten by the cell's next character: only its first can begin a match.
            found = (self.matched == self.text.len())
                .then(|| self.ends.back().copied().flatten())
                .flatten();
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use ghostty_vt::Terminal as Engine;
    use ghostty_vt::screen::RowRef;
    use ghostty_vt::terminal::{Options, Point, PointCoordinate};
    use steg_sdk::{FindPosition, Found, MAX_FIND_MATCHES, MAX_FIND_TEXT, RowId};

    use super::{PART_CELLS, find_part};
    use crate::Terminal;

    /// A match as `(row, column, end row, end column)`, rows counted from the oldest kept.
    type Place = (u64, u16, u64, u16);

    fn engine(cols: u16, rows: u16, input: &str) -> Engine {
        let mut engine = Engine::new(Options {
            cols,
            rows,
            max_scrollback: 50_000_000,
        })
        .unwrap();
        engine.vt_write(input.as_bytes());
        engine
    }

    const OLDEST: RowId = RowId {
        epoch: 3,
        offset: 700,
    };

    /// Every match, asking part after part, each of `part_cells`. Checks that each part reads
    /// no more than it may and gets somewhere.
    fn find_all(engine: &Engine, text: &str, part_cells: usize) -> Vec<Place> {
        let mut places = Vec::new();
        let mut before = None;
        loop {
            let part = find_part(engine, OLDEST, text, before, part_cells).unwrap();
            // Past the newer end, as far as the text can reach: two columns for each of its
            // characters, gone over twice.
            let reach = 4 * text.chars().flat_map(char::to_lowercase).count();
            let cols = usize::from(engine.cols().unwrap());
            assert!(
                part.read <= part_cells.max(cols) + reach,
                "{} cells read for a part of {part_cells}",
                part.read
            );
            let Found::Matches { matches, next } = part.found else {
                panic!("{:?}", part.found)
            };
            places.extend(matches.iter().map(|found| {
                (
                    found.start.row.offset - OLDEST.offset,
                    found.start.column,
                    found.end.row.offset - OLDEST.offset,
                    found.end.column,
                )
            }));
            let Some(next) = next else { return places };
            assert!(before.is_none_or(|before| next < before), "{next:?}");
            before = Some(next);
        }
    }

    /// The matches, checked to be the same however the search is cut into parts.
    fn find(engine: &Engine, text: &str) -> Vec<Place> {
        let whole = find_all(engine, text, PART_CELLS);
        for part_cells in 1..=40 {
            assert_eq!(
                find_all(engine, text, part_cells),
                whole,
                "{text:?} in parts of {part_cells}"
            );
        }
        whole
    }

    #[test]
    fn a_column_past_the_width_is_refused_and_never_read() {
        let mut engine = engine(80, 4, &"x".repeat(80));
        let point = Point::Screen(PointCoordinate { x: 0, y: 0 });
        {
            let row = RowRef::new(&engine, point).unwrap();
            let last = row.at_column(79).unwrap().cell().unwrap();
            assert_eq!(last.codepoint().unwrap(), u32::from('x'));
            for column in [80, u16::MAX] {
                assert_eq!(
                    row.at_column(column).err(),
                    Some(ghostty_vt::Error::InvalidValue),
                    "column {column}"
                );
            }
        }

        engine.resize(40, 4, 0, 0).unwrap();
        let row = RowRef::new(&engine, point).unwrap();
        assert!(row.at_column(39).unwrap().cell().is_ok());
        for column in [40, 79] {
            assert_eq!(
                row.at_column(column).err(),
                Some(ghostty_vt::Error::InvalidValue),
                "column {column} was lost when the terminal narrowed"
            );
        }
    }

    #[test]
    fn a_row_is_the_same_whichever_column_the_point_names() {
        let engine = engine(10, 2, "abcdefghij");
        for x in [0, 4, 9, 500] {
            let row = RowRef::new(&engine, Point::Screen(PointCoordinate { x, y: 0 })).unwrap();
            let cell = row.at_column(2).unwrap().cell().unwrap();
            assert_eq!(cell.codepoint().unwrap(), u32::from('c'), "from x {x}");
        }
    }

    #[test]
    fn matches_come_from_scrollback_and_the_live_screen_newest_first() {
        let engine = engine(20, 2, "one fox\r\ntwo\r\nthree fox\r\nfour\r\nfox fox");
        assert_eq!(
            find(&engine, "fox"),
            [(4, 4, 4, 7), (4, 0, 4, 3), (2, 6, 2, 9), (0, 4, 0, 7)]
        );
        assert_eq!(find(&engine, "wolf"), []);
    }

    #[test]
    fn case_is_ignored_on_both_sides() {
        let engine = engine(20, 2, "Straße ÉCOLE");
        assert_eq!(find(&engine, "sTRAßE"), [(0, 0, 0, 6)]);
        assert_eq!(find(&engine, "école"), [(0, 7, 0, 12)]);
    }

    #[test]
    fn a_letter_that_changes_length_with_its_case_moves_no_column() {
        // Lower case of `İ` is two characters, `i` and a combining dot.
        let engine = engine(20, 2, "İİ fox İ");
        assert_eq!(find(&engine, "fox"), [(0, 3, 0, 6)]);
        assert_eq!(
            find(&engine, "İ"),
            [(0, 7, 0, 8), (0, 1, 0, 2), (0, 0, 0, 1)]
        );
        assert_eq!(find(&engine, "İ FOX i\u{307}"), [(0, 1, 0, 8)]);
        // Half of a cell is no match.
        assert_eq!(find(&engine, "i"), []);
    }

    #[test]
    fn a_combining_accent_belongs_to_its_cell() {
        let engine = engine(20, 2, "cafe\u{301} bar");
        assert_eq!(find(&engine, "bar"), [(0, 5, 0, 8)]);
        assert_eq!(find(&engine, "fE\u{301} b"), [(0, 2, 0, 6)]);
        assert_eq!(
            find(&engine, "cafe"),
            [],
            "the match would end inside a cell"
        );
        assert_eq!(find(&engine, "\u{301}"), [], "or begin inside one");
    }

    #[test]
    fn a_wide_character_counts_two_columns() {
        let engine = engine(20, 2, "a日本b");
        assert_eq!(find(&engine, "b"), [(0, 5, 0, 6)]);
        assert_eq!(find(&engine, "本"), [(0, 3, 0, 5)]);
        assert_eq!(find(&engine, "日本"), [(0, 1, 0, 5)]);
        assert_eq!(find(&engine, "日 本"), [], "its second half is not a space");
    }

    #[test]
    fn a_wide_character_that_did_not_fit_leaves_no_gap_at_the_wrap() {
        let engine = engine(5, 4, "abcd日e");
        assert_eq!(find(&engine, "d日"), [(0, 3, 1, 2)]);
        assert_eq!(find(&engine, "cd日e"), [(0, 2, 1, 3)]);
        assert_eq!(find(&engine, "d 日"), []);
    }

    #[test]
    fn a_match_runs_over_a_wrap_but_not_over_a_line_break() {
        let engine = engine(4, 8, "abcdefghij\r\nklmn\r\nop");
        assert_eq!(find(&engine, "defghi"), [(0, 3, 2, 1)]);
        assert_eq!(find(&engine, "cd"), [(0, 2, 0, 4)]);
        assert_eq!(find(&engine, "ef"), [(1, 0, 1, 2)]);
        assert_eq!(find(&engine, "jk"), []);
        assert_eq!(find(&engine, "no"), [], "a full row that did not wrap");
    }

    #[test]
    fn every_place_the_text_begins_counts() {
        let engine = engine(3, 4, "ababa\r\naaaa");
        assert_eq!(find(&engine, "aba"), [(0, 2, 1, 2), (0, 0, 0, 3)]);
        assert_eq!(
            find(&engine, "aa"),
            [(2, 2, 3, 1), (2, 1, 2, 3), (2, 0, 2, 2)]
        );
    }

    #[test]
    fn blank_cells_are_spaces_up_to_the_last_text_of_a_row() {
        // Moving the cursor leaves the cells it passes blank.
        let engine = engine(12, 3, "a\x1b[3Cb\r\nc \r\nd");
        assert_eq!(find(&engine, "a   b"), [(0, 0, 0, 5)]);
        assert_eq!(find(&engine, "a "), [(0, 0, 0, 2)]);
        assert_eq!(find(&engine, "b "), [], "nothing was written after it");
        assert_eq!(find(&engine, "c "), [(1, 0, 1, 2)], "this space was");
        assert_eq!(find(&engine, "c  "), []);
        assert_eq!(find(&engine, "  b"), [(0, 2, 0, 5)]);
    }

    #[test]
    fn a_gap_is_still_found_when_the_line_is_wrapped_inside_it() {
        let mut engine = engine(12, 4, "ab\x1b[6Ccd");
        assert_eq!(find(&engine, "b      c"), [(0, 1, 0, 9)]);
        engine.resize(5, 4, 0, 0).unwrap();
        assert_eq!(find(&engine, "b      c"), [(0, 1, 1, 4)]);
    }

    #[test]
    fn a_part_with_very_many_matches_ends_at_the_last_it_may_give() {
        let engine = engine(80, 24, &"a".repeat(80 * 40));
        let part = find_part(&engine, OLDEST, "a", None, PART_CELLS).unwrap();
        let Found::Matches { matches, next } = part.found else {
            panic!("{:?}", part.found)
        };
        assert_eq!(matches.len(), MAX_FIND_MATCHES);
        assert_eq!(next, matches.last().map(|last| last.start));
        assert!(part.read <= MAX_FIND_MATCHES, "{} cells read", part.read);
        assert_eq!(find_all(&engine, "a", PART_CELLS).len(), 80 * 40);
    }

    /// The three shapes R43 names, for the longest text there can be: rows of 80 columns, very
    /// wide rows, and one line over thousands of rows.
    #[test]
    fn no_part_reads_more_than_its_limit() {
        let rows_of_80: String = (0..10_000).map(|i| format!("line {i}\r\n")).collect();
        let wide: String = (0..300).map(|i| format!("{i:<990}fox\r\n")).collect();
        let one_line = format!("fox{}", "日".repeat(80_000));
        for (cols, input, text, times) in [
            (80, &rows_of_80, "line 77", 111),
            (1000, &wide, "fox", 300),
            (80, &one_line, "fox", 1),
            (80, &one_line, &*"日".repeat(MAX_FIND_TEXT), 80_000 - 255),
        ] {
            // `find_all` checks what each part read.
            let engine = engine(cols, 24, input);
            let mut places = find_all(&engine, text, PART_CELLS);
            assert_eq!(places.len(), times, "in {cols} columns");
            places.dedup();
            assert_eq!(places.len(), times, "each once");
        }
    }

    #[test]
    fn the_rest_of_the_widest_row_never_stops_a_part_from_getting_on() {
        // Whether the blank after "a" is a space is only known at the far end of the row.
        let engine = engine(u16::MAX, 2, "a\x1b[65000Cb");
        let before = FindPosition {
            row: OLDEST,
            column: 2,
        };
        for (text, times) in [("a ", 1), ("b ", 0)] {
            let part = find_part(&engine, OLDEST, text, Some(before), PART_CELLS).unwrap();
            assert!(part.read <= PART_CELLS + 4 * 2, "{} cells read", part.read);
            let Found::Matches { matches, next } = part.found else {
                panic!("{:?}", part.found)
            };
            assert_eq!((matches.len(), next), (times, None), "{text:?}");
        }
    }

    #[test]
    fn a_position_is_gone_once_pruned_or_from_another_epoch() {
        let engine = engine(20, 2, "fox\r\nfox");
        let from = |epoch, offset, column| {
            let row = RowId { epoch, offset };
            find_part(
                &engine,
                OLDEST,
                "fox",
                Some(FindPosition { row, column }),
                99,
            )
            .unwrap()
            .found
        };
        let count = |found| match found {
            Found::Matches {
                matches,
                next: None,
            } => matches.len(),
            Found::Matches { next: Some(_), .. } | Found::Gone | Found::AlternateScreen => {
                panic!("{found:?}")
            }
        };
        assert_eq!(from(3, 699, 5), Found::Gone);
        assert_eq!(from(2, 700, 5), Found::Gone);
        assert_eq!(from(4, 700, 5), Found::Gone);
        assert_eq!(
            count(from(3, 700, 0)),
            0,
            "nothing is before the oldest cell"
        );
        assert_eq!(
            count(from(3, 700, 1)),
            1,
            "a match may end after the position"
        );
        assert_eq!(count(from(3, 701, 0)), 1);
        assert_eq!(count(from(3, 701, u16::MAX)), 2);
        assert_eq!(
            count(from(3, u64::MAX, 0)),
            2,
            "every row is before one not there yet"
        );
    }

    #[test]
    fn the_alternate_screen_is_said_and_not_searched() {
        let mut terminal = Terminal::new(20, 2, 100).unwrap();
        terminal.write(b"fox\x1b[?1049hfox");
        assert_eq!(terminal.find("fox", None), Ok(Found::AlternateScreen));
        terminal.write(b"\x1b[?1049l");
        let Ok(Found::Matches { matches, next }) = terminal.find("fox", None) else {
            panic!("the primary screen is back")
        };
        assert_eq!((matches.len(), next), (1, None));
        assert_eq!(matches[0].start.row, terminal.oldest_row());
    }
}
