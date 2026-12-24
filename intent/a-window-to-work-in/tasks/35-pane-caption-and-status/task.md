---
kind: task
step: 15
delivers: [R13, R22]
depends: [12-ui-caption-and-tab-molecules]
size: 5
---
# Task: See what each pane is running, where, and whether it finished or failed

## What to build

One thing a person can do: look at a pane and know what is running in it, where, and whether its last command finished or failed. Plan Step 15 has the design, the artifact's passages and the caption's widths.

**Before any code:** check this text against `main` and the design artifact, and say on the pull request what either has made wrong. Work in small commits that each compile.

- Draw the caption (task 12's component) inside each pane's rectangle, `steg_ui::foundations::PANE_CAPTION` tall. The pane's grid shrinks by that and is declared again as any layout change is. A click, a drag and a scroll must map to the right cell under the caption, and the hit-test for focus must include it.
- `caption_props(record, active)` is a pure mapping from `PaneRecord`: title, folder and status.
- Status starts from the record and is updated by its own event for that one pane, with no `tab.show`. The server sends `pane.status_changed`, `pane.title_changed` and `pane.cwd_changed` (`crates/sdk/src/tree_event.rs`); the window subscribes to none of them today and ignores them in `window.rs`.
- No buttons: task 36 draws them when they work.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- Unit tests of `caption_props` and of the status-to-indicator mapping.
- A test that a point below the caption maps to the right cell, failing if the caption's height is ignored.
- Capture-scenario stills: two panes with captions; a command that failed; a command that finished.
- The capture scenarios this change can affect are named on the pull request with a line on why, and run once; any still that changed is posted and explained, with a stated answer for a pane that was never split.
- The pull request carries the stills named above.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try.
