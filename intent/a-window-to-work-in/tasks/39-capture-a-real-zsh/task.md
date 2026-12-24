---
kind: task
step: 20
delivers: []
size: 3
---
# Task: The capture tool can draw a real zsh that reads a throwaway home

## What to build

Plan Step 20, all of it. The capture tool draws only command panes, and a command pane ignores prompt marks, so a typed command's status cannot be pictured. The next task needs that picture.

- A scenario may give `zshrc = """..."""` in place of `program`, never both (`crates/app/examples/capture_scenario/scenario.rs`).
- For such a scenario the `capture-scenario` recipe (`justfile`) starts `crates/server/examples/zsh_server.rs` (new) instead of `steg server start`. It calls `steg_server::serve` with `/bin/zsh` as the login shell and a home inside the run's own socket directory holding only that `.zshrc`, as `with_zsh` in `crates/server/tests/front.rs` does. `base_env` is `HOME` and a fixed `PATH`, nothing else.
- **The home is checked before any shell starts.** Checking the shell's own pane is too late: against an ordinary server it would already have run the person's real `.zshrc`. For such a scenario, `main.rs` in the same example:
  1. calls `session.new` with the program `/bin/cat` and no `cwd`. With none given, the server starts it in its login home (`resolve_default_cwd`, `crates/server/src/runtime/start.rs`);
  2. reads that pane's folder with `pane.show` and compares it with the throwaway home the recipe passes, both with links resolved. If they differ, it ends that session and exits with an error, having started no shell;
  3. only then calls `session.new` with no program and no `cwd` for the shell pane it draws, expects it to run `shell`, and ends the `cat` session.

  Neither call may pass a `cwd`: a folder the tool chose itself proves nothing about the server's home.
- A scenario with `program` runs exactly as before.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.
- Never paste environment output or raw failing output into a commit, pull request or comment. No picture or test may read the person's own zsh files.

## Done when

- Parser tests cover `zshrc` alone, `program` alone, both and neither.
- A still shows a prompt set in a scenario's `.zshrc`, and nothing of the machine's or the person's name.
- The pull request shows the refusal against an ordinary throwaway server (`steg server start`), and that the only pane that server ever started was `/bin/cat`: no shell pane, so no `.zshrc` of the person's was read.
- Neither `session.new` call passes a `cwd`.
- One existing scenario is run again and still passes.
- `just check` passes at the final commit.
