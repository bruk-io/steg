---
kind: task
step: 1
delivers: [R1, R2, R3, R4, R5, R12, R13, R14, R15, R16, R17]
size: 5
---
# Task: --env on session new, tab new and pane split, kept in memory and never given back

## What to build

Step 1 of `intent/start-a-program-with-its-own-environment/plan.md`; the requirements are in that intent's `spec.md`. After it a person can run `steg pane split --env GREETING=hi`, and the same on `session new` and `tab new`, and read the variable in the new pane. It is a 5 because it crosses the sdk, kernel, server and command line and a mistake can print a secret. It is not split, so that no build ever takes a value it might repeat.

**Before starting.** Both of these must be on `main`, in this order; if either is not, stop and say so.

1. The pull request holding only the change to decision-1 that adds `repeats` to the parameter table. This task does not write it.
2. Step 5, "Several keys in one call", of `intent/send-a-prompt-or-interrupt-to-a-pane/plan.md`. It adds `repeats` to `Param` (`crates/sdk/src/description/shapes.rs`), makes `validate` (`description/request.rs`) accept one value or a non-empty list, and lets `crates/steg/src/cli/tree.rs` and `params.rs` repeat the flag. This task sets the field on `env` and changes nothing of the mechanism.

**Change these.**

- `docs/spec/doc-2 - Spec-CLI.md`: add `--env NAME=value` to the table of recurring flags (section 5) and to the rows for `session new`, `tab new` and `pane split` (section 8), saying that it repeats.
- `crates/sdk/src/description/methods/shared.rs`: add `env()`, a `Role::Flag`, `ValueKind::Text` parameter with `repeats` set. Its summary says it is not for secrets and that the shell's startup files may change a value. Add it to the three methods in `session.rs`, `tab.rs` and `pane.rs`. `VERSION` stays 1.0.
- `crates/steg/src/cli/tree.rs`, `add_param`: show this parameter's value as `NAME=value`, not `value_name`'s `text`.
- `crates/kernel/src/variables.rs` (new, exported from `lib.rs`): `GivenVariables`, a list of name and value pairs with a hand-written `Debug` that prints nothing of them, and no serde. `Pane` (`pane.rs`) gets a field for it, apart from `Program`. `Tree` (`tree.rs`) gets one method that sets it and `Pane` one that reads it. It goes when the pane does, including in `rollback_mint`.
- `crates/server/src/program_param.rs`: a pure `variables_from_request`. It reads a string or a list, splits at the first `=`, lets a later name replace an earlier one, and refuses no `=`, an empty name, a zero byte, and the names `STEG_SERVER`, `STEG_SESSION`, `STEG_TAB`, `STEG_PANE`, `STEG_BIN_DIR` and `STEG_ZDOTDIR`. A refusal is `BadRequest` (status 2) and names the variable by its place ("variable 2"), and by name only for those six. No message holds any other part of what was given.
- `crates/server/src/runtime/start.rs`: `start_and_dispatch` calls it beside the `cwd` check, before `dispatch` mints anything, and stores the result right after `tree.start_program`. `launch_spec` takes the pane's variables as an argument and appends them to a copy of `self.login.base_env`; that copy is what `zsh::variables` and the current `PATH` are read from and what the final list starts with. `try_run_again` passes `pane.variables()`.
- Same file, failures: for a pane with given variables, both the `pane::start` error arm and `handle.restart`'s replace the error with a message that names the program (the command's first word, or the shell) and not the cause.
- If the server log is on `main` (`crates/server/src/log.rs`): a failed start of a pane with given variables is never recorded from the source error. What is recorded is at most the fixed wording of the replaced message, without the program's name, since the log holds no commands (R16 of `know-when-the-server-is-old-or-failing`). The plan says to record the replaced message; the name is left out for that reason. No record holds a given name or value.
- If `restore-layout-after-restart` is on `main`: `GivenVariables` stays out of its saved file and out of anything else it writes.
- If `--file` is on `pane split` or `tab new` when this is built, refuse `--env` with `--file` as bad usage.

Nothing here reads a value from a file or standard input, shows a name or value back, writes one to disk, or changes how a shell pane is started (the spec's C1 to C4).

**Tests.** `crates/server/tests/env_param.rs` (new), with a real server, as `tests/pane_start.rs` does. `crates/steg/tests/cli_env.rs` (new) drives the real CLI against `fixture_server` with `/bin/sh` or `/bin/zsh` and a throwaway home, so no real person's startup files run. It needs a `[[test]]` with `required-features = ["fixtures"]` in `crates/steg/Cargo.toml`, and `--test cli_env` on the fixtures line of `check-packages` in the `justfile`. Use marked, made-up names and values, and never put a whole real environment into a failure message.

## Done when

- A command and a shell pane made by `session new`, `tab new` and `pane split`, each with two `--env`, read both values back (`cli_env.rs`).
- A value holding `=`, an empty value and a repeated name (the later wins) behave as the spec's R4 says; no `=`, an empty name and a zero byte are refused with status 2 and the tree is unchanged; a name alone never copies the client's value.
- Each of the six `STEG_` names is refused and the tree is unchanged.
- `--help` of the three commands shows `NAME=value` and says it is not for secrets and that startup files may change a value.
- A split and a new tab made from a pane given a variable do not have it.
- A command reads its variable on its first run and on two `pane.start` runs.
- A marked name and value appear in no `list` or `show` reply (with and without `--json`) and nothing `event.watch` sends.
- No refusal, and no failure to start or run again a command with a marked `PATH`, puts a given value in the message or on stderr.
- `env_param.rs` makes a pane with a marked name and value, fails to start one, and lets the layout be saved; it then finds neither in any file beside the socket, and `GivenVariables` is written nowhere. If `ServerConfig.state_dir` is on `main`, the test sets it to a temporary folder and searches every file there too, the log and the saved layout among them.
- doc-2 sections 5 and 8 name `--env`.
- `just check` passes.
