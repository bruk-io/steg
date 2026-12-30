---
kind: task
step: 6
delivers: [R4, R5, R6, R13, R17]
depends: [05-side-bar-parity-and-end-session]
size: 5
---
# Task: A button and the palette move the bar

## What to build

On 2026-12-29 Bruk decided to go ahead with the side bar, in its place in the build order (spec C3, `intent/put-the-bar-on-the-side/spec.md`).

Read first: `intent/put-the-bar-on-the-side/spec.md` (the requirements this delivers) and step 6 of `intent/put-the-bar-on-the-side/plan.md`.

The design is the Design artifact of decision-10, read with the Artifact tool. The spec and plan cite version `1798168242-fe7a`: `project/App.dc.html` (`nav`, "Sessions and tabs"), the "Session row" card of `project/Molecules.dc.html`, "Bar, on the side" of `project/Organisms.dc.html`. Invent no visual value; where the design is silent, say so on the pull request.

A person moves the bar from either bar's button or from the palette.

This is a 5: it touches both bars, the palette, the actions table, the smallest window and many scenarios. It is not split because the top bar's button and the wider smallest window have to land together, so that no build on `main` has four buttons in a window made for three.

- **Button (R4).** Just before the palette's button in each bar: 30px square in the top bar, 24px in the side bar, with the icons of task 02. It sends `setting.set` for `bar-position`; the window moves on the event, not before. In `crates/app/src/tabs.rs`, `beside_the_tabs` and `chips_room` count its 36px when it is offered.
- **Keyboard and VoiceOver.** The button, in both bars, joins the keyboard order just before the palette's button, is used by Return and Space, and has a name (as its tooltip), the button role and an `on_a11y_action`: add it to `Control` and `described()` in `crates/app/src/controls.rs`.
- **Top bar's smallest width (R17, top half).** `tabs::smallest_width` becomes 386px, with or without the button, since the window is made before the server is known. Its unit tests and `attachment_tests/palette/smallest.rs` follow. Points in the scenarios that press in the top bar move with what they press: `tab-closed-by-mouse` and `tab-new-by-mouse` certainly do; check `close-asks-first`, `session-new`, `session-switch`, `tab-clicked`, `tabs-scroll`, `tabs-scroll-dark` (all in `crates/app/scenarios/`).
- **Actions (R5).** `actions.rs` gains "Bar: Move to the side", "Bar: Move to the top" and "Settings: Bar position…" (three more entries), none with a key, placed after "Settings: Theme…" so that Return in the theme and colour scenarios still runs the row it runs today. `palette.rs` is given the position when opened and on change: it lists only the move that applies, shows `top` or `side` on the settings row (`value_of`), and has a choice step with "Top", "Side" and "current". If `main` already has a choice step that takes the setting, use it; else make one that does, and add no second copy of the theme's. If `crates/sdk/src/action.rs` (from `bind-your-own-keys`) is on `main`, add a row there for each of the three, with no key, named as that file names the others.
- **Scenario row counts.** A scenario runs with the bar at the top, so its action list gains two rows, "Bar: Move to the side" and "Settings: Bar position…". These `expect_palette` counts in `crates/app/scenarios/` change (as on `main` at `2981e067`; if other actions have landed since, add to what is there):
  - `palette-actions`: `>` 20 to 22, `>s` 12 to 14.
  - `palette-actions-listed`: `>` (three steps) 20 to 22, `>s` 12 to 14.
  - `palette-help`: `>` 20 to 22.
  - `session-colour`, `session-colour-dark`: `>` 20 to 22, `>s` 12 to 14, `>se` 8 to 9, `>set` 2 to 3.
  - `session-end`: `>` (two steps) and `>e` (two steps) 20 to 22.
  - `session-wash`, `session-wash-dark`: `>` 20 to 22.
  - `theme`, `theme-dark`: `>settings` 1 to 2.
- **Older server (R6).** With `None` (the name missing from `setting.list`, or `setting.show` refused; never the default `top`), the button and all three rows are left out.
- **Tooltips (R13).** `tooltip.rs` gains `Button` values: "New session  ⌘N", "New tab  ⌘T", "Close tab", "End session", "Command palette  ⌘P", "Move the bar to the side", "Move the bar to the top", drawn and timed as `a-window-to-work-in.R53` has it. Both bars mark their places.

The settings row's "not in your config" mark and `steg.Config`'s fields belong to `keep-settings-in-a-python-config`; write them here only if that plan's code is already on `main` and needs the new setting.

## Done when

- Window tests of a click in each position read the `setting.set` sent (R4).
- In each bar, window tests that keyboard focus reaches the button and Return sends the same `setting.set`, and a unit test of its `described()` name and role.
- A person has found and pressed the button in each bar with VoiceOver, recorded on the pull request.
- `palette.rs` tests of each row in both positions, the value sent by the action and by the step (R5).
- A window test with a server that does not know `bar-position` (refuses `setting.show` for it, or leaves it out of `setting.list`, whichever `startup.rs` reads): no button, no rows, top bar (R6).
- A unit test of each tooltip text and a window test of one tooltip in the side bar (R13).
- The smallest window is 386px wide with one pane or none, unit tests show nothing in the top bar passes its edge, and the moved scenarios and those with changed row counts pass.
- Stills of each button, and `just check` passes.
