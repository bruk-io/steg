---
kind: task
step: 7
delivers: [R8]
depends: [06-pane-click-focus]
size: 2
---
# Task: Keys reach only the pane the app most recently asked to focus

**Corrected 2026-12-22, by the orchestrator standing in for the owner.** Task 11 (narrowed to
within-tab reconciliation) now comes *before* task 06, not after it - task 06's own text already
builds both the unanswered-focus-request field and its own clearing on a task-11 reconciliation,
with its own test. By the time this task starts, that field's full lifecycle is already built and
proven; the paragraph that follows is corrected to say so.

## What to build

Plan step 7. **Sized 2, not 1: this is the task that prevents a misdirected keystroke - a key reaching the pane it was typed into rather than the one that held focus a moment before - and that guarantee rests on a test of a precise interleaving (a click immediately followed by a key, with no server round trip simulated in between) that has to be constructed correctly, not mechanically copied from an existing one.** Task 06 already built the field this task reads, which is why it is small; it is not zero-unknown, which is why it is not 1.

In `crates/app/src/window.rs`'s `on_key_down`: resolve bytes against whichever pane task 06's upgraded `current_pane_for_display` names, read fresh on every keystroke, never a value cached at the start of a frame. `keys::key_to_bytes` itself is unchanged.

By the time this task starts, the unanswered-focus-request field (task 06) is already cleared
both by its own `pane.focus` reply arriving and by task 11's own reconciliation running for any
other reason - task 06's own full lifecycle, built there, not added by this task or by a later
one. This task's own race-freedom rests on the first of those two paths alone; the second is
task 06's own proof, not this one's to repeat.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A unit test dispatches a click event immediately followed by a key event, with no simulated server round trip in between, and asserts the key's own bytes are sent to the newly-clicked pane's writer, never the one focused before the click. Negative control: route keys by `Attachment::current_pane` alone, bypassing the unanswered-request field, and confirm this test now fails.
- A capture-scenario `key` step immediately after a `mouse` step, with no `wait_ms` between them, is confirmed by the newly-focused pane's own program echoing the key - posted on the pull request.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`), posted on the pull request.
