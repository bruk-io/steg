---
kind: task
step: 3
delivers: [R8]
depends: [03-show-a-text-file]
size: 3
---
# Task: An ended viewer can be started again

## What to build

Plan step 3. `pane start`, and Return in an ended viewer, show the file again, checked again first (R8). Replace the refusal that task 03 put on `pane start` for a viewer.

`try_run_again` in `crates/server/src/runtime/start.rs` takes the state lock before it finds the pane, and only the pane holds the viewer's path, so a viewer takes two locks:

1. Under the lock, find the pane, make today's checks, and read its `viewing` path and run number.
2. Release the lock. Open and check the file (`viewer.rs`).
3. Take the lock again. Confirm the pane is still there, its path and run number are the same and it is still ended; otherwise refuse, as for a pane that is gone or running. Then start, handing `launch_spec` the checked handle.

No open or read of the file happens under the lock, so a file on a hung mount stalls only its own request. Write the two halves as two functions, so a test can close or restart the pane between them. A command pane that is not a viewer keeps today's single lock.

## Done when

- `cli_show_file.rs`: send `q`, wait for exit, `pane start`, and the file is read from the same identifier.
- A `runtime/start.rs` test closes the pane, and another restarts it, between the two halves: the request is refused and nothing is started.
- A viewer whose file is now missing or not text is refused with status 1 and the pane stays ended.
- A command pane that is not a viewer is started under one lock as before.
- `just check` passes.
