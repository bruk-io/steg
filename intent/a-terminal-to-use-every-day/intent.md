---
kind: intent
author: Bruk Habtu
---
# Intent: Steg works as a terminal Bruk can use every day

## Problem

Bruk, 2026-12-19: "can we sort out the state of steg itself? I really want to use it as my daily driver".

Reading the code on `main` the same day: the server, kernel and CLI are solid. Sessions outlive the app, and reattach re-reads the live screen. The app is one window with one terminal. Typing, resize, paste in, colours, wide characters, font fallback and the cursor work. What stops a person using it all day:

- No mouse handling at all: the wheel or trackpad does not scroll back through output, and programs that ask for the mouse (vim, tmux, htop, less) never get it.
- No selection, so nothing can be copied out.
- Modifiers on named keys are dropped (alt or ctrl with an arrow, shift with tab), so moving by word at a prompt does not work.
- A cursor move that changes no cell does not reach the window, so arrow keys and a non-erasing backspace look dead. The fix is built and not merged (pull request 99; it waits for Bruk's live run).
- The shell is started as a login shell that is not interactive, so `.zshrc` is not read: no aliases, no prompt, none of the person's own setup.
- There is no app bundle: steg cannot be opened from the Dock or Spotlight; it is started from a build in a checkout.

## Proposed outcome

This first cut only. A person can open steg as an app and use it as their terminal for a day:

- It opens from the Dock or Spotlight like any app.
- The shell is their own: `.zshrc` is read.
- They can scroll back through output with the wheel or trackpad.
- They can select text with the mouse and copy it.
- Programs that ask for the mouse get it.
- Arrow keys, backspace, and modifiers with named keys do what they do in any terminal.
- vim, tmux, htop and less are usable in it.

Not in this cut: tabs and split panes, the command palette, settings and font choice, reconnecting to a restarted server, prompt marks (finished or failed), the component library's atoms, molecules and organisms, and the tool that records the app without a window. They stay with the second stopping point, "M1b: a window to work in", whose intent is drafted and parked.

## Affected users and systems

- A person using steg as their terminal on one Mac.
- The app.
- The kernel and server, where the window needs something they do not yet report or accept: mouse input, the shell's start.
- The build recipes for the app bundle.

## Constraints

- The spec documents (`docs/spec/`) and decision records (`docs/decisions/`) already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none.
- The app's design is the Design artifact (decision-10); components are built on GPUI directly (decision-11). Nothing from Zed's GPL crates enters the build.
- Workers do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard on Bruk's machine. Bruk does the live checks himself.
- A pull request that changes how the app looks carries an image, and a recording when it moves.
- macOS only.
- This intent is taken ahead of M1a and M1b, in the order `CLAUDE.md` sets for the stopping points, at Bruk's ask: he wants to use steg daily now. It takes select and copy, and key handling, out of M1b's list early, and adds no requirement to M1 and moves none out.

## Open questions

### Q1: How does a change in this cut that alters how the app looks get its image and recording, when workers may not capture the screen and the recording tool is not in this cut?

Bruk does the live checks himself, but the pull request still needs the image before he looks at it.

### Q2: Is the app bundle only for this machine (built locally, unsigned), or signed and notarised?

Nobody has said which; it changes what the build recipes must do.

### Q3: How will Bruk judge that this cut is reached?

A day of his own work in it is the obvious reading; nobody has said so.
