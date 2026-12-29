---
kind: spec
---
# Spec: A person can have sessions and tabs down the side of the window

Where this says "not confirmed", the intent or the design left a choice open, this spec took the recommended one, and Bruk has not confirmed it.

"The design" is the Design artifact of decision-10, read on 2026-12-25 at version `1798168242-fe7a`. "The top bar" is the bar along the top and "the side bar" is the bar down the left side.

## Requirements

### R1: The server has a setting `bar-position`, `top` or `side`, which is `top` unless a person says otherwise

`steg setting list`, `show`, `set` and `unset` read and change it, as they do any setting. Any other value is refused and changes nothing. `unset` returns it to the config file's value, or `top` when the file names none (`keep-settings-in-a-python-config.R6`, pull request #439). It lasts for the run of the server (decision-9, clause 4).

The default departs from the design, whose window gives `side`. Not confirmed (C2).

Checked by: tests of the kernel's store and of each of the four methods; the commands against a running server.

### R2: Every open window puts the bar where the setting says, at once

A change made in any window or from the command line moves the bar of every window connected to that server, with no restart. A window opened later starts with the bar there. There is one choice for all windows, not one each (not confirmed).

Checked by: a window test that changes the setting from outside the window and sees the bar move both ways; one of a window that starts with it at `side`.

### R3: The bar is along the top or down the side, never both and never neither

With the side bar there is no strip along the top: the panes start at the side bar's right edge, 232px from the window's left edge, and 6px from the top, the right and the bottom (the design, `App`, `panePad` "6px 6px 6px 0").

Checked by: unit tests of the pane area in both positions; stills of each.

### R4: A button in the bar moves it to the other position

In the top bar it is at the right end, just before the palette's button, 30px square. In the side bar it is at the top, just before the palette's button, 24px square. Its icons are the design's "Bar on the side" and "Bar on top" (`IconSet`). Its tooltip is "Move the bar to the side" or "Move the bar to the top", the names the design's `App` page gives it. A press sets `bar-position`, so it counts for every window and every client.

Checked by: window tests of a click in each position, seeing the setting changed on the server; unit tests of the tooltip text; stills of each button.

### R5: The palette moves the bar

The list of actions has "Bar: Move to the side", or "Bar: Move to the top" when it is at the side. Running it moves the bar to the other position and closes the palette. It also has "Settings: Bar position…", with `top` or `side` at the far end of its row, and Cmd-comma lists it with the other settings. Return on that row opens a follow-up step, as "Settings: Theme…" does, with "Top" and "Side" and "current" on the one in force; choosing one sets it and closes the palette. Neither has a key of its own. The button (R4) and "Bar: Move to …" are the one-press ways.

The settings row, its mark and its step are as `keep-settings-in-a-python-config` (pull request #439) has them for every setting. This follows the design's `States` page, where Return opens a step, and departs from its `App` page, where Return on this row moves the bar at once (C5).

Checked by: tests of each row in both positions, that the action sends the other value, and that the step sends the chosen one.

### R6: With a server that has no `bar-position`, the window keeps the top bar and offers no way to move it

A newer window can reach an older server. It draws the top bar, with no move button and neither row of R5.

Checked by: a window test against a server that refuses `setting.show` for the name.

### R7: The side bar lists every session, with the open one's tabs under it

The sessions are in the server's order, and a session with no label is called by its position, as in the top bar. The open session's row has a chevron pointing down, its name in the heavier weight, and the tint of the session's colour. Its tabs follow it, indented 28px, in the session's own order, before the next session. Every other row has a chevron pointing right, no tint and no tabs. A session made, ended, renamed or recoloured, and a tab made, closed or renamed, from any client, shows at once.

Above the list are the word "Sessions" and a + that makes a session. Above that are the buttons of R4 and of the palette. The bar is 232px wide, its rows 30px high and 2px apart. A name or title too long for its row is cut with an ellipsis.

Checked by: unit tests of the rows for several sessions; a window test of changes made from outside; stills with one and three sessions, in light and in dark.

### R8: A tab in the side bar shows its status as a tab in the top bar does, and a session row shows none

A tab has one slot at its right end: the ring at rest, the close button under the pointer or with keyboard focus. The selected tab shows no ring. No session row, open or closed, shows a ring, a count or any other sign of status.

Checked by: tests of each state of a tab and of a row with a tab in each status; stills.

### R9: A click on a session row shows that session, and a click on a tab shows that tab

A click on a closed session's row makes it the open one: its tabs appear under it and the last one's go. A click on the open session's row does nothing. There is no way to fold the open session's tabs away.

Checked by: window tests of each click.

### R10: Everything that can be done with sessions and tabs from the top bar can be done with the side bar showing

That is: show a session and a tab, make a session and a tab, rename them (R20), close a tab (asking first when something runs in it), open the palette, and every key and palette action for sessions and tabs, unchanged. The + for a new tab is on the open session's row only.

Checked by: the window tests of the top bar's clicks and keys, repeated with the side bar.

### R11: Each session row has an x, shown under the pointer or with keyboard focus, that ends that session, asking first

While `confirm-end-session` is on, as it is by default (`a-window-to-work-in.R63`), the x asks before anything ends. The question is the one "Session: End" asks (`a-window-to-work-in.R38`): it asks even when nothing runs, "Keep the session" is selected, and a key already held down does not answer it. It names the row's session, open or not, counts that session's tabs and programs, and "End it" ends that session and no other. Ending a session that is not open leaves the open one showing. If the session ends by itself while the question is up, the question goes and nothing else ends. With the setting off, one press of the x ends the row's session at once, as `a-window-to-work-in.R64` has it.

Checked by: window tests that press the x of the open session and of another, keep and then end each, and check which sessions and programs are left; one in which the session ends first; one with the setting off that presses the x of a session that is not open and finds that one alone ended, with no question.

### R12: A list too long for the side bar scrolls, and the current tab is brought into view

Rows never shrink. The buttons and the "Sessions" header stay where they are and the rows under them scroll. When the current session or tab changes, however it was changed, the list moves just far enough to show the current tab whole. While the pointer is over the bar a scroll may take it out of view; once the pointer leaves, it is brought back, as `a-window-to-work-in.R56` does for the top bar.

Checked by: unit tests of the place at both ends with forty rows; window tests of a scroll and of a tab chosen by key while out of view.

### R13: The + and x, and the buttons of the side bar, say their names in a tooltip

"New session  ⌘N", "New tab  ⌘T", "Close tab", "End session", "Command palette  ⌘P" and the two of R4, drawn and timed as `a-window-to-work-in.R53` has it.

Checked by: a unit test of each text; a window test of one tooltip in the side bar.

### R14: One strip at the window's top holds the traffic lights and the top bar; with the side bar they are at its top left
- replaces: a-window-to-work-in.R45

With the top bar, the window is as it is today: no title bar above it, the bar 40px high, the lights centred on its height, and the track, or the first chip when no session is open, starting 86px from the window's edge. While the window is connecting or disconnected the strip is there with the lights and no tabs.

With the side bar, no title bar is drawn either. The top 40px of the side bar holds the lights, in the same place in the window as with the top bar, and nothing else. While the window is connecting or disconnected the side bar is there with the lights and no rows.

Checked by: unit tests of where the lights and the first control are in each position; stills with a session open and with none; the lights by hand.

### R15: Empty side bar moves the window

Empty side bar is all of it but its rows and buttons, the lights' strip included. Dragging it or double-clicking it does what `rename-tabs-and-sessions-in-the-window.R2` (pull request #430, which replaces `a-window-to-work-in.R46`) gives empty top bar, and the same rules hold for a press that starts on a row or a button, for keyboard focus and for the palette's scrim. The one difference is the names: in the side bar a name is part of its row, so dragging it does not move the window, and a double click on it renames (R20).

Checked by: tests with the window's move replaced by a record of being asked, of a drag and a double click on empty side bar and on each kind of control.

### R16: In full screen the side bar leaves no room for the lights

It starts 6px from the window's top, with the buttons of R4 and the palette first. Leaving full screen brings the lights' room back. The design is silent. This takes the top bar's rule (`a-window-to-work-in.R47`) and is not confirmed (C5).

Checked by: a unit test of both states; the change itself by hand.

### R17: The tabs that fit are whole and can be clicked, down to the smallest window
- replaces: a-window-to-work-in.R48

With the top bar, the room for the lights comes out of what the tabs and chips share, chips shorten before a tab goes below 120px, and a longer session name is cut with an ellipsis, to no less than 72px, rather than push anything out. Tabs that do not all fit scroll. The smallest window with one pane or none is 386px wide, from 350px, to hold the lights, a 72px name, one tab at 72px and now four buttons.

With the side bar, the smallest window with one pane or none is 438px wide (the bar, a 200px pane and 6px) and 174px high. That height holds the lights, the buttons, the header, the open session's row, one tab and the bar's 10px at the foot, all whole. With more panes it is wide and high enough for both the bar and the panes at their smallest.

Checked by: unit tests that nothing in either bar passes the window's edge at its smallest, with short and long names, one tab and many, in and out of full screen; the existing scenarios that click in the top bar, with their points moved.

### R18: Moving the bar never leaves a pane smaller than the smallest pane where the screen has room

If the window is smaller than the new position needs, it grows to fit, no larger than the screen's room. If it is not, its size does not change. Moving back does not shrink it. The design is silent on what a window too small does. Not confirmed (C5).

Checked by: a window test that moves the bar in a window at its smallest, in both directions, and reads the window's and the panes' sizes.

### R19: Moving the bar changes nothing for a running program but the size of its pane

No program is ended, restarted or typed to. The session, tab and pane shown, the layout, each pane's scrollback and keyboard focus stay as they were. Each pane's new size is declared to the server.

Checked by: a test with a running program in each of two panes that moves the bar both ways and checks the processes, the focus, the layout and the declared sizes.

### R20: Tabs and the open session are renamed in the side bar as in the top bar

A double click on a tab's name or on the open session's name in the side bar, and "Tab: Rename" and "Session: Rename" from the palette, open the field of `rename-tabs-and-sessions-in-the-window.R3` to `R10` (pull request #430) in that row. This holds whichever of the two specs is built second.

Checked by: window tests of each of the four in the side bar, with Return and Escape.

## Design

**The setting.** `crates/sdk/src/setting.rs` gains a second entry in its registry, `bar-position`, a choice of `top` and `side` with `top` the default. The kernel's store (`crates/kernel/src/setting.rs`) and the server's dispatch (`crates/server/src/dispatch/setting.rs`) work from that registry, and the CLI's `setting` commands come from the description, so R1 needs no new method, verb or wire shape. The name is this spec's own choice.

**The app follows it as it follows `appearance`.** `crates/app/src/startup.rs` reads it once beside the theme, `crates/app/src/window.rs` keeps it and follows `SettingChanged`, and a new module `crates/app/src/bar_setting.rs` (new) holds what `theme_setting.rs` holds for the theme.

**Layout.** `crates/app/src/tabs.rs` assumes the bar is at the top: `pane_area`, `is_over_bar` and `smallest_width`. Each comes to depend on the position, as do `crates/app/src/smallest_window.rs` and what `window.rs` draws. The side bar's state and layout go in `crates/app/src/side_bar.rs` (new). `crates/app/src/sessions.rs` already names sessions. `crates/app/src/traffic_lights.rs` needs no change: 14px from the left and centred on 40px is where the design's side bar has them too (10px of bar padding and 4px).

**Ending a session that is not open.** `window.rs` asks only about the open session today (`ask_to_end_session`). The question, its reading of tabs and panes (`crates/app/src/closing.rs`) and the close already take a session id, so the row's x asks with its own.

**Palette.** `crates/app/src/actions.rs` gains the two entries and `crates/app/src/palette.rs` shows the value on the settings row and offers the two choices in a step. The design's States card draws "Settings: Bar position" with `side`; the "…" follows "Settings: Theme…".

**Components.** A session row molecule, `crates/ui/src/molecules/session_row.rs` (new). `crates/ui/src/molecules/tab.rs` gains the side form (full width, 28px before the title). `crates/ui/src/atoms/icon.rs` gains the two bar icons and a chevron pointing right. The side bar is arranged in `crates/ui/src/organisms/bar.rs`, and the gallery (`crates/ui/gallery/main.rs`) shows each.

**Values, all from the design.** `nav.side` (232px wide, rows 30px, tabs indented 28px) is already in `crates/ui/design/foundations.json`. From the `Molecules` card "Session row": padding 8px before and 4px after, a 12px chevron with 6px after it, a name at weight 600 open and 500 closed, two 22px slots, a + that is muted until the row is under the pointer, a 14px muted x, the open row's session tint, the hover fill under the pointer and the quiet fill while pressed. From the `App` page: the bar's padding (none above, 10px at each side and below), the 40px strip for the lights, the header's padding (8px before, 4px after, 6px below, 22px high) and label (11px, weight 600, capitals, muted). From the `Organisms` card "Bar, on the side": 4px between the two buttons and 10px below them. The bar has no fill of its own and sits on the window's ground, which takes the session wash as now. The `icon.button` token names sizes for the top bar and pane headers only; the 24px in the side bar is what the `Organisms` card draws.

**What this changes in what is accepted.** It ends `a-window-to-work-in.R45` (one strip at the top) and `a-window-to-work-in.R48` (a smallest window of 350px). `rename-tabs-and-sessions-in-the-window.R2`, which replaces `a-window-to-work-in.R46`, and `a-window-to-work-in.R47`, `R55` and `R56` stay in force for the top bar, and R12, R15 and R16 give the side bar its own. No requirement in `docs/spec` is rewritten. doc-10 R79 makes the design the statement of the window, and R1's default departs from it until the design is changed (C2). doc-10 R80 and decision-9 are followed. No decision record needs to change: decision-10 still holds, and the difference is mended in the design.

**When.** This spec being accepted does not start the work. No plan or tasks are cut until Bruk says so (C3).

**Not in this.** Keeping the choice after the server stops (`keep-settings-in-a-python-config`), and folding away or resizing the side bar.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| The bar along the top keeps working as it does now. | R14, R17 and R10: everything it does is unchanged. It gains one button (R4), which takes 36px and widens the smallest window from 350px to 386px (C4) |
| It needs no configuration: a person who never chooses still gets a usable window. | R1: the default is `top`, the window as it is today |
| Moving the bar does not disturb the programs running in the panes, beyond the panes changing size. | R19, and R18 for how small a pane can become |
| No visual value is invented: each comes from the Design artifact, and where it is silent the spec says so. | Design, "Values, all from the design"; R16, R18 and C5 say where it is silent. The sizes in R17 are sums of its values |
| The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none. | Design, "What this changes in what is accepted" |
| It is not built until Bruk says so. On 2026-12-24 he said: "Hold off on new features for now - i would like to make sure everything we have implemented follows the intended design, cli/sdk/ui and so on". | Design, "When"; C3 |

## Open questions from intent

### Q1: Which position is the default?
- answer: answered

The top, as the intent recommends. Not confirmed by Bruk. R1, C2.

### Q2: Is this built now, or later?
- answer: answered

Later, after the conformance fixes, as the intent recommends. Not confirmed by Bruk. C3.

### Q3: Is the choice one for every window, or each window's own?
- answer: answered

One for every window, as the intent recommends. Not confirmed by Bruk. R2.

### Q4: Is it enough that the choice is lost when the server stops?
- answer: answered

Yes, as for the other settings (decision-9, clause 4), as the intent recommends. Not confirmed by Bruk. R1.

## Areas of concern

### C1: The x on a session row can end programs
- owner: Bruk Habtu

Ending a session ends every program in it, and the x puts that one click and one answer away, beside the +, on rows for sessions that are not in view. The design draws it and says ending always asks. Decided by Bruk, 2026-12-29: ending a session asks by default, and a setting turns that off (`a-window-to-work-in.R63`). With the question on, R11 has it name the session, has "Keep the session" selected, ignores a held key, and ends only that session. With it off, one click beside the + ends a session that may be out of view. R11 keeps the x on closed sessions; the decision did not speak to leaving it off them. The design's "always asks" is to be changed (`a-window-to-work-in`, C-confirm-off).

### C2: The default is not the design's
- owner: Bruk Habtu

The design's window defaults to `side`. This spec requires `top`, so nothing moves for a person who did not ask. Until the design is changed to agree, it and R1 disagree, which doc-10 says to raise rather than settle. Proposed: change the design.

### C3: Accepting this is not permission to build it
- owner: Bruk Habtu

doc-10 R79 and the design put the side bar in the first release, and Bruk has held new features. Proposed: cut no plan until the conformance fixes are done and he says so.

### C4: The top bar cannot both gain a button and stay exactly as it was
- owner: Bruk Habtu

The outcome asks for a button that moves the bar, and the design draws one in the top bar. The constraint asks that the top bar keep working as now. Everything it does still works, but the tabs have 36px less room and the smallest window is 36px wider. Proposed: accept that. The other choice is to move from the top only by the palette and the command line.

### C5: The design is silent or disagrees with itself in four places
- owner: Bruk Habtu

- Its `App` page puts a colour swatch, "steg" and "local" in the same row as the two buttons of the side bar, spaced 8px apart, with 14px below the row. Its `Organisms` card "Bar, on the side" draws only the buttons, 4px apart with 10px below. This spec takes the card's 4px and 10px over those values, and leaves the swatch and the words out: "local" names a host, and there is one until the third release.
- Its `App` page moves the bar when Return is pressed on "Settings: Bar position". Its `States` page, card "Settings", draws that row and says Return "opens a follow-up step with the choices". This spec follows `States` (R5). For the owner to choose.
- It says nothing of the side bar in full screen (R16).
- It says the window cannot be made smaller than its panes, but not what happens to a small window when the bar moves to the side (R18).

None of the four is confirmed.
