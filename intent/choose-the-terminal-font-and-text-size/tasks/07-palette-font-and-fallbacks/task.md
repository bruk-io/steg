---
kind: task
step: 7
delivers: [R5, R12, R13]
depends: [05-draw-family-ligatures-and-fallbacks, 06-palette-size-line-height-ligatures]
size: 3
---
# Task: Terminal font and fallback fonts are set from the palette

## What to build

Step 7 of `intent/choose-the-terminal-font-and-text-size/plan.md`. Read `spec.md` R5, R12 and R13. It builds on the usable-family check in `crates/app/src/metrics.rs` (task 05) and the three settings rows and their tests (task 06).

Design: the design artifact (decision-10), `project/States.dc.html`, card 07 "Settings", draws a row "Settings: Terminal font" with the value "JetBrains Mono 13", and says "Return opens a follow-up step with the choices". It does not draw that step, a fallback fonts row, ", not usable" or how a list is picked; those are the spec's (R5, R13, C2).

- `crates/app/src/actions.rs`: "Settings: Terminal font…" and "Settings: Fallback fonts…", placed as R12 orders the five (font first, fallbacks last). If `crates/sdk/src/action.rs` is on `main`, add them there as `settings.font` and `settings.font-fallbacks`.
- `crates/app/src/window.rs`: list the installed families when a font or fallback step first opens, measure them for the monospaced list with the check of task 05, and keep both lists for the life of the window.
- `crates/app/src/palette.rs`: a step of its own for these two settings, built here. The general choice step, with its fixed rows, cannot express a list of installed families or an ordered pick of several; leave it as it is. Terminal font rows: "steg's own", then each installed monospaced family and no other. Fallback rows: "None", then each installed family. A chosen fallback's note is its place in the order; Return on it removes it, and on another adds it at the end. Picking a fallback sends the whole new list, or `unset` when it empties. "steg's own" sends `auto` and "None" the empty value. The font row's value reads "JetBrains Mono 13" (the family drawn and the size), or the chosen name followed by ", not usable".
- Add both steps' tests to `attachment_tests/palette/font.rs` and their frames to `crates/app/scenarios/font-step.toml`. The count for `>settings` in `theme.toml` and `theme-dark.toml` goes up by 2, and the counts in `palette-actions*.toml` and `attachment_tests/palette/theme.rs` follow. So do the counts for `>` and for what is typed after it (`>s`, `>se`, `>set`, `>e`) in `palette-help.toml`, `session-colour.toml`, `session-colour-dark.toml`, `session-end.toml`, `session-wash.toml` and `session-wash-dark.toml`. `just check` runs no scenario, so run each one changed.

Listing monospaced families loads every installed font and may stall the window the first time.

## Done when

- All five settings rows are listed under `>settings` in R12's order, with their values, with no session open.
- Tests cover both steps' rows, that no proportional family is offered as a terminal font, the "current" mark, narrowing, the fallback order and removal, and a refusal.
- A test in `palette.rs` shows the font row says ", not usable" for a name the window cannot use.
- `font-step.toml` shows both steps, and choosing another family draws it.
- The pull request states how long the first opening of the font step took.
- The pull request has an image of each step.
- Every scenario whose count changed has been run and passes.
- `just check` passes.
