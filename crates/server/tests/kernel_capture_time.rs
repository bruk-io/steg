//! How long the text of a full scrollback takes with its wrapped lines joined and without
//! (`copy-a-wrapped-line-as-one-line` R7), and how long one update of a large screen takes,
//! which reads which of its rows wrap (R9). It prints and compares nothing, for the reason
//! `kernel_find_time.rs` gives.
//!
//! The list of wrapping rows is always read, so the update without it was timed by running
//! this with that read taken out; the numbers are on the pull request that added it.

use std::time::{Duration, Instant};

use steg_kernel::Terminal;
use steg_sdk::ScreenUpdate;

/// The best and the worst of nine.
fn time(mut read: impl FnMut() -> String) -> (Duration, Duration) {
    let mut times: Vec<Duration> = (0..9)
        .map(|_| {
            let start = Instant::now();
            let text = read();
            let took = start.elapsed();
            assert!(!text.is_empty());
            took
        })
        .collect();
    times.sort_unstable();
    (times[0], times[8])
}

#[test]
fn ten_thousand_rows_with_and_without_joining() {
    for cols in [80_u16, 1000] {
        // Short lines, then lines of three rows, which is where there is joining to do.
        for (kind, length) in [
            ("short lines", usize::from(cols) / 2),
            ("wrapped lines", usize::from(cols) * 3 - 1),
        ] {
            let mut terminal = Terminal::new(cols, 24, 10_000).unwrap();
            let line = "x".repeat(length);
            for _ in 0..10_000 {
                terminal.write(format!("{line}\r\n").as_bytes());
            }
            let kept = terminal.top_row().unwrap().offset - terminal.oldest_row().offset + 24;
            // What is timed is only worth reading if the rows are of the shape named.
            let first = terminal.joined_text().unwrap();
            // The second line: a prune can leave the first as the end of one.
            assert_eq!(first.lines().nth(1), Some(line.as_str()), "{kind}");
            let plain = time(|| terminal.text().unwrap());
            let joined = time(|| terminal.joined_text().unwrap());
            println!("{cols} columns, {kept} rows, {kind}: unjoined {plain:?}, joined {joined:?}");
        }
    }
}

/// The typing path: one character written, then the update that carries it.
#[test]
fn an_update_of_a_large_screen() {
    for (cols, rows) in [(80_u16, 24_u16), (300, 100), (1000, 300)] {
        for (kind, length) in [
            ("short lines", usize::from(cols) / 2),
            ("wrapped lines", usize::from(cols) * 3),
        ] {
            let mut terminal = Terminal::new(cols, rows, 100).unwrap();
            let line = "x".repeat(length);
            for _ in 0..rows {
                terminal.write(format!("\r\n{line}").as_bytes());
            }
            let wraps = terminal.screen().unwrap().wraps.len();
            let ScreenUpdate::Full { mut seq, .. } = terminal.changes_since(None).unwrap() else {
                panic!("the first is a whole screen");
            };
            // Each round is a hundred updates, so that one is long enough to time.
            let took = time(|| {
                for _ in 0..100 {
                    terminal.write(b"\ry");
                    let ScreenUpdate::Delta { seq: next, .. } =
                        terminal.changes_since(Some(seq)).unwrap()
                    else {
                        panic!("one row changed");
                    };
                    seq = next;
                }
                String::from("done")
            });
            println!(
                "{cols}x{rows}, {kind}, {wraps} wrapping: one update {:?} to {:?}",
                took.0 / 100,
                took.1 / 100
            );
        }
    }
}
