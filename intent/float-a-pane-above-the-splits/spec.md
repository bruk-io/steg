---
kind: spec
---
# Spec: A person can float a pane above a tab's splits, move it, and put it away

## Requirements

In this spec a "split pane" is a leaf of its tab's layout tree (doc-15 R95). A "floating pane" is a pane of the tab that is not in the tree. A floating pane is either shown or minimised.

### R1: A split pane can be floated above its tab's splits

It leaves the tree, its space goes to the other child of its split, as when a pane is closed (R95), and it becomes the front-most floating pane, shown. Floating it does not change which pane is current. Its program is the same process as before.

### R2: A new pane can start out floating

It is made in a named tab, the current tab by default, with a working directory, label and program as for `pane split`. It becomes its tab's current pane unless asked not to (R115).

### R3: A floating pane has a place and a size that the server holds as shares of the tab

Left, top, width and height, each a share of the tab in thousandths (permille, 0 to 1000), as a split's ratio is, never a count of cells or pixels (R95). The whole pane is always inside the tab: a value that would put part of it outside is brought to the nearest value that does not. A pane floated with no place or size given takes the default the Design artifact gives.

### R4: A floating pane can be moved and resized

From the CLI and from the window. A resize that would leave its terminal under 20 columns by 4 rows stops at that floor and is not an error (R100). A window that grows smaller refuses, closes and moves nothing, and the terminal is cropped.

### R5: Focusing a floating pane brings it to the front

A click or a wheel gesture goes to the front-most pane under the pointer. A click focuses it, a wheel gesture scrolls it and changes no focus.

### R6: A floating pane can be minimised and restored

While minimised it is not drawn, its program runs, what it prints is kept, and its terminal keeps the size it last had. Restored, it has the place and size it had before. Only a floating pane can be minimised.

### R7: The current pane is never a minimised one

When the current pane is minimised, the front-most shown floating pane becomes current, or, with none, the split pane that was current most recently. Minimising any other pane leaves the current pane as it was.

### R8: A minimised pane is listed by the CLI, can be found in the command palette, and focusing it restores it

Choosing it in the palette, or `pane focus` on it, restores it, brings it to the front and makes it current.

### R9: A floating pane's status counts towards its tab's status, shown or minimised

By doc-15's order, as for a split pane. Which tabs draw a ring is unchanged (see C1).

### R10: A floating pane can be put back into the splits

By default it splits the split pane that was current most recently, on its right. The CLI can name the pane to split and the side. It becomes a half of that split, as a new split does. When that would leave a terminal under the floor of R100 it is refused and nothing changes. Which pane is current does not change.

### R11: Floating a tab's last split pane is refused

A tab always has at least one split pane.

### R12: When a tab's last split pane goes, a floating pane takes its place and the tab stays

This holds when the last split pane is closed, when its shell exits, and when it is moved to another tab. The front-most shown floating pane becomes the tab's one split pane. With none shown, the front-most minimised one is restored into that place. No program ends, and no tab or session ends, because of this.

### R13: Closing a tab or session treats a floating pane, shown or minimised, as it treats a split pane

The refusal without `--force`, and the window's question before it closes something that is running (`a-window-to-work-in` R37), count every floating pane.

### R14: Filling covers only split panes and hides the floating ones

Only a split pane can fill its tab: asking it of a floating pane is refused. While a pane fills the tab no floating pane is drawn, and each keeps its place, size and state. What ends a fill is as `fill-the-tab-with-one-pane.R10` to `R17` (pull request #431) have it; so focusing a floating pane, or making a new one that takes focus, ends it. Floating the pane that fills the tab ends it too.

### R15: A tab's panes are ordered split panes first, then floating panes from back to front

Split panes keep R112's order among themselves. Minimised panes are included, at their place from back to front. This order is what `pane list` prints and what a position in a target counts.

### R16: A directional focus move never crosses between split panes and floating panes

From a split pane, the move looks only at split panes, as now, with wrapping. From a floating pane it moves nowhere, and succeeds, as at an edge.

### R17: Splitting, swapping and moving a split border are refused on a floating pane

`pane split` of a floating pane, `pane swap` with a floating pane on either side, and `pane resize` of one each fail and change nothing.

### R18: A floating pane moved to another tab arrives in that tab's splits, and a tab moved to another session keeps its floating panes

A `pane move` of a floating pane lands as a move of a split pane does. A moved tab keeps each floating pane's place, size, order and state.

### R19: The window draws the split panes, or only the filled one, and every shown floating pane above them

This replaces `fill-the-tab-with-one-pane.R4` (pull request #431), which itself replaces `a-window-to-work-in.R2`. The `- replaces:` line is added to this requirement once that spec is on `main`, and before this one is merged: until then `asdlc document check` refuses the reference.

With no pane filling the tab, each split pane of the current tab is drawn in its own rectangle from the server's live layout, and every shown floating pane is drawn above them, from the places and sizes the server holds, in its order. A minimised pane is not drawn. While a pane fills the tab, that pane alone is drawn, with its caption, in the rectangle a tab with only one pane would give it; no floating pane is drawn, and no border between panes can be seen, grabbed or dragged.

### R20: A visible gap, never a drawn line, separates each split pane from its neighbours and from the window's edge

- replaces: a-window-to-work-in.R3

How a floating pane is set apart from what it covers is as the Design artifact draws it.

### R21: Everything the window can do with a floating pane, the CLI can do, and a change from either shows in every window at once

Float, make a new floating pane, move, resize, bring to front, minimise, restore and put back. Two windows showing one session show the same floating panes with the same places, order and state (R89).

### R22: The window sends no typed key or paste to a pane it is not drawing, or to one that floating panes wholly cover

The pane stays current on the server. Input resumes when any part of it is in view or another pane takes focus. `pane send`, which names its pane, is unchanged.

### R23: How a floating or minimised pane looks, and how it is handled by hand, is as the Design artifact draws it

This covers the pane's frame, its handles and gestures, the controls and palette words that act on it, its default place and size, and where a minimised one is shown. None of it is built before the artifact draws it.

### R24: A tab with no floating pane looks and behaves as it does now

### R25: No program ends, restarts or loses what it printed because its pane was floated, moved, resized, minimised, restored or put back

## Design

The owner has confirmed none of the choices below. Where a choice follows one of the intent's recommendations, the question's entry says so.

**Model.** `Layout` in `crates/sdk/src/layout.rs` does not change. A tab holds, beside the tree, a list of floating panes from back to front, each with a pane id, left, top, width, height and whether it is minimised. `crates/kernel/src/tab.rs` today keeps `panes` equal to the tree's leaves in order (`panes_match_layout`). That becomes leaves first, then the floating list, so status, closing checks and target positions, which all read `Tab::panes`, include floating panes. The tab also remembers its most recently current split pane (R7, R10). `lost_by` and the size a pane is told take a floating pane's size from its share of the tab's size. The target rules are in `crates/kernel/src/target.rs`, and the cascade in R12 is in `crates/kernel/src/tree.rs`, beside `close_pane` and `move_pane_to_tab`.

**API.** Shares are whole thousandths of the tab (permille), 0 to 1000, the unit of `Layout`'s ratio (`crates/sdk/src/layout.rs`), so the flags, the records and the events use one unit and `ValueKind::Integer` carries them.

- `pane new [tab]` (new method, the verb `new`): makes a floating pane. Flags `--left`, `--top`, `--width`, `--height`, `--cwd`, `--label`, `--focus` and `--no-focus`, and a program after `--`. It prints the pane's identifier.
- `pane set`: switches `--floating` and `--no-floating`, `--minimised` and `--no-minimised`; flags `--left`, `--top`, `--width`, `--height`; and with `--no-floating`, `--beside <pane>` and `--direction`. One call applies all of it or none. `pane unset --floating` and `--minimised` turn each off, as `--zoomed` does.
- `pane focus` restores and raises (R5, R8).
- A tab's record and `tab.layout_changed` gain `floating`, the list above. `layout` keeps its meaning. A move, resize, raise, minimise or restore is one `tab.layout_changed`. The field is additive, so the protocol version does not change.
- New errors in `crates/sdk/src/description/methods/errors.rs`: the pane is floating (R14, R17); the pane is not floating (`--minimised` or a geometry flag on a split pane); it is the tab's last split pane (R11).

The declarations are in `crates/sdk/src/description/methods/pane.rs`, `tab.rs` and `event.rs`, the records in `crates/sdk/src/record.rs` and `tree_event.rs`. The CLI is generated from the description (R32).

**Server.** `crates/server/src/dispatch/pane.rs` handles the new method and flags. `crates/server/src/runtime/arrangement.rs` compares `floating` as well as the layout and fill, so every change is told. The close paths in `crates/server/src/runtime/close.rs` read `Tab::panes`, so R13 needs tests more than code.

**Window.** `crates/app/src/window.rs` attaches floating panes that are shown as it does leaves, and draws them after the tree. It already sends keys only to a pane it has attached; R22 adds the covered case there. An app built before this attaches only leaves, so by its code (read, not run) it draws no floating pane and types into none. `crates/app/src/layout.rs` computes the rectangles. The new parts are in `crates/ui`, shaped by R23.

**Order of work.** The kernel, API, CLI and events do not wait for the Design artifact, except for the default place and size (R3). The window does. M3 is where R11 sits (doc-1, section 6).

**What this changes in earlier intents' specs.** R19 ends `fill-the-tab-with-one-pane.R4` (its `replaces` line waits for that spec to be on `main`), and R20 ends `a-window-to-work-in.R3`.

**What this changes in the product's spec documents.** Each is amended openly, with its number kept, when this is built.

- doc-15 R8: a tab holds panes in nested splits, and may hold floating panes above them.
- doc-15 R11: stands. This spec is its detail. The open question "Floating panes (R11, M3) do not fit a tree of splits" is closed by the model above.
- doc-15 R96: filling is for split panes, and hides floating ones (R14).
- doc-15 R112: the order gains floating panes after the leaves (R15).
- doc-15 R113: a neighbour is found among split panes only (R16). R95 and R100 stand; R100's floor applies to floating panes too.
- doc-2 sections 3, 5 and 8: `pane new`, and the new properties and flags.
- doc-14, "Pane layout" and the tab row: the `floating` field.
- `a-window-to-work-in` R9 and R17 stand: a wheel scrolls the pane under the pointer, and the direction keys work among split panes.

**Decision records.** None has to change for the requirements above. decision-5 point 5 (two windows show the same layout) holds with floating panes counted in the layout. decision-7 point 2 would have to change to show a minimised pane's status on the selected tab (C1); this spec does not change it. The Design artifact (decision-10) has to be extended, which is not a change to the record.

**What the design says now.** All twelve pages of the artifact were fetched and searched on 2026-12-25, at version `1798168242-fe7a`: none contains "float", "minimise" or "minimize". Its Layout page says the overlay surface is "used by the command palette, and by nothing else", so a floating pane does not take that surface unless the page is changed.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| A tab with no floating pane looks and behaves as it does now. | R24 |
| A program never ends, restarts or loses what it printed because its pane was floated, moved, resized, minimised, restored or put back. | R25, and R12 for a tab whose last split pane goes |
| Anything the window can do with a floating pane, the CLI can do through the same API, and what the CLI does shows in the window (doc-1, principles 1 and 3). | R21 |
| Two windows showing the same session show the same floating panes, as they show the same layout (R89). | R21: the server holds place, size, order and state |
| No visual value is invented. How a floating or minimised pane looks comes from the Design artifact, which has to draw it first. | R23, and R3 for the default place and size |
| The accepted spec documents and decision records keep their requirement numbers. A change to what they say is made openly, not worked around. | The list of changes under Design; no number is added, moved or reused |

## Open questions from intent

### Q1: How does a tab hold a floating pane?
- answer: answered

The intent's recommendation, which the owner has not confirmed: the tree stays, and the tab holds floating panes beside it, front to back, placed and sized as shares of the tab (R1, R3).

### Q2: What does it look like, and how is it moved and resized by hand?
- answer: carried

The intent's recommendation, which the owner has not confirmed: the Design artifact draws it before any look or gesture is set (R23). What it draws is carried to C2.

### Q3: Where does a minimised pane go, and how does a person know it is there?
- answer: carried

The intent's recommendation, which the owner has not confirmed: the design decides where, and meanwhile it is listed, restorable from the palette and counted in its tab's status (R8, R9). The place is carried to C2, and what the selected tab shows to C1.

### Q4: Can a floating pane go back into the splits, and where does it land?
- answer: answered

The intent's recommendation, which the owner has not confirmed: yes, beside the last used split pane, with the pane and side nameable from the CLI (R10). The right side as the default is this draft's, after `pane split`.

### Q5: Can every pane of a tab be floating or minimised?
- answer: answered

The intent's recommendation, which the owner has not confirmed: no (R11). The recommendation does not say what happens when the last split pane ends by itself. R12 is this draft's answer, chosen so that no other program is lost.

### Q6: Can a new pane start out floating?
- answer: answered

The intent's recommendation, which the owner has not confirmed: yes, both ways (R1, R2).

### Q7: What do the rules for panes in splits mean for a floating one?
- answer: answered

The intent's recommendation, which the owner has not confirmed (R4, R14, R15, R16). R17, R18 and what a fill does to floating panes are this draft's, the last so that the current pane is never one that is out of sight.

### Q8: When is this wanted?
- answer: answered

The intent's recommendation, which the owner has not confirmed: M3, after the design has drawn it.

## Areas of concern

### C1: A minimised pane in the tab on screen can wait for a person with nothing to show it
- owner: Bruk Habtu

The selected tab shows no ring (decision-7 point 2, doc-11 R50) and doc-15 R90 counts every pane of the current tab as in view. A minimised pane is in that tab and has no caption on screen. The proposal is the one in `fill-the-tab-with-one-pane` Q3: the selected tab shows the ring for panes it hides, by one rule for both. It needs a decision record change of its own, and doc-11, doc-15 and the design changed. Until then the selected tab shows none, unless the design's place for a minimised pane shows its status.

### C2: The window part cannot be built until the design draws it
- owner: Bruk Habtu

The artifact has no floating or minimised pane, no default place or size, and no words for the actions. `pane new` without a place and size depends on the default too.

### C3: A floating pane can hide where typing goes
- owner: Bruk Habtu

A floating pane, which a script can make, move or resize, can cover the current split pane, and a person could type a command or a password into something they cannot see. R22 stops keys only when it is wholly covered. A pane covered in part, with its cursor hidden, still takes them. A new floating pane that takes focus moves keys to itself, as `pane split` does today. The safest behaviour required here is R22; whether partly covered should also stop keys, or bring the current pane forward, is the owner's.

### C4: A position in a target can name a different pane after a click
- owner: Bruk Habtu

Floating panes are ordered front last (R15), and focusing one reorders them (R5). A script that closes or sends to pane `3` by position could reach another floating pane than it did a moment before. An identifier or a name does not move. The proposal is to keep the intent's order; the alternative is to order floating panes by when they were floated, for targets only.

### C5: A saved layout may not include floating panes
- owner: Bruk Habtu

`restore-layout-after-restart` has no spec yet. Whichever is specified second has to say whether floating panes, their places and their minimised state are saved. Left out of a saved layout, their folders and places would be lost at a restart.
