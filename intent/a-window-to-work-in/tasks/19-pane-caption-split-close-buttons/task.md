---
kind: task
step: 17
delivers: [R19]
depends: [13-pane-caption-drawn, 11-tab-reconciliation-and-focus-belief, 15-capture-arbitrary-point]
size: 3
---
# Task: Split and close buttons on the pane caption

## What to build

Plan step 17, split into this task (the caption's own split and close buttons) and task 20 (the session row's new-tab affordance) - the plan's own named splitting candidate for this step's size. **Re-read `crates/app/src/window.rs` and `project/Organisms.dc.html`'s own Pane story against `main` and the live artifact before starting - the exact icons for the caption's own "four buttons" are not predicted by the plan; confirm at minimum a split and a close are among them before assuming the other two.**

Draw and wire the caption's split and close buttons (task 13's caption, drawn without them until now). A close sends `pane.close` with no `--force`, refused exactly as `closing-an-idle-pane.R1`/`.R2` (built) already refuse the same request from the CLI - do not add a force option. A split sends `pane.split`. Neither button redraws the window itself: the depended-on piece of task 11 this task actually needs is its *reconciliation* - the `pane.created`/`pane.closed` event each request triggers, re-fetched and redrawn by task 11's own mechanism - not anything else that task built.

## Design artifact

Read directly, at build time: `project/Organisms.dc.html`'s Pane story, for the exact icons and layout of the caption's own control row.

**This pull request carries an image**: a still (new scenario, `pane-buttons.toml`) clicking the caption's own split or close button, each followed by a `tab.show` readback matching the equivalent CLI command's own effect.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The artifact re-read above is reported on the pull request, naming what was actually found for the caption's own buttons.
- A capture-scenario using task 15's own step kind clicks the split button and the close button in turn, each followed by a `tab.show` readback matching the CLI's own effect - posted on the pull request.
- A capture-scenario clicks close on a pane with a foreground job and asserts it is still there, the same refusal `closing-an-idle-pane.R2`'s own test already proves at the CLI.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`).
