---
kind: task
step: 26
delivers: [R32]
depends: [44-see-and-switch-sessions]
size: 2
---
# Task: Make a session from the window

## What to build

One thing a person can do: make a session with Cmd-N or the "+" after the last chip, and type in it at once.

Plan Step 26, all of it: read it first. In short:

- Both send `session.new` with the first `scratch-<n>` no session has, and start a hold. The reply's id is then asked for as in task 44, keeping what was typed. A refusal discards it.
- While one is unanswered another does nothing, and holding Cmd-N makes one.
- `an_unlisted_cmd_key_does_nothing` (`crates/app/src/actions.rs`) uses Cmd-N as its example; give it another key.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- Unit tests: the name chosen, a gap in the numbers included; typing straight after Cmd-N reaches the new session; a refusal discards it and the next key reaches the old pane; a second Cmd-N before the answer sends nothing.
- `session-new.toml` passes, by key and by click, with `stills = false`, since it runs the login shell.
- One still of the "+" on the pull request, from `sessions-at-rest.toml`.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try: Cmd-N, then typing a command without waiting.
