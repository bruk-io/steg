---
kind: task
step: 1
delivers: []
size: 3
---
# Task: Pure layout-to-rectangles function

## What to build

Plan step 1. New `crates/app/src/layout.rs`, a pure function with no `gpui::Window` and no socket:

```rust
pub(crate) fn pane_rectangles(
    layout: &steg_sdk::Layout,
    content: gpui::Bounds<gpui::Pixels>,
) -> Vec<(steg_sdk::PaneId, gpui::Bounds<gpui::Pixels>)>
```

Walk `steg_sdk::Layout::Split { orientation, ratio, first, second }`, dividing `content` along `orientation` at `ratio` and recursing into each child; `Layout::Pane(id)` is the base case, returning one `(id, rect)` pair. Subtract `steg_ui::foundations::PANE_GAP.resting` once from each of `content`'s own four edges before the walk begins, and once at every split boundary (half to each side, so the two children's own facing edges sit `PANE_GAP.resting` apart, not `2 * PANE_GAP.resting`). Return the pairs in `Layout::leaves()`'s own order (compose with that existing function for the order; do not re-derive it). Use `size::inset`'s own floor-at-zero shape (`crates/app/src/size.rs`) for the case a rectangle is smaller than the gap on one side - never a negative size.

No caller yet. This file has no dependents until task 03.

**This task has no dependency of its own and touches no file any other task in this batch or `drawing-defects-seen-on-first-use` task 03 touches - it may be built at once, in parallel with that padding task, with no need to wait for it the way task 02 does.**

## Design artifact

Not applicable to this task directly - the two values this function composes (`pane.gap`, 6px) are already the generated constant `steg_ui::foundations::PANE_GAP.resting`; this task reads that constant, it does not read the artifact itself. The artifact passage that grounds the composition (`project/Tokens.dc.html`, "Nothing is separated by a line..."; `project/App.dc.html:134,657`) is cited in task 03, which is the task that actually draws from this function's output.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `pane_rectangles` exists with the signature above, in `crates/app/src/layout.rs`, with no caller anywhere else in the crate.
- A unit test: a single `Pane` leaf returns one rectangle, inset by `PANE_GAP.resting` on every side.
- A unit test: two children of a horizontal split at `ratio` 0.5 divide the width evenly, each inset from the other by `PANE_GAP.resting` and from the content rectangle's own edge the same way. Negative control: change the split-boundary subtraction to apply once per *layout* instead of once per *boundary* and confirm this test fails.
- A unit test: a three-pane layout (one horizontal split whose first child is itself split vertically) nests correctly, and its own leaf order matches `Layout::leaves()`'s. Negative control: swap which child is walked first and confirm this test fails.
- A unit test: a content rectangle smaller than `PANE_GAP.resting` on a side never produces a negative size.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`), and its output (or the path of its full log under `.quiet/` if it fails) is posted on the pull request.

## Amended 2026-12-20

This task is already built and merged (pull request 193). Its "Done when" line named a command
that does not exist, `just test -p steg-app`: `just test` takes no arguments - it selects the
affected crates itself from the diff against `origin/main` (confirmed directly in `justfile`'s
own `test` recipe, which calls `uv run --quiet --project tools steg-affected` with no `-p`
passed through, and in `tools/src/steg_tools/affected.py`'s own `selection`, which builds the
`-p <crate>` arguments itself from the changed files). The line above is corrected to `just
test` passes, with a parenthetical stating which crate this change must select, so it names a
command that actually runs. This changes no requirement and no code already merged - only how
the already-delivered work's own test command is described.

Decided by the orchestrator, standing in for the owner, from the review of this task's own
pull request (`https://github.com/bruk-io/steg/pull/193#issuecomment-7898184481`).
