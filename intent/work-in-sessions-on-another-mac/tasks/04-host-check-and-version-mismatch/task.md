---
kind: task
step: 4
delivers: [R8, R14, R16]
depends: [03-host-flag-on-every-command]
size: 3
---
# Task: host check, and a version mismatch that says what to do

## What to build

Step 4 of `intent/work-in-sessions-on-another-mac/plan.md` (R8, R14, R16 in `spec.md`). It builds on `cli/remote.rs` and `--host` (task 03).

1. `host.check` joins `crates/sdk/src/description/methods/host.rs` and is carried out by the calling client, as `server.start` is: the server's own answer to it is "not implemented", and `crates/steg/src/main.rs` sends it to a new `crates/steg/src/cli/host.rs`. It connects with `--no-autostart` and prints one outcome: usable; SSH failed, with what `ssh` said; `steg` not found; versions do not match; or usable with no server running and versions not compared (the relay's own status, the constant in `ssh.rs`). Anything but usable is status 4.
2. A version mismatch, for `host check` and for every `--host` command, comes from three places: a refusal in the hello (`crates/sdk/src/wire/handshake.rs`); exit 2 from a `steg` too old for `--stdio`, with the version it printed to standard error; and, when `crates/sdk/src/build_info.rs` is on `main`, a different build identity in a hello that was accepted.
3. The message names the host and both versions, says which Mac is older and what to do there. When the running server is the older side it says that restarting it ends every program running there and, through `crates/sdk/src/ending.rs`, what comes back. A different build with one protocol version still works and only gets the line.
4. Nothing is copied, installed, stopped or restarted.
5. `docs/spec/doc-2 - Spec-CLI.md` gains the `host check` row.

`build_info.rs` and `ending.rs` belong to steps 1 and 2 of the plan of `know-when-the-server-is-old-or-failing`; call them and write no second copy. If they are not on `main`, name protocol versions only and word a restart as ending every program with nothing coming back.

If `read-reference-docs-for-the-cli-and-api` is on `main` (`crates/steg/tests/reference_marks.rs` exists), run `just generate-reference`, commit the pages, and add its cases for `host.check`, whose "not implemented" answer from the server is deliberate.

## Done when

- `cli_remote.rs` shows each `host check` outcome with its stand-in `ssh`, and `check` leaves no server behind.
- A fake server with another protocol version and a `steg` that exits 2 to `--stdio` each give a message naming the host, the versions and the older side; so does another build identity, if `build_info.rs` is on `main`.
- A different build with the same protocol version still completes the command.
- No stop is sent to any server.
- `host check` against a saved host is the only `host` command that runs `ssh`.
- `just check` passes.
