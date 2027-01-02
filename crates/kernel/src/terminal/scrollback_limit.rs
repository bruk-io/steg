//! A pane keeps at least its limit of history, at every width (`keep-more-scrollback.R3`).
//!
//! The engine prunes a whole page at a time, and only once its own limit is passed, so what is
//! kept swings below that limit by up to a page. Every test here reads what is kept after each
//! line, across several prunes, and judges the lowest and the highest it saw.

use std::collections::HashMap;

use super::Terminal;

const HEIGHT: u16 = 24;

/// The most rows an engine page holds at `cols`, by the test's own reckoning: a page is under
/// 400 KiB, and a row is 8 bytes and 8 more for each column.
fn page(cols: u16) -> usize {
    400 * 1024 / (8 * (usize::from(cols) + 1))
}

/// Prints `lines` lines and gives the least and the most history kept from the first time the
/// limit was reached, after checking that something was pruned.
fn swing(
    terminal: &mut Terminal,
    limit: usize,
    lines: usize,
    line: impl Fn(usize) -> String,
) -> (usize, usize) {
    let floor = terminal.oldest_row();
    let (mut reached, mut least, mut most) = (false, usize::MAX, 0);
    for number in 0..lines {
        terminal.write(line(number).as_bytes());
        let kept = terminal.scrollback_rows_kept().unwrap();
        reached |= kept >= limit;
        if reached {
            least = least.min(kept);
            most = most.max(kept);
        }
    }
    assert!(reached, "never kept {limit}");
    let now = terminal.oldest_row();
    assert!(
        now.epoch > floor.epoch || now.offset > floor.offset,
        "nothing was pruned, so this proves nothing"
    );
    (least, most)
}

/// Enough lines for the history to fill and be pruned twice over.
fn enough(limit: usize, cols: u16) -> usize {
    limit + 3 * page(cols) + usize::from(HEIGHT)
}

fn assert_kept(limit: usize, cols: u16) {
    let mut terminal = Terminal::new(cols, HEIGHT, limit).unwrap();
    let (least, most) = swing(&mut terminal, limit, enough(limit, cols), |_| {
        "x\r\n".into()
    });
    assert!(least >= limit, "{cols} columns: {least} of {limit} kept");
    assert!(
        most <= limit + page(cols),
        "{cols} columns: {most} kept for {limit}, more than a page over"
    );
}

#[test]
fn small_limits_are_kept_at_every_width() {
    for limit in [1, 100, 1_000] {
        for cols in [2, 20, 80, 120, 300, 1_000] {
            assert_kept(limit, cols);
        }
    }
}

#[test]
fn the_default_and_the_highest_limit_are_kept() {
    for limit in [10_000, 50_000] {
        for cols in [80, 120, 300] {
            assert_kept(limit, cols);
        }
    }
}

#[test]
fn styles_wide_characters_clusters_and_links_do_not_cost_history() {
    let line = |number: usize| {
        let mut line = String::new();
        for word in 0..8 {
            let colour = (number + word) % 255 + 1;
            line.push_str(&format!(
                "\x1b[38;5;{colour};48;2;{};{word};7m漢e\u{301}\x1b[0m ",
                number % 256
            ));
        }
        line.push_str(&format!(
            "\x1b]8;;http://example.test/{number}\x1b\\link\x1b]8;;\x1b\\\r\n"
        ));
        line
    };
    for limit in [100, 1_000] {
        for cols in [40, 80, 200] {
            let mut terminal = Terminal::new(cols, HEIGHT, limit).unwrap();
            let (least, _) = swing(&mut terminal, limit, enough(limit, cols), line);
            assert!(least >= limit, "{cols} columns: {least} of {limit} kept");
        }
    }
}

/// With and without reflow, which a program turns off with `?7l`.
#[test]
fn the_limit_is_kept_through_changes_of_width_and_height() {
    for (wraparound, modes) in [(true, "\x1b[?7h"), (false, "\x1b[?7l")] {
        for limit in [1, 100, 1_000] {
            let mut terminal = Terminal::new(200, HEIGHT, limit).unwrap();
            terminal.write(modes.as_bytes());
            let mut cols = 200;
            swing(&mut terminal, limit, enough(limit, cols), |_| {
                "x\r\n".into()
            });
            for (next, height) in [(20, 24), (300, 24), (80, 60), (10, 5), (1_000, 24), (2, 24)] {
                let narrower = next < cols;
                cols = next;
                terminal.resize(cols, height).unwrap();
                // Short lines do not wrap, so a change of width alone loses none.
                if height == HEIGHT && narrower {
                    let kept = terminal.scrollback_rows_kept().unwrap();
                    assert!(
                        kept >= limit,
                        "wraparound {wraparound}: {kept} of {limit} kept on narrowing to {cols}"
                    );
                }
                swing(&mut terminal, limit, enough(limit, cols), |_| {
                    "x\r\n".into()
                });
                // The first lines after a resize fill a screen grown taller.
                let (least, _) = swing(&mut terminal, limit, enough(limit, cols), |_| {
                    "x\r\n".into()
                });
                assert!(
                    least >= limit,
                    "wraparound {wraparound}, {cols} columns: {least} of {limit} kept"
                );
            }
        }
    }
}

#[test]
fn a_widening_keeps_the_limit_at_once() {
    for limit in [1, 100, 1_000] {
        for (from, to) in [(20, 80), (20, 300), (80, 81)] {
            let mut terminal = Terminal::new(from, HEIGHT, limit).unwrap();
            for _ in 0..enough(limit, from) {
                terminal.write(b"x\r\n");
            }
            terminal.resize(to, HEIGHT).unwrap();
            let kept = terminal.scrollback_rows_kept().unwrap();
            assert!(kept >= limit, "{from} to {to}: {kept} of {limit} kept");
            assert!(
                kept <= limit + page(to),
                "{from} to {to}: {kept} kept for {limit}"
            );
        }
    }
}

/// No history at all, and no row's id given to a second row. A screen of one row is left out of
/// the second half: with no history the engine clears its row where it is, as `\r` and an
/// overwrite would, and there is no row above it for a client to have read.
#[test]
fn a_limit_of_nothing_keeps_no_history() {
    for (cols, rows) in [(80, 24), (20, 2), (20, 1), (1_000, 24)] {
        let mut terminal = Terminal::new(cols, rows, 0).unwrap();
        let mut seen = HashMap::new();
        for number in 0..2_000 {
            terminal.write(format!("\r\nn{number}").as_bytes());
            if number == 1_000 {
                terminal.resize(cols * 2, rows).unwrap();
                terminal.resize(cols, rows).unwrap();
            }
            assert_eq!(
                terminal.scrollback_rows_kept().unwrap(),
                0,
                "{cols}x{rows} after line {number}"
            );
            let last = terminal.page(terminal.top_row().unwrap(), rows).unwrap();
            for (id, row) in last.rows {
                let text: String = row.iter().map(|run| run.text.as_str()).collect();
                if text.is_empty() || rows == 1 {
                    continue;
                }
                let first = seen.entry((id.epoch, id.offset)).or_insert(text.clone());
                assert_eq!(*first, text, "{cols}x{rows}: {id:?} names a second line");
            }
        }
    }
}

/// Where a row outgrows the engine's usual page, which then holds 215 of them.
#[test]
fn the_limit_is_kept_on_very_wide_screens() {
    for cols in [44_000, 46_000, 48_500, 50_000, 52_000] {
        let mut terminal = Terminal::new(cols, HEIGHT, 100).unwrap();
        let (least, _) = swing(&mut terminal, 100, 800, |_| "x\r\n".into());
        assert!(least >= 100, "{cols} columns: {least} of 100 kept");
    }
}

/// Every row a client can read now, as its id and text.
fn rows_by_id(terminal: &Terminal) -> Vec<(steg_sdk::RowId, String)> {
    let mut rows = Vec::new();
    let mut id = terminal.oldest_row();
    loop {
        let page = terminal.page(id, 500).unwrap();
        if page.rows.is_empty() {
            return rows;
        }
        id.offset += page.rows.len() as u64;
        rows.extend(
            page.rows
                .into_iter()
                .map(|(id, row)| (id, row.iter().map(|run| run.text.as_str()).collect())),
        );
    }
}

fn assert_ids_still_read(terminal: &Terminal, before: &[(steg_sdk::RowId, String)]) {
    let now: HashMap<_, _> = rows_by_id(terminal).into_iter().collect();
    for (id, text) in before {
        assert_eq!(now.get(id), Some(text), "{id:?}");
    }
}

fn print_numbered(terminal: &mut Terminal, lines: std::ops::Range<usize>) {
    for number in lines {
        terminal.write(format!("n{number}\r\n").as_bytes());
    }
}

#[test]
fn row_ids_taken_before_a_raise_still_read() {
    for (limit, alternate) in [(1_000, false), (1_000, true), (0, false), (0, true)] {
        let mut terminal = Terminal::new(80, HEIGHT, limit).unwrap();
        print_numbered(&mut terminal, 0..3_000);
        let before = rows_by_id(&terminal);
        let oldest = terminal.oldest_row();
        if alternate {
            terminal.write(b"\x1b[?1049h");
        }
        terminal.raise_scrollback_limit(10_000).unwrap();
        if alternate {
            terminal.write(b"\x1b[?1049l");
        }
        assert_eq!(terminal.oldest_row(), oldest, "nothing came back or went");

        // The last row read is the blank one the next line is printed on.
        let before = &before[..before.len() - 1];
        print_numbered(&mut terminal, 3_000..8_000);
        assert_ids_still_read(&terminal, before);
        // Changes of height that drop nothing keep the epoch.
        for height in [10, 60, HEIGHT] {
            terminal.resize(80, height).unwrap();
        }
        assert_ids_still_read(&terminal, before);
    }
}

#[test]
fn a_raised_limit_is_kept_through_later_resizes() {
    for limit in [0, 100] {
        let mut terminal = Terminal::new(80, HEIGHT, limit).unwrap();
        print_numbered(&mut terminal, 0..2_000);
        terminal.raise_scrollback_limit(10_000).unwrap();
        for (cols, rows) in [(80, 10), (200, HEIGHT), (40, HEIGHT)] {
            terminal.resize(cols, rows).unwrap();
            let (least, _) = swing(&mut terminal, 10_000, enough(10_000, cols), |_| {
                "x\r\n".into()
            });
            assert!(least >= 10_000, "{cols}x{rows}: {least} kept");
        }
    }
}

#[test]
fn a_lower_limit_does_not_lower_the_one_it_has() {
    let mut terminal = Terminal::new(80, HEIGHT, 5_000).unwrap();
    print_numbered(&mut terminal, 0..4_000);
    let before = rows_by_id(&terminal);
    for lines in [0, 100, 5_000] {
        terminal.raise_scrollback_limit(lines).unwrap();
    }
    assert_eq!(rows_by_id(&terminal), before);
}
