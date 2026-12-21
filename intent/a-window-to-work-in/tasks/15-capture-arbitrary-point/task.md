---
kind: task
step: 13
delivers: [R15]
size: 3
---
# Task: Capture tool: press or drag at an arbitrary pixel point

## What to build

Plan step 13. Independent of every app-side task - touches only `crates/app/examples/capture_scenario`. **Re-read `scenario.rs`/`sampler.rs` against `main` before starting**, in case task 09 (step 8's own capability) changed their shape in a way that affects where this one is added.

`scenario.rs`'s `mouse` step kind gains an alternative form addressed by a raw `x`/`y` pixel point instead of a `column`/`row` grid cell (or a new, sibling step kind - whichever keeps the existing grid-cell form's own callers unchanged, decided when building this), dispatched through the same real `Window::dispatch_event`/`on_mouse_down`/`on_mouse_up`/`on_mouse_move` path. Sampling resumes only once the dispatched event, and any input handling it triggers inside the app, have finished - the same obligation task 09 built for a server mutation, kept here for a synthetic input event.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A new scenario fixture presses at a named pixel point outside any pane's grid and asserts the dispatched event reached whatever is drawn there.
- That fixture is run twice and its captures diffed byte-identical, posted on the pull request.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`).
