//! What a program is told when it asks its terminal something (doc-9 R14), with a real program on
//! a real pseudo-terminal: it asks, reads its own standard input, and prints what it read.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see routing.rs's own comment"
)]

use std::ffi::OsString;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use steg_sdk::{PaneId, Screen};
use steg_server::{LaunchSpec, PaneEvent, PaneHandle, RealLauncher};

/// Longer than any of these programs takes, so a broken one fails and does not hang.
const BOUND: Duration = Duration::from_secs(20);

/// Prints the next thing to arrive on standard input, or nothing after three seconds.
const PRINT_REPLY: &str = "dd bs=256 count=1 2>/dev/null | od -An -c | tr -d ' \\n'";

fn start(script: &str) -> (PaneHandle, mpsc::Receiver<PaneEvent>) {
    let (events_tx, events_rx) = mpsc::channel();
    let spec = LaunchSpec {
        argv: ["sh", "-c", script].map(str::to_string).to_vec(),
        cwd: std::env::temp_dir().to_str().unwrap().to_string(),
        env: vec![(
            OsString::from("PATH"),
            std::env::var_os("PATH").unwrap_or_default(),
        )],
        size: (80, 24),
    };
    let handle = steg_server::start(
        spec,
        PaneId::from_raw(1),
        Arc::new(RealLauncher::default()),
        events_tx,
        Duration::from_millis(1),
        steg_sdk::DEFAULT_SCROLLBACK_LINES,
    )
    .unwrap();
    (handle, events_rx)
}

fn screen_text(screen: &Screen) -> String {
    screen
        .rows
        .iter()
        .map(|row| row.iter().map(|run| run.text.as_str()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

/// What a program that prints `query` then reads is sent, as `od -c` shows it.
fn reply_to(query: &str) -> String {
    let (handle, events) = start(&format!(
        "stty raw -echo min 0 time 30; printf '{query}'; {PRINT_REPLY}"
    ));
    let ended = events.recv_timeout(BOUND).expect("the program should end");
    assert!(matches!(ended, PaneEvent::Exited { .. }), "{ended:?}");
    let text = screen_text(&handle.snapshot().unwrap());
    handle.shutdown();
    text.trim().to_string()
}

#[test]
fn a_program_that_asks_where_the_cursor_is_is_told() {
    assert_eq!(reply_to("\\033[3;5H\\033[6n"), "033[3;5R");
}

#[test]
fn a_program_that_asks_what_the_terminal_is_is_told() {
    assert_eq!(reply_to("\\033[c"), "033[?62;22c");
}

#[test]
fn a_program_that_asks_the_size_before_any_resize_is_told() {
    assert_eq!(reply_to("\\033[18t"), "033[8;24;80t");
}

#[test]
fn a_program_that_asks_for_size_reports_gets_one_for_each_resize() {
    let (handle, events) = start(&format!(
        "stty raw -echo min 0 time 100; printf '\\033[?2048h'; dd bs=256 count=1 \
         >/dev/null 2>&1; printf '\\033]133;C\\007'; {PRINT_REPLY}"
    ));
    // The program has read the report that turning them on sends.
    let ready = events.recv_timeout(BOUND).expect("the program should run");
    assert!(
        matches!(ready, PaneEvent::CommandOutputStarted { .. }),
        "{ready:?}"
    );

    handle.resize(100, 30).unwrap();

    let ended = events.recv_timeout(BOUND).expect("the program should end");
    assert!(matches!(ended, PaneEvent::Exited { .. }), "{ended:?}");
    let text = screen_text(&handle.snapshot().unwrap());
    handle.shutdown();
    assert_eq!(text.trim(), "033[48;30;100;0;0t");
}

/// The pseudo-terminal holds only so much that its program has not read. A pane that waited there
/// for room would stop drawing, and would not answer its window.
#[test]
fn a_program_that_asks_without_end_and_never_reads_does_not_stop_its_pane() {
    let (handle, _events) = start(
        "stty raw -echo; awk 'BEGIN { for (i = 0; i < 20000; i++) printf \"\\033[6n\" }'; \
         printf 'still drawing'; exec sleep 30",
    );
    let (seen_tx, seen_rx) = mpsc::channel();
    // On a thread of its own, since a pane that has stopped never answers. The program dies with
    // its pseudo-terminal when this test's process ends, or by itself.
    std::thread::spawn(move || {
        while let Ok(screen) = handle.snapshot() {
            if screen_text(&screen).contains("still drawing") {
                let _ = seen_tx.send(());
                handle.shutdown();
                return;
            }
            std::thread::yield_now();
        }
    });
    seen_rx
        .recv_timeout(BOUND)
        .expect("the pane stopped at its program's unread replies");
}

#[test]
fn a_program_that_asks_about_marked_frames_is_told_and_about_other_modes_is_not() {
    assert_eq!(reply_to("\\033[?2026$p"), "033[?2026;2$y");
    assert_eq!(reply_to("\\033[?2004$p"), "");
}

#[test]
fn a_program_that_asks_about_focus_reporting_is_told() {
    assert_eq!(reply_to("\\033[?1004$p"), "033[?1004;2$y");
}

#[test]
fn a_program_that_asks_for_colours_before_any_window_has_said_is_told_nothing() {
    assert_eq!(reply_to("\\033]10;?\\007\\033]11;?\\007"), "");
}
