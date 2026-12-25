---
kind: task
step: 1
delivers: [R1, R2, R3, R4, R5, R8]
size: 5
---
# Task: A program-clipboard setting stops programs' copies at the server

## What to build

Step 1 of `intent/turn-off-programs-copying-to-the-clipboard/plan.md`; the design is in "Server side" of its `spec.md`. It is a 5 because it adds ordering rules between a settings change, a waiting copy and the event thread, and a missed path delivers a copy the person believes is refused. It is not split: the setting without every part of its enforcement would break R3 or R4.

**Before starting.** All of `intent/a-program-copies-to-clipboard` must be on `main`. This task changes what its tasks add: `send_copy` in `runtime/events.rs`, each pane's copy slot and `Outbound`'s waiting copy. Read the names below against what was merged.

**The setting.** `crates/sdk/src/setting.rs` gains `program-clipboard`: `Choice(["on", "off"])`, default `on`, with a summary and a unit test. Correct any doc comment there that says how many entries there are. The kernel, the dispatch, the protocol and the CLI follow from the registry and do not change. `crates/server/tests/dispatch/setting.rs` asserts the list of registered settings, so it changes.

**Enforcement** (`crates/server/src/runtime/events.rs`). `send_copy`, the only place that decides who receives a copy, reads `state.settings.value_of("program-clipboard")` and drops the text when it is `off`. The slot is already emptied by then, so nothing is kept.

Add one function there, `program_clipboard_changed(state, was)`. It does nothing when the value is still `was`. When it changed, either way, it empties every pane's copy slot through a new `discard_copy` on `PaneHandle` (`crates/server/src/pane.rs`, which keeps a clone of the slot), so a copy taken while off cannot arrive after copying is turned on. When the value is now `off`, it also empties the waiting copy of every subscriber through a new `Outbound::clear_copy` (`crates/server/src/outbound.rs`). `pane::start` keeps its signature.

**When it is called** (`crates/server/src/runtime/mod.rs`). In the arm that dispatches `setting.set` and `setting.unset` (the `_` arm), read the value before dispatch and call the function after an `Ok`, under the same lock and so before the reply is queued. If `keep-settings-in-a-python-config` is on `main`, its reload (`runtime/config.rs`) calls it too.

No escape sequence reaches the setting store, and none is added. No decision record changes: the value lasts one run of the server (decision-9).

**Tests.** Unit tests for `clear_copy` in `outbound.rs`, and for `program_clipboard_changed` and `send_copy` in `runtime/events.rs`. Socket tests in a new `crates/server/tests/program_copy_setting.rs`, with a program that waits for a line of input before each copy, covering what the plan's "Proof" lists for R2, R3, R4, R5 and R8. If `crates/server/tests/config.rs` exists, add there that `program_clipboard="off"` in the file holds at start and that `unset` returns to it.

A person can try it: with the window open, run `steg setting set program-clipboard --value off`, then a `printf` of OSC 52 in a pane; Cmd-V still gives the earlier text.

## Done when

- On a new server with no config file, `setting list` and `setting show program-clipboard` give `on`.
- `set --value off`, `set --value on` and `unset` change the value and whether a copy arrives, including from a second connection; `--value maybe` is refused and changes nothing.
- While off, two panes and two viewing clients get no `pane.copied`, and after turning it on only a copy printed afterwards arrives.
- A copy waiting in an `Outbound` is gone after the change to off and other frames are not, and a copy left in a pane's slot across off and on is not sent.
- The change applies with the program and the client already running.
- OSC 52 and other OSC sequences naming the setting leave it unchanged and send no `setting.changed`.
- One value holds for panes of two sessions, and a second server starts at `on`.
- `just check` passes.
