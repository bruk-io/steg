---
kind: task
step: 44
delivers: [R60, R61]
size: 3
---
# Task: Choose the theme

## What to build

One thing a person can do: make the window dark, light or the same as macOS, with Cmd-comma and "Settings: Theme…" in the palette, or with `steg setting set appearance --value dark`, and see it at once in every open window.

Plan Step 44, all of it: read it first, with R60, R61 and C-theme in the spec, and in the design artifact the theme step (`project/App.dc.html`, `app.pal.step === 'theme'`) and the "Settings" card (`project/States.dc.html`). The step says where the design's pages differ and what was chosen.

It is a 3: the server is done and the palette already has a step like this one, but the setting reaches the window in three ways (the opening, an event, the answer to its own request), and their order matters.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.
- The kernel, the sdk and the server do not change.

## Done when

- Every test in the step's proof passes, those of a server that refuses the read and of one that sends no event included.
- A test that an event between the window's request and its answer stands. It fails if the answer is always applied, and the pull request shows that failure.
- Stills of `theme.toml`, `theme-dark.toml` and `theme-by-server-call.toml` are on the pull request, compared with the design's step and card.
- The scenarios whose lists of actions gained a row pass with their new counts.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged. They are told to try Cmd-comma, and asked whether the window's three lights look right with the theme pinned against macOS (C-theme).
