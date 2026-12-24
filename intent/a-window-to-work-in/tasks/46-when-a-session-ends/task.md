---
kind: task
step: 27
delivers: [R33]
depends: [45-make-a-session]
size: 3
---
# Task: When the open session ends, the window says so

## What to build

One thing a person sees: when the session they are in ends, the window says so and offers the others and a new one. Today a dead pane stays, with "the pane was closed" under it.

Plan Step 27, all of it: read it first, with R33 in the spec for the words and the design artifact's "Empty window" (`project/States.dc.html`) and `project/App.dc.html`, `{{empty.on}}`, for the look. In short:

- A cycle that finds no open session, and none asked for, drops its panes and tabs and keeps its name. With a switch under way it waits: if the switch then fails, this state is shown, never a dead pane.
- **The panic:** `handle_pane_attach_reply` copies the font's measurements from a pane already held. They move to `Attachment`, and `smallest_pane` reads them there.
- Only Cmd-N, "New session", the "+", the chips and the session keys act. Anything else typed goes nowhere, unless a session has been asked for, which holds it.
- `crates/app/src/empty.rs` (new) draws it, with a button and a key cap new in `crates/ui/src/atoms/`. Leave out the design's Cmd-P line: there is no palette yet.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- Tests: a typed key and Cmd-T send nothing here; a session ending mid-switch gives the new session, or this state when the switch then fails.
- A test that a session opened from here attaches and is drawn. The pull request shows it panicking without the move.
- Stills on the pull request from `session-ended.toml`: others left, and none left.
- `session-new.toml` also clicks "New session" from here.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try: typing `exit` in a session's last pane, with another session open and then without.
