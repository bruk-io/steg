---
kind: task
step: 14
delivers: [R16]
depends: [14-tab-bar-drawn, 11-tab-reconciliation-and-focus-belief, 15-capture-arbitrary-point]
size: 2
---
# Task: A person can switch tabs by clicking one

## What to build

Plan step 14. **Re-read `crates/app/src/window.rs` as `main` has it before starting.**

A click on an unselected tab's own rectangle (task 14) sends `tab.focus` for it (`Tree::focus_tab`, already built) - task 11's own reconciliation redraws the newly current tab's own panes; this task adds no reconciliation of its own.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A capture-scenario (new, `tab-click-switch.toml`) using task 15's own step kind clicks an unselected tab; a still afterward shows that tab's own panes drawn in place of the previous tab's - posted on the pull request.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`).
