---
kind: task
step: 39
delivers: [R49, R50, R51]
depends: [57-run-again-on-the-server]
size: 5
---
# Task: Return runs an ended program again

## What to build

One thing a person can do: when a pane's program has ended, its second line offers "↵ run it again   ⌘W close", and Return does it.

Plan Step 39, all of it: read it first, with R49 to R51 and C-ended in the spec, and card 02 in the design artifact (`project/States.dc.html`, "A pane whose program has ended"). The first line of words, the missing cursor and Cmd-W are already built.

It is a 5 because every path a key can take must be ruled out but one. It is not split: the words may not offer what does not work, and Return is not safe without all of R51.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- Every test in the step's proof passes, with one for each way R51 names, asserting that no request is sent.
- The table of cases for `place_end_words` covers two lines: a full pane gives up two rows.
- A test that a refusal with `ProgramRunning` shows the pane as it now is, and never "could not run it".
- Stills of `ended-program.toml`, `ended-program-dark.toml` and `run-again.toml` are on the pull request, compared with card 02. They show that the terminal's font draws ↵ and ⌘.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged. They are told that a server already running must be restarted to run a program again, which ends what runs in it.
