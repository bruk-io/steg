---
kind: task
step: 16
delivers: [R18]
depends: [17-focus-direction-key, 11-tab-reconciliation-and-focus-belief]
size: 1
---
# Task: A key switches to another tab

## What to build

Plan step 16. **Re-read `crates/app/src/actions.rs` as task 17 left it before starting.** One more binding in that same file, sending `tab.focus` (already built) for the tab in a given position or direction among `SessionTree.tabs`. The visible effect reaches the window through task 11's reconciliation, the same as task 17's own bindings.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A capture-scenario (new, `tab-switch-key.toml`, two or more tabs) `key` step, the same still-based assertion task 16's own proof makes, posted on the pull request.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`).
