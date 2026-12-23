---
kind: task
step: 6
delivers: [R7, R9]
depends: [05-pane-focus-fill, 11-tab-reconciliation-and-focus-belief]
size: 3
---
# Task: A click focuses a pane and swallows the gesture

Task 01 merged as pull request 193; the function is `crate::layout::pane_rectangles`.

**Amended 2026-12-22, by the orchestrator standing in for the owner, from a pre-check task 11's
own builder ran before that task was built.** This task now follows task 11 (narrowed to
within-tab reconciliation) rather than coming before it, and gains the one piece of R1's own full
rule task 11 does not build: the unanswered-focus-request field itself, and clearing it on
reconciliation. Task 11's own reconciliation already takes `current_pane` fresh from `tab.show`
on every qualifying event, with no such field involved - this task adds the field as the
*exception* to that: for the span between this task's own focusing click and the server's reply
to the `pane.focus` it sent, "which pane is current" is read from this field instead, exactly
R1's own text. `current_pane_for_display` (task 05) reads `Attachment::current_pane` alone today
(`fn current_pane_for_display(attachment: &Attachment) -> steg_sdk::PaneId { attachment.
current_pane }`, confirmed by reading `origin/task/a-window-to-work-in/05-pane-focus-fill:
crates/app/src/window.rs` directly - not a `TabTree`, which nothing in this file keeps; task 11's
own reconciliation is what keeps `current_pane` itself fresh). This task upgrades that same
function's input and body in place, per its own doc comment ("the one place to change, not a
second helper to add beside it"): read the unanswered-request field when it is `Some`, `Attachment
::current_pane` otherwise - never a second "which pane is current" source.

## What to build

Plan step 6, the click half (R7; task 07 is the wheel half, R9, sharing the function this task builds).

Add `pane_at_point(point: gpui::Point<gpui::Pixels>, rects: &[(steg_sdk::PaneId, gpui::Bounds<gpui::Pixels>)]) -> Option<steg_sdk::PaneId>` in `crates/app/src/mouse.rs` (or `layout.rs`, wherever reads most naturally alongside `pane_rectangles`) - a pure hit-test returning the pane whose rectangle contains the point, or `None` for the gap or the window's own padding.

In `crates/app/src/window.rs`'s `on_mouse_down`: call `pane_at_point` against task 03's current rectangles. On a hit that is *not* the already-focused pane: send `pane.focus` for that `PaneId`, and in the same handler set a new `AppWindow` field - the "unanswered focus request," `Option<steg_sdk::PaneId>` - to that pane, before the request's reply can possibly arrive. Upgrade `current_pane_for_display` (task 05) in place, per the "Amended" paragraph above: read the unanswered-request field when it is `Some`, `Attachment::current_pane` otherwise - do not add a second function. A hit on the already-focused pane sends no new request (the server already agrees) and is forwarded as an ordinary click (mouse-report or scroll-start handling, `a-terminal-to-use-every-day`'s R5/R6, already built) - a hit that *does* change focus is swallowed, delivered to neither a mouse-reporting program nor a selection. The hit-test's own `Focus` outcome and an ordinary `MouseEvent` outcome must be two distinct results of one call, never both for one mouse-down.

Clear the unanswered-focus-request field in two places, both now this task's own, since task 11
already exists by the time this task is built: its own `pane.focus` reply arriving, and task 11's
own reconciliation running for any other reason at all - the full form of the spec's own R1 rule.
A reconciliation that runs while a request is still outstanding must not read `current_pane` from
the fresh `TabRecord` in its place; it must clear the field and let the *next* read of
`current_pane_for_display` fall through to the fresh value, the same way the field's own reply
already does. The field never outlives the one gap it exists to close.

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
- A window-less test asserts the unanswered-focus-request field is cleared the instant its own
  `pane.focus` reply arrives, and a second asserts it is cleared the instant task 11's own
  reconciliation runs for any other reason - so it never survives past the one gap it exists to
  close.
- A capture-scenario clicking a second, unfocused, mouse-reporting pane asserts no report bytes reach it for that click, and the still described above is posted.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`), posted on the pull request.
