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
- `main.rs` in the same example expects the first pane to run `shell`, and refuses to draw unless the server reports its folder as that throwaway home.
- A scenario with `program` runs exactly as before.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.
- Never paste environment output or raw failing output into a commit, pull request or comment. No picture or test may read the person's own zsh files.

## Done when

- Parser tests cover `zshrc` alone, `program` alone, both and neither.
- A still shows a prompt set in a scenario's `.zshrc`, and nothing of the machine's or the person's name.
- The pull request shows the refusal happening against an ordinary throwaway server.
- One existing scenario is run again and still passes.
- `just check` passes at the final commit.
