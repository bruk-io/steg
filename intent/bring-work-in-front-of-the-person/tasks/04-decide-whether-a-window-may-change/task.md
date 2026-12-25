---
kind: task
step: 3
delivers: [R6, R7, R8]
size: 3
---
# Task: The window can tell whether it may obey a request to show a session

## What to build

Step 3 of `intent/bring-work-in-front-of-the-person/plan.md`, first of two pieces: the event and the rule of R7. Task `05-obey-a-request-to-show-a-session` makes the window act on it (R6, R8); this task's `delivers` is the whole step's. Nothing on `main` sends the event until task `06-session-focus`, and this task changes nothing a person can see.

- `crates/sdk/src/tree_event.rs` and `description/methods/event.rs` gain `session.focus_requested` (`session`, optional `pane`: the pane the command was run in). Its description says only the addressed window is sent it, so `--for session.focus_requested` prints nothing. Raise the count in `description/methods/tests.rs` by one (22 once the client events are in).
- `crates/app/src/shown.rs` (new, declared in `lib.rs`) holds the two times (5 seconds of recent input, 1 second of dropped input, used by task 05) and one pure function from what the window is doing and the time now to obey or drop. It drops when any of these holds (R7):
  - a key was typed or text pasted or committed in the last 5 seconds. One exception: the latest of them was Return with no modifier, typed into the event's `pane`;
  - the palette is open (which covers an unanswered question), find is open, an input method is composing, or a mouse button or split border is held;
  - a session or tab the person chose is still on its way (`hold`, `asked_session`, `asked_tab` or `new_session` in `window.rs`).
- `crates/app/src/window.rs` records the last input from `on_key_down`, `paste` and `replace_text_in_range`, with the pane it went to if it was Return with no modifier, reading `self.clock` and never `Instant::now`.
- The rename field of `rename-tabs-and-sessions-in-the-window` (steps 1-4, before this intent in the build order) takes keys at the top of `on_key_down`, and committed text and paste in the other input methods, before anything else sees them. Record the last input before that branch, so that typing a name counts as use of the window.
- An open rename field is not itself one of the conditions above, because R7 as accepted does not list it: left idle for 5 seconds, it does not drop a request. Task 05 proves what keeps the keyboard safe then.
- The new variant joins the matches in `window.rs` and `caption.rs` and does nothing yet.

## Done when

- Unit tests in `shown.rs` cover each condition on its own, both sides of 5 seconds, and the Return exception against another pane, a modifier and a later key.
- App tests show `window.rs` records a key, a paste and committed text with the set clock.
- An app test types into an open rename field and then receives `session.focus_requested`: the key is recorded and the request is one to drop.
- Receiving `session.focus_requested` changes nothing the window shows.
- `just check` passes.
