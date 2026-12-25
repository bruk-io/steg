---
kind: task
step: 3
delivers: [R10, R12]
depends: [02-cli-says-which-side-is-older]
size: 3
---
# Task: A refused server stop says what would end

## What to build

This is step 3 of `plan.md` in `intent/know-when-the-server-is-old-or-failing/`; its `spec.md` there holds the requirements. It builds on task 02, which gives `crates/sdk/src/ending.rs` and its wording of what comes back.

In `crates/steg/src/cli/connect.rs`, when `server.stop` is refused, the CLI reads `session.list`, `tab.list` for each session and `pane.list` for each tab, on the same connection, and prints its own message in place of the server's: the counts, what comes back (the function in `ending.rs`, for the refusing server) and `--force`. A pane counts as running when `blocks_close` is true and as unknown when it is absent. The counting and the wording ("2 programs are still running", "At least 2 programs are still running", "Programs may be running", or that nothing is running) are pure functions in `ending.rs`. `count` in `crates/app/src/closing.rs` calls them for its non-zero cases, so the close question and this agree.

A failed read follows R12: no exact number that was not read, "programs may be running", and the refusal is still printed with exit status 1. If `session.list` fails there are no numbers, and the message says sessions exist. If a later read fails, keep the count of sessions and give the programs already known as "at least N". It must work against older servers. The server's own error and `api call server.stop` are unchanged. `docs/spec/doc-2 - Spec-CLI.md` section 8 says what the refusal says.

## Done when

- `crates/steg/tests/server_show_stop.rs`: with two sessions holding a running and an ended program, `steg server stop` prints the exact expected words, names `--force` and exits 1.
- `crates/steg/tests/cli_server_age.rs`: against a fake old server with no `blocks_close`, and one whose `session.list` or `pane.list` fails, the refusal is printed, claims no exact number that was not read, says programs may be running and exits 1.
- Unit tests in `ending.rs` cover zero, one, several, unknown panes and each failed read.
- The close question's words are unchanged for the cases it already had.
- `api call server.stop` gives the same error as before.
- `just check` passes.
