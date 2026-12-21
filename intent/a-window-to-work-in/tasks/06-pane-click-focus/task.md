---
kind: task
step: 6
delivers: [R7, R9]
depends: [05-pane-focus-fill]
size: 3
---
# Task: A click focuses a pane and swallows the gesture

Task 01 merged as pull request 193; the function is `crate::layout::pane_rectangles`.

## What to build

Plan step 6, the click half (R7; task 07 is the wheel half, R9, sharing the function this task builds).

Add `pane_at_point(point: gpui::Point<gpui::Pixels>, rects: &[(steg_sdk::PaneId, gpui::Bounds<gpui::Pixels>)]) -> Option<steg_sdk::PaneId>` in `crates/app/src/mouse.rs` (or `layout.rs`, wherever reads most naturally alongside `pane_rectangles`) - a pure hit-test returning the pane whose rectangle contains the point, or `None` for the gap or the window's own padding.

In `crates/app/src/window.rs`'s `on_mouse_down`: call `pane_at_point` against task 03's current rectangles. On a hit that is *not* the already-focused pane: send `pane.focus` for that `PaneId`, and in the same handler set a new `AppWindow` field - the "unanswered focus request," `Option<steg_sdk::PaneId>` - to that pane, before the request's reply can possibly arrive. Upgrade `current_pane_for_display` (task 05) in place: read the unanswered-request field when it is `Some`, the `TabTree` otherwise - do not add a second function. A hit on the already-focused pane sends no new request (the server already agrees) and is forwarded as an ordinary click (mouse-report or scroll-start handling, `a-terminal-to-use-every-day`'s R5/R6, already built) - a hit that *does* change focus is swallowed, delivered to neither a mouse-reporting program nor a selection. The hit-test's own `Focus` outcome and an ordinary `MouseEvent` outcome must be two distinct results of one call, never both for one mouse-down.

Checked directly against the artifact for whether the artifact says anything about a focusing click's own double duty: it does not (`project/Organisms.dc.html`'s Pane story; `project/Storyboards.dc.html`'s "Splitting a pane" flow - re-check before building, in case either has changed since the spec was written). This is the spec's own R7, decided by the orchestrator standing in for the owner: swallow it.

## Design artifact

See above - the artifact is silent on this specific point; cite that silence on the pull request rather than a passage, per the spec's own C-click.

**This pull request carries an image**: a still showing the focus mark (task 05's fill) moved to a second, clicked pane.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `pane_at_point` exists, pure, with a unit test over a small set of rectangles including the gap and the window's own padding (returns `None`).
- A unit test asserts a click's own `Focus` outcome never also produces mouse-report bytes for the clicked pane, even when that pane has mouse reporting on. Negative control: remove the `Focus`/`MouseEvent` distinction and confirm the clicked pane's own mouse-report bytes now appear for the focusing click.
- A capture-scenario clicking a second, unfocused, mouse-reporting pane asserts no report bytes reach it for that click, and the still described above is posted.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`), posted on the pull request.
