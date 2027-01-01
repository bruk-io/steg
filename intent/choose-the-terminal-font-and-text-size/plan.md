---
kind: plan
---
# Plan: A person can choose the terminal's font and make the text larger or smaller

## Files that change

- crates/sdk/src/setting.rs
- crates/kernel/src/setting.rs
- crates/kernel/src/terminal.rs
- crates/server/tests/dispatch/setting.rs
- crates/steg/tests/cli_settings.rs (new)
- crates/app/src/lib.rs
- crates/app/src/font_setting.rs (new)
- crates/app/src/metrics.rs
- crates/app/src/terminal_element.rs
- crates/app/src/startup.rs
- crates/app/src/window.rs
- crates/app/src/actions.rs
- crates/app/src/palette.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/theme.rs
- crates/app/src/window/attachment_tests/palette/font.rs (new)
- crates/app/scenarios/font-size-by-server-call.toml (new)
- crates/app/scenarios/text-size-by-key.toml (new)
- crates/app/scenarios/font-by-server-call.toml (new)
- crates/app/scenarios/font-step.toml (new)
- crates/app/scenarios/theme.toml
- crates/app/scenarios/theme-dark.toml
- crates/app/scenarios/palette-actions.toml
- crates/app/scenarios/palette-actions-listed.toml

## Order of work

Nothing has to land first, and no decision record changes. Each step is one change that a person can try, except step 2.

Four neighbouring specs share parts of this work. Each part keeps the owner named here.

- The list of actions belongs to `bind-your-own-keys`. If `crates/sdk/src/action.rs` is on `main` when step 4 is built, step 4 adds `text.larger`, `text.smaller`, `text.default-size`, `settings.font`, `settings.font-size`, `settings.line-height`, `settings.ligatures` and `settings.font-fallbacks` there (the last five in steps 6 and 7). If it is not, the entries go in the table in `crates/app/src/actions.rs`, and that intent moves them with the rest.
- The config file, and what `unset` returns to, belong to `keep-settings-in-a-python-config`. This plan adds registry entries only. The value checks of step 1 go in one function of `crates/kernel/src/setting.rs` that a value from the file can be given to as well. If the file is already built, its `steg.Config` gains these five fields in step 1, as that spec's R2 asks.
- Which window sets a terminal's size belongs to `open-more-than-one-window`. If its R13 is built, the declarations step 3 makes for a font change use its way of declaring a size that is not the person's.
- `choose-terminal-colour-themes` also edits the palette's steps and `crates/server/src/dispatch/setting.rs`. Neither needs the other. Whichever is second keeps one kind of step per setting and rebases.

### Step 1: The server keeps and checks the five settings
- delivers: R1, R2

In `crates/sdk/src/setting.rs`, add `font` (`Text`, `auto`), `font-size` (`Integer`, `13`), `line-height` (`Text`, `auto`), `ligatures` (`Choice` of `on`, `off`; `off`) and `font-fallbacks` (`Text`, empty) after `appearance`, and bring the doc comment on `settings()` up to date.

In `crates/kernel/src/setting.rs`, `set` checks by name after `accepts` has checked the kind: `font-size` 6 to 72; `line-height` `auto` or 6 to 144; `font` not empty; `font` and `font-fallbacks` at most 256 bytes with no `char::is_control` character. A refusal is `Error::InvalidSettingValue` and changes nothing. No check of installed families.

`crates/server/src/dispatch/setting.rs` and the CLI are generic over the list and need no change. `crates/server/tests/dispatch/setting.rs` expects one record today and is updated to six. Try it: `steg setting list`, `steg setting set font-size --value 18`, `steg setting set font-size --value 200`.

### Step 2: Measure what larger text does to a full history

Groundwork for C3, before anything can change a font. Add a test to `crates/kernel/src/terminal.rs`: a `Terminal::new(80, 24, 10_000)` given more than 10,000 rows of 79-character lines, resized to 40 columns and back to 80, comparing the oldest line still held before and after. Do the same with short lines. The test records what the engine does; the pull request states the counts. If lines are lost, say so to Bruk there. Step 3 goes ahead either way, since R9 lets a font change do only what a window resize does.

### Step 3: Text size and line height are drawn, at start and at once
- delivers: R3, R4, R6, R9

R4 for `font-size` and `line-height`; the other three settings are step 5.

New `crates/app/src/font_setting.rs`, declared in `crates/app/src/lib.rs` and shaped like `theme_setting.rs`: a `TerminalFont` holding the five values read from their wire text, with steg's own value for anything it cannot read and a size held to 6 to 72; `from_records` for a `setting.list` reply; `told_by` for `setting.changed`. The line height is the chosen one, or `(size * 20 + 6) / 13` for `auto`, and never less than the size. A test ties the registry's default size to `foundations::TERMINAL.size`.

`crates/app/src/startup.rs` takes the values from the one `setting.list` it already reads (`type-as-in-any-mac-terminal` step 1) and carries the `TerminalFont` in `Attached`, so the first size declared is already right.

`crates/app/src/metrics.rs`: `CellMetrics::measure` takes the `TerminalFont` and keeps the font size in `CellMetrics` with the family and line height. `crates/app/src/terminal_element.rs`: `shape_text` takes the size from the metrics, not `foundations::TERMINAL.size`. Check that no other reader of `TERMINAL` is left.

`crates/app/src/window.rs`: keep the `TerminalFont` on the window and update it from the event. The window sends no call for these settings until step 4, so the fallback to a reply, for a server that sends no event, comes with the calls. When it differs from what the metrics were measured with, the next render (which has the `Window` that shaping needs) measures again, puts the metrics on the `Attachment` and every `AttachedState`, gives each pane a new `row_cache` (`run_key` does not hash the font or size) and calls `declare_drawn_sizes` between `writer.gather()` and `send_gathered()`, as `on_resize` does. That path already keeps the last size of a pane under 20 by 4, and a pane in another tab is measured from `attachment.metrics` when it is attached. A pane told no size yet (at start, and when attached to an open window) that would be under 20 by 4 is declared at the size the server has it. While any pane of the shown tab is under 20 by 4, no tab-wide size is declared: the server gives each pane its share of the tab's size once the window stops showing it, and a share of a size counted in large cells would shrink the program (R9). The server is unchanged. A border is then moved by the tab size last declared or, where none was, by what the panes' sizes add up to.

Add `crates/app/src/window/attachment_tests/palette/font.rs`, registered in `attachment_tests/palette.rs`, with a test that `setting.changed` changes the size and line height an open window draws with.

Add `crates/app/scenarios/font-size-by-server-call.toml`, modelled on `theme-by-server-call.toml`. Try it: with the window open, `steg setting set font-size --value 18`, then `stty size` in a pane.

### Step 4: Cmd-plus, Cmd-minus and Cmd-zero
- delivers: R10, R11, R14

`crates/app/src/actions.rs`: actions for larger, smaller and default size. "Text: Larger" is bound to Cmd-=, "Text: Smaller" to Cmd-- and "Text: Default size" to Cmd-0, listed before the settings row. Cmd-+ is bound to the larger action by entries with no title, one for `+` with Cmd (macOS gives the shifted character, as for the braces) and one for `=` with Cmd-Shift. `TABLE`'s length, `BINDINGS` and the listing test follow; that test filters out the untitled Cmd-+ entries as it does the digits.

`crates/app/src/font_setting.rs`: a pure count of what has been sent and not answered. A press counts from the last size sent, or from the size in force when nothing is out, and sends `setting.set` for `font-size`, held to 6 to 72; at a limit nothing is sent. Default sends `setting.unset`. Presses made while an `unset` is out are added up and sent when its answer says what the size now is. A refused call is dropped. With no event heard after a `set`, the reply updates the window's `TerminalFont`, as `theme_told_by` does; after an `unset`, the window asks `setting.show`.

`crates/app/src/window.rs`: `run` does these, without the `is_held` guard, so a held key steps. With the palette or the find field open the keys do what other app shortcuts do there, and never reach a program.

Add `crates/app/scenarios/text-size-by-key.toml`. Raise the row counts in every scenario whose count the three actions change: `palette-actions.toml`, `palette-actions-listed.toml`, `palette-help.toml`, `palette-parity.toml`, `session-colour*.toml`, `session-end.toml`, `session-wash*.toml`, `rename-session*.toml`, `rename-tab*.toml`, `fill-the-tab.toml` and `move-border-from-palette.toml`. The counts in the tests in `palette.rs` and `attachment_tests/palette.rs` follow too.

### Step 5: Family, ligatures and fallback fonts are drawn
- delivers: R4, R5, R7, R8

R5's fallback to the family being drawn only; the row that says ", not usable" is step 7. R4 for `font`, `ligatures` and `font-fallbacks`.

`crates/app/src/metrics.rs`: `measure` chooses the family. `auto` uses `resolve_family` over `FONT_TERMINAL`. A chosen name is usable when it is exactly one of `all_font_names()`, `get_font_for_id(resolve_font(..))` gives that family back (gpui falls back without saying so, and skips a family with no `m`), and the advances of `i`, `M`, `W`, `.` and space are equal. Otherwise keep the family in the metrics before, or steg's own list on opening. The metrics keep the family, the ligatures flag and the fallbacks: the installed chosen names in order, then `FONT_TERMINAL`.

Both `terminal_font` functions, in `metrics.rs` and `terminal_element.rs`, are built from the metrics, so what is measured and what is painted cannot differ. With ligatures on, the feature list is empty; off, it disables `calt` and `liga` as today. `shape_and_check_run` needs no change if a ligature leaves each glyph on its own column; try it with `=>` and `!=` in JetBrains Mono, and where it re-shapes one grapheme at a time, fix the check so a ligature that starts on its column passes.

Add `crates/app/scenarios/font-by-server-call.toml`: another family, a proportional one that must be refused, ligatures on, a fallback. Extend the `setting.changed` test in `attachment_tests/palette/font.rs` to these three. Check R4 here for all five, with a second window and a window opened afterwards.

### Step 6: Text size, line height and ligatures in the palette
- delivers: R12, R13

The three settings whose rows are fixed lists. The other two are step 7.

`crates/app/src/actions.rs`: entries with no key, "Settings: Text size…", "Settings: Line height…" and "Settings: Ligatures…", after "Settings: Theme…" in the order of R12.

`crates/app/src/palette.rs`: one `Step` for a font setting, holding which one, its rows and its `Sent`, with `Choice::Value` naming a row by its place so that it stays `Copy`. It uses the existing chip, `palette_row::Kind::Choice`, footer and empty result, and needs nothing new in `steg-ui`. The rows are those of R13's table; "current" marks the value in force. `value_of` returns a `String`.

`crates/app/src/window.rs`: `choose` sends `setting.set`, and the palette closes on the answer or says the refusal, as `send_theme` does. "Automatic" sends `auto`.

Add the palette tests to `attachment_tests/palette/font.rs`, and `crates/app/scenarios/font-step.toml`. The count for `>settings` in `theme.toml` and `theme-dark.toml` goes from 1 to 4, and the counts in `palette-actions*.toml` and `theme.rs` follow.

Try it: Cmd-comma, "Settings: Text size…", choose 18.

### Step 7: Terminal font and fallback fonts in the palette
- delivers: R5, R12, R13

R5's row value, and the two settings whose rows come from the installed fonts.

`crates/app/src/actions.rs`: "Settings: Terminal font…" and "Settings: Fallback fonts…", placed as R12 orders the five.

`crates/app/src/window.rs`: list the installed families when a font or fallback step first opens, measure them for the monospaced list with the check of step 5, and keep both lists for the life of the window.

`crates/app/src/palette.rs`: the two settings in step 6's `Step`. The font row's value reads "JetBrains Mono 13", or the chosen name followed by ", not usable". A chosen fallback's note is its place in the order. Picking a fallback sends the whole new list, or `unset` when it empties. "steg's own" and "None" send `auto` and the empty value.

Add the two steps' tests to `attachment_tests/palette/font.rs` and their frames to `font-step.toml`. The count for `>settings` in `theme.toml` and `theme-dark.toml` goes from 4 to 6, and the counts in `palette-actions*.toml` and `theme.rs` follow.

Try it: Cmd-comma, "Settings: Terminal font…", choose another family.

## Risks

- Step 3 is the riskiest. The metrics are copied into every pane and read by painting, mouse cells, selection, find, the drag limits and the window's smallest size; one stale copy draws on a different grid from the one declared. The row cache must go with them.
- Larger text raises the smallest pane and so the window's minimum (`keep_room_for_the_panes`), up to what the screen holds. Try size 72 with a split tab: nothing may panic in `size::grid_size`, and panes under 20 by 4 are drawn cropped.
- Listing monospaced families loads every installed font, which may stall the window the first time the step opens. Time it in step 7 and report it if it is noticeable.
- A server older than step 1 does not know the names: `setting.list` leaves steg's own values and a press does nothing. The server has to be restarted after step 1.
- What GPUI reports for Cmd-+ on a real keyboard, and on other layouts, is not checked by a scripted keystroke. Press it on the built app.
- C1: the CLI reads back a font the window may not be drawing. This plan does what the spec proposes: only the palette says so.
- C2: the ranges, step and words are taken as the spec writes them, for Bruk to change after trying.
- C3: step 2 measures it. If lines are lost, Bruk decides whether that is acceptable.
- C4: no guard beyond installed fonts only, bounded sizes and values shown in the palette.
- C5: left to `open-more-than-one-window`.

## Proof

- R1: a test in `crates/sdk/src/setting.rs` of the five kinds and defaults; `crates/steg/tests/cli_settings.rs` runs `setting list`, `show`, `set` and `unset` for each against a real server.
- R2: tests in `crates/kernel/src/setting.rs` for each refusal and its two boundaries, each asserting the value is unchanged; a CLI case in `cli_settings.rs` that `font-size` 200 exits non-zero.
- R3: a test in `crates/app/src/font_setting.rs` that the registry's defaults give 13px, 20px, ligatures off and no fallbacks; a capture of one scenario on `main` and on the branch with the same rows, columns and picture.
- R4: `font-by-server-call.toml`; the test in `attachment_tests/palette/font.rs` (steps 3 and 5) that `setting.changed` updates an open window; by hand, a second window opened afterwards, and a server restart that returns the defaults.
- R5: a test in `metrics.rs` of the choice over fake installed, resolved and advance answers (not installed, proportional, fallen back, a path as a name); `font-by-server-call.toml` with Helvetica; a test of the row's ", not usable" in `palette.rs` (step 7).
- R6: tests in `font_setting.rs` of `auto` at 6, 13 and 72, a chosen height, and a height under the size.
- R7: a capture with ligatures on showing `=>` joined and the text after it on its columns, beside one with them off.
- R8: a test in `metrics.rs` of the order and the skipped name; a capture of a glyph only the chosen fallback has, with an unchanged cell width.
- R9: a test in `window.rs` that a metrics change sends `pane.declare-size` for each running pane and none for one under 20 by 4; `stty size` in `font-size-by-server-call.toml`, and in a second tab.
- R10: tests in `font_setting.rs` of quick presses, the limits and presses after an unanswered default; tests in `actions.rs` of the three bindings; `text-size-by-key.toml`, and a held key by hand with nothing typed at the prompt.
- R11: a test that Cmd-0 sends `setting.unset` for `font-size` only; `text-size-by-key.toml` after a size set from the CLI.
- R12: tests in `palette.rs` and `attachment_tests/palette/font.rs` of the rows under `>settings` with their values, with no session open, three in step 6 and all five in step 7; `font-step.toml`.
- R13: tests in `palette.rs` of each step's rows, the "current" mark, narrowing, fallback order and a refusal; `font-step.toml`.
- R14: the listing test in `actions.rs` shows the three titles and keys; a test that choosing each in the palette runs it and closes the palette.
