---
kind: task
step: 2
delivers: [R6, R7, R8, R9, R10, R11]
depends: [01-give-a-pane-variables-of-its-own]
size: 3
---
# Task: A given PATH, TERM, COLORTERM or ZDOTDIR does what the spec says

## What to build

Step 2 of `intent/start-a-program-with-its-own-environment/plan.md`; the requirements are in that intent's `spec.md`. Task 01 has added `--env` and passes the pane's variables to `launch_spec` (`crates/server/src/runtime/start.rs`), which appends them to a copy of the login environment. After this task a given `PATH`, `TERM`, `COLORTERM` or `ZDOTDIR` does what the spec says.

- **`PATH`.** `launch_spec` reads the last `PATH` of the merged environment, not the first. When the given `PATH` is empty it passes `None` to `pane_environment` (`crates/server/src/env.rs`), so no trailing `:` follows steg's folder. With no `PATH` given, what it passes is what it passes today. `portable-pty` looks a bare command up in the environment's `PATH`, so the lookup needs no code.
- **`TERM` and `COLORTERM`.** Push each of `PANE_TERM` and `PANE_COLORTERM` only when that name was not given. A value from the login environment is still replaced, as today. Fix the order described in `launch_spec`'s comment and in `env.rs`'s module comment.
- **`ZDOTDIR`.** `zsh::variables` already takes the last one in the environment it is handed, so the merged copy is enough. Add the test.
- **Tests.** A test in the `mod tests` of `runtime/start.rs` compares the whole `LaunchSpec.env` with and without given variables, for a command and for a shell. The rest go in `crates/server/tests/env_param.rs` and `tests/zsh.rs`, with marked, made-up values and no whole real environment in a failure message.

How a shell pane is started does not change. A test of the startup files sets the name in `.zshrc`, because a shell pane does not read `.zprofile`.

## Done when

- A given `PATH` is read back from the pane with steg's folder first, and an empty one gives steg's folder alone with no trailing `:`.
- A command found only in a folder the given `PATH` names starts.
- A given `TERM` and a given `COLORTERM` replace steg's.
- With `ZDOTDIR` given to a zsh shell pane, the files in it load and a typed command shows its status where it does without it.
- The whole environment built with a given variable differs from the one without only in that name, apart from the `PATH` and `ZDOTDIR` rules; with none given it is what it was before.
- A shell pane given a variable closes when its shell exits, closes without `--force` when idle, and shows a typed command's status.
- A `.zshrc` that sets the given name wins over the given value.
- `just check` passes.
