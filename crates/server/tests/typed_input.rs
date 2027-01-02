//! Typing into a program that is not reading (doc-9 R14), with a real program on a real
//! pseudo-terminal.

#![expect(
    clippy::unwrap_used,
    reason = "this whole file is a test; see routing.rs's own comment"
)]

use std::ffi::OsString;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use steg_sdk::PaneId;
use steg_server::{LaunchSpec, PaneEvent, PaneHandle, RealLauncher};

#[path = "support/mod.rs"]
mod support;
use support::{ScopedTempDir, run_bounded};

/// Longer than the program takes, so a broken pane fails and does not hang.
const BOUND: Duration = Duration::from_secs(20);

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

fn screen_text(handle: &PaneHandle) -> String {
    let screen = handle.snapshot().unwrap();
    screen
        .rows
        .iter()
        .map(|row| row.iter().map(|run| run.text.as_str()).collect::<String>())
        .collect()
}

fn wait_for(handle: &PaneHandle, seen: impl Fn(&str) -> bool) {
    while !seen(&screen_text(handle)) {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The program fills its own input with replies it does not read, so that the next key has
/// nowhere to go. It draws a dot at a time until it is told to read.
#[test]
fn typing_into_a_program_that_is_not_reading_does_not_stop_its_pane_and_is_read_later_in_order() {
    let dir = ScopedTempDir::new();
    let read_now = dir.path("read-now");
    let (handle, events) = start(&format!(
        "stty raw -echo; awk 'BEGIN {{ for (i = 0; i < 20000; i++) printf \"\\033[6n\" }}'; \
         printf 'asked'; until [ -e '{}' ]; do printf .; sleep 0.05; done; \
         stty min 0 time 10; printf '\\r\\n'; tail -c 19",
        read_now.display()
    ));

    run_bounded(
        "the pane to go on drawing, and its program to read what was typed",
        BOUND,
        move || {
            wait_for(&handle, |text| text.contains("asked"));

            handle.send_input(b"typed one, ".to_vec()).unwrap();
            handle.send_input(b"then two".to_vec()).unwrap();

            let dots = |text: &str| text.matches('.').count();
            let drawn = dots(&screen_text(&handle));
            wait_for(&handle, |text| dots(text) > drawn);

            std::fs::write(&read_now, "").unwrap();
            let ended = events.recv().unwrap();
            assert!(matches!(ended, PaneEvent::Exited { .. }), "{ended:?}");
            let text = screen_text(&handle);
            assert!(text.contains("typed one, then two"), "{text:?}");
            handle.shutdown();
        },
    );
}
