---
kind: task
step: 3
delivers: [R2, R3, R7, R9, R19]
depends: [01-bar-position-setting, 02-side-bar-components]
size: 5
---
# Task: The window follows the setting and shows sessions and tabs down the side

## What to build

On 2026-12-29 Bruk decided to go ahead with the side bar, in its place in the build order (spec C3, `intent/put-the-bar-on-the-side/spec.md`).

Read first: `intent/put-the-bar-on-the-side/spec.md` (the requirements this delivers) and step 3 of `intent/put-the-bar-on-the-side/plan.md`.

The design is the Design artifact of decision-10, read with the Artifact tool. The spec and plan cite version `1798168242-fe7a`: `project/App.dc.html` (`nav`, "Sessions and tabs"), the "Session row" card of `project/Molecules.dc.html`, "Bar, on the side" of `project/Organisms.dc.html`. Invent no visual value; where the design is silent, say so on the pull request.

After this, `steg setting set bar-position --value side` moves every open window and the side bar shows sessions and tabs. The side bar's buttons and row and tab states are task 04.

Before you start: `tab.changed` (`rename-tabs-and-sessions-in-the-window.R12` and `R13`, owned by that plan) has to be on `main`, or a tab renamed from another client does not show at once (R7). If it is not, stop and say so.

This is a 5 because the pane area is assumed to start below a top bar in layout, pointer hit tests, scroll routing and size declaration, and a missed caller gives clicks that land a row or a column off. It is not split: following the setting without the layout and the bar shows nothing a person can try.

**The setting in the app.** New `crates/app/src/bar_setting.rs`, shaped like `theme_setting.rs`: `BarPosition` (`Top`, `Side`), `from_wire`, `to_wire`, `told_by`. `startup.rs` reads it the way `main` reads settings when this is built. As this is written that is one `setting.show` for each of `appearance` and `cursor-animation`, so add one for `bar-position`; pull request #540 replaces them with one `setting.list`, and if it has merged, take `bar-position` from that reply by name. Either way, a name missing from `setting.list`, or a refused `setting.show`, is `None` (an older server), not the default `top`: do not give it the `unwrap_or_default` the other settings have. `None` draws the top bar, and step 6 offers no move for it. Test fixtures answer every setting read `startup.rs` makes. `window.rs` keeps `Option<BarPosition>`, follows `setting.changed` in `apply_client_event`, and keeps the last value while disconnected. The app also remembers the last position it was told, in a global made in `application.rs`, so a window opened later in the same run starts with the bar there while it connects (R2).

**Layout.** In `tabs.rs`, `pane_area` and `is_over_bar` take the position. Side: the area starts at x = 232 - `PANE_GAP` and y = 0, so `pane_rectangles` puts panes at 232 from the left and 6 from the other edges; over the bar is x < 232. Every caller in `window.rs` passes it, including `on_resize` and the `hear_first` handlers. A change of position does what `on_resize` does (recompute content, `declare_drawn_sizes`), since macOS sends no resize. `empty.rs` starts its area beside the side bar rather than below the top one.

**The app's side bar.** New `crates/app/src/side_bar.rs`, registered in `lib.rs`: the rows from `attachment.sessions` and `attachment.tabs` as a function with no window (names from `sessions::name` and `tabs::title`), and `render`, using task 02's components. The server's order; a session with no label is called by its position; only the open session's tabs, under it; a name too long is cut with an ellipsis. A click on a session row or a tab goes through `click_in_bar` with the existing `tabs::Click`, so a click on the open row does nothing. `traffic_lights.rs` does not change.

Scenarios are new files under `crates/app/scenarios/` only as needed for stills; `side-bar.toml` and its kin are task 07's.

## Done when

- A `setting.changed` sent from outside moves the bar both ways in a window test; `startup.rs` tests attach with `side`, and with a server that does not know `bar-position`, which gives `None`; a later window still connecting has the side bar (R2).
- Unit tests give the pane area in both positions, and there is no strip along the top with the side bar (R3).
- Unit tests of the rows for several sessions, and a window test of session and tab events from outside, a tab rename included (R7).
- Window tests of a click on a closed row, the open row and a tab (R9).
- A window test with two panes: moving the bar sends only `setting.set` and size declarations, and focus and layout are unchanged (R19).
- Stills of both positions, with one and three sessions, in light and dark, and `just check` passes.
