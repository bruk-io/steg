---
kind: task
step: 18
delivers: [R9]
depends: [06-pane-click-focus]
size: 2
---
# Task: Scroll the pane under the pointer without focusing it

## What to build

One thing a person can do: scroll a pane by pointing at it, without focusing it. Plan Step 18.

**Before any code:** check this text against `main` and the design artifact, and say on the pull request what either has made wrong. Work in small commits that each compile.

- `on_scroll` picks its pane with `mouse::pane_at_point` instead of taking the current one. `mouse::decide` is unchanged; it is called with that pane's own modes. Nothing here moves focus.
- Over the gap or the padding, nothing scrolls.
- Leftover scroll distance (the part of a line not yet used) belongs to a pane: check it does not carry from one to the next.
- The artifact is silent on this; cite the spec's R9.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A unit test that the pane chosen is the one under the pointer and not the current one, and none in the gap. It fails if the current pane is used.
- A capture-scenario still of an unfocused pane scrolled back while the focused one, and the highlight, are unchanged.
- The pull request carries the stills named above.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try.
