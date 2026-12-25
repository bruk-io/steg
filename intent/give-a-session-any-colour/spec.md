---
kind: spec
---
# Spec: A person or agent can give a session any colour or a gradient

## Requirements

Below, a **word** is one of violet, pink, orange, blue and green. A **hex colour** is `#` and six hexadecimal digits, in either case. A **gradient** is two to six words or hex colours separated by commas, with no spaces, such as `#a98cff,#ff9950` or `violet,#102030,green`. A **custom colour** is a hex colour or a gradient.

### R1: `session set --colour` accepts a word, a hex colour or a gradient, and nothing else
- replaces: a-window-to-work-in.R57

`steg session set --colour <value>` sets the target session's colour, beside `--label`. Any value that is not a word, a hex colour or a gradient is refused with status 2, and the message names the three forms. Refused values include `red`, `#abc`, `#a98cff80`, `violet, pink` and a list of seven. Two sessions may have the same colour.

Checked by: server tests of each word, a hex colour in upper and lower case, gradients of two and six, and each refused value above; a command-line test of the exit status and message.

### R2: A refused colour changes nothing

If either of `--label` and `--colour` is refused, neither is applied, and no event is sent.

Checked by: server tests of a good label beside a bad colour and of a bad label beside a good custom colour.

### R3: A session reads back the colour that was set

`session show` and `session list` give the colour for as long as the session lives, and, once layout restore is built (`restore-layout-after-restart`), after a restart that restores it, `custom_colour` saved with `colour`. A record has `colour`, which is always a word, and `custom_colour`, which holds the custom colour with its hex digits in lower case, or nothing. Setting a word puts it in `colour` and empties `custom_colour`. Setting a custom colour fills `custom_colour` and leaves `colour` as it was.

Checked by: command-line tests reading back a word, a hex colour and a gradient, and a word set over a gradient, with `--json` and as a table.

### R4: A change of colour reaches every client and every open window at once

When a session's label, `colour` or `custom_colour` changes, whoever changed it, the server sends one `session.changed` with the identifier, label, `colour` and `custom_colour`. A request that changes none of them sends none. Every open window then draws the new colour in every place it draws the session's colour.

Checked by: server tests of the event reaching two clients and of none when nothing changed; a window test that the event redraws the open session.

### R5: A session with a custom colour uses none of the five

A new session takes the first word that no session without a custom colour holds, and `violet` again when all five are held. It never starts with a custom colour.

Checked by: a kernel test in which the only violet session is given a hex colour and the next new session is violet.

### R6: The five words look as they do now

With no custom colour, every place the window draws the session's colour is drawn as before this work, in light and in dark, with and without Increase Contrast.

Checked by: the existing tests of the five forms and of the wash corners, unchanged.

### R7: A hex colour is used as given in dark, and darkened in light

In a dark window a hex colour is drawn exactly as given, except where R8 and R9 say otherwise. In a light window, where it takes the session colour directly (the tint, cursor, ring, outline, find match, palette caret and dragged split handle), it is drawn as given if it has 3:1 or more against the light `surface.ground`, and otherwise darkened, keeping its hue, only until it does. The ground's wash is not darkened by this rule: in both appearances it mixes in the colour as given, where a word gives its dark form (R13, `project/App.dc.html`, `ground`), subject only to R9. The stored and reported value does not change. Each colour of a gradient follows the same rule by itself.

Checked by: unit tests of white, black, a pale yellow and a mid blue in both appearances, and one that a light window washed with `#a98cff` has the same corner as one washed with `violet`.

### R8: A character drawn on the session colour stays readable in dark

Steg draws a character on the session colour in two places: under a filled block cursor, and in the current find match. In a dark window, if the fill from a hex colour gives that character less than 3:1, the fill alone is lightened until it gives 3:1. The cursor, ring, outline and tint elsewhere keep the colour as given.

Checked by: unit tests with `#000000` and `#101010` of the contrast at both places; a capture of each.

### R9: A custom colour makes no text harder to read than the five do

Take any text colour the window draws on the washed ground, on a see-through fill over it, or on the session's tint. In each appearance, its contrast there with any custom colour is at least the lowest that the five words give for the same text colour and surface. Where a colour would give less, the wash or tint is drawn from a darker (in dark) or lighter (in light) form of it.

Checked by: a unit test over the text colours of the window and of both terminal themes, with white, black, `#ffff00`, `#0000ff` and a gradient of white and black, on each surface in both appearances.

### R10: A gradient is drawn across the large fills, and its first colour on the small ones

The tint of the open session's track and of the selected palette row runs left to right through the gradient's colours, evenly spaced. The ground's wash runs through them along the wash's own diagonal, top left first, evenly spaced, and ends at plain `surface.ground` where the wash ends today (75% of the way). The cursor, the focus ring, the Increase Contrast outline, the current find match, the palette's caret and a dragged split handle take the first colour alone.

Checked by: unit tests of the stops; capture-scenario stills in both appearances with a gradient of three.

### R11: The palette still offers the five

"Session: Set colour…" lists the five words and nothing else. When the session has a custom colour, no row says "current". Choosing a word replaces the custom colour.

Checked by: a palette test with a session holding a gradient.

### R12: A window or CLI built before this keeps working with a newer server

The protocol version does not change. An older client still lists sessions and follows `session.changed`, and an older window draws the word in `colour`. A newer CLI asking an older server for a custom colour is refused, and nothing changes.

Checked by: a test that the record and the event, with `custom_colour` present, decode into the shapes as they are today, and that the new shapes decode without it.

### R13: The ground takes the session's colour, a custom one included
- replaces: a-window-to-work-in.R59

The colour fades from the window's top left corner into the plain ground (`project/App.dc.html`, `ground`; `project/Tokens.dc.html`, card 03 and "Rules: colour"). For a session with one of the five words:

| | Dark | Light |
|---|---|---|
| Top left: how much of the session's colour, in its dark form, is mixed into `surface.ground` | 20% | 30% |
| Plain `surface.ground` from | 75% of the way | 75% of the way |
| A pane's fill | white at 4% | white at 50% |
| The active pane's fill, and the selected tab's | white at 10% | white |

So the wash shows through the panes, behind their text. It changes with the session shown and with its colour. With no session open it is violet; while the window is still connecting, the ground is plain. Text, and a background colour that a program sets, are drawn as today.

A session with a custom colour is the exception, in two ways only. A hex colour is mixed in as given where a word's dark form is (R7), from a darker or lighter form where R9 requires. A gradient runs through its colours as R10 says. The percentages, the 75% and the pane fills are the same.

`choose-terminal-colour-themes` R11 also replaces `a-window-to-work-in` R59 and is not accepted. If it is merged first, this replaces that R11 instead, and keeps its filled terminal area under a theme other than steg's own.

Checked by: a unit test of the values for each word in light and in dark; a unit test of the contrast where the wash is strongest, for each word, of at least 7:1 for the terminal's default text and 4.3:1 for the design's secondary text, with R9's test for custom colours; stills of the five words in light and in dark, with two panes.

## Design

**The shape.** `colour` stays the closed set of five, and the custom colour is a second field. Widening `colour` to any string was rejected: today's window decodes session records into the five-value `Colour` (`crates/app/src/startup.rs` falls back to an empty list when that fails), and raising the protocol version to refuse it would make a person stop a server, ending every program in it.

**Files.**

- `crates/sdk/src/colour.rs`: a `CustomColour` type that parses and prints the forms of R1. It does no I/O.
- `crates/sdk/src/record.rs`, `crates/sdk/src/tree_event.rs`: `custom_colour`, optional and defaulting to none, on `SessionRecord` and `SessionChanged`.
- `crates/sdk/src/description/methods/session.rs`, `event.rs`, `tests.rs`: the `--colour` parameter becomes text whose help names the forms (it is a closed `Choice` today, which both `clap` and the server's validation hold to five words); the record and event gain the field.
- `crates/kernel/src/session.rs`, `tree.rs`: the session holds the custom colour; setting a word clears it; `next_colour` is given only the words of sessions without one.
- `crates/server/src/dispatch/session.rs`, `runtime/events.rs`: parse the value before anything is changed; count the new field as a change.
- `crates/ui/src/foundations/mod.rs`, `wash.rs`, `crates/ui/src/organisms/bar.rs`, `molecules/palette_row.rs`: `Theme` takes one or more session colours and holds the rules of R7 to R10. No public function outside `Theme` returns a colour (doc-17 R123). `generated.rs` is not edited by hand.
- `crates/app/src/sessions.rs`, `window.rs`, `terminal_element.rs`, `palette.rs`: the theme is made from the record; the cursor and find match take the fill of R8; the palette marks no row for a custom colour.
- `crates/server/src/saved.rs` (new, from `restore-layout-after-restart`): `custom_colour` is part of what that work saves with each session's colour. Whichever of the two is built second adds it.
- `crates/steg/tests/cli_exit_statuses.rs`, `cli_output_formats.rs`: the new field and forms.
- `docs/spec/doc-2 - Spec-CLI.md` (the `session set` row) and `docs/spec/doc-14 - Spec-wire-protocol.md` (the session row and `session.changed`): these list the five words and the fields, and are brought up to date.

**A gradient in GPUI.** `gpui::linear_gradient`, as used in `wash.rs`, takes two stops. More colours are drawn as adjoining pieces or layers; the plan chooses, and shows it on a capture.

**Requirements elsewhere.** This delivers doc-10 R81 for the CLI and the API, not Python (Q3). doc-10 R26 and doc-15 R109 stand, with R5 as the reading of "using". `a-window-to-work-in` R31 and R58 stand: nothing they require changes for the five words. Its R59 is replaced by R13, which keeps it for the five words. No decision record changes: decision-8 already places this in the second release.

**The design artifact** (decision-10, version 1798168242-fe7a), read for this spec:

- `project/Tokens.dc.html`, "Rules: colour": "A session colour is a fill. It never colours text", and "A colour set from the CLI is used as given in dark, and darkened until it reaches 3:1 on the light ground in light."
- `project/States.dc.html`: the current find match "is filled in the session colour, with the text in the ground colour so it stays readable."
- `project/App.dc.html`, `ground`: the wash is one colour at 135 degrees, 20% in dark and 30% in light, plain from 75%.
- It draws no session colour that is a gradient: its pages were searched for one, and the gradients found are the app's own ramps and cursor patterns. Six, the most R1 takes, is the number of stops in its longest ramp (`ramp6` in `Tokens.dc.html`).
- It gives no floor for dark (R8), no limit on the wash or tint (R9) and no way of darkening (R7). Those are this spec's.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| The five colour words accepted today by `steg session set --colour` keep working and keep their present appearance. | R1, R6 |
| A new session still takes the first of the five colours that no session is using (R26, R109). | R5 |
| A session colour is a fill and never colours text (the design artifact, the Colour rules). | R4, R8, R10: every place named is a fill, a ring or an outline, and no requirement colours text |
| A colour set from the CLI is used as given in dark, and darkened in light until it reaches 3:1 on the light ground (the design artifact, the Colour rules), unless Q2 changes that rule. | R7; R8 and R9 are the exceptions Q2 leads to (C1) |
| A refused colour changes nothing about the session, including any other property set by the same command (`docs/spec/doc-2`, `session set`). | R2 |

## Open questions from intent

### Q1: How is a gradient written on the command line?
- answer: answered

The intent's recommendation, taken on the owner's standing instruction for this drafting; the owner has not confirmed it: the same `--colour` flag, with commas (R1). The limit of six and the refusal of spaces are added here.

### Q2: What happens to a colour too faint to read?
- answer: answered

The intent's recommendation, taken on the same terms and not confirmed: every well-formed colour is accepted and stored as given (R1, R3), with a floor in dark where text is drawn on it (R8). The floor covers the block cursor as well as the find match the question names, because `drawing-defects-seen-on-first-use` R1 requires the character under it to stay legible and it is drawn in the pane's background colour. The recommendation also says the design is changed first. It has not been: see C1.

### Q3: Does the Python half wait for steg to be extensible with Python?
- answer: answered

Yes, by the intent's recommendation, not confirmed by the owner. This delivers the API and CLI. `extend-steg-with-a-python-program` is now accepted and has Python reach what the public API offers, so it needs nothing further from the server.

### Q4: How is a gradient drawn on each thing that shows the session's colour?
- answer: answered

The intent's recommendation, not confirmed by the owner: the gradient on the large fills, its first colour on the small ones (R10). Which way it runs is chosen here. The design has not drawn it: see C2.

### Q5: Can the window's palette set any colour too?
- answer: answered

No, by the intent's recommendation, not confirmed by the owner (R11).

## Areas of concern

### C1: R8 and R9 depart from the design's "used as given in dark"
- owner: Bruk Habtu

The design says a CLI colour is used as given in dark. The intent's outcome says text stays readable with any accepted colour. With black or white both cannot hold. R8 and R9 keep the stored value and change only what is drawn under or behind text. The 3:1 floor mirrors the design's light rule, and "no worse than the five" takes its bound from the design's own colours, but neither is drawn. Proposed: the design's rule is amended to say both before the app is changed. Merging this spec does not amend it.

### C2: The design draws no gradient for a session
- owner: Bruk Habtu

R10's geometry is this spec's. A gradient may look wrong on the narrow track, or muddy under the wash. Proposed: draw it in the design before the task that draws it is cut.

### C3: A colour close to the ground is hard to see
- owner: Bruk Habtu

A near-black colour in a dark window leaves the focus ring, Increase Contrast's outline and the tint hard or impossible to see. The intent's recommendation accepts every well-formed colour, so R7 draws these as given. A person or a program in a pane can undo it with another `session set`, or the person with the palette. Proposed: leave it, and add a floor for the ring and outline if it happens in use.

### C4: An older window shows a different colour from the one set
- owner: Bruk Habtu

R12 keeps an older window working by having it draw the word in `colour`, which a later session may also take (R5). It shows the custom colour once the app is updated.

### C5: R81 is only partly delivered, and ahead of the rest of M1
- owner: Bruk Habtu

R81 names Python, which arrives with `extend-steg-with-a-python-program`. R81 is M2; when this is built relative to M1's remaining work is not decided here.
