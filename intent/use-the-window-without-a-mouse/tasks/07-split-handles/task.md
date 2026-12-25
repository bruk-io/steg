---
kind: task
step: 6
delivers: [R2, R3, R6, R7]
depends: [02-move-the-border-from-the-palette, 06-caption-buttons-and-empty-window]
size: 3
---
# Task: Split handles from the keyboard

## What to build

Step 6 of the plan (spec R7, and with it the whole of R2, R3 and R6). Needs `Drag::nudge` (task 02) and the controls of tasks 04 to 06.

- `crates/app/src/controls.rs`: `Control::Handle(Divider)`, named by the panes on both sides, after the caption buttons, in the order of the panes before them.
- `crates/app/src/divider.rs` and `crates/ui/src/molecules/split_handle.rs`: while focused the pill is drawn in the outline colour (`split_handle::State` gains the focused state; design `project/Molecules.dc.html`, card 07), and the handle's grab rectangle is marked for the ring of task 03.
- On an upright handle left and right, and on a level one up and down, call `Drag::nudge` for that divider, held keys included; the other two arrows do nothing; Tab and Shift-Tab leave. Return and Space call `Drag::even_out`, as a double click does, and focus stays. The border stops where a drag stops it.
- A handle whose pane goes, or a change of current pane, sends focus to the shown tab, never to another handle.
- New scenario `crates/app/scenarios/focus-split-handle.toml`. `crates/ui/gallery/main.rs` shows every ring, the focused handle included.

## Done when

- Tests cover the whole order both ways round with every control, and every fallback of R6 (tab closed elsewhere, current pane changed, a divider's pane gone, session ended), with a Return just after closing nothing.
- Arrows resize with one `pane.resize` out at a time and stop at the smallest pane; Return and Space even the sides and keep focus.
- `focus-split-handle.toml`'s still shows the pill and the ring, and is on the pull request with the gallery's rings.
- A second client sees the new layout.
- `just check` passes.
