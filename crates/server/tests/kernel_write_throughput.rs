//! Throughput measurement for `Terminal::write`
//! ("a-terminal-to-use-every-day/16-exact-prune-accounting"), run from
//! `crates/server`'s own tests because the kernel may not read the clock
//! itself (`crates/kernel/clippy.toml`'s `disallowed-methods`, doc-16 R110).
//!
//! Not a pass/fail gate in this file: the task's own 10% regression budget
//! is checked by hand, by running this at two different points in the
//! branch's history (`origin/main`'s own `Terminal::write`, and this task's
//! own final commit) and comparing the printed numbers, reported on the
//! task's own pull request against doc-9 R19. `cargo test --release
//! --test kernel_write_throughput -- --nocapture` prints five repetitions
//! of each of the four measurements; the budget is judged against the
//! minimum of each five, with the spread reported alongside it since other
//! builds can run on the same machine while this measures.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see routing.rs's own comment"
)]

use std::time::Instant;

use steg_kernel::Terminal;

/// A 10 MB buffer of numbered lines (the task's own example is 50 MB; this
/// is smaller so the measurement stays quick without losing the ability to
/// discriminate a real regression - still two orders of magnitude larger
/// than any single pty read `crates/server/src/pane.rs`'s own
/// `spawn_relay` ever forwards in one piece).
fn ten_megabytes_of_numbered_lines() -> Vec<u8> {
    let mut buffer = Vec::with_capacity(11 * 1024 * 1024);
    let mut i: u64 = 0;
    while buffer.len() < 10 * 1024 * 1024 {
        buffer.extend_from_slice(
            format!("line{i:010}, eighty column width filler text goes here for realism\r\n")
                .as_bytes(),
        );
        i += 1;
    }
    buffer
}

/// Builds a pane and warms it up to the given scrollback depth (in
/// kept rows, roughly - `warmup_lines` one-at-a-time writes, each adding
/// exactly one row), then times exactly one `Terminal::write` call with
/// `buffer`.
fn measure_one_write(cols: u16, rows: u16, scrollback_lines: usize, warmup_lines: u64) -> u128 {
    let mut term = Terminal::new(cols, rows, scrollback_lines).unwrap();
    for i in 0..warmup_lines {
        term.write(format!("warmup{i:010}\r\n").as_bytes());
    }

    let buffer = ten_megabytes_of_numbered_lines();
    let start = Instant::now();
    term.write(&buffer);
    start.elapsed().as_micros()
}

/// Five repetitions of one configuration, printed as a single line: the
/// task's own "take each measurement several times and report the spread"
/// instruction, since other builds can be running on this machine at the
/// same time as this one.
fn measure_five_times(
    label: &str,
    cols: u16,
    rows: u16,
    scrollback_lines: usize,
    warmup_lines: u64,
) {
    let mut micros: Vec<u128> = (0..5)
        .map(|_| measure_one_write(cols, rows, scrollback_lines, warmup_lines))
        .collect();
    micros.sort_unstable();
    println!(
        "{label}: {micros:?} microseconds (min {}, max {})",
        micros[0],
        micros[micros.len() - 1]
    );
}

#[test]
fn throughput_below_cap() {
    // Scrollback configured at 10,000 lines (doc-9 R15's own real
    // default); warmed up to only a few hundred lines, well under it -
    // no pruning happens for this pane at all.
    measure_five_times("below cap", 80, 24, 10_000, 500);
}

#[test]
fn throughput_at_cap() {
    // Same configuration, warmed up well past the cap (confirmed by this
    // task's own kernel tests to reach real pruning equilibrium around
    // 9,434-10,024 kept rows at this line length) - every further line
    // the 10 MB buffer adds prunes real scrollback.
    measure_five_times("at cap", 80, 24, 10_000, 20_000);
}

/// ~10 MB of ordinary alternate-screen redraw: cursor hidden once per
/// whole-screen redraw, 24 lines each addressed to their own row and
/// written, cursor shown again once at the end - the shape a full-screen
/// program such as htop, vim or less actually produces (hiding the
/// cursor once per redraw batch, not once per line, which no real
/// program does since it would cost it a round trip's worth of terminal
/// state for nothing), repeated, never leaving the alternate screen.
/// Pull request 135's own round-2 review scenario: this is exactly the
/// content a resize made while such a program is up, then "carrying on"
/// (the ordinary outcome, not an edge case), feeds through `Terminal::
/// write` for as long as the program keeps running.
fn ten_megabytes_of_alternate_screen_redraw() -> Vec<u8> {
    let mut buffer = Vec::with_capacity(11 * 1024 * 1024);
    while buffer.len() < 10 * 1024 * 1024 {
        buffer.extend_from_slice(b"\x1b[?25l");
        for row in 1..=24u16 {
            buffer.extend_from_slice(format!("\x1b[{row};1H").as_bytes());
            buffer.extend_from_slice(
                b"eighty column width filler text goes here for realism, a bit more",
            );
        }
        buffer.extend_from_slice(b"\x1b[?25h");
    }
    buffer
}

/// Builds a pane, writes one real line so a genuine anchor exists before
/// any excursion, enters the alternate screen, optionally issues a
/// no-op resize while on it (leaving the anchor *owed* - `Terminal::
/// prune_anchor`'s own doc), then times feeding the whole redraw buffer
/// through exactly one `Terminal::write` call.
fn measure_one_redraw(resize_first: bool) -> u128 {
    let mut term = Terminal::new(80, 24, 10_000).unwrap();
    term.write(b"before the excursion\r\n");
    term.write(b"\x1b[?1049h"); // enter the alternate screen
    if resize_first {
        term.resize(80, 24).unwrap(); // a no-op resize while on it: owed
    }

    let redraw = ten_megabytes_of_alternate_screen_redraw();
    let start = Instant::now();
    term.write(&redraw);
    start.elapsed().as_micros()
}

fn measure_five_redraws(label: &str, resize_first: bool) {
    let mut micros: Vec<u128> = (0..5).map(|_| measure_one_redraw(resize_first)).collect();
    micros.sort_unstable();
    println!(
        "{label}: {micros:?} microseconds (min {}, max {})",
        micros[0],
        micros[micros.len() - 1]
    );
}

#[test]
fn throughput_alternate_screen_redraw_with_an_owed_anchor() {
    // A no-op resize while a full-screen program is up, then the program
    // keeps running (redrawing, never leaving) - pull request 135's own
    // round-2 review scenario.
    measure_five_redraws("alternate-screen redraw, owed anchor (resized first)", true);
}

#[test]
fn throughput_alternate_screen_redraw_with_no_resize() {
    // The same redraw, nothing owed - the control this scenario is
    // measured against.
    measure_five_redraws("alternate-screen redraw, no resize", false);
}

/// The same two scenarios as the pair above, but in one test so the two
/// arms alternate (owed, control, owed, control, ...) rather than each
/// arm running as five back-to-back repetitions of its own - removing
/// any one-sided advantage from running first (a cold cache, the CPU
/// still ramping up) that `cargo test`'s own test-to-test ordering could
/// otherwise give consistently to whichever of the two happens to run
/// first.
#[test]
fn throughput_alternate_screen_redraw_owed_vs_control_interleaved() {
    let mut owed = Vec::with_capacity(5);
    let mut control = Vec::with_capacity(5);
    for _ in 0..5 {
        owed.push(measure_one_redraw(true));
        control.push(measure_one_redraw(false));
    }
    owed.sort_unstable();
    control.sort_unstable();
    println!(
        "alternate-screen redraw, owed anchor, interleaved: {owed:?} microseconds (min {}, max {})",
        owed[0],
        owed[owed.len() - 1]
    );
    println!(
        "alternate-screen redraw, no resize, interleaved: {control:?} microseconds (min {}, max {})",
        control[0],
        control[control.len() - 1]
    );
}
