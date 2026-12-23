---
kind: task
step: 5
delivers: [R6]
depends: [03-attach-and-draw-every-pane]
size: 3
---
# Task: The focused pane's fill, and its cursor animating there alone

## What to build

Plan step 5. **Before writing any `terminal_element.rs` code, check whether `the-cursor-animates-by-default` task 04 has merged to `main`.** This is an ordering *preference*, not a hard wait (that task sits behind its own tasks 02/03): if task 04 has merged, build against whatever `cursor_paint_plan`'s signature and `paint_cursor`'s own call to it look like then. If it has not, go ahead anyway, and state plainly on this task's own pull request the signature this task leaves behind - `fn cursor_paint_plan(shape: CursorShape, visible: bool, window_active: bool, pane_focused: bool, blink_requested: bool, reduce_motion: bool, ended: bool) -> CursorPaint` (`terminal_element.rs:498-506` as of this plan's own writing - re-read it, this may have shifted) - so task 04 rebases its own new parameters onto it rather than the reverse.

Add a helper, `current_pane_for_display(tab: &steg_sdk::TabTree) -> steg_sdk::PaneId`, reading `TabTree.current_pane` directly - the provisional form of "which pane is current"; task 06 upgrades this same helper, it is not rebuilt there.

**Corrected 2026-12-22, by the orchestrator standing in for the owner, from a pre-check task 11's
own builder ran:** built instead as `fn current_pane_for_display(attachment: &Attachment) ->
steg_sdk::PaneId { attachment.current_pane }` - no `TabTree` is kept anywhere in `window.rs`, at
construction or later; `Attachment::current_pane` (already built by task 03) is what this helper
reads, and what task 11's own reconciliation keeps fresh once it exists. Confirmed by reading
`crates/app/src/window.rs` as this task actually built it, not assumed. The helper's own doc
comment still names it "the one place to change" for whoever upgrades it next (now task 06,
amended 2026-12-22 to follow task 11 rather than precede it) - that part is unaffected by this
correction.

In `crates/app/src/terminal_element.rs`: the terminal element's own wrapper, `div().size_full().bg(theme.bg)` (`:179`), becomes `.bg(if pane_focused { theme.bg } else { theme.bg_inactive })`. Confirm directly in `crates/ui/src/foundations/generated.rs` that both fields are already generated and numerically identical to `surface_raised`/`surface_pane` respectively, and that `bg_inactive` is read nowhere in the app today (it should not appear in a `grep` of `crates/app/src` before this change). `pane_focused`, for each drawn pane, becomes `pane_id == current_pane_for_display(&tab)` wherever it is passed into `cursor_paint_plan` (via `paint_cursor`'s own call, near `:1130-1132`) - no longer hardcoded `true`. Do not touch `cursor_paint_plan`'s own gate logic; this task changes only the *value* fed into its existing `pane_focused` parameter.

## Design artifact

Read directly: `project/Organisms.dc.html`, the Pane story's own "Rules" - "The active pane is the lighter surface, with the ramp caption and a filled cursor. Other panes keep their text at full strength." `project/Tokens.dc.html`, "Rules: surfaces" - "Surfaces step up in three fills: the window, a pane, the active pane." `project/Atoms.dc.html`, the Cursor atom's own rule - "It moves only in the active pane of the focused window... Everywhere else it is filled and steady, or the hollow outline."

**This pull request carries an image**: a still with two or more panes, one focused, showing the fill difference and the cursor difference (filled and animating in the focused one, hollow in the others) together.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The `the-cursor-animates-by-default` task 04 merge check above was made before any `terminal_element.rs` code was written, and the outcome (and, if task 04 had not merged, the exact signature left behind) is reported on this task's own pull request.
- A unit test of the per-pane paint-plan logic asserts the terminal element's own background reads `theme.bg` for the pane `current_pane_for_display` names and `theme.bg_inactive` for every other drawn pane, and that only that one pane's call to `cursor_paint_plan` ever receives `pane_focused: true`. Negative control: hardcode `pane_focused: true` for every pane and confirm this test fails.
- The capture-scenario still described above is posted on the pull request.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`), posted on the pull request.
