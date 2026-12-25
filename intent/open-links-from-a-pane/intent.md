---
kind: intent
author: Bruk Habtu
---
# Intent: A person can see and open links printed in a pane

## Problem

An agent drafted this intent. It rests on requirements already accepted and on what the code does today, not on a new request. Nothing here is quoted from the owner except what the requirements say.

The requirements, all in `docs/spec/doc-9 - Spec-terminal.md`:

- R14 (M1) lists "OSC 8 links" among the features full-screen programs are to find supported.
- R17 (M1): "The app supports text selection, copy, paste, find in scrollback, and clickable links."
- R116 (M1): "A cell says whether it is part of a link, which is enough to draw one. A link's address is not carried with the screen: it is asked for, by cell, when a person acts on the link."

Today only the first half of R116 is there, for OSC 8 links:

- A cell says whether it is part of a link (`crates/sdk/src/screen.rs`), but no client can ask for the address. The terminal in the kernel can answer (`Terminal::link_at`), and only its own tests call it.
- The window does not mark a linked cell and cannot open a link.
- A plain web address printed by a program does nothing.

A conformance audit, kept outside this repository, lists clickable links among the M1 items never built.

## Proposed outcome

- A person can tell which text in a pane is a link.
- A person can see where a link goes before opening it.
- A person can open a link in their browser.
- This works for an OSC 8 link and for a plain web address printed as text.
- A plain web address that wraps over two rows opens whole.
- A client can ask, through the API, for the address of the link at a cell, and the `steg` command can do the same.

## Affected users and systems

- The person using the window, and the coding agents whose output they read.
- Clients of the API: the window and the CLI, and Python when it is built.
- `steg-kernel`, `steg-sdk`, `steg-server`, `steg`, `steg-app` and `steg-ui`.

## Constraints

- A program that has asked for the mouse still receives the clicks it receives today, except the gesture that opens a link when it is made on a link (Q2).
- Selecting and copying text in a pane works as it does today.
- A link's address is not carried with the screen (R116).
- Printing a link opens nothing: only a person's own action does.
- Anything the app can do with a link, the CLI can do through the same API (doc-1, principles 1 and 3).

## Open questions

### Q1: How does a link look, at rest and under the pointer, and where is its address shown?

The design artifact (decision-10) says nothing about links in a pane: its twelve pages were searched on 2026-12-25, and the only "link" found is a file name in sample `git status` output on Details. Recommendation: draw this in the design before the spec is written.

### Q2: Which gesture opens a link?

No requirement says. Recommendation: Command-click, so a plain click keeps its present meaning. The spec also has to settle what Command-click does in a program that has asked for the mouse; the recommendation is that it opens the link. Today a Command-click reaches such a program as a plain click, so on a link this takes that click away from it.

### Q3: Which kinds of address may be opened?

An OSC 8 link can carry any address, and its visible text need not match it. Recommendation: open `http`, `https` and `mailto` only, and show any other address without opening it.

### Q4: Are plain web addresses part of this?

R17 says only "clickable links". This draft reads plain addresses into it; no requirement states them. Recommendation: include them, since most programs print an address as plain text.

### Q5: Do file paths count as links?

No requirement says they do. Recommendation: no, leave them for a later intent.

### Q6: Which work adds the fact that a line wrapped?

Nothing on the wire says so today, and `copy-a-wrapped-line-as-one-line`, proposed separately, needs it too. Recommendation: whichever of the two is built first adds it, in a form the other can use.
