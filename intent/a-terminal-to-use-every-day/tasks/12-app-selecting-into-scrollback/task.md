---
kind: task
step: 12
delivers: [R7]
depends: [08-app-scroll-view, 11-app-selection-and-copy]
size: 3
---
# Task: app: selecting into scrollback

## What to build

**Before writing any code**, check the root `Cargo.toml`'s `gpui` pin, the same check Tasks
08-11 make. Stop and report if it still reads `gpui = { version = "=0.2.2" }` - by the time
Tasks 08 and 11 have merged this will almost always already be confirmed moved, but check
again rather than assume.

Extend Task 11's bounds-building function to read from whichever rows Task 08's scrollback
state holds once a drag crosses above row `0` of the live screen, the same rows the view itself
already draws in that state - no new fetch path, no server change (C5, decided: built after
C2's method and R3's view exist, in that order, which Tasks 05 and 08 already give it).

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The root `Cargo.toml`'s `gpui` pin was checked before any code was written, and the outcome
  is reported on this task's own pull request.
- A test proves a selection dragged above row 0 reads its text from scrollback's already-
  fetched rows, not only from the live screen.
- `just check` passes on this task's own branch, built on top of Tasks 08 and 11, and the
  sibling intent's GPUI move.
