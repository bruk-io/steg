---
kind: task
step: 36
delivers: [R41]
depends: [54-find-in-a-pane]
size: 2
---
# Task: Find keeps up with new output

## What to build

One thing a person can see: with find open, text printed since is found too, and marks never stay on text that has changed.

Plan Step 36, all of it: read it first, with "Output that arrives meanwhile" in R41. It is in `crates/app/src/find.rs`, with the timer in `window.rs`.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- Every test in the step's proof passes: output that adds a match, overwrites the current one, prunes it and changes nothing, with the view unmoved in each.
- A test that a busy pane has one request out at a time, and that a pass starts no sooner than 100 ms after the last.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try: Cmd-F in a pane that is still printing.
