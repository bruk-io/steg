---
kind: task
step: 33
delivers: [R39]
depends: [48-run-an-action]
size: 1
---
# Task: The palette lists what it can do

## What to build

One thing a person can do: type "?" in the palette and see its three uses.

Plan Step 33, all of it: read it first, with R39 in the spec and the design artifact's "Palette: help" (`project/States.dc.html`) for the words. The three rows and where each leads are in `crates/app/src/palette.rs`; the footer gains "? help".

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- A test of the three rows, of where Return leads from each, and of Backspace.
- A still on the pull request from `palette-help.toml`.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try: Cmd-P, then "?".
