---
kind: task
step: 43
delivers: [R59]
depends: [61-choose-a-sessions-colour]
size: 3
---
# Task: The window's ground takes the session's colour

## What to build

One thing a person can see: the window's ground is tinted, faintly, with the open session's colour, fading out from the top left and showing through the panes.

Plan Step 43, all of it: read it first, with R59 and C-colour in the spec, and in the design artifact `ground`, `c.bg` and `c.raised` in `project/App.dc.html` and card 03 of `project/Tokens.dc.html`.

It is a 3: the values are the design's, but a pane's fill is painted by up to three elements today, and see-through fills would add up.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- Every test in the step's proof passes. The contrast test holds muted text to at least 2.9:1, secondary text to 4.3:1 and default text to 7:1, for each colour in light and in dark.
- A test that a pane's fill is painted once, current or not. It fails with the fills left as they are today, and the pull request shows that failure.
- Inverse text, the letter under the cursor and the cursor's shades are unchanged, by the tests that cover them today, unedited.
- Stills of `session-wash.toml` and `session-wash-dark.toml` are on the pull request, compared with the design's mock.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged. They are asked whether the wash is too strong or shows bands (C-colour).
