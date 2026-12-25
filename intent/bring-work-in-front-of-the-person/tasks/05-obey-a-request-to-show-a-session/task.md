---
kind: task
step: 3
delivers: [R6, R7, R8]
depends: [04-decide-whether-a-window-may-change]
size: 5
---
# Task: The window shows the asked session without misdirecting a key

## What to build

Step 3 of `intent/bring-work-in-front-of-the-person/plan.md`, second of two pieces: acting on the request (R6, R7, R8), on the rule and event from task `04-decide-whether-a-window-may-change`. This task's `delivers` is the whole step's. Nothing on `main` sends the event until task `06-session-focus`, so it is proved against the app's fake server and there is nothing to try by hand.

It is a 5 because `window.rs` assumes a change of session is the person's and holds their typing for it; a command's request must take the same reading path with none of that hold, and a missed way for a cycle to end leaves a request pending or input dropped for good. It is not split further: showing the session without the cancel and drop of R8 would let keys reach a program the person cannot see.

All in `crates/app/src/window.rs`:

- On `session.focus_requested`: a request for the session already shown does nothing. One `shown.rs` says to drop is forgotten and never applied later. An obeyed one sets `asked_session` without calling `start_hold`, records a pending request and starts a reconciliation cycle, which reads the session whole before anything changes.
- The finished read is not committed where it lands. Keep it, ask for a repaint, and commit it inside `render` before building the frame's elements, so the commit and the first frame that draws the session are one.
- Until that `render` the old session is shown and takes input. Any key, paste, committed or marked text, or mouse press clears the request, `asked_session` and a read waiting to be committed, then goes on as usual to what is on screen. A read still under way is then stale.
- For 1 second from that `render`, `on_key_down`, `on_key_up`, `paste`, `replace_text_in_range` and `replace_and_mark_text_in_range` send nothing to a program and keep nothing. A mouse press is not dropped.
- The rename field (task 04) takes input before anything else, so clear a pending request before its branch in each input method. A field left open and idle for 5 seconds does not drop a request: when the other session is committed, the field closes, nothing is sent and the keyboard is held, as `rename-tabs-and-sessions-in-the-window.R10` says.
- Every end of a pending request (commit, abandoned read, input, session closed, disconnect) clears it.
- Call nothing that activates, raises or unhides the window (R6).
- The shown session's current tab and pane take what is typed, from an ended session too. No program is stopped or restarted and no `tab.focus`, `pane.focus` or close is sent (R1).

Known limit, not to be fixed here: a window the system stops drawing shows the session only when next drawn.

## Done when

- App tests with the fake server: the event shows the session's current tab and pane and later typing goes there, from an ended session too, with no `tab.focus`, `pane.focus` or close sent; the shown session named again sends nothing.
- App tests with a set clock: a key, a paste and a click while pending leave the old session shown and reach its pane, including after the read has landed and before the window is drawn.
- After the draw, input at 0.9 seconds reaches no program and is not sent later, and at 1.1 seconds it does.
- App tests with an open rename field: typing into it and then receiving the event leaves the old session shown; a key typed into it while a request is pending clears the request; a field idle for more than 5 seconds lets the change through, sends no name, and keys typed after the second of dropped input, the Return included, reach no pane, as R10 of the rename intent says.
- A dropped request is not applied once the condition that dropped it ends.
- Each way a pending request can end clears it, with a test for an abandoned read, a closed session and a disconnect.
- The new path calls nothing that activates, raises or unhides the window.
- `just check` passes.
