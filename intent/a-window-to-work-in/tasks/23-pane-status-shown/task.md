---
kind: task
step: 20
delivers: [R22]
depends: [13-pane-caption-drawn, 11-tab-reconciliation-and-focus-belief]
size: 2
---
# Task: A command shows finished or failed in the window

## What to build

Plan step 20. **Re-read `crates/app/src/window.rs` against `main` before starting.** `PaneRecord.status` and `pane.status_changed` already exist and already travel the wire; nothing in `crates/app/src` reads a pane's status today - re-confirm with a grep before assuming.

Task 11's own event subscription gains one more handling arm: `pane.status_changed` updates only that one pane's own cached `status`, never a full `tab.show` re-fetch the way task 11's structural events do. Show it in that pane's caption (task 13).

## Design artifact

Re-read directly, not quoted in the spec: `project/Status.dc.html` - "Finished: The ring closes and turns green. A tick in the middle." / "Failed: The arc stops where it was and turns red, with an exclamation mark. It shakes once." doc-10's own table scopes "their motion" into M1 for both (R82), so the tick and the shake are in scope, not only the static colour. Confirm the caption's own wider "bar" form (distinct from the tab's compact ring, task 14) against `project/Molecules.dc.html`'s own "not active, quiet"/"running, 62%" story states before drawing it.

**This pull request carries an image**: a still (new scenario, `pane-status.toml`) running a command that exits non-zero, showing the failed indicator, and one ending in exit code 0 showing finished.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The two capture-scenario stills described above are posted on the pull request.
- A unit test of the pure status-to-indicator mapping.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`).
