---
kind: task
step: 9
delivers: [R19, R20]
depends: [10-run-action]
size: 3
---
# Task: The palette offers plugin actions and runs them

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

**Must be on `main`, built, first** (another intent's work; if it is not, stop and say so): `bind-your-own-keys`, built.

Plan step 9: R19, R20 and R23's palette half.

The window already reads `action.list` and follows `action.changed` (from `bind-your-own-keys`).

- `crates/app/src/palette.rs` appends a row for each record with a plugin after the built-in ones, matched on its title as they are, with `steg_ui`'s `Kind::Action`: the title at the plain weight, the key in a cap if it has one, then `plugin · <name>` as the hint.
- **Design** (artifact of decision-10, version 1798168242-fe7a, read 2026-12-25): `project/Molecules.dc.html` card 05, "an action from a plugin", draws the title "Git: Split hunk into commits" at weight 400 and "plugin · git-tools" at 12px in the second ink at the far end, with no key cap and no icon; `project/Organisms.dc.html` card 05 draws the same row after the built-in ones. A plugin row with a key is not drawn; R19 orders it title, key, hint, as the built-in rows do. The Icon set's "Plugin" icon is not drawn. Nothing is drawn for a failure. In `crates/ui/src/molecules/palette_row.rs` only the module comment saying the plugin row is not drawn changes. Read the artifact before building.
- A row's identity is an id given once to a full name and never reused in that window, not its place. When the list changes under an open palette, the row Return would run is pinned first: today `selected_in` falls back to the first row while nothing is selected. If the pinned row has gone, Return does nothing until the selection moves.
- Choosing closes the palette and sends `action.run` with the shown pane through `client.call` (`crates/app/src/window.rs`); the window ignores the reply and waits for nothing.
- Add `crates/app/scenarios/palette-plugin-action.toml` for the pull request's picture.

Try it: open the window, type `>` in the palette, choose the plugin's row.

## Done when

- Tests in `palette.rs` show order, hint, key, rows appearing and going with no restart, and built-in rows unchanged.
- Tests show a list that changes under an open palette never changes which action Return runs, and a removed pinned row runs nothing.
- An app test shows that with a run never answered, typing and another action still happen.
- The pull request has the capture, looked at beside the two cards.
- `just check` passes.
