---
kind: plan
---
# Plan: A person or script can start a pane with environment variables of its own

## Files that change

- docs/spec/doc-2 - Spec-CLI.md
- crates/sdk/src/description/methods/shared.rs
- crates/sdk/src/description/methods/session.rs
- crates/sdk/src/description/methods/tab.rs
- crates/sdk/src/description/methods/pane.rs
- crates/kernel/src/variables.rs (new)
- crates/kernel/src/lib.rs
- crates/kernel/src/pane.rs
- crates/kernel/src/tree.rs
- crates/server/src/program_param.rs
- crates/server/src/env.rs
- crates/server/src/runtime/start.rs
- crates/server/tests/env_param.rs (new)
- crates/server/tests/zsh.rs
- crates/steg/src/cli/tree.rs
- crates/steg/tests/cli_env.rs (new)
- crates/steg/Cargo.toml
- justfile

## Order of work

**What must land first.** Neither step starts until both of these are on `main`, in this order. `send-a-prompt-or-interrupt-to-a-pane` owns a parameter that repeats; its plan is pull request 469, not yet accepted.

1. The pull request holding only the change to decision-1 that adds `repeats` to the parameter table. That plan names it, and this plan does not write it.
2. Step 5 of that plan, "Several keys in one call". It adds `repeats` to `Param` (`crates/sdk/src/description/shapes.rs`), makes `validate` (`description/request.rs`) accept one value or a non-empty list, and lets `crates/steg/src/cli/tree.rs` and `params.rs` repeat the flag, sending one value as a string and several as a list. This plan sets the field on `env` and changes nothing of the mechanism.

The spec also needs a doc-2 change. It is not a decision record, so step 1 makes it. The API's minor version is settled here: `VERSION` (`methods/shared.rs`) stays 1.0. It is also the `since` of every method, clients compare only the major part, and an older server already refuses `env` as an unknown parameter.

The spec's concerns C1 to C4 are questions to the owner. No step waits on them: each step builds the behaviour the spec requires meanwhile. That is no reading from a file or standard input (C1), neither names nor values shown (C2), nothing written to disk (C3), and no change to how a shell pane is started (C4).

### Step 1: `--env` on the three commands, kept in memory and never given back
- delivers: R1, R2, R3, R4, R5, R12, R13, R14, R15, R16, R17

After this a person can run `steg pane split --env GREETING=hi`, and the same on `session new` and `tab new`, and read the variable in the new pane. The safety requirements come in the same step so that no build ever takes a value it might repeat.

- **doc-2.** Add `--env NAME=value` to the table of recurring flags (section 5) and to the rows for `session new`, `tab new` and `pane split` (section 8), saying that it repeats.
- **Description.** Add `env()` to `methods/shared.rs`: a `Role::Flag`, `ValueKind::Text` parameter with `repeats` set. Its summary says it is not for secrets and that the shell's startup files may change a value. Add it to the three methods in `session.rs`, `tab.rs` and `pane.rs`.
- **Command line.** In `add_param` (`crates/steg/src/cli/tree.rs`), show this parameter's value as `NAME=value` in place of `value_name`'s `text`.
- **Kernel.** `variables.rs` holds `GivenVariables`, a list of name and value pairs with a hand-written `Debug` that prints nothing of them, and no serde. `Pane` gets a field for it, apart from `Program`. `Tree` gets one method that sets it and `Pane` one that reads it. It goes when the pane does, including in `rollback_mint`.
- **Checking.** Add a pure `variables_from_request` to `program_param.rs`. It reads a string or a list, splits at the first `=`, lets a later name replace an earlier one, and refuses no `=`, an empty name, a zero byte, and the names `STEG_SERVER`, `STEG_SESSION`, `STEG_TAB`, `STEG_PANE`, `STEG_BIN_DIR` and `STEG_ZDOTDIR`. A refusal is `BadRequest` (status 2) and names the variable by its place ("variable 2"), and by name only for those six. No message holds any other part of what was given.
- **Starting.** `start_and_dispatch` calls it beside the `cwd` check, before `dispatch` mints anything, and stores the result right after `tree.start_program`. `launch_spec` takes the pane's variables as an argument and appends them to a copy of `self.login.base_env`. That copy is what `zsh::variables` and the current `PATH` are read from and what the final list starts with. `try_run_again` passes `pane.variables()`.
- **Failures.** For a pane with given variables, both the `pane::start` error arm and `handle.restart`'s replace the error with a message that names the program (the command's first word, or the shell) and not the cause.
- **Tests.** `crates/server/tests/env_param.rs`, with a real server, as `tests/pane_start.rs` does. `crates/steg/tests/cli_env.rs` drives the real CLI against `fixture_server` with `/bin/sh` or `/bin/zsh` and a throwaway home, so that no real person's startup files run. It needs a `[[test]]` with `required-features = ["fixtures"]` in `crates/steg/Cargo.toml`, and `--test cli_env` added to the fixtures line of `check-packages` in the `justfile`.

### Step 2: What steg sets itself, and what a shell pane does with a given variable
- delivers: R6, R7, R8, R9, R10, R11

After this a given `PATH`, `TERM`, `COLORTERM` or `ZDOTDIR` does what the spec says.

- **`PATH`.** `launch_spec` reads the last `PATH` of the merged environment, not the first. When the given `PATH` is empty it passes `None` to `pane_environment` (`env.rs`), so that no trailing `:` follows steg's folder. With no `PATH` given, what it passes is what it passes today. `portable-pty` looks a bare command up in the environment's `PATH`, so R6's lookup needs no code.
- **`TERM` and `COLORTERM`.** Each of `PANE_TERM` and `PANE_COLORTERM` is pushed only when that name was not given. A value from the login environment is still replaced, as today. Fix the order described in `launch_spec`'s comment and in `env.rs`'s module comment.
- **`ZDOTDIR`.** `zsh::variables` already takes the last one in the environment it is handed, so the merged copy from step 1 is enough. Add the test.
- **Tests.** A `mod tests` in `runtime/start.rs` compares the whole `LaunchSpec.env` with and without given variables, for a command and for a shell. `tests/env_param.rs` and `tests/zsh.rs` hold the rest.

## Risks

- **A value in a message is the worst failure (C1, C2).** It is in step 1, the riskiest step. `portable-pty` 0.9.0 puts the searched `PATH` into its spawn error (`cmdbuilder.rs`, `search_path`), and any later code that formats a `LaunchSpec` or a `Request` prints every value. `GivenVariables` hides itself. `LaunchSpec` still derives `Debug` over the whole environment, and nothing prints it today.
- **A pair without its own `--env`.** `--env A=1 B=2` makes `B=2` the target on `pane split` and `tab new`, and the "no such target" reply would show it. It was not given with `--env`, so R16 does not cover it, and clap's own message for an unexpected argument can do the same. Not changed here.
- **C1.** `steg api call pane.split` takes parameters on standard input and needs nothing more. No other way to read a value is built.
- **C3.** `restore-layout-after-restart` builds panes from a saved file. Whichever lands second keeps `GivenVariables` out of it, which its having no serialised form makes the default.
- **C4.** A test of R11 sets the name in `.zshrc`. One in `.zprofile` would not show it, because the shell pane does not read that file.
- **The server's log.** `know-when-the-server-is-old-or-failing` owns it (its R16 forbids environment values). Whichever lands second records the replaced message of a failed start, never the source error, and adds the log to R17's search.
- **A file viewer.** `show-a-file-beside-your-work` says `--env` with `--file` is bad usage. If `--file` is on `main` when step 1 is built, step 1 adds that refusal. Otherwise that intent adds it.
- **Shared files.** Other open plans change `methods/pane.rs`, `tree.rs`, `runtime/start.rs` and doc-2. These are ordinary merge conflicts, with builds done one at a time.
- **Test leaks.** The tests use marked, made-up names and values, and never dump a whole real environment into a failure message.

## Proof

`just check` passes after each step.

- R1: `crates/steg/tests/cli_env.rs`: `session new` with two `--env`, for a command and for a shell pane, each reading both back from the program.
- R2: the same file, the same two cases for `tab new`.
- R3: the same file, the same two cases for `pane split`.
- R4: `crates/server/tests/env_param.rs`: a value holding `=`, an empty value, a repeated name, no `=`, an empty name and a zero byte, a name alone set in the client's environment, and the tree unchanged after each refusal. `cli_env.rs` checks status 2.
- R5: `env_param.rs`: each of the six names is refused and the tree is unchanged.
- R6: `env_param.rs`: a given `PATH` and an empty one read back from the pane, and a command found only in a folder the given `PATH` names.
- R7: `env_param.rs`: a given `TERM` and a given `COLORTERM`.
- R8: `crates/server/tests/zsh.rs`: `ZDOTDIR` given to a shell pane, its files load and a typed command shows its status, against the same home without it.
- R9: the test in `crates/server/src/runtime/start.rs` that compares the whole environment.
- R10: `env_param.rs`: a shell pane given a variable closes when its shell exits and closes without `--force` when idle. `zsh.rs`: a typed command in it shows its status.
- R11: `zsh.rs`: a `.zshrc` that sets the given name wins.
- R12: `cli_env.rs`: `--help` of the three commands says both things and shows `NAME=value`.
- R13: `env_param.rs`: a split and a new tab from a pane given a variable do not have it.
- R14: `env_param.rs`: a command reads the variable on its first run and on two `pane.start` runs. Return in the window sends the same `pane.start`.
- R15: `env_param.rs`: after making panes with a marked name and value, search every `list` and `show` reply and everything `event.watch` sends. `cli_env.rs` searches `list` and `show` output with and without `--json`.
- R16: `env_param.rs` and `cli_env.rs`: each refusal of R4 and R5, and a command that cannot be started with a marked `PATH`, on first start and on run again, searching the message and stderr.
- R17: review that `GivenVariables` is written nowhere, and `env_param.rs` searches every file beside the socket for the marked value.
