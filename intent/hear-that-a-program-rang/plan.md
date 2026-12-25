---
kind: plan
---
# Plan: A script or agent can wait for a program's bell

## Files that change

- crates/kernel/src/terminal.rs
- crates/server/src/bell.rs (new)
- crates/server/src/lib.rs
- crates/server/src/pane.rs
- crates/server/src/runtime/events.rs
- crates/sdk/src/description/methods/event.rs
- crates/server/tests/events.rs
- crates/steg/tests/cli_send_and_watch.rs

## Order of work

Nothing has to land first. No decision record and no document under `docs/spec` changes.

This plan owns the bell signal: `Terminal::take_bell`, the limit in `crates/server/src/bell.rs`, `PaneEvent::Bell` and the sending of `pane.bell`. `see-what-a-program-is-doing` R11 (which replaces R9 here) builds the status on that signal and adds no second path or limit. `a-program-copies-to-clipboard` takes its copy from the engine in the same two places (`drain_events` in the kernel, after `Terminal::write` in the pane's worker); whichever is built second adds beside the first.

### Step 1: Measure typing under a flood of ordinary bytes

Groundwork for step 3, and the measurement C4 asks for, made before any bell code. In `crates/steg/tests/cli_send_and_watch.rs`, beside `start_cat` and `wait_for_screen`, add a test with two panes in one session: one whose program is `/bin/sh -c 'exec tr "\0" a </dev/zero'`, one running `/bin/cat`. After the flood has run for a few seconds, assert with `steg event watch` and `steg pane capture` that:

- a key sent to the `cat` pane is on its screen within 1 second;
- Ctrl-C sent to the flooding pane brings its `pane.exited` within 1 second. `--key` has no `ctrl` name (`key_names` in `crates/sdk/src/keys.rs`), so send the byte: `steg pane send <pane> --text` with the one character U+0003 as the argument. `send_bytes` in `crates/server/src/runtime/input.rs` passes text through as it is, so this waits for nothing from `send-a-prompt-or-interrupt-to-a-pane`.

Write the flooding program and the timing as a helper that takes the byte to flood, so step 3 reuses it with byte 7. Run it with `just test` and record the two times on the pull request. If the ordinary flood misses 1 second, stop: C4 says that is a fault of its own for the owner, not one to mend here, and R7 cannot be shown until it is mended. Do not raise the bound.

### Step 2: A ring reaches a watch, at most one a second for each pane
- delivers: R1, R2, R3, R4, R5, R6, R9

One step, because a build with the event and no limit would let a flood fill the event thread's unbounded channel. A person can try it: `steg event watch --all --for pane.bell`, then `printf '\a'` in a pane.

- `crates/kernel/src/terminal.rs`: `Terminal` gains a `bell: bool` field. `drain_events` sets it on `Event::Bell`. A new `pub fn take_bell(&mut self) -> bool` answers and clears it. `start_again` clears it beside `command_marks.clear()`.
- `crates/server/src/bell.rs` (new), declared `mod bell;` in `crates/server/src/lib.rs`: a `Bell` value for one pane holding when a report was last sent and whether one is held. The time is always a parameter.
  - `ring(now) -> bool`: true when nothing was sent in the last second (and records `now`); otherwise holds and answers false.
  - `due_at() -> Option<Instant>`: one second after the last report, only while one is held.
  - `take_due(now) -> bool`: true once when the held report is due; records `now`, so the next window starts from the report actually sent.
  - `end() -> bool`: true if a report was held; forgets everything, so the next run's first ring is immediate.
- `crates/server/src/pane.rs`:
  - Add `PaneEvent::Bell { pane }`.
  - In `worker_loop`, keep one `Bell` beside `front`. In the `PtyBytes` arm, after `terminal.write`, send `PaneEvent::Bell` when `terminal.take_bell() && bell.ring(Instant::now())`.
  - At the top of the loop, beside the check of `front.look_at()`, send it when `bell.take_due(Instant::now())`. Add `bell.due_at()` to the array the `deadline` is the minimum of. The existing timeout arm already goes round the loop for a deadline that is not the screen tick.
  - In the `Exited` arm, send `PaneEvent::Bell` when `bell.end()`, before `PaneEvent::Exited`.
- `crates/server/src/runtime/events.rs`: a `PaneEvent::Bell` arm in `apply_event_locked` calling `emit_pane_event(state, pane, &steg_sdk::TreeEvent::PaneBell { pane })`. No kernel state changes. A pane closed by a request needs nothing more: it leaves the tree before `force_end` ends its program, and `emit_pane_event` says nothing for a pane the tree does not hold, so a held or late report is dropped (R5's exception).
- `crates/sdk/src/description/methods/event.rs`: the summary of `pane.bell` becomes "A pane's program rang the bell; rings less than a second apart are one event".

The tests named under Proof for R1-R6 and R9 are written in this step. If the engine reports a bell for the BEL that ends an OSC sequence, the R3 test fails: stop and take it to the owner, since the spec's design rests on it not doing so.

### Step 3: A program that rings without stopping holds nothing up
- delivers: R7, R8

In `crates/steg/tests/cli_send_and_watch.rs`, run step 1's helper with byte 7 (`tr "\0" "\007"`), with an `event watch --for pane.bell` reading all the while. Add the R8 test below. A person can try it: run the flood in one pane, type in another, and watch the event lines arrive one a second. If either bound fails, the fix belongs in `crates/server/src/pane.rs` or `crates/server/src/bell.rs`; a change to the pane's input queue (C4) or to when a subscriber is closed (C3, `crates/server/src/outbound.rs`) is not part of this intent and goes to the owner.

## Risks

- Step 3 is the riskiest. The 1 second bounds of R7 are wall-clock bounds on a machine also running other tests; C4 says the wait behind unparsed output was never measured. A failure is reported with its times, not hidden by a longer bound or a retry.
- C4: input and output share one queue with no bound. Step 1 finds out before any bell code.
- C3: a watcher that stops reading is still closed once 256 frames wait, and loses events. Nothing here changes that; one event a second for each ringing pane makes it take minutes.
- C2: a watch that begins while a report is held is sent a ring up to 1 second older than itself. This is what R4 and R6 require, and it follows from holding the report.
- C1: the 1 second is one constant in `crates/server/src/bell.rs`.
- The deadline must be checked before every command, not only on a timeout, or a program that never stops printing holds a report past R5's 1 second.

## Proof

- R1: in `crates/server/tests/events.rs`, a ring in a pane reaches a watch of its session and a watch of all, each with and without `--for pane.bell`, carrying that pane's id; a watch of another session hears nothing.
- R2: the same tests have no `pane.attach` and no app; the event arrives.
- R3: unit tests in `crates/kernel/src/terminal.rs`: a BEL sets `take_bell` once however many there are; `OSC 2 ; title BEL`, an OSC 133 mark ended by BEL and an OSC 8 link ended by BEL do not, whole, split in two writes and one byte at a time. `assert_as_new` also asserts `!take_bell()`, which covers `start_again` from each half-sent sequence.
- R4: unit tests in `crates/server/src/bell.rs` with given times: first ring at once; many rings in the second give one more at its end; a ring after a quiet second is at once; two values do not affect each other; after `end()` the next ring is at once.
- R5: tests in `crates/server/src/pane.rs` on the `PaneEvent` channel: a program that rings, rings again and stays running gives the second `Bell` within 1 second (plus the test's margin); one that rings twice and exits gives `Bell`, `Bell`, `Exited` in that order. In `crates/server/tests/events.rs`, closing a pane with a report held brings `pane.closed` and no second `pane.bell`.
- R6: in `crates/server/tests/events.rs`, a watch that subscribes more than 1 second after a ring hears no `pane.bell` for it.
- R7: the byte 7 flood test of step 3: the other pane's echo and the ringing pane's `pane.exited` after Ctrl-C each within 1 second.
- R8: a test in `crates/steg/tests/cli_send_and_watch.rs` that reads the watch for 5 seconds of flood: still connected, and no more lines than whole seconds elapsed and one. The full minute is run once by hand with the same commands, and the line count and the watch still running are posted on the pull request. The limit over 60 simulated seconds (at most 61 reports) is a unit test in `crates/server/src/bell.rs`.
- R9: `just check` passes with the existing event tests unchanged apart from any that list every event heard; a test in `crates/server/tests/events.rs` shows `pane.show` and `tab.show` give the same status and label before and after a ring. No file under `crates/app` or `crates/ui` changes. `api show` prints the new summary.
