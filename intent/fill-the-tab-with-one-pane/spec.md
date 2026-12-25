---
kind: spec
---
# Spec: A person can fill the tab with one pane and go back to the split

## Requirements

### R1: The current pane's caption has a button that fills the tab with that pane

The button is between "Split down" and "Close pane", with the design's "Fill the tab" glyph and a tooltip that reads "Fill the tab", with no shortcut. It goes where the design drops it: a caption under 200px has only the title and close. A tab with one pane has the button too.

### R2: While a pane fills the tab, the same button restores the split

In the same place, it is named "Restore the split" in its tooltip and draws the design's "Restore" glyph (area of concern C3).

### R3: The palette fills and restores

One action for the current pane, listed after "Pane: Split down" and before "Pane: Close", with no shortcut. It reads "Pane: Fill the tab", and "Pane: Restore the split" while a pane fills the tab.

### R4: The window draws every pane of the current tab in its split, or only the filled pane over the whole tab

- replaces: a-window-to-work-in.R2

With no pane filling the tab, each pane is drawn in its own rectangle from the server's layout, as before. While one fills it, that pane alone is drawn, with its caption, in the rectangle a tab with only one pane would give it, and no border between panes can be seen, grabbed or dragged.

### R5: A fill or restore made by any client shows at once in every window showing that session

That includes one made with the command line, and a window that opens the session, or switches to the tab, after the fill was made.

### R6: Restoring puts every pane back where it was

Filling and then restoring, with nothing else done, leaves the layout tree and every split's ratio exactly as they were.

### R7: A pane out of sight keeps running

Its program is not stopped, paused or restarted. After a restore the pane shows everything the program printed meanwhile, and its title, directory and status as they are now.

### R8: A pane out of sight keeps the terminal size of its share of the split

Filling does not resize it. A window resized during a fill resizes it as it would with no fill.

### R9: The filled pane's terminal takes the size of the whole tab

Restoring gives it the size of its share again.

### R10: A tab's filled pane is always its current pane

Filling a pane makes it the current pane of its tab. It does not change the session's current tab, or what any window shows of another tab.

### R11: Nothing typed or pointed in a window reaches a pane that window is not drawing

Keys, committed input-method text, pastes, mouse reports, wheel steps and held mouse buttons. This holds while the window has only part of the news of a change: a window that knows of a fill but takes another pane to be current draws the split.

### R12: Moving focus to another pane restores the split

By a directional key, by going to a pane from the palette, or by `pane focus` from any client. The split is restored and focus goes where it would have gone with no fill. A request that moves no focus, such as a direction key at an edge with nothing to wrap to, or focusing the filled pane itself, leaves the fill.

### R13: Splitting a pane restores the split first

Any split in the tab, from the window or from any client, with or without `--no-focus`. Whether there is room is judged on the pane's share of the split, not on its filled size.

### R14: A split that fails leaves the fill as it was

A split that is refused for room or for a bad label, or whose program cannot be started, changes nothing.

### R15: Closing a pane, or moving one into or out of the tab, on request restores the split

`pane close` or the window's close, of the filled pane or of any other in the tab, and `pane move` from or to the tab. A close that is refused, or asked about and not confirmed, changes nothing.

### R16: A hidden pane that closes because its shell exited leaves the fill

The filled pane stays filled. When the filled pane's own shell exits, it closes and nothing fills the tab.

### R17: What neither moves focus nor adds or removes a pane leaves the fill

A new tab, switching tabs or sessions, resizing or swapping panes from the command line, and reading from or sending to a pane out of sight. On return to the tab the same pane still fills it.

### R18: `pane set --zoomed` and `pane set --no-zoomed` take the same targets and succeed as they do now

Same flags, output and exit status. `--zoomed` on a pane that is not current now also makes it current (R10, area of concern C1).

## Design

Read in the code on `main` and in the Design artifact (decision-10, version `1798168242-fe7a`) on 2026-12-25.

**What the design says.** `project/App.dc.html` draws the caption's third button named `zoomLabel` ("Fill the tab" or "Restore the split"), lists "Pane: Fill the tab" / "Restore the split" with no key, and shows only the active pane while the tab is filled; its split and close clear the fill. `project/Atoms.dc.html` shows the tooltip "Fill the tab". `project/IconSet.dc.html`, card "Pane", has "Fill the tab" and "Restore". `project/Organisms.dc.html`, pane layout: "The active pane covers the tab. The others keep running and keep their shares for when it ends." `project/Molecules.dc.html`, "Pane caption": split and fill are dropped under 200px. The design shows no motion for a fill, so none is added.

**Server and kernel.** The rules live in the server, so that every client follows them (doc-1, principle 1). `crates/kernel/src/tab.rs`: `fill_pane` also makes the pane current; `focus` to another pane, `split_pane`, a requested close and a move in or out clear the fill. `record_exit` in `crates/kernel/src/tree.rs` closes a shell's pane through `close_pane` today, so it needs a path of its own that leaves another pane's fill. The rollbacks of a failed split (`crates/server/src/dispatch/pane.rs`, and `rollback_mint` in `crates/server/src/runtime/start.rs`) put the fill back. `crates/server/src/runtime/arrangement.rs` already tells clients of a change to `zoomed` (`tab.layout_changed`) and then of the new current pane (`pane.focused`). No method, parameter or record field is added.

**App.** `crates/app/src/window.rs` keeps the tab's `zoomed` from its `TabRecord` and from `tab.layout_changed`, which it ignores today. A fill is drawn only when the filled pane is the one the window takes to be current. That meets R11 between the two events, after a focus key and before the server answers it, and with a server that predates R10. `crates/app/src/layout.rs` gives either every pane's rectangle or the one. Every pane stays attached, so captions, statuses and clipboard copies from hidden panes arrive as now. Sizes declared: the filled pane its drawn rectangle, each hidden pane its share. The kernel's `lost_by` already ignores a pane larger than its share. A button held in a pane that is about to be hidden is released to it first, a border drag ends, and a find field on that pane closes. Directional focus still picks the neighbour from the tab's split layout, and the window's smallest size is still worked out from the split, so that a restore fits.

**Controls.** `crates/app/src/actions.rs` gains the action, with no key and a title that depends on the tab; `crates/app/src/palette.rs` lists it; `crates/app/src/caption.rs` draws the button (`IconKind::Expand` exists, and the caption molecule already asks for it); `crates/app/src/tooltip.rs` names it; `crates/ui/src/atoms/icon.rs` gains the Restore glyph, with the strokes of `project/IconSet.dc.html`. Both send `pane.set` with `zoomed`.

**Requirements elsewhere.** `a-window-to-work-in.R2` ends and R4 takes its place. doc-15 R9 and R96 are met and not changed; R10 to R17 add rules R96 does not state. `a-window-to-work-in.R5`, `.R17` and `.R21` stay: a hidden pane's rectangle for its size is its share, and focus keys and border drags work on the split. No decision record needs changing for this spec. Taking Q3's recommendation would need decision-7 changed.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| Filling changes nothing in the layout tree (R96). | R6. The fill stays a mark beside the tree, as `crates/kernel/src/tab.rs` holds it now. |
| Panes that are out of sight keep running (R96). | R7, R8 |
| The command line's `pane set --zoomed` and `pane set --no-zoomed` keep working as they do now. | Not met in one respect: R18 keeps targets, output and exit status, but R10 makes `--zoomed` move the tab's current pane. See C1. |
| How it looks comes from the design artifact (decision-10), with no invented visual value. | R1 to R4, and "What the design says" above |

## Open questions from intent

### Q1: What do a directional focus key, a split, closing another pane or a new tab do while a pane fills the tab?
- answer: answered

From the intent's recommendation; the owner has not confirmed it. Moving focus to another pane, splitting or closing a pane restores the split first and then does what was asked. A new tab leaves the fill. A request from the command line follows the same rule (R10, R12, R13, R15, R17). What the recommendation does not cover is in R14, R16 and area of concern C4.

### Q2: Which key fills and restores?
- answer: answered

None to begin with, from the intent's recommendation; the owner has not confirmed it. The button and the palette are the two ways. A key is added only after the design is changed to show one.

### Q3: How does a person learn that a pane out of sight needs them?
- answer: carried

To area of concern C2. The intent leaves it to the owner. Until then the selected tab shows no ring, as doc-11 R50 says.

## Areas of concern

### C1: A command-line fill moves where the person's typing goes
- owner: Bruk Habtu

Two things cannot both hold. The constraint says `pane set --zoomed` keeps working as it does now, which is to fill a pane and leave the current pane alone. The window must show that fill, and what a person types goes to the current pane. Together, the keys would go to a program the person cannot see, which could run a command or answer a prompt unseen.

The spec requires the safest behaviour meanwhile: filling makes the pane current (R10), so keys follow what is on screen. The cost is that an agent or script that fills a pane takes the person's typing to it, as `pane focus` can today. The other choices are to refuse `--zoomed` on a pane that is not current, which breaks more of the command line, or to draw no fill until the pane is focused, which hides a command-line change from the window (doc-1, principle 3). I propose R10. Not confirmed by the owner.

### C2: A hidden pane's status shows nowhere in the window's bar or panes
- owner: Bruk Habtu

doc-15 R90 counts every pane of the current tab as in view, and doc-11 R50 and decision-7 point 2 give the selected tab no ring, because each pane's caption shows its own. A hidden pane has no caption on screen. So a program that waits or fails behind a fill is not seen, and a finished or bell status can time out unseen (R83). The palette still lists a failed pane under "Needs you".

The intent recommends a ring on the selected tab for its hidden panes. That changes decision-7 (by a pull request of its own), doc-11 R50, doc-15 R90 and the design, so it is not taken here. `float-a-pane-above-the-splits` asks the same of a minimised pane, and one answer should serve both. Until then the selected tab shows none.

### C3: The design draws two things for the button that restores
- owner: Bruk Habtu

`project/IconSet.dc.html` draws a "Restore" glyph, "Back to the split layout", among the caption's controls. `project/App.dc.html` changes only the button's name and keeps the "Fill the tab" glyph. The intent did not notice. I propose the Restore glyph (R2), since the icon page was drawn to say which icon means what. The owner has not confirmed it.

### C4: Some ways of losing a pane were not asked about
- owner: Bruk Habtu

Q1 speaks of what a person or client asks for. This spec reads it two ways of its own. A move into or out of the tab restores, like a close (R15). A hidden shell that exits by itself does not (R16): nothing was asked, the current pane is still in sight, and a background job ending should not undo a person's fill. Separately, any client's split or close in the tab restores the fill of whoever is watching, which follows from Q1's rule and could be unwelcome with a busy agent.
