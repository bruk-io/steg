---
kind: task
step: 7
delivers: [R16, R17, R18]
depends: [06-button-and-palette-move-the-bar]
size: 5
---
# Task: The window keeps room for the panes when the bar moves

## What to build

**Do not build this until Bruk says so** (spec C3, `intent/put-the-bar-on-the-side/spec.md`). Merging this task accepts its wording; it is not permission to build.

Read first: `intent/put-the-bar-on-the-side/spec.md` (the requirements this delivers) and step 7 of `intent/put-the-bar-on-the-side/plan.md`.

The design is the Design artifact of decision-10, read with the Artifact tool. The spec and plan cite version `1798168242-fe7a`: `project/App.dc.html` (`nav`, "Sessions and tabs"), the "Session row" card of `project/Molecules.dc.html`, "Bar, on the side" of `project/Organisms.dc.html`. Invent no visual value; where the design is silent, say so on the pull request.

The side bar's smallest window, growth when the bar moves, and full screen.

This is a 5: it resizes the window from the app, which steg has not done, and it meets `open-more-than-one-window`'s rule for what counts as a person's resize. It is not split because the growth depends on the side bar's smallest size and on full screen.

- **Smallest size (R17).** `crates/app/src/smallest_window.rs` takes the position: side is `max(438, 232 + panes + 6)` wide by `max(174, 6 + panes + 6)` high.
- **Growth (R18).** `keep_room_for_the_panes` (`window.rs`) follows a change of position, and when the viewport is under the new need it calls `window.resize` to the larger of each side, capped by `Limit`'s screen room. It never shrinks and does nothing in full screen. It must run before the pane sizes are declared on a change of position, or be followed by `on_resize`.
- **Several windows.** A change of the viewport in `on_resize` counts as a person's resize under `open-more-than-one-window` and takes a shared tab's size from other windows. Step 6 of its plan adds the server's `follow` flag; step 7 adds the `on_resize` rule, and the rule that a window the app grows itself records the size it asked for. So the growth records that size, and the declaration that follows is sent with `follow`. Both steps have to be on `main` before the growth is joined to them; whichever of the two intents is built second joins them. If they are not on `main`, do not join, and say so on the pull request. `smallest_window::our_window` finds the first window; that plan owns it.
- **Full screen (R16).** The side bar drops the lights' strip and starts 6px from the top, the buttons first. Leaving full screen brings it back.
- New scenarios in `crates/app/scenarios/`: `side-bar.toml`, `side-bar-dark.toml` (one and three sessions, both positions) and `side-bar-programs-stay.toml` (two programs print their process ids, the bar moves both ways, they print them again).

The design says nothing of full screen or of a window too small (spec C5); build as above. macOS may leave a grown window partly off screen: check by hand near the right edge.

## Done when

- Unit tests that nothing in either bar passes the window's edge at its smallest, with short and long names, one tab and many, in and out of full screen (R17).
- A unit test of both full-screen states; full screen checked by hand (R16).
- `attachment_tests/palette/smallest.rs` moves the bar at the smallest size both ways and reads window and pane sizes, with a screen too small as well (R18).
- With steps 6 and 7 of `open-more-than-one-window` on `main`: a test that a window grown by a move of the bar sends `follow` and takes no shared tab's size.
- `side-bar-programs-stay.toml` against a real server shows the same process ids and scrollback (R19).
- `side-bar.toml` and `side-bar-dark.toml` stills are on the pull request, and `just check` passes.
