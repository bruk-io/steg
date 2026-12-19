---
kind: task
step: 6
delivers: [R2, R7]
depends: [06-capture-scenario-and-echoed-keys, 04-cursor-clock-seam]
size: 2
---
# Task: The cursor dissolve as a capture scenario

## What to build

Plan step 6, delivering R2 and R7's second half (R7's first half, pull request 99, was task 06). Depends on task 06 (the harness, the scenario format, and the `capture-scenario` recipe must already exist) and task 04 (the clock seam this scenario drives). No new code is needed in `crates/app/src` or the example beyond what task 06 already built - the clock is already a seam, and the harness already parses a scenario, waits on real pane output, and samples on a fixed interval.

New `crates/app/scenarios/cursor-dissolve.toml`: a scripted timeline through a full dissolve cycle - idle cycles with nothing sent, a key press, a loss and regain of focus, and the cursor resting over a character.

This completes R7: task 06's `echoed-keys` scenario proved pull request 99; this one proves pull request 101.

Standing limits on this task, as on every task in this intent: do not launch the app in a window; do not inject keyboard or mouse input; do not capture the screen or touch the clipboard; run project commands only through `just`, never cargo directly; never run Zig by hand or edit `third_party/`; never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `just capture-scenario cursor-dissolve` writes stills and a recording with nothing shown on screen, running the full dissolve cycle described above (idle, key press, focus loss and regain, cursor resting over a character).
- Running `just capture-scenario cursor-dissolve` twice produces byte-identical stills and recording both times (R2).
- No file under `crates/app/src` or the example changes beyond the new scenario TOML - reviewable directly in the diff.
- `just check` passes.
- `asdlc document check --root <worktree>` and `asdlc branch check --root <worktree>` print nothing on this task's branch.
