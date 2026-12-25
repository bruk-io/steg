---
kind: task
step: 4
delivers: [R1, R3, R4, R5, R10]
depends: [04-keyboard-reaches-the-bar-and-leaves]
size: 3
---
# Task: Return or Space uses the focused control once

## What to build

The second of two parts of step 4 of the plan (spec R3 and the last bullet of R4): using a control. Task 04 built focus and movement.

- `crates/app/src/window.rs`: a root `capture_key_down` calls `window.prevent_default()` for unmodified Return and Space while a control is set. This stops GPUI recording the press it would turn into a click on release (GPUI `elements/div.rs`, `pending_keyboard_down`).
- The app acts on the key going down, once; `is_held` does nothing. Apply `controls::resolve` before the key is read. Use goes through `click_in_bar` with a click count of 1, so it asks first wherever a click asks (`a-window-to-work-in` R37, R38).
- Then `control` is cleared, the terminal focused and the key spent (`spend_key`). Where it opens the palette the same holds, so the terminal has the keyboard when the palette closes.
- A muted button does nothing and keeps focus.

No test or scenario here sends a key release, so the release is proved by a person.

## Done when

- Tests show Return and Space on each bar control send what a click sends and ask where it asks, a held key's repeats send nothing, and nothing reaches a program.
- After using a control, the terminal has the keyboard; after the palette it opened closes, too.
- A Return pressed just after the focused tab was closed by another client closes nothing.
- A person records on the pull request that with focus on "Close tab", holding Return and letting go does exactly one thing.
- `just check` passes.
