---
kind: plan
---
# Plan: A person can choose how much history a pane keeps

## Files that change

- crates/server/tests/kernel_scrollback_depth.rs (new)
- justfile
- crates/sdk/src/setting.rs
- crates/sdk/src/lib.rs
- crates/sdk/src/record.rs
- crates/sdk/src/description/methods/pane.rs
- crates/sdk/src/description/methods/setting.rs
- crates/kernel/src/setting.rs
- crates/kernel/src/error.rs
- crates/kernel/src/pane.rs
- crates/kernel/src/tree.rs
- crates/kernel/src/terminal.rs
- crates/server/src/dispatch/kernel_error.rs
- crates/server/src/dispatch/pane.rs
- crates/server/src/dispatch/outcome.rs
- crates/server/tests/dispatch/setting.rs
- crates/server/src/pane.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/start.rs
- crates/server/src/runtime/events.rs
- crates/server/src/runtime/input.rs
- crates/server/src/runtime/lifecycle.rs
- crates/server/tests/runtime.rs
- crates/server/tests/events.rs
- crates/server/tests/pane_page.rs
- crates/server/tests/pane_find.rs
- crates/server/tests/pane_capture.rs
- crates/app/src/scrollback_setting.rs (new)
- crates/app/src/lib.rs
- crates/app/src/startup.rs
- crates/app/src/window.rs
- crates/app/src/palette.rs
- crates/app/src/actions.rs
- crates/app/src/caption.rs
- crates/app/src/closing.rs
- crates/app/src/tabs.rs
- crates/app/src/status_motion.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/closing.rs
- crates/app/src/window/attachment_tests/palette/scrollback_setting.rs (new)
- crates/app/src/window/attachment_tests/palette/clipboard_setting.rs
- crates/app/src/window/attachment_tests/palette/fill_tab.rs
- crates/app/src/window/attachment_tests/palette/font.rs
- crates/app/src/window/attachment_tests/palette/terminal_theme.rs
- crates/app/src/window/attachment_tests/palette/theme.rs
- crates/app/scenarios/theme.toml
- crates/app/scenarios/theme-dark.toml
- crates/app/scenarios/palette-actions.toml
- crates/app/scenarios/palette-actions-listed.toml
- crates/app/scenarios/palette-help.toml
- crates/app/scenarios/session-colour.toml
- crates/app/scenarios/session-colour-dark.toml
- crates/app/scenarios/session-end.toml
- crates/app/scenarios/session-wash.toml
- crates/app/scenarios/session-wash-dark.toml
- crates/app/scenarios/scrollback-setting.toml (new)
- crates/app/scenarios/scrollback-setting-dark.toml (new)
- crates/app/scenarios/fill-the-tab.toml
- crates/app/scenarios/move-border-from-palette.toml
- crates/app/scenarios/palette-parity.toml
- crates/app/scenarios/rename-session.toml
- crates/app/scenarios/rename-session-dark.toml
- crates/app/scenarios/rename-tab.toml
- crates/app/scenarios/rename-tab-dark.toml
- crates/app/scenarios/text-size-by-key.toml
- crates/app/scenarios/theme-palette.toml
- crates/app/scenarios/theme-palette-dark.toml
- crates/app/scenarios/turn-off-program-copies.toml
- crates/app/scenarios/turn-off-program-copies-dark.toml
- crates/app/scenarios/scrollback-deep.toml (new)

## Order of work

Nothing has to merge before Step 1. No decision record changes, and `docs/spec` is not changed
(decision-9 holds as written, as the spec says).

Three things are shared with neighbouring specs:

- **The per-setting value check is owned by `choose-the-terminal-font-and-text-size`** (its plan
  in pull request 456, not merged): one function in `crates/kernel/src/setting.rs` that `set`, and
  a value from the config file, are given to, refusing with `Error::InvalidSettingValue`. This plan
  adds the `scrollback-lines` rule to that function and adds no second check or error. If this one
  is built first, it creates the function in that shape.

- **Applying a changed limit is owned here.** One function in the runtime (Step 3) is the only
  place a new value reaches panes. `keep-settings-in-a-python-config` owns `config reload`, the
  file's values under the overrides in `crates/kernel/src/setting.rs`, and loading the file at
  server start. Its reload and its start-up load call that function, and check a file's value with
  the same range check as `setting set`. Whichever is built second adds the call and its test.
- **The list of actions is owned by `bind-your-own-keys`.** If `crates/sdk/src/action.rs` is on
  `main` when Step 5 is built, Step 5 adds `settings.scrollback` to it.

### Step 1: Measure 50,000 lines before the maximum is built

Groundwork for Step 2's maximum and Step 4's bounds (spec C2 and the Design's "Reading deep
history").

Add `crates/server/tests/kernel_scrollback_depth.rs`, beside `kernel_find_time.rs` and written
like it, with its tests marked `#[ignore]`. It makes a `steg_kernel::Terminal` with 50,000 lines
and prints:

- the best and worst of nine of `page` for 100 rows, and of one `find` part, at the oldest and the
  newest end, at 120 columns;
- the time of `text` for the whole history at 80 columns, against `CAPTURE_TIMEOUT` (5 s,
  `crates/server/src/pane.rs`);
- the growth in the process's resident memory (`ps -o rss=`) for one full pane at 120 columns, of
  plain text and of text with a colour on every word.

Add the recipe `test-scrollback-depth` to `justfile`, running that file with `--release`,
`--ignored` and `--nocapture` through `{{quiet}}`; run it with `STEG_VERBOSE=1` and post the
output on the pull request.

Stop and tell the owner, and do not start Step 2, if any of these holds: a page or a find part
takes 100 ms or more (R13); a full plain pane costs more than about 116 MB, twice decision-3's
rate (C2); or `text` takes 5 s or more (R12). The spec then changes: the maximum comes down or the
read path changes.

### Step 2: The setting, and new panes follow it, from the CLI and the API
- delivers: R1, R2, R3, R10

After this a person can run `steg setting set scrollback-lines --value 50000`, split a pane and
keep 50,000 lines in it.

- `crates/sdk/src/setting.rs`: add `DEFAULT_SCROLLBACK_LINES` (10,000) and `MAX_SCROLLBACK_LINES`
  (50,000), export them from `crates/sdk/src/lib.rs`, and register `scrollback-lines`, kind
  `Integer`, default `"10000"`.
- `crates/kernel/src/setting.rs`: the shared check function (above) accepts `scrollback-lines`
  only from 0 to the maximum, and `set` stores it as plain digits. So that the refusal names the
  range, `Error::InvalidSettingValue` (`crates/kernel/src/error.rs`) gains an optional reason that
  any setting's rule can fill and its message prints. It stays `bad-request`
  (`crates/server/src/dispatch/kernel_error.rs`, whose test builds the variant).
- `crates/server/tests/dispatch/setting.rs` expects one record from `setting.list` today: assert
  every registered setting, `appearance` and `scrollback-lines` among them.
- `crates/kernel/src/pane.rs` and `tree.rs`: a `Pane` holds its limit, and the `Tree` holds the
  limit for new panes, starting at the default. `new_session`, `new_tab` and `split_pane` give the
  new pane the tree's value.
- `crates/server/src/runtime/mod.rs`: after a successful request, set the tree's value from
  `state.settings`.
- `crates/server/src/pane.rs`: remove its own `DEFAULT_SCROLLBACK_LINES`. `pane::start` and
  `worker_loop` take the limit and pass it to `Terminal::new`. `runtime/start.rs` reads it from the
  new pane. The test callers of `pane::start` in `pane.rs`, `runtime/events.rs`, `input.rs` and
  `lifecycle.rs` pass the default.

- `crates/kernel/src/terminal.rs`: the engine prunes a whole page at a time and treats its line
  limit as a ceiling, so the terminal gives it the pane's limit and one page's rows more, set
  again when the width changes. A pane then keeps at least its limit (R3) and at most one page
  more. At a limit of 0 it sets the engine's byte limit to 0, which alone keeps no history. A
  change of height that makes the engine drop rows from the top (at 0, or with a full history)
  ends the row-id epoch, as a change of width does.

Run again (`pane.start`) keeps the pane's terminal, so it needs no change. `setting list`, `show`,
`unset` and `setting.changed` already work from the registry.

### Step 3: Raising reaches panes already there, lowering drops nothing, and a client can read each pane's limit
- delivers: R4, R5, R6, R9

After this a running pane, or an ended one, keeps more as soon as the value rises, and `pane show`
says what it keeps.

- `crates/kernel/src/tree.rs`: `apply_scrollback_limit(lines)` sets the value for new panes, raises
  every pane whose limit is lower, and returns the panes raised. No pane's limit is ever lowered.
- `crates/kernel/src/terminal.rs`: `raise_scrollback_limit(lines)` changes the terminal's own
  limit, gives the engine that and a page more (Step 2) and, when the limit was 0, removes the byte
  limit of 0. It does nothing when `lines` is not above what it has.
- `crates/server/src/pane.rs`: `PaneHandle::raise_scrollback_limit` sends a new `PaneCommand` on the
  worker's queue, so it applies to output queued after it.
- `crates/server/src/runtime/mod.rs`: `apply_scrollback_limit_locked` calls the tree's function and
  tells each returned pane's handle. It replaces Step 2's line, beside
  `emit_setting_changed_event`, so it covers `set`, `unset` and either through `api.call`. This is
  the function a config reload and a start-up load call. If `config reload` is on `main` when this
  is built, call it there too.
- The record: add `scrollback_limit: Option<u32>` to `PaneRecord` (`crates/sdk/src/record.rs`, left
  off the wire when `None`, as `blocks_close` is), the field to `pane_fields`
  (`description/methods/pane.rs`), and fill it in `record_for`
  (`crates/server/src/dispatch/pane.rs`). Add the field to the `PaneRecord`s built in the app's
  `palette.rs`, `closing.rs`, `caption.rs`, `tabs.rs`, `status_motion.rs`, `startup.rs` and
  `window/attachment_tests/palette/closing.rs`, and to `pane_record_example` in
  `crates/server/src/dispatch/outcome.rs`.
- Help: in `crates/sdk/src/description/methods/setting.rs`, add to the details of `setting set` and
  `setting unset` that a lower `scrollback-lines` applies to new panes only and that panes already
  there keep their history. The CLI prints it as long help. Neither asks anything.

This takes the safer behaviour C1 asks for. The palette's half of R9 is Step 5.

### Step 4: Show that a long history can be read, searched, selected and captured
- delivers: R11, R12, R13

No new behaviour is expected. Add the tests in Proof to `crates/server/tests/pane_page.rs`,
`pane_find.rs` and `pane_capture.rs`, the window tests to
`window/attachment_tests/palette/scrollback_setting.rs` (with its `mod` line in
`window/attachment_tests/palette.rs`), and `crates/app/scenarios/scrollback-deep.toml`: a pane at
50,000 lines prints them, and Cmd-F goes to the first. Run `just test-scrollback-depth` again and
post the times. A failure found here is fixed in this step, or reported to the owner if it needs
the spec to change.

`pane capture` already answers a text too large for one frame with "the answer is too large to send
in one reply" (`Connection::reply`, `crates/sdk/src/wire/connection.rs`); C3 accepts that.

### Step 5: Choose the limit in the palette
- delivers: R7, R8, R9

- `crates/app/src/scrollback_setting.rs`, declared in `lib.rs`: the setting's name, reading its
  value from a record or a `TreeEvent`, the four listed values, the words "10,000 lines", and the
  parsing of a typed whole number against `MAX_SCROLLBACK_LINES`. As `theme_setting.rs`.
- `crates/app/src/startup.rs`: take `scrollback-lines` by name from the one `setting.list` reply
  (`type-as-in-any-mac-terminal` R6); a reply without the name, or a refused call, gives no value.
  Its fake server's answer in the tests gains the record.
- `crates/app/src/window.rs`: hold the value, follow `setting.changed` and the reply to its own
  call (as `theme_told_by` does), and send `setting.set`.
- `crates/app/src/actions.rs`: "Settings: Scrollback…" after "Settings: Theme…".
- `crates/app/src/palette.rs`: the row with the value at its far end; a step with chip
  "Settings: Scrollback" listing 1,000, 10,000, 25,000 and 50,000, and the value in force when it
  is another; "current" on that one and "new panes only" on each lower one; a typed number from 0 to
  50,000 as the single row; anything else no row and the words "Type a number from 0 to 50,000."
  Choosing works as the theme's step does, a refusal included, and it is offered with no session
  open. The row and step reuse the drawn ones (`design/canvas/project/States.dc.html`, "Settings");
  the words are the spec's (C4).
- The new row changes counts, for `>` and for what is typed after it: `theme.toml`,
  `theme-dark.toml`, `palette-actions.toml`, `palette-actions-listed.toml`, `palette-help.toml`,
  `session-colour.toml`, `session-colour-dark.toml`, `session-end.toml`, `session-wash.toml` and
  `session-wash-dark.toml`, and the lists in the tests of `actions.rs` and `palette.rs`.
  `just check` runs no scenario, so run these ten.
- The row also moves what is below it and counts in other scenarios: `fill-the-tab.toml`,
  `move-border-from-palette.toml`, `palette-parity.toml`, `rename-session.toml`,
  `rename-session-dark.toml`, `rename-tab.toml`, `rename-tab-dark.toml`, `text-size-by-key.toml`,
  `theme-palette.toml`, `theme-palette-dark.toml`, `turn-off-program-copies.toml` and
  `turn-off-program-copies-dark.toml`. Run these too. In tests, the count and the row's place also
  change in `window/attachment_tests/palette.rs` and `palette/terminal_theme.rs`, and the
  `Attached` built by the others gains the field.
- Add `scrollback-setting.toml` and `scrollback-setting-dark.toml`: Cmd-comma, the step, a typed
  number, and a lower value's note. Their stills go on the pull request.

## Risks

- Step 1 is the riskiest: `Terminal::page` finds each cell from the top of the scrollback, and its
  own comment says depth past about 10,000 rows is untested. A failed bound changes the spec, which
  is why it is measured first.
- Memory (C2): there is no bound over all panes, and one measurement of one pane does not give one.
- Raising on a live engine is used nowhere yet. It must hold on an ended pane and while the
  alternate screen is active; row ids must stay good.
- A limit of 0 makes `split_bound` half the screen's height. With no history, a screen of one row
  is cleared where it is on a line feed, so its one row keeps its id, as it does under `\r`.
  Step 3 tests a raise from 0.
- C1: a lower limit drops nothing, so it frees no memory until old panes are closed.
- C3: capture of wide lines fails with an error, more often at a higher limit.
- `config reload` does not exist yet, so R4 and R5 are shown for it only once both intents are on
  `main`.

## Proof

- R1: a test in `crates/server/tests/events.rs`: on a new server `setting.show scrollback-lines`
  gives value and default `10000`; `set` and `unset` change what `list` and `show` give and each
  sends `setting.changed`. `steg setting list` prints the row.
- R2: tests in `crates/kernel/src/setting.rs`: 0 and 50,000 are accepted; 50,001, -1, `1.5` and
  `many` are refused with the range and change nothing; `+500` reads back `500`.
- R3: tests in `crates/server/tests/runtime.rs`: with 50,000 set, panes from `session.new`,
  `tab.new`, `pane.split` and each through `api.call` still hold their first of 30,000 printed
  lines; a pane made at the default does not; a pane made at 0 keeps less than one engine page. Seen
  to fail with the limit not passed to `Terminal::new`.
- R4: in `runtime.rs`, raise by `set` and by `unset` (after a pane made at 1,000): a running pane,
  an ended one then run again, and one in the alternate screen keep output printed afterwards up to
  the new limit, and nothing dropped comes back. Seen to fail with the command to the worker
  removed. A kernel test in `terminal.rs` that row ids taken before a raise still read.
- R5: in `runtime.rs`, lower by `set` and by `unset`: an existing pane still holds its oldest line
  after more output and after being run again; a new pane follows the lower value. For `config
  reload`, for R4 and R5 both, a test added by whichever of the two intents is built second.
- R6: a server test that `pane show` and `pane list` give `scrollback_limit`: the value at creation,
  the higher after a raise, unchanged after a lowering; and an sdk test that a record without the
  field decodes.
- R7: window tests that the row is under `>settings` and Cmd-comma with "10,000 lines", follows a
  `setting.changed` from another client, and is there with no session open; stills from
  `scrollback-setting.toml`, light and dark.
- R8: tests in `palette.rs` of the rows, "current", a value not among the four, typed 0, 50,000,
  50,001 and `abc`; a window test that choosing by key and by click sends `setting.set` and closes,
  and that a refusal stays with its words and sends nothing to a pane.
- R9: a `palette.rs` test that each lower row, and no other, says "new panes only"; `steg setting
  set --help` and `steg setting unset --help` print the sentence; no prompt exists to test.
- R10: a server test that sets 50,000, starts a new server and reads `10000`. The config file's
  value at start is checked by `keep-settings-in-a-python-config` R3 and R6, with the call above.
- R11: `pane_page.rs` reads the first of 50,000 printed lines at `oldest_row`; `pane_find.rs` finds
  it; window tests that the view scrolls to the oldest row and that a selection including it copies
  its text; `scrollback-deep.toml` shows Cmd-F reaching it.
- R12: `pane_capture.rs`: 50,000 lines of 80 ASCII columns come back whole, first and last checked
  and the count; a wide enough history answers with the too-large error and no text.
- R13: the output of `just test-scrollback-depth` on the pull request, each of page and find under
  100 ms at both ends; a test in `pane_page.rs` on 50,000 lines, with a test `ProgramLauncher`
  whose reader gives the lines and whose writer records what it receives, that sends a read, input
  and a second read without waiting, and asserts that the writer receives the input, in order,
  with no further reading of the history. The writer has its own thread, so the test does not
  time the write against the second reply: the order comes from the pane's queue, which takes the
  input first. A window test that keys are taken while a page is not yet answered.
