---
kind: task
step: 42
delivers: [R57, R58]
size: 5
---
# Task: Choose a session's colour

## What to build

One thing a person can do: give a session another of the five colours, with "Session: Set colour…" in the palette or with `steg session set --colour`, and see it at once in every open window.

Plan Step 42, all of it: read it first, with R57 and R58 in the spec, and in the design artifact the follow-up step (`project/Organisms.dc.html`, "Command palette"; `project/App.dc.html`, `app.pal.step === 'colour'`) and the "Swatch" card (`project/Atoms.dc.html`).

It is a 5 because it crosses the server, the sdk, the command line and the app, and adds a state to the palette. It is not split: each part is small, and the window's half has nothing to call without the server's.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- Every test in the step's proof passes, the one of a server without the new parameter included.
- A test that a choice sends one `session.set`, for the session open when the step began, and that no key typed in the step reaches a pane.
- doc-2 (the property rule, section 8 and "Later releases add") and doc-8 R38 are changed as the step says, and nothing under `docs/decisions/` is.
- Stills of `session-colour.toml` and `session-colour-dark.toml` are on the pull request, compared with the design's follow-up step.
- `just check` passes at the final commit.
- The owner's installed app and server are rebuilt from `main` once merged. They are told that a server already running must be restarted first, which ends what runs in it, and that until then the palette says "needs a newer server".
