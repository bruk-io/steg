---
kind: task
step: 3
delivers: [R1, R2, R3]
depends: [02-the-window-draws-the-fill]
size: 3
---
# Task: The caption button and the palette action fill and restore

## What to build

Step 3 of `intent/fill-the-tab-with-one-pane/plan.md`; the requirements are in `spec.md` beside it. A person can then fill and restore with no command line. Both ways send `pane.set` with `zoomed`.

- `crates/app/src/actions.rs`: `PaneAction::Fill`, which does not repeat, and an entry with no key titled "Pane: Fill the tab" between "Pane: Split down" and "Pane: Close" (`TABLE` grows by one; it has 29 entries when this is written).
- `crates/app/src/window.rs`: `act_on` sends `pane.set` with `zoomed` true or false for that pane, by whether a fill is drawn. It does nothing when the window has no events (`watching` false), since it could not show the result.
- `crates/app/src/palette.rs`: the palette is told whether the tab is filled, when it opens and when that changes while it is open, and then lists the action as "Pane: Restore the split", matched by that name.
- `crates/app/src/caption.rs`: `action_of` answers `IconKind::Expand` with the action, and `button` draws `IconKind::Restore` while filled. `steg_ui`'s pane caption already asks for the button and drops it under 200px. Correct the module comment that says the button is left out.
- `crates/app/src/tooltip.rs`: a `Button` for it, reading "Fill the tab" or "Restore the split", with no shortcut.
- `crates/ui/src/atoms/icon.rs`, `crates/ui/src/atoms/icon_button.rs` (`icon_size` matches every kind; `Restore` takes the usual size) and `crates/ui/gallery/main.rs`: `IconKind::Restore`.

The design (decision-10, artifact version `1798168242-fe7a`; the export under `design/` does not hold these pages):
- `project/IconSet.dc.html`, the "Restore" glyph ("Back to the split layout."), viewBox `0 0 16 16`, stroke width 2, round caps and joins, no fill: `M13 3L9.5 6.5M9.5 3.5v3h3M3 13l3.5-3.5M6.5 12.5v-3h-3`.
- `project/App.dc.html`: `zoomLabel` is "Restore the split" or "Fill the tab", and the palette lists "Pane: " followed by one of the two, with no key, after "Pane: Split down" and before "Pane: Close". The page changes only the button's name, not its glyph; drawing Restore is the spec's choice (area of concern C3).

The new button moves the two split buttons 24px to the left and adds a palette row. Update the pointer positions and row counts in these scenarios in `crates/app/scenarios/`: `caption-narrow`, `palette-actions`, `palette-actions-listed`, `palette-help`, `session-colour`, `session-colour-dark`, `session-end`, `session-wash`, `session-wash-dark`, `split-and-close-by-mouse`, `split-too-small`, `tooltip`, `tooltip-dark`. Update `the_buttons_of_a_panes_caption_touch` in `crates/app/src/window/attachment_tests/palette/strip.rs`, and the listings tested in `actions.rs` and `palette.rs`. In `caption-narrow.toml`, move the press on the muted Split right button, and the move before it, from x = 602 to x = 578: with the new button, 602 is Split down, which would make a fourth pane.

Add the scenario `crates/app/scenarios/fill-the-tab.toml` (split, fill by the button, restore by the palette), run with `just capture-scenario fill-the-tab`; the pull request's pictures come from it.

## Done when

- A window test shows the button between `split-down` and `close-pane`, in a one-pane tab too, and absent in a caption under 200px; a `tooltip.rs` test shows it reads "Fill the tab" with no shortcut (R1).
- A window test shows that while filled the same button reads "Restore the split" and sends `zoomed` false, and the pictures show the Restore glyph (R2).
- `palette.rs` tests show the action's place, both titles, no shortcut and the title changing while open, and choosing it sends `pane.set` (R3).
- The listed scenarios aim at the buttons and rows they aimed at before.
- The pull request has pictures from `fill-the-tab`.
- `just check` passes.
