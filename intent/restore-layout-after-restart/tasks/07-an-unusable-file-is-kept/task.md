---
kind: task
step: 6
delivers: [R1, R2, R3, R7, R8, R9, R10, R20, R21, R23]
depends: [03-the-layout-is-saved-after-each-change]
size: 3
---
# Task: A saved layout that cannot be used is kept, and server show says why

## What to build

The first of two tasks for step 6 of `intent/restore-layout-after-restart/plan.md` (R20, R23; spec C4): what a server does with the file it finds, before anything restores from it. The plan keeps these in one step because restore must not ship without the handling of a bad file, so this half lands first and the restore itself is `08`.

- At server start, in `crates/server/src/runtime/restore.rs` (new), called from `listen::run` after `bind_server_address` and before the idle wiring and the accept loop: load the layout file through `saved.rs`. Restore nothing yet.
- Before the first save, the bytes read are written as the restored copy, when they held a session. If that write fails, nothing is saved over the layout and `server show` says saving is failing. A file with no session leaves the earlier copy.
- A file that is damaged, cut short or of an unknown format is renamed to the unreadable copy; one refused by `state_dir.rs` is left and not written over for that server's life. `server show` gives what happened, why and the path (`ServerRecord`, `server_fields()`, `dispatch/server.rs`, `outcome.rs`).
- A newer copy of one kind replaces the older; nothing else is deleted.

## Done when

- With a truncated, garbled, future-format or refused file the server starts with no sessions, the file is kept, and `steg server show` says why and where.
- A refused file is byte for byte unchanged after the server has had changes and stopped.
- After a start with a file that holds a session, the restored copy is byte for byte that file, also after further changes; a file with no session leaves the earlier copy.
- When the copy cannot be written, the layout file is not written over and `server show` says saving is failing.
- At most one copy of each kind is on disk.
- `just check` passes.
