//! A one-off proof of R11's own isolation mechanism: `gpui_platform`'s `test-support`
//! feature (the off-screen drawing the capture tool needs) reaches `steg-app` only through
//! this crate's `[dev-dependencies]` edge and this `[[example]]` target, never
//! `[dependencies]` or `[build-dependencies]` - the edge the shipped binary shares.
//!
//! Opens an unshown (`show: false`) window through `gpui_platform`'s headless app context,
//! paints a solid-coloured square, reads the pixels back with `capture_screenshot`, and
//! asserts them against the known colour. That is its only job: proving this one
//! dependency-kind isolation works at all, before a larger harness relies on the same
//! mechanism. It never opens a visible window, injects keyboard or mouse input, or
//! touches the screen or clipboard (`.claude/rules/app.md`).
//!
//! Run once, by hand, as `cargo run --example headless_smoke -p steg-app` - never a `just`
//! recipe, since nothing needs to run it again: `just check`'s own `lint` step already
//! compiles it on every run, and `just check-shipped-features` is the standing, repeated
//! proof of the mechanism this demonstrates here once.

use std::sync::Arc;

use gpui::{AnyWindowHandle, HeadlessAppContext, Window, div, prelude::*, px, rgb, size};

/// The colour this example paints and then reads back. `0x33_66_99` has no special
/// meaning - any colour would do, as long as capture and paint agree on it.
const PAINTED: u32 = 0x33_66_99;

struct Swatch;

impl Render for Swatch {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().bg(rgb(PAINTED))
    }
}

fn main() {
    let platform = gpui_platform::current_platform(true);
    let text_system = platform.text_system();

    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );

    let window: AnyWindowHandle = cx
        .open_window(size(px(32.0), px(32.0)), |_window, app| {
            app.new(|_cx| Swatch)
        })
        .expect("opening an unshown headless window never touches the screen")
        .into();

    cx.run_until_parked();

    let image = cx
        .capture_screenshot(window)
        .expect("the headless renderer returns a frame for an unshown window");

    let (width, height) = (image.width(), image.height());
    let pixel = image.get_pixel(width / 2, height / 2);
    let [red, green, blue, _alpha] = pixel.0;

    assert_eq!(
        (red, green, blue),
        (0x33, 0x66, 0x99),
        "the pixel captured off-screen must match the colour painted off-screen; \
         R11's isolation mechanism is unproven if it doesn't"
    );

    println!(
        "headless_smoke: captured {:#04x}{:02x}{:02x} at a {width}x{height} window's centre - \
         R11's isolation mechanism works",
        red, green, blue
    );
}
