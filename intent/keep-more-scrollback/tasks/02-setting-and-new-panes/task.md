---
kind: task
step: 2
delivers: [R1, R2, R3, R10]
depends: [01-measure-50000-lines]
size: 3
---
# Task: The scrollback-lines setting, followed by new panes

## What to build

Step 2 of `intent/keep-more-scrollback/plan.md` (spec R1, R2, R3, R10). Do not start it if the
measurements of task 01 hit a stop condition. After it a person can run
`steg setting set scrollback-lines --value 50000`, split a pane and keep 50,000 lines in it.

- `crates/sdk/src/setting.rs`: add `DEFAULT_SCROLLBACK_LINES` (10,000) and `MAX_SCROLLBACK_LINES`
  (50,000), export them from `crates/sdk/src/lib.rs`, and register `scrollback-lines`, kind
  `Integer`, default `"10000"`.
- `crates/kernel/src/setting.rs`: accept `scrollback-lines` only from 0 to the maximum, and have
  `set` store it in plain digits (`+500` reads back `500`). The rule goes in the one per-setting
  value check that `set`, and later a value from a config file, are given to; it refuses with
  `Error::InvalidSettingValue`. `choose-the-terminal-font-and-text-size` Step 1 owns that function:
  if it is on `main`, add the rule to it; if not, create it in that shape. No second check or error.
- So the refusal names the range, `Error::InvalidSettingValue` (`crates/kernel/src/error.rs`)
  gains an optional reason that any setting's rule can fill and its message prints. It stays
  `bad-request` (`crates/server/src/dispatch/kernel_error.rs`, whose test builds the variant).
- `crates/server/tests/dispatch/setting.rs`: assert every registered setting is listed,
  `appearance` and `scrollback-lines` among them, not a fixed count of one.
- `crates/kernel/src/pane.rs` and `tree.rs`: a `Pane` holds its limit, and the `Tree` holds the
  limit for new panes, starting at the default. `new_session`, `new_tab` and `split_pane` give the
  new pane the tree's value.
- `crates/server/src/runtime/mod.rs`: after a successful request, set the tree's value from
  `state.settings`.
- `crates/server/src/pane.rs`: remove its own `DEFAULT_SCROLLBACK_LINES`. `pane::start` and
  `worker_loop` take the limit and pass it to `Terminal::new`; `runtime/start.rs` reads it from the
  new pane. The test callers of `pane::start` in `pane.rs`, `runtime/events.rs`, `input.rs` and
  `lifecycle.rs` pass the default.

Running a pane again (`pane.start`) keeps its terminal and needs no change. `setting list`,
`show`, `unset` and `setting.changed` already work from the registry. Nothing is written to disk.

## Done when

- A test in `crates/server/tests/events.rs`: on a new server `setting.show scrollback-lines` gives value and default `10000`; `set` and `unset` change what `list` and `show` give and each sends `setting.changed`.
- `steg setting list` prints the `scrollback-lines` row.
- Tests in `crates/kernel/src/setting.rs`: 0 and 50,000 are accepted; 50,001, -1, `1.5` and `many` are refused with a message naming the range and change nothing; `+500` reads back `500`.
- Tests in `crates/server/tests/runtime.rs`: with 50,000 set, panes from `session.new`, `tab.new`, `pane.split`, and each through `api.call`, still hold their first of 30,000 printed lines; a pane made at the default does not; a pane made at 0 keeps less than one engine page.
- The pull request shows the 50,000 test failing with the limit not passed to `Terminal::new`.
- A server test sets 50,000, starts a new server and reads `10000`.
