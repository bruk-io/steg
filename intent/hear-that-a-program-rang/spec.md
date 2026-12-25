---
kind: spec
---
# Spec: A script or agent can wait for a program's bell

## Requirements

### R1: A program's bell reaches a watch that covers its pane, and names the pane

A BEL (byte 7) a program writes in a pane sends `pane.bell`, with that pane's identifier, to every `event watch` that would be sent another event of that pane: one watching the pane's session or `--all`, with `--for pane.bell` or no `--for`.

### R2: A bell is reported when no window is showing the pane

It holds with no app running and no client attached to the pane.

### R3: A byte 7 that only ends an escape sequence is not a bell

A title, or any other OSC sequence, ended by BEL sends no `pane.bell`, also when the sequence arrives in more than one read. A restart of an ended pane sends none of its own.

### R4: One pane sends at most one `pane.bell` in any second

A ring from a pane that has sent none in the last second is reported at once. Rings after it, within that second, are reported together, by one more `pane.bell`, when the second ends. The limit is each pane's own: one pane ringing does not delay another's report. The one exception to one a second is a report still held when the program ends, which is sent at once (R5). A run started again in the pane does not inherit the limit: its first ring is reported at once.

### R5: No ring goes unreported

The server holds a ring back for no more than 1 second. When the program ends with a report still held, `pane.bell` is sent before that pane's `pane.exited`. The one exception is a pane closed by a request while a report is held: nothing more is said about its bell.

### R6: A bell from before the watch began is not kept

A watch is sent no ring that was already reported, and none that is more than 1 second old when the watch begins. A ring still held under R4 when the watch begins is sent to it (C2).

### R7: Typing is not held up by a program that rings without stopping

While a program in one pane writes BEL without stopping, Ctrl-C typed into that pane ends it and a key typed into another pane is echoed by its program, each within 1 second.

### R8: A watching client that keeps reading is not disconnected by ringing

With a program ringing without stopping for a minute, an `event watch` whose output is being read is still connected at the end of it, and has received no more than one `pane.bell` for each second and one besides.

### R9: Nothing else changes

The other events, and a watch with no `--for`, behave as before apart from now including `pane.bell`. A bell changes no pane's or tab's status, record or label, and the window draws nothing for it.

## Design

The bell is carried the way a command mark is carried today: from the engine, through the kernel's terminal, to the pane's worker, to the server's one event thread.

- `crates/kernel/src/terminal.rs`: `drain_events` drops `Event::Bell` today. It records that a ring happened, one flag however many rings, and `Terminal::take_bell` (a new method) answers and clears it. `Terminal::start_again` writes its sequences with the `ESC \` terminator, so a restart records nothing (R3).
- `crates/server/src/bell.rs` (new): the one-a-second rule of R4 for one pane, given the time as a value: whether a ring is to be sent now, and if held, when it is due. The end of a program releases a held report and forgets when the last was sent (R4).
- `crates/server/src/pane.rs`: a `PaneEvent::Bell` variant. The pane's worker asks `take_bell` after `Terminal::write`, and adds the held report's time to the deadlines it already waits on (the screen tick and the look at what is in front). As with that look, the time is also checked before every command, because a program that never stops printing leaves no gap. There is a deadline only while a report is held, so an idle pane still never wakes. A held report is sent before `PaneEvent::Exited` (R5).
- `crates/server/src/runtime/events.rs`: `apply_event_locked` turns it into `TreeEvent::PaneBell` with `emit_pane_event`, which already scopes an event to the pane's session and says nothing for a pane that has closed.
- `crates/sdk/src/description/methods/event.rs`: the summary of `pane.bell` says that rings close together are one event, so `api show` says it too.

The limit is applied in the pane's worker, not where subscribers are written to, so a flood of BEL puts at most one message a second on the channel to the event thread, which has no bound.

Unchanged: the event's shape in `crates/sdk/src/tree_event.rs`, the CLI (which already accepts `--for pane.bell`), and the app, whose matches on `TreeEvent::PaneBell` in `window.rs` and `caption.rs` already do nothing. The protocol version does not change. The later bell status (`see-what-a-program-is-doing`, M2) can start from the same kernel signal.

This meets doc-8 R38 (M1) for the bell. It ends and changes no requirement in docs/spec or in an earlier intent's spec, and no decision record needs changing: decision-7 puts the bell as a status in the second release, and this spec draws none.

That the engine reports a BEL that ends an OSC sequence to nobody is what R3 requires and was not run for this spec; the plan has to prove it by test.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| The other events, and a watch with no `--for`, keep working as they do now, apart from now including bells. | R9 |
| Anything the app can do, the CLI can do, through one API (doc-1: "the server is the product"). | R1: the event is in the one API, and `event watch` receives it |
| A byte 7 that only ends an escape sequence, such as one that sets the title, is not reported as a bell. | R3 |
| The spec documents and decision records already accepted stay as they are, with their requirement numbers. | Design: none is changed or ended |

## Open questions from intent

### Q1: Should drawing the bell in the window come forward to M1?
- answer: answered

No (R9). This is the intent's recommendation, taken because the owner has said to take recommendations; he has not confirmed this one. doc-11 R82 and decision-7 point 1 put the bell as a status in the second release.

### Q2: How many events does a program that rings without stopping produce?
- answer: answered

One a second for each ringing pane (R4). Reporting close rings once is the intent's recommendation, taken on the owner's general instruction; the figure of 1 second is this spec's. The owner has confirmed neither (C1).

### Q3: Is a bell that rang before anyone was watching kept?
- answer: answered

No (R6). This is the intent's recommendation, taken on the owner's general instruction and not confirmed by him. R4's held report bends it by up to 1 second (C2).

### Q4: Should `steg pane wait` be able to wait for a bell?
- answer: answered

No. This is the intent's recommendation, taken on the owner's general instruction and not confirmed by him. doc-2 section 5 (Flags) keeps `exit` as the one condition in M1, and `event watch` is enough for doc-8 R38.

## Areas of concern

### C1: One second may be the wrong interval
- owner: Bruk Habtu

Nothing accepted gives a figure. A shorter one reports rings more separately and fills a stalled watcher's queue sooner; a longer one delays the second of two rings by longer. Proposed: 1 second.

### C2: A new watch can be told of a ring from just before it
- owner: Bruk Habtu

"Rings that come close together are reported once" and "a bell from before anyone was watching is not kept" meet when a ring is being held as a watch begins: a script could wake for a ring up to 1 second older than its watch. The other choice, holding nothing and dropping the later rings, would let a script miss a ring that happened while it was watching, which is worse for something that waits. Proposed: keep the held report (R4, R6).

### C3: A watcher that stops reading is still disconnected, and loses events
- owner: Bruk Habtu

The intent says a program that rings without stopping does not get a watching client disconnected. The server today closes a subscriber that has 256 frames waiting (`crates/server/src/outbound.rs`, `crates/server/src/runtime/events.rs`), and does not resend what it missed. Both cannot hold for a client that has stopped reading: at one event a second from one pane, its queue still fills after some minutes, sooner with more panes ringing. R8 meets the outcome only for a client that keeps reading, so for one that does not it is not met. Proposed: leave the rule as it is, which keeps the server's memory bounded and lets the client see its connection end rather than silently miss events. Whether events may be lost this way is the owner's to decide, and this spec changes nothing about it.

### C4: Typing into a flooding pane waits behind its output, bell or not
- owner: Bruk Habtu

A pane's worker takes input and output from one queue with no bound (`PaneCommand::Input` and `PaneCommand::PtyBytes`, `crates/server/src/pane.rs`), so a key can wait behind output not yet parsed. This design adds nothing to that wait, but R7 asks for 1 second in the ringing pane, and whether today's code gives that under a flood was not run. Proposed: the plan measures it first; if a flood of ordinary bytes misses it too, that is a fault of its own to raise, not to mend under this intent.
