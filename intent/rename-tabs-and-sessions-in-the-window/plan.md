---
kind: plan
---
# Plan: A person can rename a tab or a session in the window

## Files that change

- crates/sdk/src/tree_event.rs
- crates/sdk/src/description/methods/event.rs
- crates/sdk/src/description/methods/tests.rs
- crates/server/src/runtime/arrangement.rs
- crates/server/tests/events.rs
- crates/app/src/window.rs
- crates/app/src/window/renaming.rs (new)
- crates/app/src/caption.rs
- crates/app/src/lib.rs
- crates/app/src/rename.rs (new)
- crates/app/src/actions.rs
- crates/app/src/palette.rs
- crates/app/src/tabs.rs
- crates/app/src/sessions.rs
- crates/app/src/strip.rs
- crates/app/src/startup.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/strip.rs
- crates/app/src/window/attachment_tests/rename.rs (new)
- crates/ui/src/molecules/name_field.rs (new)
- crates/ui/src/molecules/mod.rs
- crates/ui/src/molecules/tab.rs
- crates/ui/src/organisms/bar.rs
- crates/ui/gallery/main.rs
- crates/app/scenarios/rename-tab.toml (new)
- crates/app/scenarios/rename-tab-dark.toml (new)
- crates/app/scenarios/rename-session.toml (new)
- crates/app/scenarios/rename-session-dark.toml (new)
- crates/app/scenarios/palette-actions.toml
- crates/app/scenarios/palette-actions-listed.toml
- crates/app/scenarios/palette-help.toml
- crates/app/scenarios/session-colour.toml
- crates/app/scenarios/session-colour-dark.toml
- crates/app/scenarios/session-end.toml
- crates/app/scenarios/session-wash.toml
- crates/app/scenarios/session-wash-dark.toml
- crates/app/scenarios/move-border-from-palette.toml
- crates/app/scenarios/palette-parity.toml

## Order of work

Steps 1 to 4 need nothing that is not on `main`. Steps 5 and 6 each wait on something else and can be built in either order. No decision record changes.

**What this intent owns.** `tab.changed`; the rules of an edited name (`crates/app/src/rename.rs`); the field (`crates/ui/src/molecules/name_field.rs`). `float-a-pane-above-the-splits` also changes `runtime/arrangement.rs` and leaves `tab.changed` here. `bring-work-in-front-of-the-person` leaves it out too. `put-the-bar-on-the-side.R20` draws this field in the side bar: whichever is built second uses these two files and adds no second copy. If `bind-your-own-keys` step 1 is on `main` first, the step that adds an action here also adds its row, `tab.rename` or `session.rename` with no key, to `crates/sdk/src/action.rs`.

### Step 1: A tab renamed elsewhere shows at once
- delivers: R12, R13

`TreeEvent` gains `TabChanged { id, label, position }` as `tab.changed` (`tree_event.rs`), and `events()` in `description/methods/event.rs` gains its record. The counts of 17 events in `tree_event.rs` and `description/methods/tests.rs` become 18.

In `runtime/arrangement.rs`, `TabArrangement` gains the label and `SessionArrangement`'s tab order gives the position, counted as `tab list` counts it. `emit_changes` sends `tab.changed` to the tab's session when the label differs, and, only when a session has the same set of tab ids before and after, for each tab whose place differs. So a tab made or closed, `pane.move` closing one included, sends nothing more. A new tab never gets one. Check that `tab.set`, `tab.unset` and `tab.move` all pass through a path that calls `emit_changes` (`runtime/mod.rs`, the general arm, does today).

In the app, `window.rs` adds the variant to `qualifies_for_reconciliation` (`may_follow_tab(attachment, id)`, so the tabs are read again) and to `note_rerun`'s match, and `caption::apply` to its arm that changes nothing. `session.changed` already does this for a session.

To try: with the app open, `steg tab set --label build` and `steg tab unset --label` change the bar straight away, and `steg event watch --for tab.changed` prints each.

### Step 2: The field and the rules for what is typed in it

Groundwork for Steps 3 to 5. Nothing in the window changes.

`crates/app/src/rename.rs`, decided with no window and declared in `lib.rs`:

- What the field holds, its caret and its selection, with the old name selected at first: Left, Right, Backspace, Forward Delete, Cmd-A, Cmd-C, Cmd-X, Cmd-V (first line only), a press that places the caret, and an input method's marked text at the caret. No control character gets in, whether it is typed, pasted or in the name the field opens with. GPUI's `examples/input.rs` is the model (decision-11); `find.rs` and `palette.rs` only edit at the end and are not reused.
- What a save sends (R6, R8), from the text the field opened with, the text now and the thing's label now: nothing when the text is as opened; `unset` with `label: true` when it is empty or only spaces and there is a label, nothing when there is none; else `set` with the text, spaces at both ends left off. The control characters removed on opening do not count as a change.
- The state: closed; editing a tab or a session by identifier; sent after Return and waiting; keyboard held (R10), with the key whose repeats are spent.

`crates/ui/src/molecules/name_field.rs`, given the text, caret, selection, marked range, width and session colour, draws R3: 22px high, 6px at each side, 6px corners, `surface.ground`, text colour at weight 600, caret and selection tint in the session's colour, a long name scrolled to keep the caret in view. Read card "Renaming a tab or a session" (`project/States.dc.html`) again before drawing and use its named tokens. Add it to `molecules/mod.rs` and to `ui/gallery/main.rs`, where a person can look at it.

### Step 3: Rename a tab from the palette
- delivers: R3, R5, R7, R8, R9, R10, R11, R13

With Step 4 this is the whole of renaming a tab. It also delivers the palette half of R1, the keys of R4 and the Return half of R6. It is one step because a field that opens without R5 and R10 would let a name run in a program.

**Where the state lives.** On `AppWindow`, not on `Phase` or `Attachment`: R10 holds the keyboard after the connection is lost, when the attachment is gone.

**Opening.** `actions.rs` gains `Action::RenameTab`, "Tab: Rename", listed after "Tab: Close" with no key; `TABLE` and its test grow by one. It does nothing with no session open; else it closes the find field, opens on the current tab and brings it into view (a method on `tabs::Row`, since a scroll may have taken it away while the pointer is over the bar). `molecules/tab.rs` takes the field in the title's place at the same tab width.

**Keys and text.** While the state is not closed, `on_key_down` asks it first, ahead of the palette, the find field, `action_for`, `press_return` and `type_key`, and consumes every key. Cmd-Q stays GPUI's and sends no name. `replace_text_in_range`, `replace_and_mark_text_in_range`, `bounds_for_range`, `Phase::paste` and `type_text_in_overlay` go to the field or nowhere. `ime.rs` gives out the marked text so the field can draw it. `typing_target` includes the field, so a tab arriving after the first click does not drop a composition. While composing, the first Return or Escape ends the composition only. The key that opens or closes the field is spent, as `SpentKey` does for the palette. A close refused by the server asks nothing while the field is open (`handle_close_reply`, as with the palette). Switching app changes nothing.

**As built in the first part.** The window's side of the field is in `window/renaming.rs`, so as not to grow `window.rs`. `ime.rs` is unchanged: `rename.rs`'s field already holds the marked text. `Phase::paste` and `type_text_in_overlay` are unchanged too: the state is on `AppWindow`, which asks it before calling either. The action also does nothing while another tab or session is on its way, as the tab shown is then not the one meant.

**Saving and leaving.** Return sends `tab.set` or `tab.unset` with `tab_target(session, tab)` of the tab the field opened on, and waits: success closes the field; a refusal puts it back to editing with what was typed. Escape closes and sends nothing. Until Step 4, the listener in `hear_first` that hears every press closes the field and sends nothing when a press is outside it, and lets the press go on, so no press leaves a field open behind what was pressed. A press inside the field does nothing yet: it does not close the field, and it counts as a control (`Strip::press_on_control`), so it never moves or zooms the window. Each refusal's reason is kept in the state for Step 6.

**Going away (R10).** After every client event, and on `tab.closed` and `session.closed` as they arrive, the window checks that the connection is up, the session is the one the field opened in and still open, and the tab is still in it. If not, the field closes, nothing is sent and the keyboard is held until Return, Escape (spent) or any mouse press.

Window tests go in `attachment_tests/rename.rs`, declared beside `palette`. The new palette row changes the row counts and lists in the eight existing palette and session scenarios under Files that change; run them again, and post no stills of those. `rename-tab.toml` and its dark copy open the field through the palette, which needs no change to the capture tool, and the pull request carries their stills. `just check`, then rebuild the owner's app; the server has to be restarted for `tab.changed` if it predates Step 1.

### Step 4: Double click a tab's name, and a press elsewhere saves
- delivers: R1, R4, R6

`molecules/tab.rs` reports a press on its title, apart from its close button. A second press (`click_count == 2`) after a first on the same tab's title opens the field, on mouse down, so no key between press and release reaches the pane. R56 of `a-window-to-work-in` still moves a cut-off tab into view on the first click; if the second press then lands on something else, nothing opens, as R1 says. A press inside the field places the caret.

A press outside the field now saves, as Return does, instead of sending nothing: the field closes at once and the press goes on. A refusal then leaves the old name, and its reason is kept for Step 6.

Add the window tests of the double click, the cut-off tab, the press inside and the press elsewhere to `attachment_tests/rename.rs`. `just check`, then rebuild the owner's app.

**As built.** The first click asks the server for the tab, which need not be shown by the second press, so a double click opens the field on the tab pressed even while that is on its way, and does not move the row itself. `strip.rs` remembers which tab's name the last press was on. A name sent by a press elsewhere is waited for in `rename::Left`, which keeps the reason for a refusal.

### Step 5: Rename the open session, and come back to it
- delivers: R2, R3, R5, R6, R8, R9, R10, R11, R13, R14

Waits on C5: step 8 of `restore-layout-after-restart`'s plan (R17, pull request 479), which owns the record of the session shown last and the session's lasting key. That plan takes over `a-window-to-work-in` plan step 45 and says no task is to be cut for it, so this waits on nothing else, and it writes no second record. The key has to hold over a server restart too (the steps of that plan before its step 8). Check `find_or_make_session` in `startup.rs` on `main` before starting.

`actions.rs` gains `Action::RenameSession`, "Session: Rename", after "Session: Set colour…". `organisms/bar.rs` `open_name` takes the field in place of the name, `name_width` wide (`tabs.rs`; `sessions.rs` measures it), so a session called `2` gets a field that narrow, as C4 says for now. `strip.rs` gains a place for the name: a drag from it moves the window, two presses on it ask to rename, and a press on it and one on other empty bar ask for nothing. Every other empty bar keeps today's zoom, connecting and disconnected included. The field, saving and going away are Steps 3 and 4's, with `session.set` and `session.unset` through `session_params`, and `session.changed` leaving an open field's text alone. The listing scenarios of Step 3 gain one more row. `rename-session.toml` and its dark copy give the stills.

Then `just check` and rebuild the owner's app.

**As built.** The name's place stays `name_width` wide, and the field in it is 12px narrower, 6px in from each end (`bar::name_field_width`): a field `name_width` wide with 6px at each side of the text would have moved the text, which R3 keeps where it was. The caret after the last character is now drawn in the field's right padding (`name_field.rs`), or a name that just fits would be moved by the caret's width.

### Step 6: The window says why a name was refused
- delivers: R9

Waits on C3. Neither the card nor the prototype draws a refused name. Once the design artifact draws it, read it, and draw the reason kept since Step 3 where and how it says, after Return and after a press elsewhere, for tabs and for sessions if Step 5 is in. The files are `window.rs`, `name_field.rs` or the molecule the design names, and the two tab scenarios. Until then a refused name stays in its field after Return, and after a press elsewhere goes back to the old name, with no reason shown, so R9 is not met.

## Risks

- **Step 3 is the riskiest.** Input reaches the window by several roads (keys, committed text, marked text, paste, a held switch's replay, a disconnect). One missed road types a name into a program. The test for R5 goes through each.
- **C2.** A held keyboard shows nothing; a person may think the window has stuck.
- **C3.** Until Step 6 a refusal such as `main.rs` is silent.
- **C4.** A short session name gives a very narrow field.
- **C5.** Building Step 5 early loses sight of the `steg-app` session's running programs.
- **C6.** The window adds no control character to a name, but names set through the API can hold them. Not changed here.
- **C1.** Every choice in the spec is unconfirmed; a changed answer changes `rename.rs` first.
- A double click on a tab cut off at the edge of the row may open nothing, since the row moves under the pointer between the presses.
- A new app with an older server gets no `tab.changed`, so a tab renamed in the window shows its new name only at the next re-read. Restart the server after Step 1.
- `window.rs` is shared with most other open plans; rebase before each step.

## Proof

- **R1**: `attachment_tests/rename.rs`: a double click on a shown and an unshown tab and on a cut-off one; on a close button and across two tabs, nothing; the palette row, after scrolling the current tab away, and with no session open.
- **R2**: `strip.rs` unit tests of each pair of places; `rename.rs` window tests with the move and double click recorded, of a drag and a double click on empty bar, the name and each control, attached and not, and of the open palette.
- **R3**: stills from `rename-tab.toml`, `rename-session.toml` and their dark copies, compared with the card by a person; a window test that the tab's width holds while a long name is typed.
- **R4**: unit tests in `rename.rs`, control characters in a title and in a paste included.
- **R5**: window tests, the server silent, of a key, committed text, a composition, Cmd-V, Cmd-W and Cmd-D, with the field open and after Return, and of Return and Escape held: no byte reaches any pane. A person composes with a Japanese or Pinyin input method and switches apps and back.
- **R6**: window tests of Return and of a press on a pane, another tab and empty bar, each asserting the identifier sent; an unchanged field sends nothing, labelled or not.
- **R7**: a window test of Escape.
- **R8**: unit tests in `rename.rs` and a window test: emptied and all spaces, with and without a label.
- **R9**: window tests with a name holding `.`, by Return and by a press elsewhere. After Step 6, a test that the server's words are drawn, and a still.
- **R10**: window tests: another client closes the tab, ends the session, and the connection drops, each with the field open; type and press Return; nothing is written to any pane and nothing sent. Then Return, Escape and a press each release it.
- **R11**: in `startup.rs` against one real server, send what `rename.rs` decides for a set and an unset of a tab (Step 3) and a session (Step 5), and read them back with `tab.list` and `session.list`. A person runs `steg tab list` and `steg session list` after renaming.
- **R12**: `server/tests/events.rs`: a set, an unset, a `tab.move` (one event for each tab moved), a set of the same label (none), and a tab closed (none). `steg event watch` by hand.
- **R13**: window tests that deliver `tab.changed` and `session.changed` with a field open and closed; the person's check in Step 1.
- **R14**: in `startup.rs` against one real server: rename `steg-app`, run the startup again with the same last-session record, and find the same session and no new one; then stop the server, start a new one on the same state folder, run the startup again and find it still.
