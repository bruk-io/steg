---
kind: task
step: 6
delivers: [R21, R22]
depends: [04-log-server-starts-and-stops]
size: 3
---
# Task: steg log show

## What to build

This is step 6 of `plan.md` in `intent/know-when-the-server-is-old-or-failing/`; its `spec.md` there holds the requirements. It builds on task 04, which gives `crates/server/src/log.rs`, `state_dir.rs` and the state folder. It does not need task 05. `crates/steg/tests/cli_log.rs` may already exist from task 05; add to it, or create it.

`crates/sdk/src/description/methods/log.rs` (new) declares `log.show`, a record of `path`, `running` and `text` (both files, oldest first), with `path` first so `-q` prints it. `nouns.rs` gains `log`, `methods/mod.rs` includes it, the tests in `methods/tests.rs` follow, and `crates/server/src/dispatch/mod.rs` lists it among the methods intercepted before dispatch, because reading a file is I/O. `crates/server/src/connection.rs` answers it with `running` true, reading through `log.rs` on the connection's thread, outside the runtime's lock.

`crates/steg/src/cli/log.rs` (new, in `cli/mod.rs`), dispatched from `main.rs` as `server.start` is, connects without autostart. When no server answers, or it refuses the method, it reads the files itself with the same function, with `running` false in the first case and true in the second. With no log the text is empty, the path is named and the status is 0. A plain `log show` prints the text as lines. The path printed comes from whoever read the file, so it says which state folder was used. `docs/spec/doc-2 - Spec-CLI.md` section 3 gains the noun `log` and section 8 gains `log show`.

## Done when

- `crates/steg/tests/cli_log.rs` covers: no log; server stopped; server running; both files in order; `-q` and `--json`; `api call log.show`; a fake server that refuses the method.
- The same tests check `running` in each case.
- A test shows that `log show` started no server.
- `just check` passes.
