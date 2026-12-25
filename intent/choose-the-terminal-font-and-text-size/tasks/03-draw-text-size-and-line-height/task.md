---
kind: task
step: 3
delivers: [R3, R4, R6, R9]
depends: [01-server-keeps-the-font-settings]
size: 5
---
# Task: Text size and line height are drawn, at start and at once

## What to build

Step 3 of `intent/choose-the-terminal-font-and-text-size/plan.md`. Read `spec.md` R3, R4, R6 and R9 and its Design section. It covers R4 for `font-size` and `line-height` only; family, ligatures and fallbacks are step 5. The server already keeps the five settings (task 01).

Size 5: the cell metrics are copied into every pane and read by painting, mouse cells, selection, find, the drag limits and the window's smallest size, and one stale copy draws on a different grid from the one declared. It is not split, because reading at start and following a change share the same metrics, and neither part alone meets R4.

Design: the design artifact (decision-10) gives the `terminal` value as 13px in lines of 20px (`foundations::TERMINAL` in `crates/ui/src/foundations/generated.rs`). Its settings card draws nothing for how a chosen size is drawn. The foundations are not edited.

- New `crates/app/src/font_setting.rs`, declared in `lib.rs` and shaped like `theme_setting.rs`: a `TerminalFont` holding the five values read from their wire text, with steg's own value for anything it cannot read and a size held to 6 to 72; `from_records` for a `setting.list` reply; `told_by` for `setting.changed`. The line height is the chosen one, or `(size * 20 + 6) / 13` for `auto`, and never less than the size. A test ties the registry's default size to `foundations::TERMINAL.size`.
- `crates/app/src/startup.rs`: the values are read with `setting.list` before the first size is declared, and `Attached` carries the `TerminalFont`. Today startup reads `appearance` with `setting.show`; add the `setting.list` call after it. `type-as-in-any-mac-terminal` step 1 replaces that read with one `setting.list`: if it is on `main`, take these values from that reply and make no second call. Update the test servers there.
- `crates/app/src/metrics.rs`: `CellMetrics::measure` takes the `TerminalFont` and keeps the font size in `CellMetrics` with the family and line height. `crates/app/src/terminal_element.rs`: `shape_text` takes the size from the metrics, not `foundations::TERMINAL.size`. Check that no other reader of `TERMINAL` is left in these files.
- `crates/app/src/window.rs`: keep the `TerminalFont` on the window and update it from the event, or from the reply where no event was heard, as `theme_told_by` does. When it differs from what the metrics were measured with, the next render (which has the `Window` that shaping needs) measures again, puts the metrics on the `Attachment` and every `AttachedState`, gives each pane a new `row_cache` (`run_key` does not hash the font or size) and calls `declare_drawn_sizes` between `writer.gather()` and `send_gathered()`, as `on_resize` does. That path already keeps the last size of a pane under 20 by 4; a pane in another tab is measured from `attachment.metrics` when it is attached.
- If `open-more-than-one-window` R13 is on `main`, the declarations made for a font change use its way of declaring a size that is not the person's.
- New `crates/app/src/window/attachment_tests/palette/font.rs`, registered in `attachment_tests/palette.rs`.
- New `crates/app/scenarios/font-size-by-server-call.toml`, modelled on `theme-by-server-call.toml`, with `stty size` in a pane and in a second tab.

Larger text raises the smallest pane and so the window's minimum (`keep_room_for_the_panes`). Try size 72 with a split tab: nothing may panic in `size::grid_size`.

## Done when

- With nothing chosen, the metrics are 13px in lines of 20px with the same family as before: a test in `font_setting.rs` on the registry's defaults, and a capture of one scenario on `main` and on the branch with the same rows, columns and picture.
- Tests in `font_setting.rs` cover `auto` at 6, 13 and 72, a chosen line height, and a height under the size.
- A test in `attachment_tests/palette/font.rs` shows `setting.changed` changes the size and line height an open window draws with.
- A test in `window.rs` shows a metrics change sends `pane.declare-size` for each running pane and none for one under 20 by 4.
- `font-size-by-server-call.toml` shows `stty size` following the new size, in the current tab and in a second tab.
- The pull request says that size 72 with a split tab was tried and did not panic.
- The pull request has an image of the window at a larger size.
- `just check` passes.
