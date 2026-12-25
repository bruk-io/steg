---
kind: task
step: 2
delivers: [R8, R9, R10]
size: 5
---
# Task: Cmd with Page Up, Page Down, Home and End moves the view

## What to build

Step 2 of `../../plan.md`: R8, R9 and R10 of `../../spec.md`, and the four paging keys' part of
R11, R12 and R13. Cmd-Page Up and Cmd-Page Down move the view (the part of a pane's history and
screen the window shows) by one page, Cmd-Home puts the oldest kept row at the top, and Cmd-End
returns to the live screen. It asks the server for nothing new. It is a 5 for its several moving
parts: new actions, the window's handling, a split of the scrollback fetch and eight scenarios.

In `crates/app/src/actions.rs`, add `Action::Scroll(ScrollAction)` with `PageUp`, `PageDown`,
`Top` and `Bottom`, four `TABLE` entries under `COMMAND` on `pageup`, `pagedown`, `home` and
`end`, titled "Pane: Page up", "Pane: Page down", "Pane: Scroll to top" and "Pane: Scroll to
bottom", with `Entry::shortcut` symbols `⇞`, `⇟`, `↖`, `↘`. GPUI reports Fn with an arrow as
`pageup`, `pagedown`, `home` or `end` with `function` false (`gpui_macos/src/events.rs`,
`parse_keystroke`, at the pinned `d01b134`), so `COMMAND` matches it and R10 needs no second
binding. Update `BINDINGS` and the listed table in that file's tests.

If `crates/sdk/src/action.rs` is on `main` when this is built (the `bind-your-own-keys` plan),
add the actions there. The symbols above stay even if that plan shows these keys as words.

In `crates/app/src/window.rs`, `run` calls a new `Phase` method for `Action::Scroll`. It acts on
`current_pane()` only, and does nothing with the palette open, on a question's hold, or while the
model says the alternate screen is up. It closes an open find field, as other shortcuts do. Page
keys call `Scrollback::scroll_by` with `viewport_rows`; Bottom calls `Scrollback::reset`; then
`drive_fetch` and `follow_view`, as `scroll_drag` does. A held page key does nothing while a page
is outstanding, so that rows are not skipped. These keys are not typing: none calls `note_typed`
or `send_to_current_pane`.

Top needs a row at the top of the view. In `crates/app/src/scrollback.rs`, split
`Scrollback::show` so that its fetch logic takes the wanted first row, keep `show` putting a find
match in the middle, and add `put_at_top(row, ..)`. Top calls it with `oldest_row`.

Add the four titles to the palette and correct every row count they change, for `>` and for what
is typed after it, in these scenarios under `crates/app/scenarios/`: `palette-actions.toml`,
`palette-actions-listed.toml`, `palette-help.toml`, `session-colour.toml`,
`session-colour-dark.toml`, `session-end.toml`, `session-wash.toml` and `session-wash-dark.toml`.
`just check` runs no scenario, so run these eight. Add `scroll-keys.toml`, which presses
`cmd-pageup`, `cmd-home` and `cmd-end`, for the pull request's images.

Tests of the window go in a new `crates/app/src/window/attachment_tests/palette/scroll_keys.rs`,
declared from `palette.rs` beside it.

## Done when

- `cmd-pageup` moves the view up by `viewport_rows` and stops at the oldest row; `cmd-pagedown`
  moves it down and follows the live screen again when it reaches it.
- `cmd-home` shows the oldest kept row as the view's top row, and `cmd-end` returns to the live
  screen, which then follows new output.
- The keys move only the focused pane of a split, work in an ended pane, do nothing with the
  palette open, send no bytes to the program (on the alternate screen too), and a held key
  repeats.
- Typing and paste return the view to live, the wheel goes on from where a key left it, and a
  selection still copies the same text.
- `no_binding_acts_without_cmd` in `actions.rs` covers the four.
- The palette lists all four with their symbols, and Return on each row does what the key does.
- The eight scenarios pass with their corrected counts, and `scroll-keys.toml` runs.
- The pull request says whether a person pressed Cmd with Fn and each arrow on a laptop, and
  what happened (R10). A test keystroke cannot show what macOS sends.
- `just check` passes.
