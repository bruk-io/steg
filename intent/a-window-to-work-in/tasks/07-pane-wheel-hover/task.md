---
kind: task
step: 6
delivers: [R7, R9]
depends: [06-pane-click-focus]
size: 2
---
# Task: A wheel gesture follows the pointer

## What to build

Plan step 6, the wheel half (R9). Reuses task 06's `pane_at_point` against the pointer's own position on every scroll event, independent of which pane holds focus. The existing pure `mouse::decide` (`crates/app/src/mouse.rs`) is unchanged; this is the one layer above it that now picks which pane's own state (`AttachedState`, scrollback or mouse-reporting mode) it is called against, instead of the single pane the whole window used to assume. Never moves focus - a wheel gesture over an unfocused pane scrolls (or reports to) that pane and leaves the focused one, and the focus mark, exactly as they were.

The artifact is silent on scoping a wheel gesture across panes (checked: no mention of wheel, hover or scroll scoping in `Organisms.dc.html`/`Tokens.dc.html` - re-check before building). This is the spec's own R9, decided by the orchestrator standing in for the owner, the same C-click concern task 06's own decision belongs to: a wheel gesture follows the pointer, never only the focused pane.

## Design artifact

The artifact is silent; cite that on the pull request rather than a passage.

**This pull request carries an image**: a still showing a wheel gesture over an unfocused pane scrolling that pane's own view while the focused pane is unaffected.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A wheel/scroll event is hit-tested with `pane_at_point` before being handled, and dispatched to that pane's own state, not the window's single former one.
- The capture-scenario still described above is posted on the pull request, and a second still or assertion confirms the focused pane's own focus mark is unaffected by a gesture over a different pane.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`), posted on the pull request.
