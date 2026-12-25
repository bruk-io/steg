---
kind: task
step: 5
delivers: [R15, R16]
depends: [04-log-server-starts-and-stops]
size: 5
---
# Task: The server writes why it failed

## What to build

This is step 5 of `plan.md` in `intent/know-when-the-server-is-old-or-failing/`; its `spec.md` there holds the requirements. It builds on task 04, which gives `crates/server/src/log.rs`, the state folder, `crates/steg/tests/server_log_process.rs` and `crates/server/tests/server_log.rs`. It is a 5: a panic hook in the server's start, records at error sites in four files, and the rule that no message text reaches the file. It is not split because the hook and the error records share the record type and its proof that nothing private is written.

- `log.rs` gains two records: an error (one of steg's fixed wordings, the `ErrorKind`, the OS error number) and a panic (file and line). A panic's file path is cut to the path inside the repository, or the dependency's folder name and the path inside it; anything it cannot cut becomes the file name alone. No payload and no error's own message is taken (spec C1). The function that installs the panic hook is public in `log.rs`, so that a fixture can call it. Nothing in the hook may panic, and every write ignores its error.
- `run_server_start` (`crates/steg/src/main.rs`) installs the panic hook once this process has become the server, and records what it now only prints: a fallback login environment, a failed detach and an `Err` from `run`. A process that did not become the server appends its failure to start.
- `crates/server/src/listen.rs` records the accept errors it retries or ends on; `pane.rs` records a failed read from a pseudo-terminal and a failed wait for its program, and `program_input.rs` a failed write, all of which are dropped now.
- `panic_fixture` (`crates/steg/tests/fixtures/panic_fixture.rs`, a `[[bin]]` in `crates/steg/Cargo.toml` with `required-features = ["fixtures"]`) installs the hook for a log in a folder it is given and panics with a marker message.

## Done when

- Unit tests of the formatter and the path cutting pass.
- `crates/steg/tests/cli_log.rs` (new, with `XDG_STATE_HOME` set to a temporary folder) forces a failure to start and finds the fixed wording and the error number in the log.
- `server_log_process.rs` runs `panic_fixture` and finds the panic logged with file and line and without its marker message.
- `crates/server/tests/server_log.rs` runs a session with a marker in the label, folder, command, typed text, output and environment, causes an error, and finds no marker in the log.
- No record variant takes free text.
- `just check` passes.
