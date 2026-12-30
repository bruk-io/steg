//! How long the text of a full scrollback takes with its wrapped lines joined and without
//! (`copy-a-wrapped-line-as-one-line` R7). It prints and compares nothing, for the reason
//! `kernel_find_time.rs` gives.

use std::time::{Duration, Instant};

use steg_kernel::Terminal;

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
            assert_eq!(first.lines().next(), Some(line.as_str()), "{kind}");
            let plain = time(|| terminal.text().unwrap());
            let joined = time(|| terminal.joined_text().unwrap());
            println!("{cols} columns, {kept} rows, {kind}: unjoined {plain:?}, joined {joined:?}");
        }
    }
}
