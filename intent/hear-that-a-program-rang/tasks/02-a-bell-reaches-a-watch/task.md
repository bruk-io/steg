---
kind: task
step: 2
delivers: [R1, R2, R3, R4, R5, R6, R9]
depends: [01-measure-typing-under-a-flood]
size: 5
---
# Task: See a pane's bell in event watch, at most once a second

## What to build

Step 2 of `intent/hear-that-a-program-rang/plan.md`, delivering R1-R6 and R9 of its spec. A BEL (byte 7) that a program writes in a pane reaches `steg event watch` as `pane.bell` with the pane's id, at most one a second for each pane. It can be tried by hand: `steg event watch --all --for pane.bell`, then `printf '\a'` in a pane.

It is a 5 because it crosses the kernel, the server and the sdk, and adds a deadline to the pane worker's loop, where ordering against `pane.exited` and against a program that never stops printing matters. It is not split: a build with the event and no limit would let a flood fill the event thread's unbounded channel.

It depends on `01-measure-typing-under-a-flood` because the plan has that measurement made before any bell code.

- `crates/kernel/src/terminal.rs`: `Terminal` gains a `bell: bool` field. `drain_events` drops `Event::Bell` today; set the field there instead. A new `pub fn take_bell(&mut self) -> bool` answers and clears it. `start_again` clears it beside `command_marks.clear()`. `start_again` writes its sequences with the `ESC \` terminator, so a restart records nothing.
- `crates/server/src/bell.rs` (new), declared `mod bell;` in `crates/server/src/lib.rs`: a `Bell` value for one pane holding when a report was last sent and whether one is held. The time is always a parameter. The 1 second is one constant here.
  - `ring(now) -> bool`: true when nothing was sent in the last second (and records `now`); otherwise holds and answers false.
  - `due_at() -> Option<Instant>`: one second after the last report, only while one is held.
  - `take_due(now) -> bool`: true once when the held report is due; records `now`, so the next window starts from the report actually sent.
  - `end() -> bool`: true if a report was held; forgets everything, so the next run's first ring is immediate.
- `crates/server/src/pane.rs`:
  - Add `PaneEvent::Bell { pane }`.
  - In `worker_loop`, keep one `Bell` beside `front`. In the `PtyBytes` arm, after `terminal.write`, send `PaneEvent::Bell` when `terminal.take_bell() && bell.ring(Instant::now())`.
  - At the top of the loop, beside the check of `front.look_at()`, send it when `bell.take_due(Instant::now())`. Add `bell.due_at()` to the array the `deadline` is the minimum of. The existing timeout arm already goes round the loop for a deadline that is not the screen tick. The check must be made before every command, not only on a timeout, or a program that never stops printing holds a report past 1 second.
  - In the `Exited` arm, send `PaneEvent::Bell` when `bell.end()`, before `PaneEvent::Exited`.
- `crates/server/src/runtime/events.rs`: a `PaneEvent::Bell` arm in `apply_event_locked` calling `emit_pane_event(state, pane, &steg_sdk::TreeEvent::PaneBell { pane })`. No kernel state changes. A pane closed by a request needs nothing more: it leaves the tree before `force_end` ends its program, and `emit_pane_event` says nothing for a pane the tree does not hold, so a held or late report is dropped (the exception in R5).
- `crates/sdk/src/description/methods/event.rs`: the summary of `pane.bell` becomes "A pane's program rang the bell; rings less than a second apart are one event".

Unchanged: the event's shape in `crates/sdk/src/tree_event.rs`, the CLI (which already accepts `--for pane.bell`), the app (its matches on `TreeEvent::PaneBell` already do nothing) and the protocol version. This task owns the bell signal that later work builds on: add no second path or limit. If `a-program-copies-to-clipboard` has already added its own lines in `drain_events` or after `Terminal::write`, add beside them.

Tests:

- Unit tests in `crates/kernel/src/terminal.rs`: a BEL sets `take_bell` once however many there are; `OSC 2 ; title BEL`, an OSC 133 mark ended by BEL and an OSC 8 link ended by BEL do not, whole, split in two writes and one byte at a time. `assert_as_new` also asserts `!take_bell()`.
- Unit tests in `crates/server/src/bell.rs` with given times: first ring at once; many rings in the second give one more at its end; a ring after a quiet second is at once; two values do not affect each other; after `end()` the next ring is at once; over 60 simulated seconds of ringing there are at most 61 reports.
- Tests in `crates/server/src/pane.rs` on the `PaneEvent` channel: a program that rings, rings again and stays running gives the second `Bell` within 1 second (plus the test's margin); one that rings twice and exits gives `Bell`, `Bell`, `Exited` in that order.
- Tests in `crates/server/tests/events.rs`: a ring reaches a watch of its session and a watch of all, each with and without `--for pane.bell`, carrying the pane's id, with no `pane.attach` and no app; a watch of another session hears nothing; closing a pane with a report held brings `pane.closed` and no second `pane.bell`; a watch that subscribes more than 1 second after a ring hears no `pane.bell` for it; `pane.show` and `tab.show` give the same status and label before and after a ring.

If the engine reports a bell for the BEL that ends an OSC sequence, the test for that fails: stop and take it to the owner, since the spec's design rests on it not doing so.

## Done when

- A BEL in a pane sends `pane.bell` with that pane's id to a watch of its session and to a watch of all, with and without `--for pane.bell`, and to no watch of another session (R1).
- The event arrives with no app running and no client attached to the pane (R2).
- A title, an OSC 133 mark and an OSC 8 link ended by BEL send no `pane.bell`, also when split across reads, and a restart of an ended pane sends none of its own (R3).
- One pane sends at most one `pane.bell` in any second, the first at once; one pane ringing does not delay another's; a run started again reports its first ring at once (R4).
- A held report is sent within 1 second, and before `pane.exited` when the program ends; a pane closed by a request says nothing more (R5).
- A watch that begins more than 1 second after a ring is not sent it (R6).
- The other events behave as before, existing event tests change only where they list every event heard, a ring changes no status or label, and no file under `crates/app` or `crates/ui` changes (R9).
- `steg api show` prints the new summary of `pane.bell`.
- The tests listed above exist and `just check` passes.
