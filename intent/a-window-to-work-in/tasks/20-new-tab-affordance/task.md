---
kind: task
step: 17
delivers: [R19]
depends: [14-tab-bar-drawn, 11-tab-reconciliation-and-focus-belief, 15-capture-arbitrary-point]
size: 2
---
# Task: Creating a tab from the window

## What to build

Plan step 17, the new-tab half (task 19 is the caption's own split/close buttons). **Re-read `crates/app/src/window.rs` against `main` before starting.**

A click on the "+" affordance the artifact draws on a session's own row, only when it is selected, sends `tab.new`. The click itself does not redraw the window: the depended-on piece of task 11 this task actually needs is its *reconciliation* - the `tab.created` event this request triggers, re-fetched and redrawn by task 11's own mechanism.

## Design artifact

Read directly: `project/Molecules.dc.html`'s `.lv-srow.on .lv-plus` rule - visible only on the active session's row, "the same place a close button occupies elsewhere."

**This pull request carries an image**: a still clicking the "+" affordance, followed by a `tab.show` readback matching `tab new`'s own effect from the CLI.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The capture-scenario still described above is posted on the pull request.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`).
