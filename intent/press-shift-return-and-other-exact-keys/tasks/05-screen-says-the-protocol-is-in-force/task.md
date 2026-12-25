---
kind: task
step: 3
delivers: [R3, R4, R5, R6, R7]
depends: [03-entries-belong-to-the-program-that-asked]
size: 3
---
# Task: The screen carries whether the protocol is in force, proved with a real shell

## What to build

Read `intent/press-shift-return-and-other-exact-keys/spec.md` and `plan.md` first. "The protocol" is the kitty keyboard protocol as <https://sw.kovidgoyal.net/kitty/keyboard-protocol/> gives it, "level 1" is its flag 1, and `CSI` is `ESC [`.

The screen part of plan step 3, which also carries the plan's real-shell proof of R9. It builds on `03-entries-belong-to-the-program-that-asked`. The app holds the value and does not use it yet, so no key changes.

- `crates/sdk/src/screen.rs`: `Screen` and `ScreenUpdate::Delta` gain the boolean `disambiguate_keys`, false when absent. The protocol version does not change (spec C4).
- `crates/kernel/src/terminal.rs`: fill it in `screen` and `changes_since`, and add it to `ReportedFacts` so a change in it alone makes an update.
- `crates/server/src/fit.rs` carries it; `crates/app/src/model.rs` holds it, as `application_cursor_keys`. Fix the other places that build a `Screen` (`crates/app/src/client.rs`, `startup.rs`, `window.rs`, `crates/sdk/src/description/methods/tests.rs`).
- `docs/spec/doc-14 - Spec-wire-protocol.md` gains the field.
- `crates/server/tests/exact_keys.rs` (new) with a real `/bin/zsh` (`support/zsh.rs`) and a throwaway home: a program pushes, is stopped with Ctrl-Z, the flag on the attached screen goes false, another command runs, `fg` brings it back and the flag is true without a second push; the same program killed leaves it false. The same with `/bin/sh` without prompt marks.

One known gap is accepted by the plan: in a shell without prompt marks, a program that asks and has already left the front when its output is read is noted against the shell's own group.

## Done when

- An attached client sees `disambiguate_keys` become true after a program in front pushes 1, and an update is made when only that changes.
- A screen without the field reads as false.
- `exact_keys.rs` passes the stop, other command, `fg` and kill cases in zsh and in `/bin/sh`.
- doc-14 names the field.
- `just check` passes.
