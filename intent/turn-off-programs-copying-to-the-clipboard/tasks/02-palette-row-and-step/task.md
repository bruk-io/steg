---
kind: task
step: 2
delivers: [R6, R7, R9]
depends: [01-server-enforces-program-clipboard]
size: 5
---
# Task: Settings: Copy from programs in the palette

## What to build

Step 2 of `intent/turn-off-programs-copying-to-the-clipboard/plan.md`; the design is in "The app" of its `spec.md`. Task 01 adds the server setting `program-clipboard` (`on` or `off`). It is a 5 because it has several moving parts: a value read at startup and followed, a palette row with a second step, and row counts across many scenarios. It is not split: the value alone shows nothing a person or a test of the row could judge.

**Before starting.** Start from a fresh `main`; many plans change `window.rs` and `palette.rs`. If `type-as-in-any-mac-terminal`, `be-told-when-a-pane-needs-you` or `put-the-bar-on-the-side` has already made a palette step for an on/off setting that takes the setting, add a row to it. If not, make that step here so it takes the setting, and add no second copy of the theme's. If `keep-settings-in-a-python-config` is on `main`, call its "not in your config" mark and keeping row for this row too.

**Design.** Read the Design artifact (decision-10) before starting. `project/States.dc.html`, "Settings", and `project/App.dc.html`, `app.pal.step === 'theme'` (version 1798168242-fe7a) draw this shape and no row for this setting. The words are the spec's (R6). No visual value is new.

**Value.** A new `crates/app/src/clipboard_setting.rs`, declared in `lib.rs`, holds the name, `On` and `Off`, their wire values and words, and `told_by`, as `theme_setting.rs` does. A value it does not know is `None`. If `startup.rs` makes the one `setting.list` call of `type-as-in-any-mac-terminal`, take the value from that reply by name, with no call of its own; a name missing from the reply, or a refused call, is `None`, never the setting's default, and the `setting.list` answer in the tests there gains the record. Only if that call is not on `main`, read it with `setting.show` after the theme, a refusal being `None`; the tests there that answer each call in order gain the answer. `window.rs` seeds it from every attach, so a new server replaces the old value, and follows `setting.changed`. It does not set it from a reply to its own call, so the row says only what the server has said.

**Row and step.** `actions.rs` gains the action and its entry "Settings: Copy from programs…" after "Settings: Theme…", with no key; `TABLE` grows by one. `palette.rs` shows "on", "off" or nothing at the far end and adds the second step: chip "Settings: Copy from programs", rows "On" and "Off", "current" on the one in force and on neither when unknown, and `No choice matches "x"` then "There are two: on and off.". It reuses `Sent`, `choice_sent`, `choice_answered` and the footer, so waiting, refusal ("needs a newer server"), Backspace and Escape are the theme step's. `window.rs` sends `setting.set`, ignores the key while held as it does for `SetTheme`, and opens with no session.

**Row counts.** Change only the counts (for example `>` gains one row and `>settings` gains one) in `crates/app/scenarios/` `palette-actions-listed`, `palette-actions`, `palette-help`, `session-colour`, `session-colour-dark`, `session-end`, `session-wash`, `session-wash-dark`, `theme` and `theme-dark` (`.toml`), in the list in `window/attachment_tests/palette.rs`, and in the titles asserted in `palette.rs`.

**Tests and pictures.** App tests in a new `crates/app/src/window/attachment_tests/palette/clipboard_setting.rs`. Two short scenarios in `crates/app/scenarios/`. `turn-off-program-copies.toml`: a program copies `first`, the palette turns copying off, the program copies `second`, and `cmd-v` shows `first` pasted back; take stills of the row and the step. `turn-off-program-copies-dark.toml` takes the same two stills in dark. The plan's Proof for R9 also has the scenario select and `cmd-c` while off, and `just capture-scenario select-text` unchanged with it on.

## Done when

- The row is listed after "Settings: Theme…", with and without a session, showing "on" or "off" as the server said.
- The second step has the chip, the rows, "current", the no-match words, the footer, Backspace, Escape, the wait and the refusal that R6 describes.
- A `setting.changed` from outside moves the row of an open palette.
- When the start-up read does not give the setting (a `setting.list` reply without `program-clipboard` or a refused call, each with a test; a refused `setting.show` where there is no `setting.list` call) the row has no value and neither choice is "current", choosing one shows "needs a newer server", and a reconnect to such a server drops the old value.
- With copying off, `turn-off-program-copies` selects, copies with `cmd-c` and pastes with `cmd-v`, and the second program copy does not arrive; `select-text.toml` is unchanged.
- The stills of the row and the step, in light and dark, are on the pull request.
- `just check` passes.
