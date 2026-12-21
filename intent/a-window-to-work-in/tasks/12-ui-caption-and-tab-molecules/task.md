---
kind: task
step: 10
delivers: [R12]
size: 3
---
# Task: steg-ui molecules for a pane caption and a tab

## What to build

Plan step 10. Written well ahead of being built - **re-read `crates/ui/src/atoms/mod.rs`, `molecules/mod.rs` and `organisms/mod.rs` against `main` before starting**; as of this plan's writing all three are still empty (TASK-1.91), but that may have changed.

Independent of the first slice (tasks 01-11) - touches only `crates/ui`. New `crates/ui/src/molecules/pane_caption.rs` and `tab.rs`, built from atoms already in the crate (or new atoms this task adds, if doc-17's own level test (R119) finds one missing). Each holds only the passing state the molecule test allows (hovered, pressed, active). `crates/ui/src/organisms/pane_grid.rs` and `bar.rs` are the plan's own placeholder names, not a settled level - apply doc-17's own test when building; if either turns out not to be an organism, the file moves or merges accordingly and this task's own "what to build" is wrong in that one detail, not R12 itself.

## Design artifact

Read directly: `project/Molecules.dc.html`'s "Pane caption" and "Tab" stories; doc-10's own page table names "Pane header" as the molecule under `DesignSystem.Molecules`.

**This pull request carries an image**: the gallery, light and dark, showing both molecules in every state (R124).

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `just check-ui-levels`/`check-ui-colours` pass against the new molecules and whichever level the organism(s) actually land at.
- `just capture-gallery` output, both themes, posted on the pull request.
- `just test` passes (it selects the affected crates itself; this change must select `steg-ui`), posted on the pull request.
