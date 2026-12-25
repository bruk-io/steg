---
kind: task
step: 3
delivers: [R1, R2, R15, R16, R17, R19, R20, R21]
depends: [01-describe-the-new-commands-in-doc-2, 02-edit-claude-settings-safely]
size: 5
---
# Task: steg hook set, show and unset

## What to build

Plan step 3. `steg hook set`, `show` and `unset`, over the module built by `02-edit-claude-settings-safely`. A person can try it: run `steg hook set`, start Claude Code in a pane and ask it which pane it is in. A 5 because it crosses the API description, the server and the CLI. Not split: none of those can be tried without the others.

API: new `crates/sdk/src/description/methods/setup.rs` with `hook.show`, `hook.set`, `hook.unset`, listed in `methods/mod.rs`, a `hook` entry in `nouns.rs`, the pairs added in `methods/tests.rs`. Parameters: `config_dir` (flag, path) and, on `set` and `unset`, the switch `dry_run`. `set` and `unset` return `Returns::Text`, empty unless `dry_run`, so success prints nothing. `show` returns a record `state`, `folder`, with `state` first so `-q` prints it: `not installed`, `installed` or `older`. One new `ErrorCode` for a refusal (exit 1) in `description/shapes.rs` and `errors.rs`; its message names the file and the folder.

Server: `Runtime::handle` (`crates/server/src/runtime/mod.rs`) answers these methods on the resolved request, so `api call` reaches them, without the state lock and under a mutex of their own, so two calls cannot interleave. Add them to the handled list in `dispatch/mod.rs`.

CLI: in `crates/steg/src/cli/connect.rs`, beside `pane_send::fill_text`, fill `config_dir` from `CLAUDE_CONFIG_DIR` for these methods when the flag is absent, and make a relative `--config-dir` absolute.

If `read-reference-docs-for-the-cli-and-api` is on `main` when this is built, run `just generate-reference` and include what it writes.

## Done when

- `steg hook set` then `show` says `installed` and names the folder; `unset` then `show` says `not installed`; a test of the classification covers `older` (only one line has been written so far).
- `set` and `unset` print nothing on success; `--dry-run` prints the change and writes nothing.
- R16: a `claude_setup.rs` test where `show`, in each state a file can be put in and with the configuration folder missing, creates nothing and changes no file's bytes or modification time.
- Tests in `claude_setup.rs` and new `crates/steg/tests/cli_setup.rs` prove the folder order (`--config-dir`, the caller's `CLAUDE_CONFIG_DIR`, the server's, `~/.claude`), and that `show`, `--dry-run` and a refusal name the folder used.
- `cli_setup.rs` calls each of the three methods through `steg api call`, and `cli_drift.rs` passes unchanged.
- Nothing is written on install, first run, server start or app start, proven by a test for server start.
- The pull request records a live run: Claude Code started in a pane after `steg hook set` names its pane.
- `just check` passes.
