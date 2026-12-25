---
kind: task
step: 5
delivers: [R12, R17, R21]
depends: [04-server-says-what-a-pane-shows, 02-record-rules-text-and-flood]
size: 5
---
# Task: A tab's ring follows what its panes show, and a pane sends at most ten status events a second

## What to build

Plan step 5 (R12, R17, R21). Start only once tasks 02 and 04 are on `main`: the report flood of R21 relies on task 02's 100ms batches and `compact` in the pane worker, which bound what reaches the event thread. It is a 5 for the timing: a held change, its deadline and two event kinds sharing one budget. It is not split, since the tab event has to be inside the limit from the day it exists.

- `crates/kernel/src/tab.rs`: `rank` orders waiting, failed, bell, finished, running; ties go to the newer, running panes included (decision-7 point 3; the design differs, spec C4, and decision-7 is followed).
- `crates/server/src/runtime/events.rs`: task 04's helper also reads what the tab shows and emits `tab.status_changed` (`tab`, `shown_status`) only if the ring's pane changed. `crates/server/src/runtime/arrangement.rs` sends it when a close or a move changes a tab's ring. `tab show` keeps `shown_status`; `crates/sdk/src/description/methods/tab.rs` and `event.rs` describe the event. doc-14 names this event and nothing sends it today.
- R21: the helper holds the limit, so reports, typed-command marks and tab events share one budget for each pane. One change may emit two events, so at most one change of a pane goes through in 200ms (at most ten events in any second). A later change inside that time is held, and when it ends the helper compares what was last sent with what the pane and tab then show and sends the difference, so the last state is always sent. The held deadline joins `next_status_deadline`, and a closed pane's is dropped. The 200ms is one constant in `events.rs`. It holds typed-command status too: a command that ends within 200ms of starting is told finished up to 200ms late.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- `steg event watch --all` beside a loop that prints `133;C` and `133;D` marks shows a limited stream that ends in the last state.
- Unit tests in `tab.rs` cover the order and ties, and `crates/server/tests/dispatch/tab.rs` covers the ring after a close and a move (R12).
- `crates/server/tests/events.rs` shows each state reaching `pane.status_changed` and `tab.status_changed`, and `pane show` and `tab show` agreeing (R17).
- `crates/steg/tests/cli_send_and_watch.rs` runs two 5-second floods with a watch reading, one of reports that change the tab's ring and one of printed `133;C` and `133;D` marks: `pane.status_changed` and `tab.status_changed` together are no more than ten a second and two besides, the last state is seen, the watch stays connected and the other pane echoes within 1 second (R21).
