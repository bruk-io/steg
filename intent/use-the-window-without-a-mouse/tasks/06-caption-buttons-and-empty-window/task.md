---
kind: task
step: 5
delivers: [R3]
depends: [05-return-and-space-use-a-control]
size: 3
---
# Task: Caption buttons and the empty window from the keyboard

## What to build

Step 5 of the plan (spec R2, R3, R6): the current pane's caption buttons and the empty window's "New session" join the controls built in tasks 04 and 05 (`crates/app/src/controls.rs`).

- `crates/ui/src/molecules/pane_caption.rs`: a `pub fn shown_controls(width)`, saying which buttons are drawn at that width.
- `crates/app/src/caption.rs` and `window.rs`: put the current pane's drawn buttons in `Drawn` and in the order, left to right, after the bar. A caption button's `Control` is named by its pane, so when the current pane changes or the pane goes, from any client, focus goes to the shown tab, never to the button that took its place. Use goes through `click_in_caption` by task 05's rule; a muted button does nothing and keeps focus.
- `crates/app/src/empty.rs` and `crates/ui/src/atoms/button.rs`: "New session" of the empty window is `Control::NewSession` there and follows the bar.
- Each draws task 03's ring when focused.

## Done when

- Tests cover the order with caption buttons, one not drawn for lack of room being skipped, each button's request by Return, and a change of current pane or a pane closed by another client moving focus to the shown tab.
- "New session" of the empty window is reached after the bar and makes a session with Return.
- A person records on the pull request that holding Return on "Split right" and on "Close pane" does one thing each.
- The pull request has a picture of the ring on a caption button and on the empty window's button.
- `just check` passes.
