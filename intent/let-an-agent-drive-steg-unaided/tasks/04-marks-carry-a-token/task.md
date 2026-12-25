---
kind: task
step: 4
delivers: [R14]
size: 3
---
# Task: steg's zsh marks carry a token only steg's zsh knows

## What to build

Plan step 4. Spec R14 and concern C1. Nothing a person sees changes.

- `crates/server/src/zsh.rs`: `variables` returns the variables with a token, or the reason it adds none (not zsh, `/etc/zshenv` mentions `ZDOTDIR`, steg's folder not usable). The token is 16 bytes of `/dev/urandom`, made in `crates/server/src/random.rs`, passed as `STEG_ZTOKEN`.
- `crates/server/src/zsh/zshenv`: move `STEG_ZTOKEN`, outside the interactive test and before the person's `.zshenv`, into an unexported `_steg_token`, and unset the variable. `_steg_preexec` sends `133;C;k=<token>`; `_steg_precmd` sends `133;D;<code>;k=<token>`, or `133;D;k=<token>` when stopped. The engine ignores the extra option, so statuses behave as now.
- `crates/server/src/runtime/start.rs` (`launch_spec`) hands the token to the pane's worker (`crates/server/src/pane.rs`) beside the `LaunchSpec`, on start and on run again. The worker gives it to its `Terminal` (`crates/kernel/src/terminal.rs`), which keeps it and does nothing else with it yet.

If `start-a-program-with-its-own-environment` is on `main` and refuses given `STEG_*` variables, add `STEG_ZTOKEN` to its list.

## Done when

- `crates/server/tests/zsh.rs` shows the marks carry the pane's token and statuses are unchanged.
- A test shows neither `STEG_ZTOKEN` nor the token is in the environment of a command run from the shell.
- A test shows each of the three reasons for adding none.
- A pane run again gets the token its new shell uses.
- `just check` passes.
