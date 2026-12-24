---
kind: task
step: 14
delivers: [R19, R20]
depends: [32-panes-by-keyboard, 33-see-and-switch-tabs]
size: 3
---
# Task: Open and close a tab from the window

## What to build

One thing a person can do: open a tab and close one, by key or mouse. Plan Step 14.

**Before any code:** check this text against `main` and the design artifact, and say on the pull request what either has made wrong. Work in small commits that each compile.

- Cmd-T sends `tab.new`, and the window follows to the new tab through task 33's switch.
- A "+" does the same. The artifact draws it on a session's row (`project/Molecules.dc.html`, `.lv-srow.on .lv-plus`), which this window does not have. Read the artifact for a new-tab control in the bar; if it is silent, ship the key alone and say so. Invent no place for it.
- Under the pointer a tab shows its close button in the status ring's slot (`project/Tokens.dc.html`, "Rules: sessions and tabs"), sending `tab.close` with no force. A refusal leaves the tab.
- Closing the shown tab moves the window to the session's new current tab. Closing the last tab is out of scope (C-empty-window): say what happens today.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- Capture-scenarios for the key, the close button, and the "+" if the artifact places one, each with a readback matching `steg tab new` or `steg tab close`; one showing a refused close.
- The pull request carries the stills named above.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try.
