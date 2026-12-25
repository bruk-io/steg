---
kind: task
step: 2
delivers: [R4, R5, R8, R13]
depends: [01-server-show-gives-build-identity]
size: 3
---
# Task: The CLI says which side is older

## What to build

This is step 2 of `plan.md` in `intent/know-when-the-server-is-old-or-failing/`; its `spec.md` there holds the requirements. It builds on task 01, which gives `crates/sdk/src/build_info.rs` (the pure comparison) and `ServerHello.build`.

`connect_and_handshake` (`crates/steg/src/cli/connect.rs`) compares the hello it already parses and writes one line to standard error when the two are not the same build. Every command that talks to a server, `api call` and `event watch` included, goes through it once, so there is one notice per invocation. No request is added, and nothing on standard output or the exit status changes. For an older server the line names `steg server stop`, never `--force`, and says what a restart ends. For a newer one it says the CLI is older and names no step.

What a restart ends and what comes back is worded by one pure function in `crates/sdk/src/ending.rs` (new), used here, by the refused `server stop` (task 03) and later by the window. It takes what the running server says comes back. Today the only value is "nothing": every session, tab, split and running program ends and none comes back. `restore-layout-after-restart` owns the rule, and its work adds the other values.

Nothing added here stops or restarts a server.

## Done when

- `crates/steg/tests/cli_server_age.rs`, against a fake server built from `accept_or_refuse` with an older identity and with none, sees exactly one line on standard error for a plain command, `--json`, `-q` and `event watch`, with standard output and exit status equal to the same run against a same-build server.
- A same-build server prints nothing (negative control).
- A newer server: the line says the CLI is older and names no restart.
- The older-server line names `steg server stop`, does not contain `--force`, and says every session and program ends.
- After each command the fake server has received no `server.stop`.
- Unit tests of `ending.rs` show that a server that says nothing about restoring is told as losing everything.
- `just check` passes.
