//! No join may span text that was not written as one line (`copy-a-wrapped-line-as-one-line`
//! R6), whatever a program does to the screen: random writes, edits, scrolls, margins and
//! resizes, with every join checked after each.
//!
//! Every character printed is its own and has a number. A print after a letter carries that
//! letter's numbering on, and any other starts a new run of numbers. So the two sides of a
//! join were written as one line only where the number after it is one more than the number
//! before it.
//!
//! One thing is left out: a resize that reflows. Reflow joins the rows the engine marks
//! wrapped on the screen itself, rewritten or not, as upstream does.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use ghostty_vt::screen::{CellWide, RowRef};
use ghostty_vt::terminal::{Mode, Point, PointCoordinate};

use super::{Terminal, graphemes_at};
use crate::wrap;

const CASES: u64 = 3_000;
const STEPS: usize = 80;

/// splitmix64, as the other property tests here use.
struct Random(u64);

impl Random {
    fn below(&mut self, high: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        usize::try_from((z ^ (z >> 31)) % high as u64).unwrap()
    }

    fn up_to(&mut self, high: usize) -> usize {
        1 + self.below(high)
    }
}

/// One thing a program, or the window it is in, does to the terminal.
enum Step {
    /// Characters no other step holds.
    Print(String),
    /// Sequences that move the cursor, edit or move cells, or set a mode or a colour.
    Edit(String),
    Resize(u16, u16),
}

#[derive(Default)]
struct Letters {
    narrow: u32,
    wide: u32,
}

impl Letters {
    /// A run of characters not given out before, mostly one column wide.
    fn run(&mut self, random: &mut Random) -> String {
        (0..random.up_to(25))
            .map(|_| {
                let code = if random.below(5) == 0 {
                    self.wide += 1;
                    0x4E00 + self.wide
                } else {
                    self.narrow += 1;
                    // Cuneiform, then Egyptian hieroglyphs: many letters, each one column.
                    if self.narrow < 0x399 {
                        0x1_2000 + self.narrow
                    } else {
                        0x1_3000 + self.narrow - 0x399
                    }
                };
                char::from_u32(code).unwrap()
            })
            .collect()
    }
}

fn step(random: &mut Random, letters: &mut Letters, cols: &mut u16, rows: &mut u16) -> Step {
    if random.below(25) == 0 {
        *cols = u16::try_from(4 + random.below(8)).unwrap();
        *rows = u16::try_from(2 + random.below(5)).unwrap();
        return Step::Resize(*cols, *rows);
    }
    let (cols, rows) = (usize::from(*cols), usize::from(*rows));
    let choice = random.below(44);
    if choice < 14 {
        return Step::Print(letters.run(random));
    }
    let count = random.up_to(4);
    let row = random.up_to(rows);
    // The edges are where the faults are.
    let column = match random.below(3) {
        0 => random.up_to(2),
        1 => cols - random.below(3),
        _ => random.up_to(cols),
    };
    let edit = match choice {
        14..=16 => format!("\x1b[{row};{column}H"),
        17 => ["\r", "\n", "\x08", "\t", "\x1bM", "\x1bD", "\x1bE"][random.below(7)].to_string(),
        18 => format!("\x1b[{}K", random.below(3)),
        19 => format!("\x1b[{}J", random.below(4)),
        20 => format!("\x1b[{count}X"),
        21 => format!("\x1b[{count}@"),
        22 => format!("\x1b[{count}P"),
        23 => format!("\x1b[{count}L"),
        24 => format!("\x1b[{count}M"),
        25 => format!("\x1b[{count}S"),
        26 => format!("\x1b[{count}T"),
        // A region is two rows at least: the engine takes no notice of less.
        27 => {
            let bottom = 1 + random.up_to(rows - 1);
            format!("\x1b[{};{bottom}r", random.up_to(bottom - 1))
        }
        // Margins are two columns apart at least, for the same reason as a region's rows.
        28 => {
            let right = match random.below(2) {
                0 => cols - random.below(3),
                _ => 1 + random.up_to(cols - 1),
            };
            let left = match random.below(2) {
                0 => random.up_to(3.min(right - 1)),
                _ => random.up_to(right - 1),
            };
            format!("\x1b[?69h\x1b[{left};{right}s")
        }
        29 => ["\x1b[?69l", "\x1b[r"][random.below(2)].to_string(),
        30 => ["\x1b[4h", "\x1b[4l"][random.below(2)].to_string(),
        31 => ["\x1b[?7h", "\x1b[?7l"][random.below(2)].to_string(),
        32 => ["\x1b[?1049h", "\x1b[?1049l"][random.below(2)].to_string(),
        33 => ["\x1b7", "\x1b8"][random.below(2)].to_string(),
        34 => ["\x1b[41m", "\x1b[0m"][random.below(2)].to_string(),
        35 => ["\x1b]133;A\x07", "\x1b]133;C\x07"][random.below(2)].to_string(),
        36 => ["\x1bV", "\x1bW", "\x1b[1\"q", "\x1b[0\"q"][random.below(4)].to_string(),
        37 => format!("\x1b[?{}{}", random.below(3), ["J", "K"][random.below(2)]),
        38 => ["\x1bc", "\x1b[!p", "\x1b[22J", "\x1b#8"][random.below(4)].to_string(),
        39 => ["\x1b[?47h", "\x1b[?47l", "\x1b[?1047h", "\x1b[?1047l"][random.below(4)].to_string(),
        40 => ["\x1b[?2027h", "\x1b[?2027l"][random.below(2)].to_string(),
        41 => ["\u{301}", "\u{fe0f}", "\u{fe0e}", "\u{200d}"][random.below(4)].to_string(),
        42 => ["\x1b[?6h", "\x1b[?6l", "\x1b[?45h", "\x1b[?45l"][random.below(4)].to_string(),
        _ => format!("\x1b[{column}G"),
    };
    Step::Edit(edit)
}

/// The first join on the screen or in the scrollback whose two sides were not written one
/// after the other. `latest` is the number of the first character the last step printed,
/// and `gaps` the joins let off so far.
fn false_join(
    terminal: &Terminal,
    numbers: &HashMap<char, u64>,
    latest: u64,
    gaps: &mut HashSet<(Option<char>, Option<char>)>,
) -> Option<String> {
    let engine = &terminal.engine;
    let total = u32::try_from(engine.total_rows().unwrap()).unwrap();
    let at = |x, y| Point::Screen(PointCoordinate { x, y });
    // What the engine keeps above the alternate screen is never read.
    let first = if terminal.alternate_screen().unwrap() {
        total - u32::from(engine.rows().unwrap())
    } else {
        0
    };
    for y in first..total.saturating_sub(1) {
        let Some(columns) = wrap::line_columns(engine, at(0, y)).unwrap() else {
            continue;
        };
        let before = letter(terminal, at(0, y), columns - 1);
        let after = letter(terminal, at(0, y + 1), 0);
        let number = |letter: Option<char>| letter.and_then(|letter| numbers.get(&letter));
        // A wide character that does not fit wraps the row from wherever the cursor is, so
        // what it follows may have been written long before, or never. Only the step that
        // prints it is let off.
        let row = RowRef::new(engine, at(0, y)).unwrap();
        let cols = engine.cols().unwrap();
        let gap = row
            .at_column(cols - 1)
            .unwrap()
            .cell()
            .unwrap()
            .wide()
            .unwrap();
        if gap == CellWide::SpacerHead {
            if number(after).is_some_and(|second| {
                *second >= latest && number(before).is_none_or(|first| first < second)
            }) {
                gaps.insert((before, after));
            }
            if gaps.contains(&(before, after)) {
                continue;
            }
        }
        if !matches!(
            (number(before), number(after)),
            (Some(first), Some(second)) if first + 1 == *second
        ) {
            return Some(format!("row {y} of {total} joins {before:?} to {after:?}"));
        }
    }
    None
}

/// The letter in the column `x` of the row `at` is on, the first half's for the second half
/// of a wide character.
fn letter(terminal: &Terminal, at: Point, x: u16) -> Option<char> {
    let row = RowRef::new(&terminal.engine, at).unwrap();
    let cell = row.at_column(x).unwrap();
    let wide = cell.cell().unwrap().wide().unwrap();
    let cell = if wide == CellWide::SpacerTail {
        row.at_column(x - 1).unwrap()
    } else {
        cell
    };
    graphemes_at(&cell).unwrap().chars().next()
}

/// The letter that what is printed next would follow: the one under the cursor where a wrap
/// is pending, and else the one to its left.
fn followed(terminal: &Terminal) -> Option<char> {
    let engine = &terminal.engine;
    let at = Point::Active(PointCoordinate {
        x: 0,
        y: u32::from(engine.cursor_y().unwrap()),
    });
    let x = engine.cursor_x().unwrap();
    let x = if engine.is_cursor_pending_wrap().unwrap() {
        x
    } else {
        x.checked_sub(1)?
    };
    letter(terminal, at, x)
}

/// Runs the steps and says what the first false join is, if there is one.
fn run(cols: u16, rows: u16, steps: &[Step]) -> Option<String> {
    let mut terminal = Terminal::new(cols, rows, 100).unwrap();
    let mut numbers = HashMap::new();
    let mut lines = 0;
    let mut gaps = HashSet::new();
    for step in steps {
        let mut latest = u64::MAX;
        match step {
            Step::Print(text) => {
                // Printed after a letter, a save and restore say, this carries that
                // letter's line on. Anywhere else it starts a new one.
                let carried = followed(&terminal).and_then(|letter| numbers.get(&letter));
                let mut number = if let Some(number) = carried {
                    *number
                } else {
                    lines += 1;
                    lines * 1_000
                };
                latest = number + 1;
                for letter in text.chars() {
                    number += 1;
                    numbers.insert(letter, number);
                }
                terminal.write(text.as_bytes());
            }
            Step::Edit(bytes) => terminal.write(bytes.as_bytes()),
            Step::Resize(cols, rows) => {
                // Without wraparound, and on the alternate screen, the engine does not
                // reflow.
                let wraps = terminal.engine.mode(Mode::WRAPAROUND).unwrap();
                terminal.write(b"\x1b[?7l");
                terminal.resize(*cols, *rows).unwrap();
                if wraps {
                    terminal.write(b"\x1b[?7h");
                }
            }
        }
        if let Some(found) = false_join(&terminal, &numbers, latest, &mut gaps) {
            return Some(found);
        }
    }
    None
}

/// The steps that fail, with each one that is not needed for it left out.
fn shortest(cols: u16, rows: u16, mut steps: Vec<Step>) -> String {
    let mut at = steps.len();
    while at > 0 {
        at -= 1;
        let step = steps.remove(at);
        if run(cols, rows, &steps).is_none() {
            steps.insert(at, step);
        }
    }
    let mut shown = format!("{cols}x{rows}\n");
    for step in &steps {
        match step {
            Step::Print(text) => writeln!(shown, "print {text:?}"),
            Step::Edit(bytes) => writeln!(shown, "{bytes:?}"),
            Step::Resize(cols, rows) => writeln!(shown, "resize {cols}x{rows}"),
        }
        .unwrap();
    }
    format!("{}\n{shown}", run(cols, rows, &steps).unwrap_or_default())
}

#[test]
fn no_join_spans_text_that_was_not_written_as_one_line() {
    for case in 0..CASES {
        let mut random = Random(case);
        let cols = u16::try_from(4 + random.below(8)).unwrap();
        let rows = u16::try_from(2 + random.below(5)).unwrap();
        let mut letters = Letters::default();
        let (mut to_cols, mut to_rows) = (cols, rows);
        let steps: Vec<Step> = (0..STEPS)
            .map(|_| step(&mut random, &mut letters, &mut to_cols, &mut to_rows))
            .collect();
        if run(cols, rows, &steps).is_some() {
            panic!("case {case}: {}", shortest(cols, rows, steps));
        }
    }
}
