---
kind: task
step: 11
delivers: [R13]
depends: [12-ui-caption-and-tab-molecules, 03-attach-and-draw-every-pane, 04-per-pane-sizing]
size: 3
---
# Task: Each pane's caption shows title, directory and status

## What to build

Plan step 11. **Re-read `crates/app/src/window.rs` as `main` has it before starting** - tasks 01-11 restructure it substantially; this task's own line references in the plan are against a snapshot before that restructuring.

Draw `pane_caption::render(title, directory, status, active)` (task 12's molecule) above each pane's own terminal element, inside that pane's rectangle, `steg_ui::foundations::PANE_CAPTION` (already generated, `px(30.0)`) tall. The pane's own grid (task 04) shrinks by that height the moment a caption is drawn and is redeclared the same way any other layout change already is. A pure mapping function, `caption_props(record: &steg_sdk::PaneRecord, active: bool) -> CaptionProps`, reads `title`/`cwd`/`status` straight off the record. No buttons yet - tasks 19/20 draw and wire those; do not draw dead controls here.

## Design artifact

Read directly: `project/Molecules.dc.html`, the Pane caption story's own states ("zsh"/"~/src/steg"; "not active, quiet"; "running, 62%") and its own breakpoint table (full at 360px+: title/directory/status bar/four buttons; regular under 360px: drops directory; narrow under 260px: drops status bar too; compact under 200px: title and close only - "never the title or close"). This task's own capture scenario holds panes wide enough for the full or regular breakpoint only; narrower breakpoints are proven once tasks 19/20 draw the buttons.

**This pull request carries an image**: a still (new scenario, `caption-shown.toml`) with captions visible, title/directory/status matching each pane's own program.

## What this task cannot predict

Whether `echoed-keys.toml`'s own still (one pane, never split) moves once this lands depends on whether a never-split pane gets a caption at all - not assumed either way. Re-run every existing capture scenario and disclose whichever stills changed, per `.claude/skills/testing/SKILL.md`, rather than predicting the outcome.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A unit test of `caption_props` against representative `PaneRecord` values.
- The `caption-shown.toml` still described above is posted on the pull request.
- Every existing capture scenario was re-run, and whichever stills changed are posted and explained, per the testing skill - including a stated answer for `echoed-keys.toml`, not a guess.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app` and `steg-ui`), posted on the pull request.
