//! How long one part of `Terminal::find` takes at each end of a full scrollback
//! (`a-window-to-work-in` R43). It prints and compares nothing, since a busy machine makes any
//! bound wrong; here and not in the kernel for the reason `kernel_write_throughput.rs` gives.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see routing.rs's own comment"
)]

use std::time::{Duration, Instant};

use steg_kernel::Terminal;
use steg_sdk::{FindPosition, Found};

/// The best and the worst of nine.
fn time(terminal: &Terminal, text: &str, before: Option<FindPosition>) -> (Duration, Duration) {
    let mut times: Vec<Duration> = (0..9)
        .map(|_| {
            let start = Instant::now();
            let found = terminal.find(text, before).unwrap();
            let took = start.elapsed();
            assert!(matches!(found, Found::Matches { .. }), "{found:?}");
            took
        })
        .collect();
    times.sort_unstable();
    (times[0], times[8])
}

#[test]
fn a_part_at_each_end_of_ten_thousand_rows() {
    for cols in [80_u16, 1000] {
        let mut terminal = Terminal::new(cols, 24, 10_000).unwrap();
        for i in 0..10_000 {
            let line = format!("{i:06} ").repeat(usize::from(cols) / 7);
            terminal.write(format!("{line}\r\n").as_bytes());
        }
        let oldest = terminal.oldest_row();
        // Exactly one part's cells from the oldest row.
        let mut old_end = oldest;
        old_end.offset += 65_536 / u64::from(cols);
        let old_end = Some(FindPosition {
            row: old_end,
            column: 0,
        });
        let kept = terminal.top_row().unwrap().offset - oldest.offset + 24;
        for (kind, text) in [("not there", "fox"), ("nearly there", "00000x")] {
            let newest = time(&terminal, text, None);
            let oldest = time(&terminal, text, old_end);
            println!(
                "{cols} columns, {kept} rows, {kind}: newest end {newest:?}, oldest end {oldest:?}"
            );
        }
    }
}
