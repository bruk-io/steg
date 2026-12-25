---
kind: task
step: 5
delivers: [R4, R5, R7, R8]
depends: [03-draw-text-size-and-line-height]
size: 5
---
# Task: Font family, ligatures and fallback fonts are drawn

## What to build

Step 5 of `intent/choose-the-terminal-font-and-text-size/plan.md`. Read `spec.md` R4, R5, R7 and R8. R5's fallback to the family being drawn only; the palette row that says ", not usable" is step 7. R4 for `font`, `ligatures` and `font-fallbacks`. It builds on `crates/app/src/font_setting.rs` and the re-measuring of task 03.

Size 5: how gpui falls back and how shaping treats ligatures are not known for certain. It is not split, because family, ligatures and fallbacks all go into the one font description that `measure` and painting both build from the metrics.

Design: the design artifact (decision-10) is silent on a chosen family, ligatures and fallbacks. With nothing chosen the terminal is drawn as today (spec R3): `FONT_TERMINAL`, ligatures off.

- `crates/app/src/metrics.rs`: `measure` chooses the family. `auto` uses `resolve_family` over `FONT_TERMINAL`. A chosen name is usable when it is exactly one of `all_font_names()`, `get_font_for_id(resolve_font(..))` gives that family back (gpui falls back without saying so, and skips a family with no `m`), and the advances of `i`, `M`, `W`, `.` and space are equal. Otherwise keep the family in the metrics before, or steg's own list on opening; the other four settings still apply. A name is never treated as a path or used to load a file. The metrics keep the family, the ligatures flag and the fallbacks: the installed chosen names in order, then `FONT_TERMINAL`. A fallback need not be monospaced and does not change the cell size.
- Both `terminal_font` functions, in `metrics.rs` and `terminal_element.rs`, are built from the metrics. With ligatures on, the feature list is empty; off, it disables `calt` and `liga` as today (`terminal_font_features`).
- `shape_and_check_run` in `terminal_element.rs` needs no change if a ligature leaves each glyph on its own column. Try `=>` and `!=` in JetBrains Mono; where it re-shapes one grapheme at a time, fix the check so a ligature that starts on its column passes.
- New `crates/app/scenarios/font-by-server-call.toml`: another family, a proportional one (Helvetica) that must be refused, ligatures on, a fallback.
- Extend the `setting.changed` test in `attachment_tests/palette/font.rs` to these three.

## Done when

- Tests in `metrics.rs` cover the choice over fake installed, resolved and advance answers: not installed, proportional, fallen back, and a path given as a name.
- A test in `metrics.rs` covers the order of fallbacks and that a name not installed is skipped.
- The `setting.changed` test in `attachment_tests/palette/font.rs` covers `font`, `ligatures` and `font-fallbacks`.
- `font-by-server-call.toml` shows another family drawn and Helvetica refused.
- A capture with ligatures on shows `=>` joined and the text after it on its columns, beside one with them off.
- A capture shows a glyph only the chosen fallback has, with the cell width unchanged.
- The pull request says what was tried for R4 with all five settings: an open window, a second window, a window opened afterwards, and a server restart that returns the defaults.
- `just check` passes.
