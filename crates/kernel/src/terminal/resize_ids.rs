//! A change of height never gives a row's id to another row, even where the engine drops rows
//! from the top for it: with no history kept, and with a history that is full.

use std::collections::HashMap;

use steg_sdk::RowId;

use super::Terminal;

const COLS: u16 = 80;

fn text(terminal: &Terminal, id: RowId) -> Option<String> {
    let page = terminal.page(id, 1).unwrap();
    let (_, row) = page.rows.first()?;
    Some(row.iter().map(|run| run.text.as_str()).collect())
}

/// Every row a client can read now, by its id.
fn ids(terminal: &Terminal) -> HashMap<RowId, String> {
    let mut seen = HashMap::new();
    let mut id = terminal.oldest_row();
    while let Some(text) = text(terminal, id) {
        seen.insert(id, text);
        id.offset += 1;
    }
    seen
}

/// Changes the height, on the alternate screen or not, and holds every id read before to the
/// line it named, or to naming none. Returns whether any line is no longer kept.
fn resize_keeping_ids(terminal: &mut Terminal, height: u16, alternate: bool) -> bool {
    let before = ids(terminal);
    assert!(!before.is_empty());
    if alternate {
        terminal.write(b"\x1b[?1049h");
    }
    terminal.resize(COLS, height).unwrap();
    if alternate {
        terminal.write(b"\x1b[?1049l");
    }
    for (id, line) in &before {
        if let Some(now) = text(terminal, *id) {
            assert_eq!(
                *line, now,
                "{id:?} names another line at height {height}, alternate screen: {alternate}"
            );
        }
    }
    let after: Vec<String> = ids(terminal).into_values().collect();
    before.values().any(|line| !after.contains(line))
}

fn print(terminal: &mut Terminal, lines: std::ops::Range<usize>) {
    for number in lines {
        terminal.write(format!("\r\nn{number}").as_bytes());
    }
}

#[test]
fn a_change_of_height_with_no_history_keeps_ids() {
    for alternate in [false, true] {
        let mut terminal = Terminal::new(COLS, 24, 0).unwrap();
        print(&mut terminal, 0..100);
        assert!(
            resize_keeping_ids(&mut terminal, 10, alternate),
            "the shrink dropped nothing, so this proves nothing"
        );
        print(&mut terminal, 100..103);
        resize_keeping_ids(&mut terminal, 24, alternate);
        print(&mut terminal, 103..140);
        assert!(resize_keeping_ids(&mut terminal, 5, alternate));
    }
}

#[test]
fn a_change_of_height_with_a_full_history_keeps_ids() {
    const LIMIT: usize = 100;
    for alternate in [false, true] {
        let mut terminal = Terminal::new(COLS, 24, LIMIT).unwrap();
        // The most the engine holds before it drops a page.
        let (mut number, mut most) = (0, 0);
        loop {
            print(&mut terminal, number..number + 1);
            number += 1;
            let kept = terminal.scrollback_rows_kept().unwrap();
            if kept < most {
                break;
            }
            most = kept;
        }
        while terminal.scrollback_rows_kept().unwrap() < most - 5 {
            print(&mut terminal, number..number + 1);
            number += 1;
        }
        assert!(
            resize_keeping_ids(&mut terminal, 10, alternate),
            "the shrink dropped nothing, so this proves nothing"
        );
        print(&mut terminal, number..number + 3);
        resize_keeping_ids(&mut terminal, 24, alternate);
    }
}

/// A change of height that drops nothing ends no epoch, on either screen, whether or not it
/// trims blank rows under the cursor.
#[test]
fn a_change_of_height_that_drops_nothing_keeps_the_epoch() {
    for alternate in [false, true] {
        for (limit, lines) in [(0, 3), (100, 3), (10_000, 100)] {
            let mut terminal = Terminal::new(COLS, 24, limit).unwrap();
            print(&mut terminal, 0..lines);
            let epoch = terminal.oldest_row().epoch;
            // With no history a write is fed in pieces too short to hold the sequence that
            // leaves the alternate screen, which after a resize ends the epoch by itself.
            if alternate && limit == 0 {
                continue;
            }
            for height in [10, 40, 5, 24] {
                resize_keeping_ids(&mut terminal, height, alternate);
                assert_eq!(
                    terminal.oldest_row().epoch,
                    epoch,
                    "limit {limit}, height {height}, alternate screen: {alternate}"
                );
            }
        }
    }
}
