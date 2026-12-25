---
kind: intent
author: Bruk Habtu
---
# Intent: A person can drop a file or screenshot onto a pane and get its path

## Problem

An agent drafted this intent. Nobody has asked for it in these words: its basis is daily use, inferred by the agent. It rests on a reading of the code and specs, and on Rex's documentation. The app was not run.

Dragging a file from Finder, or a screenshot's thumbnail, onto a pane does nothing: nothing in `crates/` handles a dropped file. To give a program in a pane a file's path today, a person has to type it, or copy the path elsewhere and paste it as text.

No requirement in `docs/spec/` mentions dropping a file, and no use of it was found in the design's export under `design/`. The nearest requirement is R17 (M1, doc-9): "The app supports text selection, copy, paste, find in scrollback, and clickable links."

Rex, steg's reference product, documents "Insert Path…", "Insert File…" ("Sends files from this device to the terminal and types their paths") and a call a Mac app makes "when a file is dropped on or pasted into a terminal". This intent covers only the drop.

doc-1 names coding agents as users of steg: "Claude Code and similar tools running inside steg terminals".

## Proposed outcome

- Dropping one file on a pane puts its path at that pane's cursor.
- Dropping several files puts all their paths there.
- A path that contains spaces reaches a shell as one argument.
- The path arrives as a paste, and Return is not pressed.
- While a file is dragged over the window, it is clear which pane will receive it.
- Dropping a screenshot's thumbnail puts the path of an image file that the program in the pane can read.

## Affected users and systems

- The person using the Mac app.
- Coding agents and other programs running in panes, which receive the path.
- The app and its UI components (`steg-app`, `steg-ui`).

## Constraints

- A drop never runs a command by itself, whatever the file is named.
- A drop sends input to no pane other than the one shown as receiving it.
- Pasting text, selecting text, and dragging a split handle keep working as they do now.
- What a drop does to a pane can also be done through the API (doc-1, principle 3: "every UI action has an API equivalent"). Sending text as a paste through the API is what `send-a-prompt-or-interrupt-to-a-pane`, proposed separately, adds. This constraint is met by that work, so it comes first or this intent's spec takes that part.

## Open questions

### Q1: Which release is this in?

No release is placed. Recommendation: M1, because the agent's guess is that it is small and touches daily work with agents.

### Q2: Does a pasted image with no file behind it count?

An image on the clipboard may have no path to give. Recommendation: leave it out of this intent, which covers drops.

### Q3: What does the drag highlight look like?

The design was not found to say. Recommendation: add it to the design before the app draws it, and invent no visual value.

### Q4: Can the program in the pane read what was dropped?

Rex documents that macOS may let the app open a dropped file but not the server, which runs the programs. A screenshot's thumbnail may also be a temporary file, or no file yet. Neither was tried with steg. Recommendation: the spec checks both on a real Mac before deciding whether a path alone is enough.
