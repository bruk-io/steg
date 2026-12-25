---
kind: spec
---
# Spec: A person can rename a tab or a session in the window

An agent wrote this spec and Bruk has not confirmed any choice in it. "The card" is "Renaming a tab or a session" in the design artifact (decision-10, `project/States.dc.html`). "The prototype" is `project/App.dc.html`. Both were read at artifact version `1798168242-fe7a`. "The field" is the text field a name is edited in.

## Requirements

### R1: A double click on a tab's name, or "Tab: Rename" in the palette, opens its name as a field

The card: "Double click the name, or run "Tab: Rename" or "Session: Rename" from the palette." The first click of a double click shows the tab, as a single click does today, and the second opens the field, so any tab in the bar can be renamed this way. "Tab: Rename" opens the field on the current tab, and brings it into view first if the row of tabs has scrolled it away. A double click whose presses are not both on the same tab's name, or one on its close button, opens nothing. With no session open, the action does nothing.

Checked by: window tests of a double click on a shown and an unshown tab, on a close button and across two tabs, and of the palette row.

### R2: A double click on the open session's name renames it, and the rest of empty bar still moves and zooms the window

- replaces: a-window-to-work-in.R46

A double click on the open session's name, or "Session: Rename" in the palette, opens that name as a field. All the rest of R46 stands, restated here: empty bar is all of the strip but its tabs, chips and buttons, and the open session's name is still part of it for a drag, so dragging the name moves the window. A double click on any other empty bar does what System Settings has for a window's title bar: zoom, fill, minimise or nothing. Moving and double clicking empty bar also work while connecting or disconnected, where a double click on the name does nothing, since nothing can be renamed. A press that starts on a tab, a chip, a button or the field never moves the window, however far it is dragged, and two quick clicks there never zoom it. A press on empty bar takes no keyboard focus and reaches no program. While the palette is open its scrim covers the bar, and a press there closes the palette. With no session open, "Session: Rename" does nothing.

Checked by: tests, with the window's move and double click replaced by a record of being asked, of a drag and a double click begun on empty bar, on the name and on each kind of control, attached and not.

### R3: The field takes the name's place, at the same size, with the old name selected

The card: "The name becomes a field of the same size in the same place, with the old name selected. Nothing opens." It holds what the bar showed: a tab's label, or else the title of its current pane; a session's label, or else its position number. A tab keeps its width while its field is open, whatever is typed, and a name longer than the field scrolls inside it. It is drawn as the design has it: 22px high, 6px at each side of the text with the text where it was, 6px corners, filled with `surface.ground`, text in the text colour at weight 600, and the caret and the selection's tint in the session's colour.

Checked by: stills of a tab and a session being renamed, in light and in dark.

### R4: The field edits as a one-line Mac text field does

The old name starts selected, so typing replaces it. Left and Right move the caret, Backspace and Forward Delete delete, Cmd-A selects all, Cmd-C, Cmd-X and Cmd-V copy, cut and paste, a press inside the field places the caret, and an input method composes in it. A paste takes the first line only, and no control character enters the field, whether typed, pasted or taken from a program's title.

Checked by: tests with no window of the field's editing, including a title and a paste that hold control characters.

### R5: While a name is being edited, nothing typed reaches a program

From the key or press that opens the field until it has closed, every key, paste and input-method text is the field's or goes nowhere. No other shortcut of steg's acts on what is behind it, Cmd-W included; quitting still quits, and sends no name. After Return the field takes nothing more until the server answers. The key that opened or closed the field is spent: held down, it repeats into neither the field nor a pane. During an input-method composition, the first Return or Escape ends the composition and leaves the field open. Switching to another app leaves the field open.

Checked by: a test for each kind of input with the field open and the server silent, asserting that nothing is written to any pane, and with Return and Escape held.

### R6: Return keeps the new name, and so does a press elsewhere

The name is set on the tab or session the field opened on, by its identifier, never on whatever is current when the answer goes out. A press outside the field saves and also does what that press does anyway. If what the field holds is what it opened with, nothing is sent: a tab that was never named goes on following its program, and a name another client gave meanwhile is not overwritten. Otherwise what is typed replaces whatever name the thing has by then.

Checked by: window tests of Return, of a press on a pane, on another tab and on empty bar, and of an unchanged field each way.

### R7: Escape puts the old name back

Nothing is sent.

Checked by: a window test.

### R8: Keeping an empty field removes the given name

A field that is empty, or holds only spaces, is kept by removing the label, never by setting an empty one. Spaces at either end of any other name are left off, as the prototype does. A tab then follows the program in its current pane, and a session is called by its position number. On something that had no label, nothing is sent.

Checked by: tests of an emptied field and a field of spaces, on a tab and a session, with and without a label.

### R9: A name the server refuses is not kept, and the window shows the server's reason

After Return the field stays open with what was typed, ready to edit, with R5 still holding. After a press elsewhere the field has been left: it closes, the old name is back, and the reason is still shown. Escape on a refused field puts the old name back. How and where the reason is drawn waits for the design (C3).

Checked by: window tests of a refused name (one holding `.`) by Return and by a press elsewhere.

### R10: If what is being renamed goes away, nothing is sent and the keyboard is held

When the tab or session being renamed closes, stops being the open one, or the connection is lost while its field is open, the field closes and nothing is sent. Keys and pasted text then still reach no program until the person presses Return or Escape, or presses a mouse button in the window. That Return or Escape is spent. So the rest of a name being typed, and the Return after it, never runs in whichever pane took its place.

Checked by: tests that close the tab and end the session from another client with the field open, then type and press Return, asserting that nothing is written to any pane.

### R11: A name given in the window is the one the command line shows

The window renames with `tab.set`, `tab.unset`, `session.set` and `session.unset`, the calls the command line makes, under the same rules for what a name may be (doc-2 section 4).

Checked by: a test against one real server that renames from the window and reads it back with `session list` and `tab list`.

### R12: The server says when a tab's label or position changes

`tab.changed`, carrying `id`, `label` and `position` (doc-14), is sent when `tab set` or `tab unset` changes a tab's label, and for each tab whose position a move changes. A call that changes nothing sends none. `steg event watch` shows it.

Checked by: server tests of a set, an unset, a move and a set of the same label.

### R13: A tab or session renamed elsewhere shows its new name in an open window straight away

A tab by R12's event, a session by `session.changed`, as today. A field already open keeps what is typed in it.

Checked by: window tests that deliver each event, with a field open and without.

### R14: After the open session is renamed, quitting and reopening the app comes back to it

The app opens that session and makes no other. This needs the session-shown-last rule: `a-window-to-work-in` R23, or `restore-layout-after-restart` R17 once merged. The rule is not yet in the code, and this intent waits for it and does not build it (C5).

Checked by: a test against one real server that renames the session called `steg-app`, runs the app's startup again, and finds the same session and no new one.

## Design

**The field (`steg-ui`, `steg-app`).** A new molecule, `crates/ui/src/molecules/name_field.rs` (new), draws R3. What it holds, its caret and selection, what a key does to it and what a save sends are decided without a window in `crates/app/src/rename.rs` (new). The text entry in `crates/app/src/find.rs` and `palette.rs` only appends and deletes from the end, so it does not meet R3 or R4; decision-11 has steg write its own text field, from GPUI's examples. `crates/app/src/ime.rs` and `input_method.rs` send composed text to the field while it is open.

**Opening it.** `crates/app/src/actions.rs` gains "Tab: Rename" and "Session: Rename", with no key. `a-window-to-work-in` R36 and R37 left renaming out until the work that builds it, so neither is replaced. `crates/ui/src/molecules/tab.rs` draws the field in place of the title, keeping its slot; `crates/ui/src/organisms/bar.rs` (`open_name`) and `crates/app/src/tabs.rs` do the same for the session. `crates/app/src/strip.rs` today answers a double click on any empty bar with macOS's action; it gains the name as a place of its own, which moves the window on a drag and renames on a double click (R2).

**Saving.** `crates/app/src/window.rs` sends the calls and waits for the answer, as the palette does for a colour. An empty field is `unset --label`, since the server stores an empty label if it is set (`crates/kernel/src/label.rs`). The server can refuse a label holding `/`, `:` or `.`, beginning with `@`, all digits, or shaped like an identifier. So a tab's title such as `main.rs`, edited and kept, is refused.

**Held keyboard (R10).** A state of its own in `rename.rs`, ahead of the pane's key routing. The window already spends a key when an event makes the palette moot; this goes further and holds the keyboard until the person acts.

**The event.** `tab.changed` is added to `crates/sdk/src/tree_event.rs` and `crates/sdk/src/description/methods/event.rs`, and sent from `crates/server/src/runtime/arrangement.rs`, which already compares the tree before and after a change, so that it gains each tab's label and position. A tab created or closed shifts the positions after it; `tab.created` and `tab.closed` tell of that and this sends nothing more, which reads doc-14's "A move sends one". The app handles the new variant in `window.rs` and `caption.rs` and fetches the session's tabs again. No open or merged pull request had made this fix on 2026-12-25 (`git log origin/main`, `gh pr list`), so by the intent's Q1 it is part of this intent.

**Where the design differs from itself.** The card says an empty name "puts back the automatic one: the program in the active pane"; the prototype keeps a session's old name. This spec follows the card and Q4. The prototype labels the actions "Tab: Rename…" and "Session: Rename…"; this spec follows the card and the intent, with no ellipsis, since neither opens a palette step.

**Left out.** Panes (Q3). Renaming in the side bar, which the card draws and `put-the-bar-on-the-side` builds. Renaming a session from its chip before opening it. Keyboard focus reaching the names, and VoiceOver (`use-the-window-without-a-mouse`); the prototype names the fields "Tab name" and "Session name" for it.

**What this changes in what is accepted.** It ends `a-window-to-work-in` R46, through R2. It adds to what doc-10 R79 and doc-14 already require and changes no requirement in `docs/spec`. No decision record needs to change.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| The window renames through the same API the command line uses. | R11. |
| After the open session is renamed, quitting and reopening the app comes back to it. | R14, which depends on the session-shown-last rule being built: `a-window-to-work-in` R23, or `restore-layout-after-restart` R17 once merged (C5). |
| The rules for what a name may be (doc-2 section 4) stay as they are. | R11 and R9: the server alone judges a name. R4 and R8 limit only what the field sends. |
| The rest of the empty bar still moves the window, and a double click on it still does what macOS is set to do (R46 of `intent/a-window-to-work-in/spec.md`). | R2. |
| A change to how the app looks takes its values from the design artifact, and its pull request carries an image, or a recording when it moves. | R3's values are the design's. What it does not draw is in C3 and C4. The pull requests that draw the field carry images. |

## Open questions from intent

### Q1: Must a tab renamed from the command line show in an open window as part of this?
- answer: answered

Yes. The intent's recommendation is taken, and Bruk has not confirmed it. The separate fix had not been made when this was written, so the event is part of this intent (R12, R13), for a tab's label and position.

### Q2: A double click on the session's name zooms the window today. Should it rename instead?
- answer: answered

Yes, and the rest of the bar keeps R46 (R2). The intent's recommendation, not confirmed by Bruk.

### Q3: Can a pane be renamed the same way?
- answer: answered

No. The intent's recommendation, not confirmed by Bruk.

### Q4: What does an empty name put back for a session?
- answer: answered

The position number (R8). The intent's recommendation, not confirmed by Bruk.

### Q5: What does the window show when a name is refused?
- answer: answered

The field stays open with what was typed and the server's reason is shown (R9). The intent's recommendation, not confirmed by Bruk. It does not cover a name saved by a press elsewhere; R9 closes that field, which is this spec's own choice. How the reason is drawn is carried to C3.

### Q6: What happens when the session called `steg-app` is renamed?
- answer: answered

The session-shown-last rule, `a-window-to-work-in` R23, or `restore-layout-after-restart` R17 once merged, is built before session renaming, by `a-window-to-work-in` plan step 45 or by that intent, and this one changes neither requirement (R14, C5). The intent's recommendation, not confirmed by Bruk.

## Areas of concern

### C1: Every recommendation and choice here is an agent's
- owner: Bruk

The intent was drafted by an agent, and so is this. The answers to Q1 to Q6, and these choices of this spec's own, are unconfirmed: an unchanged field sends nothing (R6), spaces at the ends are left off (R8), a name refused after a press elsewhere is dropped (R9), and a shortcut such as Cmd-W does nothing while a field is open (R5).

### C2: Typing meant for a name could run in a program
- owner: Bruk

Another client can close the tab or end the session while a person is typing its name. If the field only closed, the rest of the name and its Return would go to whichever pane took its place, and could run a command there. No requirement in force decides this. R10 requires the safest behaviour meanwhile: the keyboard is held until the person acts. Its cost is a window that ignores typing for one keypress or click, with nothing on screen saying why, since the design draws nothing for it.

### C3: The design does not draw a refused name
- owner: Bruk

R9 requires the server's reason to be shown, and neither the card nor the prototype draws one. The task that shows it needs the design to draw it first. No place or look is invented here.

### C4: The design does not draw a session's field in the top bar
- owner: Bruk

The card draws a session's field in a side-bar row, and the prototype's "Session: Rename" moves the bar to the side to show it. The app has only the top bar. R3 puts the same field in the name's place there. "The same size" also means a session called by its position, such as `2`, gets a field one character wide, which a longer name scrolls inside. Proposed: the design draws the top-bar field, with a least width, before it is built; meanwhile it is the name's size.

### C5: R23 is listed as built, and its last-used rule is not in the code
- owner: Bruk

`asdlc requirement list` shows `a-window-to-work-in.R23` as built. On `main`, `find_or_make_session` (`crates/app/src/startup.rs`) only looks for the label `steg-app`. So today, renaming that session would leave the next opening in a new, empty one, with the renamed session and its programs still running but not shown. Session renaming must not ship before the session-shown-last rule: `a-window-to-work-in` R23, or `restore-layout-after-restart` R17 once merged. This intent waits for `a-window-to-work-in` plan step 45, or for `restore-layout-after-restart`, and does not build the rule itself. Tab renaming does not wait.

### C6: The server accepts control characters in a name
- owner: Bruk

A label is not checked for control characters (`crates/kernel/src/label.rs`), and the command line's plain output replaces only tabs and newlines (`sanitize_for_plain_text`, `crates/steg/src/cli/output.rs`), so a label set through the API can put an escape sequence on a terminal that lists it. This predates the intent, and the intent keeps the naming rules as they are. R4 keeps the window from adding one, including from a program's title. Whether the server should refuse or the command line should strip them is for Bruk.
