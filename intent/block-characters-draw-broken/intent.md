---
kind: intent
author: Bruk Habtu
---
# Intent: Block characters and braille graphs draw as they do in Ghostty

## Problem

Comparing Ghostty with steg side by side on 2027-01-01, two things draw differently.

- The Claude Code mascot ("the claw") is one solid shape in Ghostty. In steg it is broken up by dark bands and ragged edges.
- In btop, the graphs are evenly spaced dots that fill their area in Ghostty. In steg they are small, faint dots that cover only part of each row.

There is also "some odd vertical spacing" in steg.

## Proposed outcome

- The Claude Code mascot draws in steg as one solid shape, as it does in Ghostty.
- btop's graphs in steg are as readable as they are in Ghostty.
- Both are shown by a picture of steg beside the screens above.

## Affected users and systems

- Bruk, using Claude Code and btop in the steg app.

## Constraints

- Box borders, which already join cleanly in steg, still do.

## Open questions

### Q1: Is it enough to copy the Ghostty font settings into steg?

The font settings (the intent `choose-the-terminal-font-and-text-size`) are being built first. Bruk uses Fairfax HD at size 16 in Ghostty. Whether the mascot and graphs then draw properly has not been tried.

### Q2: How much of the vertical spacing is still wrong once the line height can be set?
