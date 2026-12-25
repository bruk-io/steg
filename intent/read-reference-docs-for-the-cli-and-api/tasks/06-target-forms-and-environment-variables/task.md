---
kind: task
step: 5
delivers: [R8]
depends: [03-cli-page-commands-and-exit-statuses]
size: 3
---
# Task: The CLI page gives the target forms and environment variables

## What to build

Step 5 of `intent/read-reference-docs-for-the-cli-and-api/plan.md` (spec R8). Task 03 made `docs/reference/cli.md`, rendered by `crates/steg/src/reference.rs`.

- New `crates/sdk/src/target_forms.rs`: each form a target can take (full identifier, `@` and a shortened one, a name, a position, `steg://local/...`) with its words and an example. `help_text` in `crates/steg/src/cli/tree.rs` builds its sentence from it, with the same text as now.
- A test in `crates/kernel/src/target.rs` builds a tree and resolves each example as the page says.
- New `crates/sdk/src/environment.rs`: each variable's name as a constant, and a table of its meaning and whether `steg` reads it or sets it in a pane. It holds those R8 names (`STEG_SERVER`, `STEG_SESSION`, `STEG_TAB`, `STEG_PANE`, `STEG_BIN_DIR`, `STEG_ZDOTDIR`, `NO_COLOR`, `XDG_RUNTIME_DIR`, `TMPDIR`, `USER`, `PATH`, `TERM`, `COLORTERM`, `ZDOTDIR`), plus `HOME` (`crates/app/src/window.rs`, `crates/server/src/login_env.rs`), `STEG_BINARY` (`crates/app/src/startup.rs`), `LOGNAME` where `login_env.rs` sets it, and any the code names by then.
- Replace the literals with the constants in `crates/server/src/{env,zsh,listen,login_env}.rs`, `crates/server/src/runtime/start.rs`, `crates/steg/src/cli/connect.rs`, `crates/sdk/src/local_socket.rs`, `crates/app/src/startup.rs` and `crates/app/src/window.rs`.
- New `crates/steg/tests/reference_environment.rs` reads the source under every `crates/*/src`, leaving out `#[cfg(test)]` modules, and fails on a capitals-and-underscores string literal that is not in the table (with a short, named list of those that are not variables), and on a `STEG_` name in `crates/server/src/zsh/` that is not. The app is not a dependency of `steg`, so for an app-only change it is `check-packages` in the full `just check` that runs it.
- `reference.rs` adds both sections to `cli.md`; regenerate it.

## Done when

- `cli.md` has a section on target forms, each with an example, and one on environment variables saying which are read and which are set in a pane.
- The kernel test resolves every example as the page says, and `--help` text is unchanged.
- `reference_environment.rs` passes, and the pull request shows it failing with an unlisted name added.
- `just check` passes.
