---
kind: task
step: 15
delivers: [R17]
depends: [11-tab-reconciliation-and-focus-belief]
size: 3
---
# Task: A key moves focus to the pane in a given direction

## What to build

Plan step 15. **Re-read `crates/app/src/window.rs` as `main` has it before starting; confirm the app still has no action/key-binding registration (`grep -rn 'KeyBinding\|actions!\|register_action\|dispatch_action' crates/app/src` should still be empty) before assuming this task is the first one.**

New `crates/app/src/actions.rs`: the app's first action/key-binding registration. Four bindings, each a Cmd-held key (the spec's own Q2 answer - Cmd, never Ctrl/Alt/Shift, since `keys::key_to_bytes` already reserves Cmd exclusively for the app), sending `pane.focus --direction <left/right/up/down> [--wrap]` - the same request `Tree::focus_direction` (already built) resolves end to end. No kernel, server or sdk work. The visible effect of pressing a bound key reaches the window through task 11's own reconciliation (the server emits `pane.focused`, this window's subscription re-fetches and redraws) - this task does not update the local focus belief itself for a key-sent request, only for a click (task 06).

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A capture-scenario (new, `focus-direction-key.toml`, three or more panes) sends one `key` step per direction, each asserting the neighbour in that direction now carries the focus mark (task 05), including the edge and wrap cases - posted on the pull request.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`).
