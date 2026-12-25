---
kind: intent
author: Bruk Habtu
---
# Intent: A person can choose the terminal's colours, one theme for light and one for dark

## Problem

An agent drafted this intent. Bruk asked for the intents steg is missing to be captured. He has not asked for this work in particular or reviewed these words. It rests on a requirement already accepted, on the code and design read on `main` on 2026-12-25, and on Rex's docs.

The app spec says: "Terminal colour themes are selectable separately for light and dark." (doc-10 R27, M2; doc-1 section 6). They are not.

- The terminal is drawn in one of two sets of colours built into steg, "steg dark" in a dark window and "steg light" in a light one (`project/Details.dc.html` in the Design artifact, boards 01 and 02; `crates/ui/src/foundations/generated.rs`). A person cannot choose another set, or bring the colours they already use in another terminal.
- The design says "The terminal's colours are kept apart from the window's, so a theme can be swapped without touching the chrome" (the same page). No passage found in the exported design says where or how a theme is chosen. Its settings card (`project/States.dc.html`) has a row "Settings: Theme", which chooses light, dark or following macOS, not the terminal's colours.
- doc-17 leaves "Loading themes or values at run time" to M2.
- Rex's Mac settings page (https://www.superlogical.com/rex/docs/reference/mac-settings.md, read 2026-12-25) lists "Light theme", "Dark theme" and "Import Theme", the last being "Add a Ghostty or iTerm palette to your custom themes."

## Proposed outcome

- A person can choose one terminal theme for a light window and another for a dark one.
- Running panes show a newly chosen theme at once, scrolled-back output included, without restarting their programs.
- A person can go back to steg's own colours.
- The same choices can be read and made from the CLI.
- A colour a program sets for itself is still drawn as the program set it.

Not in this intent: making a new theme by hand inside steg, the config file, the session's colour (doc-10 R26 and R81), and answering a program that asks what the colours are, which `trust-full-screen-programs` proposes.

## Affected users and systems

- A person using steg's window.
- Scripts and coding agents that change settings through the CLI.
- `steg-sdk`, `steg-kernel`, `steg-server`, `steg` (the CLI), `steg-ui` and `steg-app`.

## Constraints

- With nothing chosen, the terminal looks as it does now, and works with no config file (doc-10 R22).
- The colours a program sets for itself win over the theme: 24-bit colours, the 240 above the sixteen, and any of the sixteen it has changed (`intent/a-window-to-work-in/spec.md` R27).
- A light window and a dark window on the same pane are both right (the same spec, R26).
- There is no settings window: a setting is changed from the palette and applies at once (doc-10 R80).
- Steg never writes to the config file (doc-10 R80, decision-9).
- A choice made in the window can also be made through the API and the CLI (doc-1).
- No theme or theme file is copied from Rex.
- No visual value is invented where the design is silent.

## Open questions

The recommendations are the drafter's, not Bruk's.

### Q1: Which themes ship with steg?

Recommendation: only "steg dark" and "steg light" to begin with, with other colours arriving by import (Q2). Any further built-in theme needs its values from somewhere, and its licence checked, since the repository is public.

### Q2: Is importing Ghostty or iTerm themes wanted?

R27 asks only that themes be selectable. Import is a gap against Rex that nobody has asked for. Recommendation: import Ghostty theme files, so there is something to select, and leave iTerm until asked for.

### Q3: Does the theme change the window around the panes, or only the terminal?

Recommendation: only the terminal, as the design says.

### Q4: What becomes of a theme's background and cursor colours?

A pane today is a see-through fill over the window's ground, and the focused pane is told apart by its fill (`pane_fill` in `crates/app/src/window.rs`). The cursor takes the session's colour. A chosen theme brings a background and may bring a cursor colour of its own. Recommendation: a pane takes the theme's background and the focused pane stays visibly different; the cursor keeps the session's colour. The design draws neither case for another theme, so it may need a drawing first.

### Q5: What is this setting called, beside "Settings: Theme"?

That name is already the choice of light or dark. Recommendation: keep it, and name the new rows for what they choose, such as "Settings: Light terminal theme" and "Settings: Dark terminal theme".

### Q6: Is it enough that the choice is lost when the server stops?

decision-9 has a setting last for one run of the server until the config file exists, and the config file is M2. Recommendation: do not add a second place to keep settings. This is M2, as the config file is, so build it after `keep-settings-in-a-python-config`, proposed separately, and the chosen themes can be kept in the file. If it is built before, the choice is lost when the server stops.

### Q7: Is this wanted before the rest of M1?

It is an M2 requirement. Recommendation: no, accept it now and build it after M1.
