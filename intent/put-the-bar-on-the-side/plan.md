---
kind: plan
---
# Plan: A person can have sessions and tabs down the side of the window

Decided by Bruk, 2026-12-29: go ahead, with the side bar in its place in the build order (C3). Every session row, open or closed, has the x, ending always asks, and there is no setting (C1).

No decision record changes. To land first:

- Before step 3: `rename-tabs-and-sessions-in-the-window.R12` and `R13` (`tab.changed`). Without it a tab renamed from another client does not show at once (R7). That plan owns the event.
- Before step 8: that spec's name field (R3 to R10). Its session half also waits for what its C5 names.
- Before step 5: `use-the-window-without-a-mouse`'s keyboard traversal (R2, R10), for the "with keyboard focus" halves of R8 and R11. That plan owns how focus moves; this one adds the side bar's controls to its order.

Neighbours' property, not written here: the settings row's "not in your config" mark, its keeping row and `steg.Config`'s fields belong to `keep-settings-in-a-python-config`, which reads them from the registry. Whichever is second calls the other's code.

Values not named by the spec's design section are read from the artifact (version `1798168242-fe7a`): `project/App.dc.html` (`nav`, "Sessions and tabs"), the "Session row" card of `project/Molecules.dc.html`, "Bar, on the side" of `project/Organisms.dc.html`. `project/IconSet.dc.html` is not exported under `design/`, so step 2 has its paths here.

## Files that change

- crates/sdk/src/setting.rs
- crates/kernel/src/setting.rs
- crates/server/tests/dispatch/setting.rs
- crates/steg/tests/cli_settings.rs (new)
- crates/app/src/bar_setting.rs (new)
- crates/app/src/side_bar.rs (new)
- crates/app/src/lib.rs
- crates/app/src/application.rs
- crates/app/src/caption.rs
- crates/app/src/startup.rs
- crates/app/src/window.rs
- crates/app/src/tabs.rs
- crates/app/src/sessions.rs
- crates/app/src/smallest_window.rs
- crates/app/src/empty.rs
- crates/app/src/actions.rs
- crates/app/src/palette.rs
- crates/app/src/tooltip.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/smallest.rs
- crates/app/src/window/attachment_tests/palette/strip.rs
- crates/app/src/window/attachment_tests/palette/tooltip.rs
- crates/app/src/window/attachment_tests/palette/side_bar.rs (new)
- crates/ui/src/atoms/icon.rs
- crates/ui/src/atoms/icon_button.rs
- crates/ui/src/molecules/mod.rs
- crates/ui/src/molecules/session_row.rs (new)
- crates/ui/src/molecules/tab.rs
- crates/ui/src/organisms/bar.rs
- crates/ui/gallery/main.rs
- crates/app/scenarios/side-bar.toml (new)
- crates/app/scenarios/side-bar-dark.toml (new)
- crates/app/scenarios/side-bar-programs-stay.toml (new)
- crates/app/scenarios/palette-actions.toml
- crates/app/scenarios/palette-actions-listed.toml
- crates/app/scenarios/tab-closed-by-mouse.toml
- crates/app/scenarios/tab-new-by-mouse.toml
- crates/app/scenarios/close-asks-first.toml
- crates/app/scenarios/session-new.toml
- crates/app/scenarios/session-switch.toml
- crates/app/scenarios/tab-clicked.toml
- crates/app/scenarios/tabs-scroll.toml
- crates/app/scenarios/tabs-scroll-dark.toml

## Order of work

### Step 1: The server has the setting
- delivers: R1

Add `bar-position` to `settings()` in `crates/sdk/src/setting.rs`: `ValueKind::Choice` of `top` and `side`, default `top`. The store, dispatch and CLI work from the registry, so no method or shape changes. Update the doc comment there, and the tests that count one setting in `crates/server/tests/dispatch/setting.rs`. Add kernel tests in `crates/kernel/src/setting.rs` and `crates/steg/tests/cli_settings.rs` (another plan may have made that file first). Try it: `steg setting set bar-position --value side`. The window does not move yet.

### Step 2: The side bar's components are in `steg-ui`

Groundwork for steps 3 and 4: nothing the app draws changes.

New `crates/ui/src/molecules/session_row.rs`; a side form of `tab::render` (full width, 28px before the title, the same slot, so R8 reuses `tabs::ring` and the rule for which pane's status shows); the arrangement in `organisms/bar.rs`: 40px strip for the lights, the buttons, the "Sessions" header with its 22px +, the rows, 2px apart. `icon.rs` gains a chevron pointing right (`M6 3.5L10.5 8 6 12.5`) and the two bar icons, on a 16 viewBox, each a `rect x=1.5 y=2.5 width=13 height=11 rx=3` at 0.35 opacity plus: "Bar on the side" `M4.5 2.5h1.75v11H4.5a3 3 0 0 1-3-3v-5a3 3 0 0 1 3-3z`; "Bar on top" `M4.5 2.5h7a3 3 0 0 1 3 3v1h-13v-1a3 3 0 0 1 3-3z`. The gallery shows each. `icon_button.rs` and `crates/app/src/caption.rs` match every `IconKind`, so each takes the three new ones in the arm that already says nothing of them.

A person can try: look at each in the gallery.

### Step 3: The window follows the setting and shows sessions and tabs down the side
- delivers: R2, R3, R7, R9, R19

After this, `steg setting set bar-position --value side` moves every open window, and sessions and tabs can be shown from the side. The side bar's buttons and the states of its rows and tabs come with step 4.

**The setting in the app.** New `crates/app/src/bar_setting.rs`, shaped like `theme_setting.rs`: `BarPosition` (`Top`, `Side`), `from_wire`, `to_wire`, `told_by`. `startup.rs` takes it by name from the reply to `setting.list`; a name not in it, or a refused call, is `None`, which draws the top bar (R6 uses it in step 6). `window.rs` keeps `Option<BarPosition>`, follows `setting.changed` in `apply_client_event`, and keeps the last value while disconnected. The app also remembers the last position it was told, in a global made in `application.rs`, so a window opened later in the same run starts with the bar there while it connects (R2, R14).

**Layout.** In `tabs.rs`, `pane_area` and `is_over_bar` take the position. Side: the area starts at x = 232 - `PANE_GAP` and y = 0, so `pane_rectangles` puts panes at 232 from the left and 6 from the other edges; over the bar is x < 232. Every caller in `window.rs` passes it, including `on_resize` and the `hear_first` handlers. A change of position does what `on_resize` does (recompute content, `declare_drawn_sizes`), since macOS sends no resize. `empty.rs` starts its area beside the side bar rather than below the top one. Until step 5 only the lights' strip of the side bar moves the window. Until step 8 no name field opens with the side bar, and one open as the bar moves there is dropped with the keyboard held, since a field out of sight would take every key.

**The app's side bar.** New `crates/app/src/side_bar.rs`: the rows from `attachment.sessions` and `attachment.tabs` as a function with no window (names from `sessions::name` and `tabs::title`), and `render`. A click on a session row or a tab goes through `click_in_bar` with the existing `tabs::Click`, so a click on the open row does nothing. `traffic_lights.rs` does not change.

### Step 4: The side bar's buttons, states and waiting drawing
- delivers: R8, R14

Both + buttons, the palette button and a tab's close are wired in `side_bar.rs`. A tab and a session row draw their ring, hover, focus and selected states (R8).

Connecting or disconnected: with `side` remembered, the side bar with the lights' strip, no rows and nothing to press. On the first connect of a run the position is not yet known, so until `setting.show` answers the window keeps the top strip it has (the lights, no tabs, and it moves the window), as R14 has it for the default. See Risks.

### Step 5: Everything the top bar does, and ending a session from its row
- delivers: R10, R11, R12, R15

**The x.** A row's slot shows it under the pointer or with keyboard focus. `tabs::Click::EndSession(SessionId)` reaches `ask_to_end_session`, which takes the session as an argument; "Session: End" passes the open one. `closing.rs` and `send_close` already take any session id, and `Target::is_closed_by` already drops the question when the session ends by itself. The question keeps its rules: always asked, "Keep the session" selected, a held key ignored. Every row, open or closed, has the x, and no setting turns the question off (C1).

**Scrolling.** `side_bar.rs` gets a vertical `Column` like `tabs::Row`, decided with no window: rows never shrink, the buttons and header stay, the current tab is brought whole into view by the shortest way, held back while the pointer is over the bar. A click made before the tabs of a newly opened session arrive must not land elsewhere.

**The window.** The side strip is the whole side bar: `tabs::strip` takes its bounds, rows and buttons call `Strip::press_on_control`, and `strip.rs` keeps its state machine. The double click on a name comes with step 8.

**Parity.** Repeat the top bar's click and key window tests with the side bar, in `attachment_tests/palette/side_bar.rs`. Add the side bar's controls to the keyboard traversal.

**Left out of step 5 as built.** `use-the-window-without-a-mouse`'s traversal and `described()` were not on `main`, so the step was built without them: the "with keyboard focus" halves of R8 and R11, the side bar's place in the keyboard order, its controls' names, roles and states, and the VoiceOver walk are still owed.

### Step 6: The button and the palette move the bar
- delivers: R4, R5, R6, R13, R17

A button before the palette's in each bar (30px top, 24px side) sends `setting.set` for `bar-position`; the window moves on the event, not before. In the top bar, `beside_the_tabs` and `chips_room` in `tabs.rs` count its 36px when it is offered.

The top bar's half of R17 comes with the button, so that no build on `main` has four buttons in a window made for three: `tabs::smallest_width` becomes 386px, with or without the button, since the window is made before the server is known, and its unit tests and `attachment_tests/palette/smallest.rs` follow. Points in the scenarios that press in the top bar move with what they press; where the tabs share the room they move: as built only `tab-closed-by-mouse`'s did, since `tab-new-by-mouse`'s one and two tabs are at their most and do not share the room. The other scenarios under "Files that change" pass unmoved. The row counts of every scenario that lists actions change, not only those of `palette-actions`. The three new actions follow the other settings rows, so that arrow keys among those reach what they did.

`actions.rs` gains "Bar: Move to the side", "Bar: Move to the top" and "Settings: Bar position…" (the table goes from 29 entries to 32), none with a key. `palette.rs` is given the position when opened and on change: it lists only the move that applies, shows `top` or `side` on the settings row (`value_of`), and has a choice step with "Top", "Side" and "current". `be-told-when-a-pane-needs-you` and `type-as-in-any-mac-terminal` need a step of the same shape: use one that takes the setting if either has made it on `main`, else make it so here, and add no second copy of the theme's. With `None`, the button and all three rows are left out. Update the row counts in the two `palette-actions` scenarios.

`tooltip.rs` gains `Button` values for the move, "End session" and the side bar's controls, with the texts of R13; both bars mark their places.

### Step 7: Sizes, growth and full screen
- delivers: R16, R17, R18

The side bar's half of R17: `smallest_window.rs` takes the position: side is `max(438, 232 + panes + 6)` by `max(174, 6 + panes + 6)`. `keep_room_for_the_panes` follows a change of position, and when the viewport is under the new need it calls `window.resize` to the larger of each side, capped by `Limit`'s screen room; it never shrinks and does nothing in full screen. It must run before the pane sizes of step 3 are declared, or be followed by `on_resize`. `open-more-than-one-window` owns what counts as a person's resize (its step 6, pull request 482): a change of the viewport in `on_resize` is one, and takes a shared tab's size from other windows. So this growth records the size it asked for, and the declaration that follows is sent with `follow`. Whichever of the two is built second joins them. In full screen the side bar drops the lights' strip and starts 6px down.

New scenarios `side-bar.toml`, `side-bar-dark.toml` (one and three sessions, both positions) and `side-bar-programs-stay.toml` (two programs print their process ids, the bar moves both ways, they print them again).

### Step 8: Renaming in the side bar
- delivers: R20

Waits for the name field (see the top). Put it in the tab's side form and the open session row, have "Tab: Rename" and "Session: Rename" open it there, and have a double click on either name rename, with the name otherwise part of its row (R15). If the field is built after steps 1 to 7 instead, its task does this work against `side_bar.rs`.

## Risks

- Step 3 is the riskiest: the pane area is assumed to start below a top bar in layout, pointer hit tests, scroll routing and size declaration. A missed caller gives clicks that land a row or a column off.
- R18 resizes the window from the app, which steg has not done. macOS may leave a grown window partly off screen; check by hand near the right edge. With several windows, `smallest_window::our_window` finds the first; `open-more-than-one-window` owns that.
- **For Bruk:** on the first connect of a run the position is not yet known, so the top strip is drawn until the server answers, even for a person who chose `side`. The lights are in the same place in both. If that is not acceptable, the app is given somewhere to keep the position, which the spec does not provide.
- `window.rs` and `palette.rs` are also changed by the font, theme and rename plans; rebase, one kind of palette step for each setting.
- C1: the x can end programs in a session out of view. Decided: closed rows keep it, and it always asks (R11).
- C2: the default is `top`, not the design's `side`.
- C4: tabs lose 36px and the smallest window widens. C5: the card's 4px and 10px, no swatch or "local", and Return opens a step.

## Proof

Steps that draw carry stills; `just check` passes on each.

- R1: kernel tests of set, unset and a refused value; `crates/server/tests/dispatch/setting.rs` for the four methods; `cli_settings.rs` runs `setting list`, `show`, `set`, `unset` against a real server.
- R2: `side_bar.rs` window test: `setting.changed` sent from outside moves the bar both ways; a `startup.rs` test that attaches with `side`; a window test of a later window while it is still connecting, which has the side bar. By hand with `steg setting set`.
- R3: `tabs.rs` unit tests of the pane area in both positions; `side-bar.toml` stills.
- R4: window tests of a click in each position reading the `setting.set` sent; `tooltip.rs` texts; stills of each button.
- R5: `palette.rs` tests of each row in both positions, the value sent by the action and by the step.
- R6: window test with a server that refuses `setting.show` for `bar-position`: no button, no rows, top bar.
- R7: unit tests of the rows for several sessions; window test of session and tab events from outside, a tab rename included; stills with one and three sessions, light and dark.
- R8: tests of the ring, hover, focus and selected states of a tab, and of a session row with a tab in each status; stills.
- R9: window tests of a click on a closed row, the open row and a tab.
- R10: the parity tests of step 5.
- R11: window tests pressing the x of the open session and another, keeping then ending each, and reading the calls sent; one where `session.closed` arrives first.
- R12: `Column` unit tests at both ends with forty rows; window tests of a scroll and of a tab chosen by key out of view.
- R13: a unit test of each text; one window test of a tooltip in the side bar.
- R14: window tests of the connecting state: with `side` remembered the side bar and no rows, with `top` the strip and no tabs, and on a first connect neither bar; unit tests of the first control's place in each position; stills with a session and with none; the lights by hand.
- R15: `attachment_tests/palette/strip.rs`: drag and double click on empty side bar and on each control, the move recorded.
- R16: unit test of both states; full screen by hand.
- R17: unit tests that nothing passes the edge at the smallest size, short and long names, one tab and many, both full-screen states; the moved scenarios pass.
- R18: `attachment_tests/palette/smallest.rs`: move at the smallest size both ways and read window and pane sizes, with a screen too small as well; with `open-more-than-one-window`'s following declarations on `main`, a window that grows sends `follow` and takes no shared tab's size.
- R19: window test with two panes: only `setting.set` and size declarations are sent, and focus and layout are unchanged; `side-bar-programs-stay.toml` against a real server shows the same process ids and scrollback.
- R20: window tests of the four ways in, each with Return and Escape.
