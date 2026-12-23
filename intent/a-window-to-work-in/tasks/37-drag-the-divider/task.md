---
kind: task
step: 17
delivers: [R21]
depends: [15-capture-arbitrary-point]
size: 5
---
# Task: Drag the divider between two panes to resize them

## What to build

One thing a person can do: drag the gap between two panes to resize them. Plan Step 17 has the artifact's words for how the handle looks at rest, under the pointer and held.

**Before any code:** check this text against `main` and the design artifact, and say on the pull request what either has made wrong. Work in small commits that each compile.

- `ratio_from_drag(start, delta_px, total_px)` is pure and clamps as `Tree::resize_pane` does.
- Find which split a point in a gap belongs to from the same layout walk that gives the rectangles, so nested splits resize the right pair.
- **The server half is part of this task.** Plan Step 17 and the spec's R21 say the request already works. It does not: on `main`, `crates/server/src/dispatch/pane.rs` answers `pane.resize` with "not implemented yet", because `Tree::resize_pane` takes a ratio and the request a direction and a number of cells, and a tab's size can be unknown. Build that first, as its own commits, so `steg pane resize` works from the command line too. Say on the pull request how a drag's ratio becomes the request, and what happens when the size is unknown.
- No event tells a window that a layout changed: `crates/sdk/src/tree_event.rs` has none for it. Without one, a resize from the command line or another window is not seen. Decide how this window learns of it, and stop and ask the orchestrator if that means a new event, since that changes the public API.
- Decide between sending while dragging and sending at release, and say why. A double-click on the handle makes the two sides equal.
- A press in the gap must not focus a pane, start a selection or reach a program.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `steg pane resize` works against a real server, in each direction and at the floor, and a window showing the tab redraws when it is used.
- A unit test of `ratio_from_drag`, including the floor, that fails with the clamp removed; one that a point in a nested layout's gap finds the right split.
- A capture-scenario presses, moves and releases on the handle, with a `tab.show` readback before and after, and stills at rest and held.
- The pull request carries the stills named above.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try.
