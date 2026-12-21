---
kind: task
step: 12
delivers: [R14]
depends: [12-ui-caption-and-tab-molecules]
size: 2
---
# Task: The tabs of the current session are shown in the bar

## What to build

Plan step 12. **Re-read `crates/app/src/window.rs` as `main` has it before starting.**

Draw one `tab::render(...)` (task 12's molecule) per tab in `SessionTree.tabs`'s own order, above the pane grid. The selected tab reads `surface_raised` (the same fill a focused pane gets, task 05), full-strength bold text, no status ring; every other tab reads a transparent or hover fill, dimmer text, and its own status ring in one fixed right-end slot.

## Design artifact

Read directly: `project/Tokens.dc.html`, "Rules: sessions and tabs" - "The right end of every tab is one fixed slot. At rest it shows the status ring, or nothing; under the pointer or with keyboard focus it shows the close button in the same place, so nothing moves sideways. The selected tab shows no ring, because its panes are in view and their headers carry the status." `project/Molecules.dc.html`'s own "Tab" story markup, `role="tab"`.

**This pull request carries an image**: a still (new scenario, `tab-bar-shown.toml`, setup creates two or more tabs) showing the selected tab's own fill/text/no-ring and the others' dimmer text and ring.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The `tab-bar-shown.toml` still described above is posted on the pull request.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`), posted on the pull request.
