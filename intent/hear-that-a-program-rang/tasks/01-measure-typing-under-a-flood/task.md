---
kind: task
step: 1
delivers: []
size: 3
---
# Task: Measure whether typing gets through a flood of ordinary output

## What to build

Step 1 of `intent/hear-that-a-program-rang/plan.md`: the measurement that area of concern C4 of the spec asks for, made before any bell code. It adds a test and a test helper, and changes no product code.

A pane's worker takes input and output from one queue with no bound (`PaneCommand::Input` and `PaneCommand::PtyBytes`, `crates/server/src/pane.rs`), so a key can wait behind output not yet parsed. R7 of the spec will ask for typing to get through within 1 second while a program rings without stopping. This task finds out whether a flood of ordinary bytes already misses that.

In `crates/steg/tests/cli_send_and_watch.rs`, beside `start_cat` and `wait_for_screen`, add a test with two panes in one session: one whose program is `/bin/sh -c 'exec tr "\0" a </dev/zero'`, one running `/bin/cat`. After the flood has run for a few seconds, assert with `steg event watch` and `steg pane capture` that:

- a key sent to the `cat` pane is on its screen within 1 second;
- Ctrl-C sent to the flooding pane brings its `pane.exited` within 1 second.

`--key` has no `ctrl` name (`key_names` in `crates/sdk/src/keys.rs`), so send the byte: `steg pane send <pane> --text` with the one character U+0003 as the argument. `send_bytes` in `crates/server/src/runtime/input.rs` passes text through as it is.

Write the flooding program and the timing as a helper that takes the byte to flood, so that the task `03-ringing-holds-nothing-up` reuses it with byte 7.

Run it with `just test` and record the two times on the pull request.

If the ordinary flood misses 1 second, stop. C4 says that is a fault of its own to raise with the owner, not one to mend under this intent, and R7 cannot be shown until it is mended. Report the times. Do not raise the bound and do not add a retry.

## Done when

- `crates/steg/tests/cli_send_and_watch.rs` has a two-pane test that floods one pane with ordinary bytes and asserts both 1 second bounds.
- The flooding program and the timing are a helper that takes the byte to flood.
- The pull request records both measured times.
- The test passes with the bounds at 1 second, with no retry. If it cannot, the pull request is not marked ready and the times have gone to the owner.
- No file outside test code changes.
