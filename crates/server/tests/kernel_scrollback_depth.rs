//! What 50,000 lines of history costs to read and to hold (`keep-more-scrollback` R12, R13
//! and C2). It prints and compares nothing, for the reason `kernel_find_time.rs` gives; `just
//! test-scrollback-depth` runs it.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see routing.rs's own comment"
)]

use std::fmt::Write as _;
use std::process::Command;
use std::time::{Duration, Instant};

use steg_kernel::Terminal;
use steg_sdk::{FindPosition, Found, RowId};

const HISTORY: u64 = 50_000;
const SCREEN: u16 = 24;

/// The best and the worst of nine.
fn time<T>(mut read: impl FnMut() -> T) -> (Duration, Duration) {
    let mut times: Vec<Duration> = (0..9)
        .map(|_| {
            let start = Instant::now();
            let answer = read();
            let took = start.elapsed();
            drop(answer);
            took
        })
        .collect();
    times.sort_unstable();
    (times[0], times[8])
}

/// A terminal with a limit of [`HISTORY`] lines, holding the most history it will: the limit and
/// the page over it that the kernel gives the engine. Each line is what `line` makes of its number.
fn full(cols: u16, line: impl Fn(u64) -> String) -> Terminal {
    let mut terminal = Terminal::new(cols, SCREEN, usize::try_from(HISTORY).unwrap()).unwrap();
    // The last line's newline leaves one row of the screen blank.
    let page = 400 * 1024 / (8 * (u64::from(cols) + 1));
    for i in 0..HISTORY + page + u64::from(SCREEN) - 1 {
        terminal.write(format!("{}\r\n", line(i)).as_bytes());
    }
    assert_eq!(history(&terminal), HISTORY + page);
    println!("{cols} columns, history held: {} lines", history(&terminal));
    terminal
}

fn history(terminal: &Terminal) -> u64 {
    terminal.top_row().unwrap().offset - terminal.oldest_row().offset
}

fn plain(cols: u16, i: u64) -> String {
    format!("{i:06} ").repeat(usize::from(cols) / 7)
}

/// The text of [`plain`], each word in another colour than the one before it.
fn coloured(cols: u16, i: u64) -> String {
    let mut line = String::new();
    for word in 0..u64::from(cols) / 7 {
        let colour = (i + word) % 255 + 1;
        write!(line, "\x1b[38;5;{colour}m{i:06}\x1b[0m ").unwrap();
    }
    line
}

/// This process's resident memory, in bytes.
fn resident() -> u64 {
    let out = Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    let kib: u64 = String::from_utf8(out.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    kib * 1024
}

fn megabytes(before: u64, after: u64) -> f64 {
    let bytes = u32::try_from(after.saturating_sub(before)).unwrap();
    f64::from(bytes) / 1e6
}

fn reads(kind: &str, terminal: &Terminal) {
    let cols = terminal.cols().unwrap();
    let oldest = terminal.oldest_row();
    let newest = RowId {
        offset: terminal.top_row().unwrap().offset - 100,
        ..oldest
    };
    for (end, first) in [("oldest", oldest), ("newest", newest)] {
        let took = time(|| {
            let page = terminal.page(first, 100).unwrap();
            assert_eq!(page.rows.len(), 100);
            page
        });
        println!("{kind}, page of 100 rows, {end} end: {took:?}");
    }

    // Exactly one part's cells from the oldest row.
    let mut old_end = oldest;
    old_end.offset += 65_536 / u64::from(cols);
    let old_end = Some(FindPosition {
        row: old_end,
        column: 0,
    });
    for (what, text) in [("not there", "fox"), ("nearly there", "00000x")] {
        for (end, before) in [("oldest", old_end), ("newest", None)] {
            let took = time(|| {
                let found = terminal.find(text, before).unwrap();
                assert!(matches!(found, Found::Matches { .. }), "{found:?}");
                found
            });
            println!("{kind}, one find part, {what}, {end} end: {took:?}");
        }
    }
}

// One test, not several: tests run side by side would disturb each other's times and memory.
#[test]
#[ignore = "a measurement, not a check; `just test-scrollback-depth` runs it in release"]
fn fifty_thousand_lines_of_history() {
    println!("Times are (best, worst) of nine.");

    // The memory first, and both panes kept, so that neither fills what something freed.
    let before = resident();
    let plain_pane = full(120, |i| plain(120, i));
    let between = resident();
    let coloured_pane = full(120, |i| coloured(120, i));
    let after = resident();
    println!(
        "memory of one full pane, 120 columns, a limit of {HISTORY}: plain {:.1} MB, \
         coloured {:.1} MB",
        megabytes(before, between),
        megabytes(between, after),
    );

    reads("120 columns, plain", &plain_pane);
    reads("120 columns, coloured", &coloured_pane);

    let terminal = full(80, |i| format!("{i:06} {}", "x".repeat(73)));
    let mut bytes = 0;
    let took = time(|| {
        let text = terminal.text().unwrap();
        assert!(text.lines().count() >= usize::try_from(HISTORY).unwrap());
        bytes = text.len();
        text
    });
    println!(
        "80 columns, text of the whole history ({bytes} bytes; CAPTURE_TIMEOUT is 5 s): {took:?}"
    );
}
