---
kind: plan
---
# Plan: A person can stop programs in panes from copying to the Mac clipboard

## Files that change

- crates/sdk/src/setting.rs
- crates/server/src/pane.rs
- crates/server/src/outbound.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/events.rs
- crates/server/tests/dispatch/setting.rs
- crates/server/tests/program_copy_setting.rs (new)
- crates/app/src/clipboard_setting.rs (new)
- crates/app/src/lib.rs
- crates/app/src/startup.rs
- crates/app/src/window.rs
- crates/app/src/actions.rs
- crates/app/src/palette.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/clipboard_setting.rs (new)
- crates/app/scenarios/turn-off-program-copies.toml (new)
- crates/app/scenarios/turn-off-program-copies-dark.toml (new)
- crates/app/scenarios/palette-actions-listed.toml
- crates/app/scenarios/palette-actions.toml
- crates/app/scenarios/palette-help.toml
- crates/app/scenarios/session-colour.toml
- crates/app/scenarios/session-colour-dark.toml
- crates/app/scenarios/session-end.toml
- crates/app/scenarios/session-wash.toml
- crates/app/scenarios/session-wash-dark.toml
- crates/app/scenarios/theme.toml
- crates/app/scenarios/theme-dark.toml

## Order of work

Land first: `a-program-copies-to-clipboard`, all three steps of its plan. This work changes what its step 2 adds (`send_copy` in `runtime/events.rs`, the pane's copy slot, the waiting copy in `Outbound`), none of which is on `main` when this plan is written. Read the names below against what that work merged.

No decision-record change is needed: the value lasts one run of the server, as decision-9 says. `keep-settings-in-a-python-config` does not have to land first. Its file and reload work from the registry, so it gives `program_clipboard` to `config.py` with no code here.

Who owns what is shared:
- **Who receives a copy** is decided only in `send_copy`, the clipboard work's function. The check goes there.
- **The step for an on/off setting in the palette** is made once, taking the setting. `be-told-when-a-pane-needs-you`, `put-the-bar-on-the-side` and `type-as-in-any-mac-terminal` need the same step (the first's plan says so). If one of them built it, add a row to it.
- **The "not in your config" mark and the keeping row** (the second is `keep-settings-in-a-python-config.R19`) belong to that work. If it is built first, step 2 calls them for this row. If not, it adds them for every row when it is built.

### Step 1: The server has the setting and enforces it
- delivers: R1, R2, R3, R4, R5, R8

A person can try it: with the window open, `steg setting set program-clipboard --value off`, run a `printf` of OSC 52, and Cmd-V still gives the earlier text.

`crates/sdk/src/setting.rs`: add `program-clipboard`, `Choice(["on", "off"])`, default `on`, with a summary and a unit test, and correct the doc comment that says there is one entry. The kernel, the dispatch, the protocol and the CLI follow from the registry. `crates/server/tests/dispatch/setting.rs` asserts the list of registered settings, so it changes.

`crates/server/src/runtime/events.rs`: `send_copy` reads `state.settings.value_of("program-clipboard")` and drops the text when it is `off`. The slot has already been emptied by `apply_event_locked`, so nothing is kept (R3).

Add one function there, `program_clipboard_changed(state, was)`, which does nothing when the value is still `was`. When it changed, either way, it empties every pane's copy slot, through a new `discard_copy` on `PaneHandle` (`crates/server/src/pane.rs`, which keeps a clone of the slot). A copy taken while off and not yet applied so cannot arrive after copying is turned on. When the value is now `off`, it also empties the waiting copy of every subscriber, through a new `Outbound::clear_copy` (`crates/server/src/outbound.rs`). `pane::start` keeps its signature.

`crates/server/src/runtime/mod.rs`: in the arm that dispatches `setting.set` and `setting.unset` (the `_` arm), read the value before dispatch and call the function after an `Ok`, under the same lock and so before the reply is queued (R4). If `keep-settings-in-a-python-config` is on `main`, its reload (`runtime/config.rs`) calls it too. If it is built later, its task must. This is the one thing that work does not get from the registry.

Tests: unit tests for `clear_copy` in `outbound.rs` and for the function and `send_copy` in `runtime/events.rs`; socket tests in `crates/server/tests/program_copy_setting.rs`, with a program that waits for a line of input before each copy. If `crates/server/tests/config.rs` exists, add there that `program_clipboard="off"` in the file holds at start and that `unset` returns to it.

### Step 2: "Settings: Copy from programs…" in the palette
- delivers: R6, R7, R9

**Value.** `crates/app/src/clipboard_setting.rs`, declared in `lib.rs`, holds the name, `On` and `Off`, their wire values and words, and `told_by`, as `theme_setting.rs` does. A value it does not know is `None`. `startup.rs` takes it by name from the one `setting.list` reply; a name missing from the reply, or a refused call, is `None`. `window.rs` seeds it from every attach, so a new server replaces the old value, and follows `setting.changed`. It does not set it from a reply to its own call, so the row says only what the server has said (R7).

**Row and step.** `actions.rs` gains the action and its entry after "Settings: Theme…", last of the settings rows so that no row a test or scenario reaches by arrow moves, with no key; `TABLE` grows by one. `palette.rs` shows "on", "off" or nothing at the far end and adds the second step: chip "Settings: Copy from programs", rows "On" and "Off", "current" on the one in force and on neither when unknown, `No choice matches "x"` then "There are two: on and off.". It reuses `Sent`, `choice_sent`, `choice_answered` and the footer, so waiting, refusal ("needs a newer server"), Backspace and Escape are the theme step's. `window.rs` sends `setting.set`, ignores the key while held as it does `SetTheme`, and opens with no session.

The design (`project/States.dc.html`, "Settings"; `project/App.dc.html`, `app.pal.step === 'theme'`, version 1798168242-fe7a) draws this shape and no row for this setting. The words are the spec's, and no visual value is new.

**What counts the rows.** The new action changes the counts in the scenarios listed above (`>` from 20 to 21, `>settings` from 1 to 2, and others), the list in `attachment_tests/palette.rs` and the titles asserted in `palette.rs`. Change only the counts.

**Tests and pictures.** `attachment_tests/palette/clipboard_setting.rs`, and two short scenarios. `turn-off-program-copies.toml`: a program copies `first`, the palette turns copying off, the program copies `second`, and `cmd-v` shows `first` pasted back; stills of the row and the step. The `-dark` one takes the same two stills in dark. The pull request carries the pictures. The person tries it in the real window: turn it off in the palette, then on again.

## Risks

- **Step 1 is the riskiest.** A missed path delivers a copy that the person believes is refused. All delivery goes through `send_copy`, and every change of value goes through `program_clipboard_changed`; a second way to change settings that does not call it leaves a waiting copy in place.
- "Printed while off" is judged when the server reads the output. Output still unread in a pane's terminal device when copying is turned on counts as printed after. A copy already being written to a socket when it is turned off arrives, as the spec says.
- `window.rs` and `palette.rs` are changed by many open plans: build step 2 on a fresh `main`, one at a time. `hear-that-a-program-rang` also changes `pane.rs` and `events.rs`.
- C1: `off` is lost when the server stops, including its own stop when idle. Built as R8 says; it is the owner's to change.
- C2: copying is on until turned off, as R1 says.
- C3: a program in a pane can turn copying back on. Nothing here stops it.
- C4: a refused copy shows nothing.
- C5: the clipboard spec's requirements are read as holding while the setting is on; none is rewritten. Its tests run with the default and are unchanged.

## Proof

- R1: the unit test in `sdk/src/setting.rs`; `crates/server/tests/dispatch/setting.rs` lists and shows it as `on` on a new server.
- R2: `program_copy_setting.rs`: `set off`, `set on`, `unset` change what `show` says and whether a copy arrives; `--value maybe` is refused and `show` is unchanged; a `setting.set` from a second connection, as a pane's program makes one, does the same. The config file's value: the case in `tests/config.rs` named in step 1, added by whichever of the two works lands second.
- R3: `program_copy_setting.rs`: two panes and two viewing clients receive no `pane.copied` while off; after `on`, only a copy printed then arrives. Unit test in `runtime/events.rs`: a copy left in a slot across off and on is not sent.
- R4: unit test in `runtime/events.rs`: a copy waiting in an `Outbound` is gone after the change to off, and other frames are not; `program_copy_setting.rs` changes it with the program and client already running. App test: a `setting.changed` moves the row of an open palette.
- R5: `program_copy_setting.rs`: a program prints OSC 52 and other OSC sequences naming the setting, with it on and off, and `show` is unchanged and no `setting.changed` is sent.
- R6: app tests in `palette/clipboard_setting.rs` for the row with and without a session, its place, the chip, rows, "current", no match, footer, Backspace, Escape, the wait, the refusal and a change from outside; the stills of both scenarios.
- R7: app tests: a `setting.list` reply without the setting, or a refused one, gives a row with no value and neither choice "current"; choosing one shows "needs a newer server"; a reconnect to such a server drops the old value.
- R8: `program_copy_setting.rs`: one value holds for panes of two sessions; a second `Runtime` starts at `on`.
- R9: `turn-off-program-copies.toml` selects, copies with `cmd-c` and pastes with `cmd-v` while off, and `just capture-scenario select-text` is unchanged with it on.

`just check` passes on each step.
