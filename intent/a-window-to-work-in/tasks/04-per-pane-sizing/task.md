---
kind: task
step: 4
delivers: [R5]
depends: [03-attach-and-draw-every-pane]
size: 3
---
# Task: Each pane declares its own grid size from its own rectangle

Task 01 merged as pull request 193; the function is `crate::layout::pane_rectangles`.

## What to build

Plan step 4. **Open immediately after task 03 merges, with nothing else merged into `crates/app` in between** - task 03's own pull request states the interim cropped state this task closes.

`crates/app/src/size.rs`'s `grid_size`/`declare_if_changed` stay unchanged and pure. In `crates/app/src/window.rs`, call them once per pane against that pane's own rectangle (after task 03's own insets), and send `declare_size` per pane's own `pane_target`, not the tab's - `startup.rs`'s own choice of `tab_target` as the declare-size target (today's single-pane-per-tab assumption) no longer fits once a tab can hold more than one pane.

Read doc-15 R100 precisely, not as one floor: a split below 20 columns by 4 rows is refused by the kernel (nothing for this task to do); a resize is clamped by the kernel (`Tree::resize_pane`, task 22's own citation, unaffected here); a window shrink that takes a pane's rectangle below the floor is this task's own case. Add the rule: once a pane's rectangle would compute a grid narrower than 20 columns or shorter than 4 rows, stop redeclaring a smaller size - keep the last size at or above the floor declared - and draw only the portion of that still-declared grid that fits the now-smaller rectangle. This is R100's own word "cropped," read literally, not a new mechanism invented for this task.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- Each attached pane's declared grid size matches its own rectangle, not the window's.
- A capture-scenario with two side-by-side panes, each running a program that reports its own size (`stty size`, echoed into the pane's own screen), shows the two sizes differ and each matches `pane_rectangles`' own prediction for that rectangle. Posted on the pull request.
- A unit test shrinking one pane's rectangle below the 20-by-4-cell floor asserts no smaller size is declared, and that the render path draws a cropped view of the still-declared, floor-sized grid. Negative control: remove the floor check and confirm this test fails (a smaller size is declared below the floor).
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`), posted on the pull request.
