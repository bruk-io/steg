---
kind: task
step: 4
delivers: [R11, R12, R13]
depends: [02-setting-and-new-panes]
size: 3
---
# Task: Show that 50,000 lines can be read, searched, selected and captured

## What to build

Step 4 of `intent/keep-more-scrollback/plan.md` (spec R11, R12, R13). No new behaviour is
expected: this shows that a pane keeping 50,000 lines (`steg setting set scrollback-lines --value
50000`, then a new pane) can be read all the way. A failure found here is fixed in this task, or
reported to the owner if it needs the spec to change.

- Add the tests in "Done when" to `crates/server/tests/pane_page.rs`, `pane_find.rs` and
  `pane_capture.rs`.
- Add the window tests to `crates/app/src/window/attachment_tests/palette/scrollback_setting.rs`,
  with its `mod` line in `window/attachment_tests/palette.rs`. The palette task (05) uses the same
  file; create it if it is not there.
- Add `crates/app/scenarios/scrollback-deep.toml`: a pane at 50,000 lines prints them, and Cmd-F
  goes to the first.
- Run `just test-scrollback-depth` again and post the times on the pull request.

`pane capture` already answers a text too large for one reply with "the answer is too large to
send in one reply" (`Connection::reply`, `crates/sdk/src/wire/connection.rs`). That is accepted
(spec C3); giving capture a way to ask for part is not in this intent.

## Done when

- `pane_page.rs` reads the first of 50,000 printed lines at `oldest_row`, and `pane_find.rs` finds it.
- Window tests show that the view scrolls to the oldest row, and that a selection including it copies its text.
- `scrollback-deep.toml` shows Cmd-F reaching the first line, and its still is on the pull request.
- `pane_capture.rs`: 50,000 lines of 80 ASCII columns come back whole (first, last and count checked); a wide enough history answers with the too-large error and no text.
- A test in `pane_page.rs` on 50,000 lines, with a test `ProgramLauncher` whose reader gives the lines and whose writer records what it receives, sends a read, input and a second read without waiting, and asserts that the writer receives the input, in order, with no further reading of the history. It does not time the write against the second reply.
- A window test shows keys are taken while a page is not yet answered.
- The output of `just test-scrollback-depth` is on the pull request, with page and find each under 100 ms at both ends.
