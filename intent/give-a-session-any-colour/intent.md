---
kind: intent
author: Bruk Habtu
---
# Intent: A person or agent can give a session any colour or a gradient

## Problem

An agent drafted this intent. It was not dictated by the requester: it rests on the requirement and decision quoted below and on the code on `main` on 2026-12-25.

R81 (`docs/spec/doc-10`, release M2) says: "A session's colour can also be any colour or gradient, set from the CLI and Python like any other session property (the design artifact, doc-10)." Decision-8, decided by Bruk on 2026-11-15, gives each session one of five colours in the first release and says: "An arbitrary colour or a gradient set from the CLI or Python stays in the second release."

That is not built. `crates/sdk/src/colour.rs` has five fixed values: violet, pink, orange, blue and green. With more than five sessions, colours repeat (R109), and an agent cannot mark its session with a colour of its own.

## Proposed outcome

- From the CLI, a session's colour can be set to any colour, not only the five.
- From the CLI, a session's colour can be set to a gradient.
- From Python, a session's colour can be set to any colour or gradient, as from the CLI (see Q3 for when).
- Every open window shows the new colour at once, wherever the session's colour appears.
- Text stays readable in light and dark with any colour or gradient that was accepted.
- Reading a session back through the CLI gives the colour or gradient that was set.

## Affected users and systems

- The person using steg, who tells sessions apart by colour.
- Coding agents working in steg's panes. R53 (`docs/spec/doc-12`, M2) says the agent skill covers setting the session's colour.
- The API, server, CLI and app, which all carry or draw a session's colour.

## Constraints

- The five colour words accepted today by `steg session set --colour` keep working and keep their present appearance.
- A new session still takes the first of the five colours that no session is using (R26, R109).
- A session colour is a fill and never colours text (the design artifact, the Colour rules).
- A colour set from the CLI is used as given in dark, and darkened in light until it reaches 3:1 on the light ground (the design artifact, the Colour rules), unless Q2 changes that rule.
- A refused colour changes nothing about the session, including any other property set by the same command (`docs/spec/doc-2`, `session set`).

## Open questions

### Q1: How is a gradient written on the command line?

No spec or decision says. Recommendation: the same `--colour` flag, taking a word, a hex colour such as `#a98cff`, or two or more of these separated by commas, read left to right.

### Q2: What happens to a colour too faint to read?

The design covers light (darkened to 3:1) and says a colour is used as given in dark. A near-black colour would then be hard to see in dark as a tint or cursor, and the design puts a search match in the session colour with its text switched to the ground colour. Recommendation: accept every well-formed colour and keep the stored value as given. The readability outcome then needs a floor in dark for the current find match, whose text is the ground colour. That changes the design's rule "used as given in dark", so it is agreed in the design before the spec.

### Q3: Does the Python half wait for steg to be extensible with Python?

Python config and plugins are not built. Recommendation: deliver the API and CLI here, and let the Python half arrive with the intent `extend-steg-with-a-python-program`, if that is accepted.

### Q4: How is a gradient drawn on each thing that shows the session's colour?

The design artifact shows the colour on the tint of the open session, the cursor, the ground under a session wash, the focus ring and the Increase Contrast outline. It does not say how a gradient would look on any of them. Recommendation: settle this in the design before the spec, with a gradient on the large fills and its first colour on the cursor, ring and outline.

### Q5: Can the window's palette set any colour too?

R81 names the CLI and Python only. Recommendation: the palette keeps offering the five.
