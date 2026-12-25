---
kind: task
step: 6
delivers: [R6, R8, R11, R13]
depends: [06-pane-record-says-commands]
size: 5
---
# Task: steg pane wait --for command answers with the number and exit code

## What to build

Plan step 6: `steg pane wait <pane> --for command --after <n> --timeout <seconds>`, answering with the command's number and exit code. A person can try it: read `commands`, send a command, wait, see the exit code. A 5 because of the ordering between a command ending and a wait being registered, across the sdk, server and CLI. Not split: the condition cannot be tried without its answer and printing. The command's output is not filled here; it is plan step 7, which is not yet cut.

- `pane.wait` (`crates/sdk/src/description/methods/pane.rs`) gains the choice `command` and the flag `after`. `WaitResult` (`crates/sdk/src/record.rs`) makes `exit_code` optional and adds `command`, `output` and `complete`, the last three left off the wire when absent, so `--for exit` answers as today. `exit_code` stays the first field.
- `register_wait` (`crates/server/src/runtime/wait.rs`) refuses as `BadRequest`: `command` without both `after` and `timeout`, `after` with `exit`, and a negative `after`. A `PendingWait` records its condition.
- For `command`: a pane with no `commands` is refused at once with a new error (exit 1) giving the reason `zsh::variables` gives and naming `pane split -- <program>`. If command `n + 1` has ended and is still the latest ended, answer at once; if a later one has ended, fail with a second new error. Otherwise wait.
- The report arm in `runtime/events.rs` resolves waits for `n + 1`; the exit arm resolves only `exit` waits with a code. Close, exit of a shell pane and disconnect clear command waits as they do exit waits (`runtime/close.rs`, `connection.rs`).
- `crates/steg/src/cli/output.rs`: a record field named `command`, `output` or `complete` that is absent from a `pane.wait` reply is not printed.

If `read-reference-docs-for-the-cli-and-api` is on `main` when this is built, run `just generate-reference` and include what it writes.

## Done when

- `command_wait.rs`: a wait for a command that already ended answers at once; a quick command sent after reading `commands` is not missed.
- `false` answers exit code 1 and the wait itself exits 0; a Ctrl-Z'd command answers with no exit code.
- New `crates/steg/tests/cli_command_wait.rs`: missing `--after` or `--timeout`, and `--after` with `--for exit`, are status 2.
- A program pane and a bash login shell are refused at once, status 1, naming the reason and `pane split -- <program>`.
- `--after 0` after two commands fails; `exit` typed while waiting fails as `--for exit` does; a mark with no token or a wrong token does not end the wait.
- Plain `pane wait --for exit` output is unchanged (`crates/server/tests/pane_wait.rs` and the CLI tests pass).
- `just check` passes.
