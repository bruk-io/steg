---
kind: task
step: 2
delivers: []
size: 2
---
# Task: Each window acts on its own macOS window

## What to build

Step 2 of `intent/open-more-than-one-window/plan.md`. It delivers no requirement by itself: it is groundwork for R8, which the plan's step 4 delivers. It changes no behaviour with one window.

`smallest_window::our_window` (`crates/app/src/smallest_window.rs`) and `traffic_lights::measured_position` (`crates/app/src/traffic_lights.rs`) take the first macOS window that has a close button. With two windows that can be the wrong one.

- Both take the GPUI `Window` instead, which `crates/app/src/window.rs` passes as its own, and reach its `NSWindow` through `raw_window_handle::HasWindowHandle` (the `NSView`, then its window).
- Add `raw-window-handle` 0.6, already in `Cargo.lock` through gpui, to `crates/app/Cargo.toml` and to `[steg-app]` in `boundaries.toml` with the reason.
- `smallest_window::Limit` keeps what reads the screen and what tells macOS as functions of the window, so tests can record which window each was called with: GPUI's test window has no handle.

## Done when

- Neither `smallest_window.rs` nor `traffic_lights.rs` picks a macOS window by searching for a close button; both act on the window passed to them.
- Unit tests record which window each call was made for, with two windows.
- With one window, the smallest size and the traffic lights behave as before.
- `raw-window-handle` is listed in `boundaries.toml` with its reason.
- `just check` passes.
