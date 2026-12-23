---
kind: task
step: 16
delivers: [R19]
depends: [32-panes-by-keyboard, 35-pane-caption-and-status, 15-capture-arbitrary-point]
size: 3
---
# Task: Split and close a pane with the mouse, from its caption

## What to build

One thing a person can do: split or close a pane by clicking its caption. Plan Step 16.

**Before any code:** check this text against `main` and the design artifact, and say on the pull request what either has made wrong. Work in small commits that each compile.

- Read `project/Organisms.dc.html`'s Pane story for the caption's "four buttons" and report what was found. Draw split and close. Draw another only if its action exists.
- Each button calls task 32's request-sending code. Close sends no force and is refused as the command line refuses it.
- A click on a button acts on that button's pane, focused or not, and never reaches the program in the pane.
- Draw the narrow and compact widths from the artifact's table: the title and close are never dropped.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A capture-scenario clicks split, then close, with a `tab.show` readback after each; one clicks close while a program runs and the pane is still there.
- Stills of the caption at the narrow and compact widths.
- The pull request carries the stills named above.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try.
