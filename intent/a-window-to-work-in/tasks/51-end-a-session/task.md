---
kind: task
step: 32
delivers: [R38]
depends: [50-closing-asks-first]
size: 2
---
# Task: End a session from the window

## What to build

One thing a person can do: end the open session, with every tab in it, from the palette. It always asks.

Plan Step 32, all of it: read it first, with R38 in the spec for the words. In short:

- "Session: End" opens the question at once, and reads the session's tabs and panes to fill in the count and the footer.
- `crates/app/src/closing.rs` gains the words that count. "End it" sends `session.close`, forced by task 50's rule.
- What the window shows next is already built (R33).

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- Tests: it asks with nothing running; keeping sends nothing; Return held from the list answers nothing; "End it" before the reading is in is forced.
- Each footer is tested, with the field and without it, for a session whose only pane is an unmarked shell running a program, one with a marked and an unmarked shell, and one of idle prompts.
- A test that "End it" after "Nothing is running in it" sends no force, and that a program started since makes the server refuse, is counted by a second question, and is still running until that is confirmed.
- `session-end.toml` ends the open session, with a still on the pull request.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try: "Session: End" in a session they do not need.
