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

## Added 2026-12-22 - declares through `pane.declare-size`, not `tab.declare-size`

This task's own builder was started, read this document and the code as it stands on `main`, and
correctly stopped before writing any code: `tab.declare-size` has no way to record one pane's own
size independent of its siblings - the kernel divides one whole-tab size by ratio for every leaf,
with no gap subtracted, which cannot match what this task's own "Done when" already asks for
(each pane's reported size matching `pane_rectangles`' own prediction). Settled by the
orchestrator, standing in for the owner, as an architecture decision: the API gains
`pane.declare-size`, cut as its own task (`28-pane-declare-size`, no requirement of its own,
depends on nothing) because a capability the app needs is added to the API first - the same
reason tasks 25 to 27 were cut from task 03 before it. It merges first; this task waits for it,
the same way task 03 waited for task 26.

This task's own deliverable is unchanged (R5, the same "Done when" lines above): once task 28 has
merged, `window.rs` calls `pane.declare-size` per pane, naming that pane's own target, **alongside
the existing `tab.declare-size` call this document's own "What to build" originally named, not in
place of it** - task 28's own kernel-side rule refuses a per-pane declaration for a tab with no
size of its own yet to divide (`Error::TabHasNoSize`), so the tab-wide call stays the one thing
that keeps a ratio basis in force for any leaf this window has not (yet) declared a size for on
its own - a pane newly split by another client, say, before reconciliation (tasks 10/11, not built
yet) has caught up to it. The tab-wide call's own size is the window's whole content area in
cells (`content`'s own `grid_size`, inset by the content padding alone, the same computation this
document's own "What to build" already had before per-pane rectangles existed) - not any one
pane's own rectangle, and never recomputed from one. `size.rs`'s `grid_size`/`declare_if_changed`
and the per-pane rectangle computation are unaffected; this task gains one additional wire call
per attach/resize (the existing tab-wide one, kept) rather than losing it.

**Order, stated so the builder never has to reason it out mid-build: the tab-wide call is sent
first, then each pane's own, on every attach and every resize.** On attach this is load-bearing,
not only tidy: the tab has no declared size at all yet (a freshly created session's tab, or one
this window has not attached to before), and task 28's own `Error::TabHasNoSize` refuses a
per-pane declaration against a tab with no basis to divide - sending any pane's own call first
would have every one of them refused, storing nothing, on every attach. The tab-wide call must
land first so a basis exists for the per-pane calls that follow it to succeed against at all.

On an ordinary resize (the tab already has a declared size from the attach above), the order
stops being load-bearing but stays worth keeping fixed: both calls make this same client the
tab's latest regardless of order (declaring is activity either way, task 28's own rule), but
`apply_size_changed_locked` (task 28's own citation) resizes every pane's own pty on *each*
`SizeChanged` it is given, not only the last one of a batch - the same order avoids every pane
being (harmlessly) resized to its ratio share for one instant before its own, correct call
corrects it a moment later, rather than the reverse flicker. Keeping one order for both cases,
rather than a different one for attach versus resize, is simpler to build and to reason about -
stated plainly rather than left for the builder to work out from first principles, or to get
wrong on the one case (attach) where getting it wrong means nothing is stored at all.
