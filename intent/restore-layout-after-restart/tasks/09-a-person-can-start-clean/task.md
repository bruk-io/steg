---
kind: task
step: 7
delivers: [R14]
depends: [08-a-new-server-restores-the-layout]
size: 2
---
# Task: server start --no-restore starts with none of the saved layout

## What to build

Step 7 of `intent/restore-layout-after-restart/plan.md` (R14).

- `server start` gains the switch `restore` (`crates/sdk/src/description/methods/server.rs`), on when not given, with a summary for `--no-restore`. The CLI makes both `--restore` and `--no-restore` from the one name (doc-2 section 5).
- `run_server_start` (`crates/steg/src/main.rs`) reads `restore` with a default of true and passes it to `ServerConfig`.
- With it off, the layout file is renamed to the discarded copy before anything is loaded (`crates/server/src/runtime/restore.rs`). The identifier mark stays.
- With a server already on the socket, `server start --no-restore` says so and exits 1, changing nothing. Without the switch it exits 0 as today.

A person can try: `steg server start --no-restore`.

## Done when

- `server start --no-restore` gives a server with no sessions, and the discarded copy equals the old file.
- With a server already running it exits 1, says so and changes nothing; `server start` without it still exits 0.
- An identifier from before is still refused with status 3.
- `server start --help` shows the switch.
- `just check` passes.
