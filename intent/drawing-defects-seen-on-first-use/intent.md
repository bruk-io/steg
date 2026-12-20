---
kind: intent
author: Bruk Habtu
---
# Intent: Drawing defects seen on first use

## Problem

This intent is written by the orchestrator, standing in for Bruk, the owner. On
2026-12-20 Bruk delegated acceptance and other decisions to the orchestrator ("Please
leverage fable in my place for okaying merge requests and other decisions"), so the
account below of the four defects, and the state table behind the first two, is the
orchestrator's own observation, not Bruk's. What is Bruk's own: he wants steg as his
daily driver ("really want to use it as my daily driver"); on 2026-12-20 he opened the
app built from `main` to look at it; he was told of these four defects by the
orchestrator and did not object to their being fixed.

The four defects, as the orchestrator observed them, in headless captures and in the
build Bruk ran:

1. A block cursor hides the character under it whenever the window is unfocused or the
   cursor is not blinking - the default for most shells, which never ask for a blinking
   cursor. The character is shown only while the window is focused and the pane has
   asked for a blinking cursor. In `crates/app/src/terminal_element.rs`, `paint_cursor`
   reveals the character only inside `paint_cursor_fade`, reached only when
   `should_show_cursor_fade` is true (window active, pane focused, cursor visible,
   blink requested, Reduce Motion off, pane not ended); that function's own
   `paint_cursor_glyph_reveal` draws the grapheme in the background colour, clipped to
   the dissolve's own six pieces. Every other state - window inactive, pane unfocused,
   blinking not requested, Reduce Motion on, or the pane ended - falls through to
   `match cursor.shape { CursorShape::Block => window.paint_quad(fill(Bounds::new(origin,
   size), colour)) }`: one solid, opaque quad over the whole cell, with no character
   reveal at all.
2. An unfocused window's block cursor looks exactly like a focused one, a solid block;
   nothing about how it is drawn shows which window has focus. `paint_cursor` already
   has a hollow painting, `CursorShape::BlockHollow` (an outline only,
   `gpui::outline(...)`, leaving whatever character the ordinary grid painting already
   drew showing through), but it is only ever reached when the terminal program itself
   requests that shape - `paint_cursor` never maps an unfocused window to it on its own.
3. Programming ligatures are on: `=>` is drawn as a single arrow glyph, and letter pairs
   such as `fi` are joined into one glyph, seen in the `echoed-keys` capture scenario's
   own stills (text `{a-z} => fi`). In a terminal, each cell should show the character
   that is in it.
4. The terminal's text starts at the window's very left and top edge, with no padding.

## Proposed outcome

- The character under a block cursor is readable in every state: focused or not,
  blinking or not, in any phase of the dissolve.
- An unfocused window's block cursor is a hollow outline, with the character drawn
  normally inside it.
- Bar and underline cursors continue to not hide the character under them.
- Ligatures are off by default, so each cell shows its own character (`=>` as two
  characters, `fi` as two characters), never a joined glyph.
- The terminal's content has a small padding from the window's edge on all sides, and
  the grid size reported to the pane accounts for that padding.
- The focused, blinking cursor's dissolve - its timing and look - is otherwise
  unchanged.
- Each change carries a headless capture showing it.

## Affected users and systems

- Bruk, who wants to use steg as his daily driver.
- `crates/app/src/terminal_element.rs`: cursor painting (`paint_cursor` and the
  dissolve), the ordinary grid painting, and whatever shapes text into glyphs
  (ligatures).
- The grid size steg reports to the pane's own program, affected by adding padding.
- The capture scenarios used as evidence, including `crates/app/scenarios/cursor-dissolve.toml` and `echoed-keys.toml`.

## Constraints

- Time is read only through the app's own clock seam, never the wall clock directly.
- No change to the wire between the app and the pane or server.
- Nothing in a test opens a window.

## Open questions

### Q1: Should ligatures become a user-facing setting later, or stay off with no setting?

Settings are not built yet; for this cut the default is off.

### Q2: How much padding?

A value the spec proposes, drawn from the design tokens under the repository's design
foundations if one of them fits.

### Q3: Does an unfocused pane's cursor, inside a focused window that shows several panes, follow the same hollow-outline rule as an unfocused window's cursor?

### Q4: Is a hollow outline also the right look for an unfocused cursor when Reduce Motion is on?
