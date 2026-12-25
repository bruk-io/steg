---
kind: intent
author: Bruk Habtu
---
# Intent: A person can move through a pane's history, prompt by prompt, and copy from it without the mouse

## Problem

An agent drafted this intent. Nobody has described the problem or asked for this in their own words: it rests on the specs, the code on `main` and Rex's documentation, read 2026-12-25. Merging it is what would make it wanted.

Only one part is a requirement. doc-9 R18 (M2): "The app can jump between shell prompts in scrollback." The marks that would find a prompt are part of R14 (M1): "OSC 133 prompt marks". The rest, moving by page and to the ends and selecting with the keyboard, is a gap against Rex and the drafter's expectation of daily use. R17 (M1) asks for selection and copy, and says nothing about the keyboard.

- Finding where the last command started means scrolling by hand. The app's actions (`crates/app/src/actions.rs`) have none that jumps to a prompt, moves by a page, or goes to the top or bottom of the history.
- Selecting text in a pane needs the mouse. Cmd-C copies a selection, and no key makes one.
- The shell integration steg adds to zsh (`crates/server/src/zsh/zshenv`) marks where a command's output starts and where the command ends, not where the prompt is. The kernel drops a prompt mark that reaches it (`crates/kernel/src/terminal.rs`).
- Rex's documented Mac actions include jumping to the previous and next prompt (Cmd-Up and Cmd-Down), scrolling a page (Cmd-Page Up and Cmd-Page Down), to the top and bottom (Cmd-Home and Cmd-End), and a copy mode that selects with the keyboard (Shift-Cmd-C).

## Proposed outcome

From R18:

- In a zsh pane with no setup, a key moves the view to the previous shell prompt, and another to the next.

Not required by any requirement:

- A key moves the view up a page, and another down a page.
- A key goes to the top of the pane's history, and another to the bottom.
- A person can select text on the screen and in the history, and copy it, using the keyboard alone.
- While a person is moving through the history or selecting, one key returns to the live screen.
- Each of these is listed in the command palette with its key.

Not in this intent: finding text (R41 of `a-window-to-work-in`), how much history a pane keeps or clearing it, rebinding keys, and programs writing to the clipboard.

## Affected users and systems

- A person using steg as their terminal on one Mac, and the output of the commands and coding agents in its panes.
- The shell integration and the server, the kernel, the sdk and its API, the app and its components.
- Release M2, where doc-1 puts R18.

## Constraints

- A key that is not bound reaches the terminal unchanged (R29).
- Every key the app takes for itself holds Cmd, so none is taken from a program (`a-window-to-work-in` Q2).
- Typing and pasting still return the view to the live screen, and the wheel and mouse selection work as they do now.
- steg works with no configuration (doc-1, R22), and no file of the person's is changed to get the prompt marks.
- Anything the app can do, the CLI and Python can do, through the same API (doc-1).
- The Design artifact (decision-10) was searched as text, all twelve pages, on 2026-12-25 and nothing was found about jumping between prompts, scrolling by key, selecting by keyboard or showing that a view is scrolled back. Nothing new is drawn without a design for it.

## Open questions

The recommendations are the drafter's, not the owner's.

### Q1: Is only the prompt jump wanted, or all of it?

Only the jump is required. Recommendation: take the jump, paging and top and bottom together, and leave selecting by keyboard to an intent of its own, since it is much the larger part.

### Q2: Which keys?

Recommendation: Rex's defaults, listed under Problem. Steg's action table uses none of them today. A laptop keyboard types Page Up, Page Down, Home and End with Fn and an arrow, which the owner should try before accepting them.

### Q3: What about shells other than zsh, and shells inside a pane?

Steg's integration is for zsh only. Recommendation: jump to any prompt mark (OSC 133) that arrives, whoever sends it, so a person's own shell setup works, and add no other shell's integration here.

### Q4: What do the keys do when there is nowhere to go?

This covers a pane with no prompt marks, a mark already dropped from history, and a full-screen program on the alternate screen. Recommendation: the view does not move, and the keys are not passed to the program.

### Q5: Does "the CLI and Python can do it" apply to moving a view?

The scrolled position is held by the app alone, not by the server. Recommendation: the API gives where the prompts are in a pane's history, so that any client can read from one, and moving the window's view stays the app's.

### Q6: How deep is keyboard selection, if it is wanted?

Rex's copy mode has word, line and block movement, its own search and counts. Recommendation: move by character, word, line and page, start a selection, copy and leave; while it is open, keys act on the selection and do not reach the program.
