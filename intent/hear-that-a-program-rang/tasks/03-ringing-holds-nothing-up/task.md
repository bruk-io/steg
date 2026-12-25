---
kind: task
step: 3
delivers: [R7, R8]
depends: [01-measure-typing-under-a-flood, 02-a-bell-reaches-a-watch]
size: 3
---
# Task: A program that rings without stopping holds nothing up

## What to build

Step 3 of `intent/hear-that-a-program-rang/plan.md`, delivering R7 and R8 of its spec: a program that rings without stopping does not hold up typing and does not get a reading watcher disconnected. It can be tried by hand: run the flood in one pane, type in another, and watch the event lines arrive one a second.

It needs the helper from `01-measure-typing-under-a-flood` and the event from `02-a-bell-reaches-a-watch`.

In `crates/steg/tests/cli_send_and_watch.rs`:

- Run the flood helper with byte 7 (`tr "\0" "\007"`), with an `event watch --for pane.bell` reading all the while. Assert that a key typed into another pane is echoed within 1 second, and that Ctrl-C typed into the ringing pane brings its `pane.exited` within 1 second.
- Add a test that reads the watch for 5 seconds of flood: the watch is still connected, and has printed no more lines than whole seconds elapsed and one.

Run the full minute of R8 once by hand with the same commands, and post the line count and that the watch is still running on the pull request.

These are wall-clock bounds on a machine also running other tests. Report a failure with its times; do not hide it with a longer bound or a retry. If a bound fails, the fix belongs in `crates/server/src/pane.rs` or `crates/server/src/bell.rs`. A change to the pane's input queue (C4) or to when a subscriber is closed (C3, `crates/server/src/outbound.rs`) is not part of this intent and goes to the owner. A watcher that has stopped reading is still closed once 256 frames wait; that is left as it is.

## Done when

- A test shows that, while one pane writes BEL without stopping and a watch reads, a key typed into another pane is echoed within 1 second and Ctrl-C ends the ringing pane within 1 second (R7).
- A test reads the watch for 5 seconds of flood and finds it still connected, with no more than one line for each whole second elapsed and one besides (R8).
- The pull request records the hand-run minute: the line count, at most 61, and the watch still connected at the end.
- No bound is above 1 second and nothing is retried.
- Neither the pane's input queue nor `crates/server/src/outbound.rs` changes.
- `just check` passes.
