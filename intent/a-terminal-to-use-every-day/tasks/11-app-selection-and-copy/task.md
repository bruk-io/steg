---
kind: task
step: 11
delivers: [R7]
depends: [10-app-mouse-events, 18-blank-cells-are-spaces]
size: 5
---
# Task: Select text with the mouse and copy it, in the live screen and in scrollback

## What to build

One thing a person can do: drag over text in a pane, see it highlighted, and press Cmd-C to copy it.

**Rewritten 2026-12-23, by the orchestrator standing in for the owner**, from a plan checked against the code by three critics. It replaces the earlier text in four ways:

- Tasks 11 and 12 are one piece of work. A selection is anchored to `RowId`s, which name a row whether it is live or in scrollback, so one mechanism serves both.
- A selection is dropped when the *selected text* changes, not on every update. The earlier text cleared it on any `Delta` or `Full`, which would lose it whenever anything on screen moved. R7 says "the moment the screen changes under it".
- The code is in `window.rs` and `AttachedState`, one selection per pane, not `main.rs`.
- The check of the `gpui` pin is met: the workspace has moved.

### Behaviour

| Gesture | Result |
|---|---|
| Press that focuses another pane | Unchanged: swallowed, no selection touched |
| Left press in the current pane | Clears that pane's selection, even if the press is reported. If the decision is `Select`, begins a new one by `click_count` |
| Local left press in the margin, or in the strip under the last row | Anchors on the nearest drawn cell. Reported presses keep the strict cell lookup |
| Left press in an ended pane | Clears that pane's selection, nothing else |
| Right or middle press | Leaves the selection alone |
| Plain click | Selects nothing |
| Drag | Covers both end cells. Dragging back leaves the first cell selected |
| Double-click / triple-click | Selects a word / the whole row. Dragging on extends by words / rows |
| Shift | Already makes the press local (`mouse.rs:153-172`). The gesture stays local until release, even if Shift is let go |
| Wheel during a drag | The selection follows the view |
| Cmd-C | Copies the current pane's selection. Always consumed, does not move the view, keeps the selection. With no text selected, the clipboard is untouched. Works on an ended pane |

**Word.** A run of graphemes that are not whitespace, not U+2500 to U+257F, and not one of `` ' " ` | : ; , ( ) [ ] { } < > $ ``. Keep the set in one constant. On a delimiter or blank, the unit is that one cell.

**Wide characters.** A unit widens to the whole grapheme. It is copied once.

**When a selection is dropped**

Always, including mid-drag:
1. The epoch changed.
2. The alternate screen switched.
3. `range.start.row < oldest_row`.
4. A selected row is at or after `top_row` but past the end of the grid.

Only when no drag is in progress:

5. A selected row is readable and its text in the selected columns differs from the copy.

During a drag, changed text refreshes the copy instead. The highlight and the copied text still agree.

A selection survives output elsewhere, scrolling off the screen, colour-only changes, edits outside the selected columns, typing, view scrolling, losing window focus, and the pane ending.

**When the end moves.** It moves only when the pointer reaches another screen cell, or when the drawn view moved for a reason other than output (a wheel tick, or a history page landing). Output that scrolls under a still pointer never extends it. This stops a one-pixel jitter after a double-click from taking extra lines.

**Text.** Each row is trimmed with `trim_end`, and rows are joined with `\n`. No newline is added after the last row. Blank rows in the range give empty lines.

### Shape

- New `crates/app/src/selection.rs`, with no gpui types: the range as `RowId`s and columns, how it grows, when it drops, and its own copy of the rows it covers, because a live view never fetches scrollback. The highlight and the copied text both read that copy, so they cannot disagree.
- Today any output ends a held drag (`pointer_capture.clear()` on every update while mouse reporting is off). That must stop for a press the app kept for itself.
- A move follows what the press decided. Every pane registers a window-level move listener, so a move into the same cell does nothing.
- Making a pane taller can pull history back into the live screen: held rows at or after the live top are dropped.
- The highlight is painted after cell backgrounds and before glyphs, because the colour is opaque.
- Decisions are functions over `AttachedState`, which a test can build; `AppWindow` stays thin.

### Left out on purpose

- Scrolling by itself when a drag passes the edge. It is a follow-up task, together with harness support for positions above the grid and for a scripted click count. Until then, use the wheel while dragging.
- Recolouring selected text that has its own background.
- Joining soft-wrapped lines (R7's own non-goal).
- Shift-click to extend, and rectangular selection.
- Starting a selection in an ended pane.
- Clearing on Escape or typing.
- One selection across panes.
- Fetching rows only for a selection.
- Erased cells that carry a background colour, and joined-emoji width. Both are separate bugs.

## Design artifact

- The colour: `project/Details.dc.html`, both terminal themes, gives selection as `#38354d` dark and `#e2dcf7` light. The code has both as `TerminalTheme::selection`; read it by that name.
- `project/Tokens.dc.html`, "Rules: surfaces": "Selection is a filled shape". Nothing is underlined.
- It is silent on every gesture, on the word rule, and on copying. The behaviour above is decided here.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed: its clipboard is a value in memory.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `selection.rs`'s tests cover each row of the tables above, both ends of a drag, wide characters, and a range that spans live and held rows. The wiring's tests cover a drag that continues while output scrolls, which fails if the capture is cleared on every update.
- Copy is proved by the text handed over in a test and by a capture-scenario that copies and pastes back.
- Capture-scenario stills or a recording show: a drag while output arrives; the highlight moving with its text; a selection reaching into scrollback; a Shift-drag over a program that has mouse reporting on.
- The pull request says double-click and triple-click are proved by tests alone, since the capture tool sends single clicks.
- `just check` passes at the final commit.
