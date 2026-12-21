---
kind: task
step: 18
delivers: [R20]
depends: [17-focus-direction-key, 19-pane-caption-split-close-buttons, 20-new-tab-affordance]
size: 2
---
# Task: Key bindings for splitting, closing and creating a tab

## What to build

Plan step 18. **Re-read `crates/app/src/actions.rs` (task 17) and the button handlers (tasks 19/20) as `main` has them before starting.** Three more bindings in `actions.rs`, reusing tasks 19/20's own request-sending code rather than rebuilding it - sending `pane.split`, `pane.close` and `tab.new`, exactly the requests those buttons already send.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A capture-scenario, one `key` step per bound action, asserts the same tree change tasks 19/20's own clicks prove - posted on the pull request.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`).
