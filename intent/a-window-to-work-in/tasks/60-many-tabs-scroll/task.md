---
kind: task
step: 41
delivers: [R55, R56]
size: 3
---
# Task: Many tabs scroll in the bar

## What to build

One thing a person can do: open more tabs than fit, scroll the bar to any of them, and always find the current one in view.

Plan Step 41, all of it: read it first, with R55, R56 and C-many-tabs in the spec, and the "Tab" card's sizes and rules in the design artifact (`project/Molecules.dc.html`).

It is a 3: the row's place is a sum, but it changes who gets every scroll in the window. It is not split, since a row that scrolls would otherwise send its leftover momentum into a pane.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- Every test in the step's proof passes.
- The two tests of a scroll that crosses between bar and pane, one each way, fail without the change, and the pull request shows that failure.
- A test shows that ordinary scrolling from one pane to another is unchanged: a scroll that goes on as the pointer crosses into another pane scrolls that pane at once, with no pause and no new start. It passes before the change and after it.
- The tests from #342 of the held tab widths and of a double click on a close button still pass, unedited except where they relied on tabs drawn a group at a time.
- Stills of `tabs-scroll.toml` and `tabs-scroll-dark.toml`, compared with the "Tab" card, are on the pull request.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged.
