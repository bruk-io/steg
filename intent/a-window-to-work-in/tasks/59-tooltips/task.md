---
kind: task
step: 40
delivers: [R53, R54]
size: 3
---
# Task: Tooltips that name a button and its shortcut

## What to build

One thing a person can do: rest the pointer on a button that is only an icon for half a second, and read its name and shortcut beside it.

Plan Step 40, all of it: read it first, with R53, R54 and C-tooltips in the spec, and card 08 in the design artifact (`project/Atoms.dc.html`, "Tooltip").

It is a 3: one new part and a small set of states, but each ending needs its own test. It is not split, since the atom shows nothing by itself.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- Every test in the step's proof passes, with one for each ending R54 names, while waiting, shown and fading.
- The test of a `MouseExitEvent` with no move before it fails without its handling, and the pull request shows that failure.
- Stills of `tooltip.toml` and `tooltip-dark.toml`, compared with card 08, and a recording of `tooltip-fades.toml` fading in and out are on the pull request.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged.
