---
kind: task
step: 29
delivers: [R36]
depends: [47-go-to-any-pane]
size: 2
---
# Task: Run any action from the palette

## What to build

One thing a person can do: press Shift-Cmd-P, find an action by name, see its shortcut, and run it.

Plan Step 29, all of it: read it first, with R36 in the spec. In short:

- The match in `action_for` (`crates/app/src/actions.rs`) becomes one table of key, action and title, read by the keyboard and the palette.
- What `on_key_down` does with an action moves to a function the palette calls too, once it has closed.
- "Tab: Close" is the one row with no key.
- Leave out what the window cannot do yet: R36 lists it.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- A test that every entry of the table but the nine digits is listed with its key, so a new one cannot be forgotten.
- A test that each row sends what its key or button sends, and one of ">" typed first and Backspace over it.
- `palette-actions.toml` splits a pane from the palette, with a still on the pull request.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try: Shift-Cmd-P, "split", Return.
