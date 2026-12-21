---
kind: task
step: 19
delivers: [R21]
depends: [11-tab-reconciliation-and-focus-belief, 15-capture-arbitrary-point]
size: 3
---
# Task: Dragging a split handle resizes the two panes it separates

## What to build

Plan step 19. **Re-read `crates/app/src/window.rs` against `main` before starting.**

A pure function, `ratio_from_drag(start: steg_sdk::Ratio, delta_px: f32, total_px: f32) -> steg_sdk::Ratio`, computes the new ratio from a drag's own pixel delta against the split's total extent, clamped the same way `Tree::resize_pane` (already built) clamps at R100's floor. Sent as a `pane.resize` request (decide at build time whether once at drag-end or continuously, mirroring the server's own clamped ratio back - not fixed here). The request itself does not redraw the two panes at their new sizes: the depended-on piece of task 11 this task actually needs is its *reconciliation* - today's six-event list does not name `pane.resize`'s own effect explicitly, so confirm at build time whether a resize needs its own new handling arm in task 11's reconciliation or is already covered, and say which on this task's own pull request.

## Design artifact

Read directly: `project/Molecules.dc.html`, "Split handle" - drawn 6px wide at rest, identical to the plain inter-pane gap (`background: transparent`); on hover or keyboard focus, a short neutral "pill" (`background: var(--outline)`); while actively held, the accent/session colour (`:active{background:var(--acc)}`); `cursor: col-resize`; a double-click sets the two sides equal; `role="separator"` `tabindex="0"` `aria-label="Resize"`.

**This pull request carries an image**: a still (new scenario, `split-handle-drag.toml`) using task 15's own step kind to press, move and release at the handle, with a `tab.show` readback before and after showing the ratio changed by the drag's own delta.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A unit test of `ratio_from_drag`, including the floor. Negative control: remove the floor clamp and confirm a drag past it now produces a ratio `Tree::resize_pane` would have refused.
- The capture-scenario still described above is posted on the pull request.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`).
