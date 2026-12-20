---
kind: intent
author: Bruk Habtu
---
# Intent: Workers can record the app's look without a window

## Problem

Bruk, earlier: "We need a way to set this up for our workers to do the recordings". On 2026-12-19, asked whether a change to the app's look should wait for him to record it by hand: "cant you run steg and record?" and then "ideally headless". The same day: "i would prefer for u to run autonomously".

A pull request that changes how the app looks must carry an image, and a recording when it moves. Workers may not open a window, inject keys or mouse, capture the screen or touch the clipboard on Bruk's machine, so every such pull request waits for him to record it by hand. Two are waiting now:

- Pull request 99: a cursor move with no cell change reaches the window; it waits for a live run of arrow keys and backspace.
- Pull request 101: review fixes to the cursor dissolve; it waits for a recording and stills.

The first cut of the daily terminal (`intent/a-terminal-to-use-every-day`) will add more pull requests like these.

The GPUI steg uses (0.2.2 from crates.io) cannot read a window's pixels except through the operating system's screen capture, which needs a person to grant it, and which GitHub's hosted runner cannot grant (the comment above `capture-gallery` in the `justfile`).

This was planned on the old board and not built. It left three things already worked through, which this intent's spec can read as history (each a file under `docs/history/board/tasks/`, cited here by task number only, never edited):

- TASK-1.154: move steg to a GPUI that can draw off screen, pinned to one commit of Zed's own repository.
- TASK-1.151: a tool by which a worker produces a UI change's stills and recording without the screen.
- TASK-1.155: the cursor dissolve as a capture scenario.

## Proposed outcome

- A worker, with one `just` recipe and a named scenario, gets stills and a recording of the app's terminal view, with no window on the screen, no keys or mouse injected, no screen capture and no clipboard use.
- The same recipe gives the same images on a second run, so a reviewer can re-run it.
- It runs on this machine with nobody at it. Whether it must also run on GitHub's hosted runner is open (Q2).
- The first scenarios prove the two waiting pull requests: keys echoed by a program, so the cursor is seen to follow arrow keys and backspace, for pull request 99; and the cursor dissolve, for pull request 101.
- The shipped app does not gain test-only code or features because of the tool.
- The images show nothing personal: scenarios run a fixed program, never the person's login shell or home directory.

Not settled here: whether pull requests 99 and 101 wait for this tool, or Bruk records those two by hand meanwhile (Q3).

## Affected users and systems

- Workers and reviewers of changes to the app's look.
- Bruk, who records by hand today.
- The app and `steg-ui` (the GPUI version under them).
- The repository's tools and recipes.

## Constraints

- GPUI comes from Zed's own repository at one pinned commit. The `gpui-pre` republish is a fallback only Bruk can choose.
- Nothing from Zed's GPL crates enters the build (`just deny` holds).
- The spec documents (`docs/spec/`) and decision records (`docs/decisions/`) already accepted stay as they are; this intent's spec cites them and rewrites none.
- Workers do not launch the app in a window, inject input, capture the screen or touch the clipboard on Bruk's machine.
- The first cut of the daily terminal is being specified at the same time and changes the same app; this work must not block it.
- macOS only.

## Open questions

### Q1: Is a change to the product wanted, so a scenario can drive the clock the cursor dissolve's phase is read from?

The dissolve's phase is read from the wall clock in the app today, so two runs differ.

### Q2: Must the tool also run on GitHub's hosted runner, or is this machine enough for now?

Nobody has said which; it changes what the tool must be built against.

### Q3: Do pull requests 99 and 101 wait for this tool, or does Bruk record those two by hand meanwhile?

Both are waiting now, and nobody has said which way they go.
