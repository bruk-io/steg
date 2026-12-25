---
kind: task
step: 5
delivers: [R7, R8, R9]
depends: [02-setting-and-new-panes, 03-raise-running-panes]
size: 5
---
# Task: Choose the scrollback limit in the palette

## What to build

Step 5 of `intent/keep-more-scrollback/plan.md` (spec R7, R8, and the window half of R9). It is a
5 because it has several moving parts: the value read at start-up and followed, a palette row and
a step with typed input, and counts that change in many scenarios and tests.

- `crates/app/src/scrollback_setting.rs` (new, declared in `lib.rs`): the setting's name, reading
  its value from a record or a `TreeEvent`, the four listed values, the words "10,000 lines", and
  the parsing of a typed whole number against `steg_sdk`'s `MAX_SCROLLBACK_LINES`. As
  `theme_setting.rs`.
- `crates/app/src/startup.rs`: if it makes the one `setting.list` call of
  `type-as-in-any-mac-terminal`, take `scrollback-lines` from that reply by name, with no second
  call; a reply without the name, or a refused call, gives no value, and the fake server's
  `setting.list` answer in its tests gains the record. Only if that call is not on `main`, read
  `setting.show scrollback-lines` beside the theme; a server that does not know it gives no value,
  and the fake server answers the extra request.
- `crates/app/src/window.rs`: hold the value, follow `setting.changed` and the reply to its own
  call (as `theme_told_by` does), and send `setting.set`.
- `crates/app/src/actions.rs`: "Settings: Scrollback…" after "Settings: Theme…". If
  `crates/sdk/src/action.rs` is on `main` (from `bind-your-own-keys`), add `settings.scrollback`
  there too.
- `crates/app/src/palette.rs`: the row, listed with the other actions and at Cmd-comma, with the
  value at its far end; a step with chip "Settings: Scrollback" listing 1,000, 10,000, 25,000 and
  50,000, and the value in force when it is another; "current" on that one and "new panes only" on
  each lower one; a typed number from 0 to 50,000 as the single row; anything else gives no row and
  the words "Type a number from 0 to 50,000." Choosing works as the theme's step does, a refusal
  included, and it is offered with no session open. No question is asked before a lower value.
- The row and step reuse the drawn ones (the Design artifact of decision-10,
  https://claude.ai/artifact/Ex9HHnDNY8C8fxV6BR4WVZ, `project/States.dc.html`, "Settings", read at
  version `1798168242-fe7a`; the file is not in this repository: "Each
  row shows its current value on the right. Return opens a follow-up step with the choices."). The
  design draws no step for a number; the words above are the spec's own (C4).
- The new row changes counts, for `>` and for what is typed after it: update `theme.toml`,
  `theme-dark.toml`, `palette-actions.toml`, `palette-actions-listed.toml`, `palette-help.toml`,
  `session-colour.toml`, `session-colour-dark.toml`, `session-end.toml`, `session-wash.toml` and
  `session-wash-dark.toml` in `crates/app/scenarios/`, and the lists in the tests of `actions.rs`
  and `palette.rs`. `just check` runs no scenario, so run these ten.
- Add `scrollback-setting.toml` and `scrollback-setting-dark.toml` there: Cmd-comma, the step, a
  typed number, and a lower value's note.
- Window tests go in `crates/app/src/window/attachment_tests/palette/scrollback_setting.rs`, with
  its `mod` line in `palette.rs` beside it; task 04 uses the same file, so create it if it is not
  there.

## Done when

- Window tests: the row is under `>settings` and Cmd-comma with "10,000 lines", follows a `setting.changed` from another client, and is there with no session open.
- Tests in `palette.rs`: the rows, "current", a value not among the four, and typed 0, 50,000, 50,001 and `abc`.
- A test in `palette.rs`: each row lower than the value in force, and no other, says "new panes only".
- A window test: choosing by key and by click sends `setting.set` and closes; a refusal stays with its words and sends nothing to a pane.
- The ten changed scenarios have been run and pass.
- Stills from `scrollback-setting.toml` and `scrollback-setting-dark.toml` are on the pull request.
