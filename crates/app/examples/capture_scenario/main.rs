//! This task's own proof of R11's isolation mechanism against the *real* `AppWindow` -
//! `lib.rs`'s own public surface, not Step 2's `headless_smoke` solid-coloured square.
//! Task 06 extends this into the full scenario runner `just capture-scenario` drives
//! (a scenario's own program and timeline, the fixed-interval sampler, the bounded wait);
//! this file only proves the restructured `lib.rs` surface itself draws off screen at all.
//!
//! Opens an unshown (`show: false`, forced by `HeadlessAppContext::open_window` - never any
//! other way of opening a window) window, builds the real `AppWindow` through its own
//! `pub fn new`, with today's own defaults (`program: Vec::new()`, the login shell;
//! `clock: Rc::new(steg_app::clock::SystemClock)`, the wall clock) - never started for
//! real here: this example sets no `STEG_BINARY`, and an example binary's own directory
//! (`target/<profile>/examples/`) never holds the `steg` binary beside it, so
//! `AppWindow`'s own startup thread fails fast with `StartupError::NoBinary` and the
//! window settles into its existing "disconnected" placeholder - a fixed, non-personal
//! frame, never a real session, real socket or real home directory. Lets the executor run
//! once, captures the frame, and writes it to a file under `target/`.
//!
//! Run once, by hand, as `cargo run --example capture_scenario -p steg-app` - never a
//! `just` recipe (`headless_smoke.rs`'s own doc gives the same reason: nothing needs to
//! run it again until task 06 extends it into the real `just capture-scenario`).

use std::rc::Rc;
use std::sync::Arc;

use gpui::{AnyWindowHandle, HeadlessAppContext, prelude::*, px, size};
use steg_app::AppWindow;
use steg_app::clock::SystemClock;

fn main() {
    let platform = gpui_platform::current_platform(true);
    let text_system = platform.text_system();

    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );

    let window: AnyWindowHandle = cx
        .open_window(size(px(640.0), px(400.0)), |window, app| {
            app.new(|cx| AppWindow::new(window, cx, Vec::new(), Rc::new(SystemClock)))
        })
        .expect("opening an unshown headless window never touches the screen")
        .into();

    cx.run_until_parked();

    let image = cx
        .capture_screenshot(window)
        .expect("the headless renderer returns a frame for an unshown window");

    // Workspace-root-relative, regardless of the directory `cargo run` is invoked from -
    // `crates/app` is two levels under the workspace root this example's own
    // `CARGO_MANIFEST_DIR` resolves to.
    let workspace_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .expect("crates/app is two levels under the workspace root");
    let out_dir = workspace_root.join("target/examples/capture_scenario");
    std::fs::create_dir_all(&out_dir).expect("create the output directory");
    let out_path = out_dir.join("frame.png");
    image
        .save(&out_path)
        .expect("write the captured frame to a file");

    println!(
        "capture_scenario: wrote a {}x{} frame of the real AppWindow, off screen, to {}",
        image.width(),
        image.height(),
        out_path.display()
    );
}
