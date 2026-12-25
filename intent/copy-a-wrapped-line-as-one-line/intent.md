---
kind: intent
author: Bruk Habtu
---
# Intent: A long line that wraps is copied and captured as one line

## Problem

An agent drafted this intent. Nobody has asked for it in their own words: it comes from a gap that accepted documents record. Nothing here is quoted from the owner except what the requirements say.

A long command or address that wraps in a pane is copied with line breaks in it, and `pane capture` returns it broken as well. It then fails when pasted or read by an agent.

What it rests on:

- R17 (M1), `docs/spec/doc-9 - Spec-terminal.md`: "The app supports text selection, copy, paste, find in scrollback, and clickable links."
- R35 (M1), `docs/spec/doc-2 - Spec-CLI.md`: "The CLI can send text and keys to a pane, capture a pane's screen and scrollback as text, and wait for an event such as a program exiting."
- `intent/a-terminal-to-use-every-day/spec.md`, R7, left joining out: "joining a soft-wrapped line with the one that follows it as if it were never wrapped is an explicit non-goal of this cut", because nothing on the wire says a line was wrapped.
- `docs/spec/doc-2 - Spec-CLI.md`, section 10, lists Rex's `--unwrap` on capture and says of what R35 does not ask for: "the rest is M2 at the earliest".

## Proposed outcome

- A person who selects and copies a wrapped line gets one line.
- Line breaks that the program printed are kept in what is copied.
- An agent can ask for a capture with wrapped lines joined.

## Affected users and systems

- The person using the window.
- The coding agents and scripts that read panes with `pane capture`.
- Clients of the API: the window and the CLI, and Python when it is built.
- `steg-kernel`, `steg-sdk`, `steg-server`, `steg` and `steg-app`.

## Constraints

- Line breaks that the program printed are never removed.
- Anything the app can do, the CLI can do through the same API (doc-1, principles 1 and 3).

## Open questions

### Q1: Is the copying half part of M1?

doc-1 puts R17 in M1, and R17 asks for copy without saying how a wrapped line is copied. doc-2 puts `--unwrap` on capture at M2 at the earliest. Recommendation: deliver both halves together in M1, since a broken command fails when pasted, and doc-1's first principle requires the CLI to do what the app can. That brings `--unwrap` forward from doc-2's "M2 at the earliest", a departure the owner accepts.

### Q2: Does a capture join wrapped lines by default, or only when asked?

No requirement says. Recommendation: only when asked, so that a capture still matches the rows on the screen and existing scripts see no change. doc-2 already names Rex's flag, `--unwrap`.

### Q3: Which work adds the fact that a line wrapped?

The intent for opening links from a pane (`open-links-from-a-pane`) wants a wrapped address to open whole, so it needs the same fact. Recommendation: whichever of the two is built first adds it, in a form the other can use.
