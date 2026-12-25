---
kind: task
step: 5
delivers: [R7, R14]
depends: [01-describe-the-new-commands-in-doc-2, 05-kernel-command-log]
size: 3
---
# Task: steg pane show says how many commands a shell has started

## What to build

The second of two parts of plan step 5: the server, the record and the CLI, over `05-kernel-command-log`. A person can try it: `steg pane show` gives `COMMANDS:` and it goes up by one for each typed command.

- `crates/server/src/pane.rs`: the worker sends the log's queued reports as a new `PaneEvent`.
- `crates/server/src/runtime/events.rs` records them in `crates/kernel/src/pane.rs` (through `tree.rs`): the count, whether one is running, the latest ended one's number and exit code.
- `PaneRecord` (`crates/sdk/src/record.rs`) gains `commands: Option<u64>` with `#[serde(default)]`, `None` for a pane that cannot report (a program pane, a shell other than zsh, a zsh steg added no marks to).
- `pane_fields` (`crates/sdk/src/description/methods/pane.rs`) gains the field and `record_for` (`crates/server/src/dispatch/pane.rs`) fills it.
- `crates/server/src/dispatch/outcome.rs` and the app's `PaneRecord` literals (`crates/app/src/`) only need the new field.

If `read-reference-docs-for-the-cli-and-api` is on `main` when this is built, run `just generate-reference` and include what it writes.

## Done when

- New `crates/server/tests/command_wait.rs`, real zsh: `commands` is 0, then 1, then 2.
- `commands` is null for a `pane split -- sleep` pane and for a bash login shell.
- A printed `133;C` and `133;D;0`, with no token or a wrong one, leave `commands` unchanged while the pane's status still moves.
- `pane show` and `pane list` give the field, and an older record without it still decodes.
- `just check` passes.
