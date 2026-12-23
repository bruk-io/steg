---
kind: task
step: 11
delivers: [R8, R17, R20]
depends: [06-pane-click-focus]
size: 5
---
# Task: Split a pane, close it, and move between panes, from the keyboard

## What to build

One thing a person can do: split a pane, close it and move between panes without the mouse or the command line. Plan Step 11 has the design and the table of keys; build that.

**Before any code:** check this text against `main` and the design artifact, and say on the pull request what either has made wrong. Work in small commits that each compile.

- New `crates/app/src/actions.rs`: a pure function from a keystroke to an action, consulted in `on_key_down` before `keys::key_to_bytes`. It is the app's one place for key bindings; later tasks add to it. A key it does not know goes on exactly as today.
- Requests go through the client's general call (task 29), to the pane `current_pane_for_display` names. Put the request-sending code where a button can call it too (task 36).
- The window redraws through task 11's reconciliation. This task adds no redraw of its own.
- A new pane takes focus as `pane.split` already does it. `pane.split` emits no focus event (the spec's C-focus-event), so confirm the highlight and the keys follow to the new pane.
- A close refused because a program is running leaves the pane as it was. Say on the pull request what the person sees; today that is nothing, and whether that is good enough is worth a line.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A unit test of the keystroke-to-action function covers every key in the table, a near miss for each (the same key without Cmd, and with an extra modifier), and Cmd-V still pasting.
- A capture-scenario with three panes moves focus once per direction, including the edge and the wrap.
- A capture-scenario splits right, splits down and closes by key, with a `tab.show` readback after each, and shows a close refused while a program runs.
- R8's remaining proof: a test that a key straight after a click, with no reply in between, reaches the clicked pane. It fails if keys follow `Attachment::current_pane`. `Attachment` cannot be built in a test today; make the choice of pane testable rather than skip this.
- The pull request carries the stills named above.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try.
