---
kind: intent
author: Bruk Habtu
---
# Intent: A window to work in for an afternoon

## Problem

Steg's first release "is reached through two stopping points, each usable by itself" (Bruk, 2026-11-15). The second is "M1b: a window to work in", and it is not reached yet.

Some of it is built and merged: a bare window with one terminal you can type in and resize, drawn in an installed monospace font on the cell grid, that shows when its program has ended; the `steg-ui` package with its foundations generated from the design; and a cursor that dissolves and re-forms while it waits for a key. It was tracked on the asdlc 1 board, kept as history under `docs/history/board/` now that the repository has moved to asdlc 2.

What the old board still held open for this stopping point when it was frozen on 2026-12-05, and what has happened to each piece since:

- The app: connecting to the server and holding what it reports (TASK-1.52), the design's named values in light and dark (1.53), the bar (1.54), panes, their headers and the layout (1.55), the terminal view and its latency budget (1.56), select, copy and paste (1.57), actions and default key bindings (1.58), measuring key to paint (1.122), font settings (1.133), and a terminal sized by another client (1.134). Select, copy and paste (1.57) is now `intent/a-terminal-to-use-every-day`'s own problem: its plan and tasks cover selection and copy, not built yet (tasks 11 and 12, both waiting on that intent). The design's named values (1.53) are built and already reach the app: `crates/ui/src/foundations/generated.rs` carries light and dark values generated from the design artifact, and `crates/app/src/window.rs` already builds its `Theme` from them (`Theme::with_default_session`), not from a placeholder. The bar, panes' headers and layout (1.54, 1.55) and actions and key bindings (1.58) are still open: nothing in `crates/app/src` draws more than the one pane the window attaches to, and nothing beyond encoding a keystroke to bytes for the terminal exists as an app-level key binding or action. 1.56, 1.122, 1.133 and 1.134 are untouched by anything accepted since 2026-12-05: nobody has reassigned them elsewhere, and whether they belong in this intent's outcome or come later is open (Q7).
- The components: the atoms (1.99 to 1.102, with the icon set's shapes in 1.118), the molecules (1.103, 1.104) and the organisms (1.106, 1.107), and the repository's rule for each level (1.95). Still open: `crates/ui/src/atoms/mod.rs`, `molecules/mod.rs` and `organisms/mod.rs` each still read "Empty today (TASK-1.91)".
- Shell panes that emit prompt marks, so a command typed at a prompt shows finished or failed (1.85). The kernel and sdk halves of this are built: the kernel reads OSC 133's prompt marks (`crates/kernel/src/terminal.rs`) and keeps a pane's own `Status` (`running`, `Finished`, or `Failed { exit_code }`), and the sdk's `PaneRecord` already carries that `status` field (`crates/sdk/src/record.rs`) over the API. The app half is not built: nothing in `crates/app/src` reads a pane's `Status` at all.
- The first release check: a session survives the app, end to end (1.65). Still open; no such check exists. The mechanism it would check already works piecemeal - the app finds or makes one labelled session and reattaches to it (`crates/app/src/startup.rs`'s `find_or_make_session`), and a terminal's screen is re-read whole on reattach - but nothing proves the whole path end to end yet.
- The cursor: it blinks by default (1.152). Two fixes were waiting to merge: a cursor move with no cell change reaches clients (1.153, pull request 99), and the review fixes to the dissolve (1.127, pull request 101). Both have since merged (pull request 99 on 2026-12-19, pull request 101 on 2026-12-20), carrying their images through the capture tool `intent/record-the-app-without-a-window` built (see the next bullet). Whether the cursor blinks by default at all is now `intent/the-cursor-animates-by-default`'s own problem, not this one's.
- "We need a way to set this up for our workers to do the recordings" (Bruk, earlier): workers could not launch the app, type into it or capture the screen on Bruk's machine, so every change to how the app looks waited for him to record it by hand. This is now done: `intent/record-the-app-without-a-window` was accepted and built. The headless capture tool exists (`just capture-scenario`), GPUI moved to a pinned commit of Zed's own repository, and pull requests 99 and 101 both merged carrying their images through it.

On 2026-12-20, using the app built from `main`, Bruk made split panes from the command line and looked at the window. His words: "visually it does look like the window is split however there is no indication of the boundary of the panes", and then "i have a few panes open - how am i to switch to another?" What was actually happening, the orchestrator's reading, checked on his running server at the time: the window attaches to one pane at start and draws only that pane; the server had shrunk that pane to its share of the layout, so the window showed a small terminal with empty space where the other panes would be. Nothing in the app draws another pane, a border, or a tab, or switches focus.

Later the same day he asked: "am i able to see the split panes and tabs in the ui?" The answer was no.

He wants steg as his daily driver: "really want to use it as my daily driver" (2026-12-19).

Checked while updating this document: the kernel and server already hold and report the whole session, tab and pane tree, its layout, and the operations this intent's outcomes need (`crates/kernel/src/tree.rs`'s `split_pane`, `new_tab`, `focus_pane`, `focus_tab`, `swap_panes`, `tab_layout`; the sdk's `TreeSnapshot`, `TabTree`, `SessionTree`; the server's `event.watch`, which replies with the tree and can push its changes). The gap this intent is about is entirely on the app side: it does not yet read or act on any of this.

Three more accepted intents touch this same app window without being part of this one: `intent/drawing-defects-seen-on-first-use` (the block cursor's character reveal when unfocused, ligatures, and padding around the grid), `intent/closing-an-idle-pane` (a CLI-only fix to `pane close`'s refusal, with no window involved), and `intent/names-for-panes-nobody-named` (a generated name for a pane nobody labelled, and a new way to write a target). None of their outcomes are asked for again here; the window this intent proposes will want to show whatever name or label the last of those settles on for a pane.

## Proposed outcome

A person can "work in one window for an afternoon":

- Every pane of the current tab is drawn in the window, each in its place in the layout, with a visible boundary between panes and a visible mark of which one has keyboard focus.
- A person can move focus to another pane by clicking it and by a key.
- The tabs of the session are shown, and a person can switch tab by clicking and by a key.
- Splitting, closing, and creating a tab can be done from the window, with no command line.
- A split or tab made from the command line appears in an open window at once.
- A pane's name or label is shown where the design puts it, including a generated name if `intent/names-for-panes-nobody-named` has given the pane one by the time this is built.
- The bar, pane headers and the rest of their layout, as the design calls for.
- Each action above - moving focus, switching tabs, splitting, closing, creating a tab - has a key binding, from a default set the spec picks (Q2).
- A command typed at a shell prompt shows finished or failed in the window.
- A session is still there after quitting and reopening the app, proven end to end.
- The `steg-ui` atoms, molecules and organisms the bar, pane headers and layout need are built. (The design's named values themselves, light and dark, are already built and already reach the app - see Problem.)

## Affected users and systems

- A person using steg as their terminal on one Mac.
- The app and `steg-ui`.
- The repository's tools, for the image and recording each pull request needs.

## Constraints

- The stopping points "divide M1's work; they add no requirement and move none out of M1".
- The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none.
- The app's design is the Design artifact (decision-10), and its components are built on GPUI directly, in a package of their own (decision-11).
- GPUI comes from Zed's own repository at one pinned commit. The `gpui-pre` republish is a fallback only Bruk can choose.
- Nothing from Zed's GPL crates enters the build.
- Workers do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard on Bruk's machine.
- A pull request that changes how the app looks carries an image, and a recording when it moves.
- macOS only.

## Open questions

### Q1: Is the icon work still parked?

"Ignore the icon asdlc changes for now" (Bruk). TASK-1.99 and TASK-1.118 were left untouched since, and the app bundle built by `intent/a-terminal-to-use-every-day` still ships with no icon.

### Q2: Which key bindings?

A default set is needed for moving focus, switching tabs, splitting and closing. Nobody has said whether it follows tmux's own bindings, the old board's design, or macOS terminal conventions.

### Q3: Is resizing a pane by dragging its border in this intent?

### Q4: Are several windows in scope?

### Q5: What order does this take against the intents still landing that touch the same app files - `a-terminal-to-use-every-day` (selection and copy), `drawing-defects-seen-on-first-use` (the cursor reveal, ligatures and padding), and `names-for-panes-nobody-named` (the target grammar change)?

### Q6: Should the first slice be the smallest thing that removes today's confusion - drawing all panes with borders and letting a click move focus - before the bar, tabs and components?

### Q7: Do 1.56 (the terminal view's latency budget), 1.122 (measuring key to paint), 1.133 (font settings) and 1.134 (a terminal sized by another client) belong in this intent's outcome, or come later?
