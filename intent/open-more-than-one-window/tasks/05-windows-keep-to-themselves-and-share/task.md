---
kind: task
step: 5
delivers: [R5, R6, R7, R9]
depends: [03-open-a-further-window]
size: 3
---
# Task: Two windows keep to themselves, and share what they should

## What to build

Step 5 of `intent/open-more-than-one-window/plan.md`, delivering R5, R6, R7 and R9 of its spec. Further windows come from task `03-open-a-further-window`. Most of this follows from each window being its own client of the server: prove it in `crates/app/src/window/attachment_tests/two_windows.rs` and fix what the tests find.

R7 needs a change in `crates/app/src/window.rs`. A key goes to `current_pane_for_display`, which changes as soon as another window's focus is read, before this window has drawn it. Record the pane marked at each draw. Where the current pane changes other than by this window's own click or key, keys, committed text and paste go to the recorded pane until the next draw, and to nothing if it is gone. This window's own focus requests move the record at once, as now.

Tests in `two_windows.rs`:

- R5: a chip, a session key, the palette, a new session and a session ending in one window each leave the other's session as it was.
- R6: a tab switch, a pane focus, a split and a close made in one are read in the other; a key typed in each reaches the current pane.
- R7: focus changes in one; a key typed in the other before its next draw reaches the pane it still marks, and after the draw the new one.
- R9: close one of two windows with a closing question open, type in the other, read the tree.

## Done when

- Changing the session shown in one window, by each way listed under R5, leaves the other's as it was.
- Two windows on one session show the same tab, current pane and layout after each change listed under R6, and typing works in either.
- Keys, committed text and paste reach only the pane the window being typed in marks, and nothing if that pane is gone.
- Text held while a window switches session goes to that window's new session or nowhere.
- Closing one of two windows drops its closing question, closes nothing it asked about, ends no session or program, and leaves the other showing what it showed.
- The pull request says a person still has to close the last window and see the app stay in the Dock.
- The tests listed above exist and `just check` passes.
