---
kind: intent
author: Bruk Habtu
---
# Intent: A person can fill the tab with one pane and go back to the split

## Problem

An agent drafted this intent. Nobody stated it in conversation for this document: it rests on the requirements, the design and the code cited below, and its wording is the drafter's.

The domain spec requires it for M1. doc-15 R9: "Panes can be split, closed, focused by direction, resized, swapped, moved to another tab, and zoomed to fill the tab and back." doc-15 R96: "At most one pane fills its tab at a time. Filling changes nothing in the layout tree, and the other panes keep running."

A person cannot give one program the whole tab for a moment. Read in the code on `main`, 2026-12-25:

- `steg pane set --zoomed` succeeds, and the server records which pane fills the tab and tells clients of it (`tab.layout_changed`). The window goes on drawing the split: nothing in `crates/app/src` acts on `zoomed`.
- The window has no button, key or palette action to fill or restore. `crates/app/src/caption.rs` says of the four buttons the design draws in a caption: "the one that fills the tab with the pane is left out: there is no such action yet."

So a change made from the command line does not show in the window, against doc-1's third principle: "Every automated change shows up in the UI, and every UI action has an API equivalent."

The design (decision-10) draws it, read on 2026-12-25:

- Storyboards: "Fill the tab. The active pane takes the whole tab, and the same button restores the split."
- Atoms: the caption's button, with the tooltip "Fill the tab" and no shortcut.
- App: a palette action, "Pane: Fill the tab", which reads "Pane: Restore the split" while a pane fills the tab, with no shortcut.
- Organisms, pane layout: "The active pane covers the tab. The others keep running and keep their shares for when it ends."

The intent `a-program-copies-to-clipboard` leaves this out and says it "comes after it".

## Proposed outcome

- A person can fill the tab with the current pane from its caption or from the palette.
- A person can restore the split the same two ways.
- A person can do both from a key, if Q2 gives it one.
- While a pane fills the tab, the other panes' programs keep running.
- After restoring, every pane is where it was, with the same share of the tab.
- A fill or restore made from the command line shows in the window at once.

## Affected users and systems

- A person using steg's window, and the programs in the panes of a tab.
- Coding agents and scripts that fill or restore a pane with the command line.
- The app, which draws the layout, and the UI components, which hold the pane caption.

## Constraints

- Filling changes nothing in the layout tree (R96).
- Panes that are out of sight keep running (R96).
- The command line's `pane set --zoomed` and `pane set --no-zoomed` keep working as they do now.
- How it looks comes from the design artifact (decision-10), with no invented visual value.

## Open questions

The recommendations are the drafter's. Nobody has decided them.

### Q1: What do a directional focus key, a split or a new tab do while a pane fills the tab?

Neither R96 nor the design's words say. In the code on `main`, only closing the filled pane clears the fill. Recommendation: moving focus to another pane or splitting restores the split first and then does what was asked, so that the current pane is never one that is out of sight. A new tab leaves the fill as it is, and it is still there on return. A focus or split made from the command line would have to follow the same rule.

### Q2: Which key fills and restores?

The design shows no shortcut, either on the button's tooltip or beside the palette action. Recommendation: none to begin with, leaving the button and the palette as the design draws them. If a key is wanted, the design is changed first.

### Q3: How does a person learn that a pane out of sight needs them?

The design shows a status in view as a bar in the pane's caption, and out of view as a ring on the tab, and says the selected tab shows no ring. A pane hidden by a fill is out of view while its tab is selected. Recommendation: the selected tab shows the ring for its hidden panes while one pane fills it.
