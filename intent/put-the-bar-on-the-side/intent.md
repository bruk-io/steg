---
kind: intent
author: Bruk Habtu
---
# Intent: A person can have sessions and tabs down the side of the window

## Problem

An agent drafted this intent; the words are not Bruk's except where quoted. Its basis is the design: the bar on the side is drawn and not built. It was found by the conformance audit of 2026-12-24, whose reports are not in the repository.

The bar that holds sessions and tabs is only along the top of the window. It cannot be moved to the side.

The Design artifact (decision-10), which doc-10 R79 makes the statement of what the window looks like and how its parts behave, draws both:

- `Tokens`: "Sessions and tabs live in one bar, on the side or along the top, never both. A button in the bar moves it; the choice is also a setting and an action in the palette." and "On the side, the bar lists sessions with the open one's tabs under it."
- `Organisms`, "Bar, on the side": "Every session, with the open one's tabs under it."
- `Organisms`, the window: the bar is `side` or `top`, and the default it gives is `side`.
- `Molecules`, "Session row": "One session in the side bar."
- `States`, the settings card: a row "Settings: Bar position", showing `side`.

## Proposed outcome

- A person can move the bar from the top to the side and back, with a button in the bar and from the palette.
- The bar is on the side or along the top, never both.
- On the side, every session is listed. The open one is tinted in its own colour and its tabs are under it, each with its status. A session shows no status of its own.
- Everything a person can do with sessions and tabs from the bar along the top can be done from the bar on the side.
- On the side, the open session's row has a + that opens a tab, and each session's row has an x, shown under the pointer, that ends the session after asking (Molecules, "Session row").
- Where the bar is can also be read and changed from the command line, as doc-1 section 3, principle 1, asks of everything the app can do: "Anything the app can do, the CLI and Python can do, through the same API." Python is not built yet.

Not in this intent: the Python config file that could also set this (M2), and any other setting.

## Affected users and systems

- A person using steg's window on one Mac.
- The app and its components, which draw the bar.
- The sdk, the kernel, the server and the CLI, as far as the choice is a setting the server remembers (doc-10 R80).

## Constraints

- The bar along the top keeps working as it does now.
- It needs no configuration: a person who never chooses still gets a usable window.
- Moving the bar does not disturb the programs running in the panes, beyond the panes changing size.
- No visual value is invented: each comes from the Design artifact, and where it is silent the spec says so.
- The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none.
- It is not built until Bruk says so. On 2026-12-24 he said: "Hold off on new features for now - i would like to make sure everything we have implemented follows the intended design, cli/sdk/ui and so on".

## Open questions

The recommendations are the drafter's, not Bruk's.

### Q1: Which position is the default?

The design's window gives `side`. The bar along the top is what is built, and the conformance audit recommended that the top stays the default. Recommendation: the top stays the default, so nothing moves for a person who did not ask. This departs from the design, which should then be changed to agree.

### Q2: Is this built now, or later?

doc-10 R79 and the design put it in the window's first release (M1), but Bruk has held new features, and no answer was found to whether this one comes now or later. Recommendation: later, after the conformance fixes.

### Q3: Is the choice one for every window, or each window's own?

The design calls it a setting, and doc-10 R80 has the server remember a setting. Recommendation: one choice for every window, like the other settings.

### Q4: Is it enough that the choice is lost when the server stops?

decision-9 has a setting last for one run of the server until the config file exists. Recommendation: yes, as for the other settings. `keep-settings-in-a-python-config`, proposed separately, is where it can be kept.
