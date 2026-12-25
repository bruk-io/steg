---
kind: task
step: 3
delivers: [R3, R5, R7, R8, R9, R10, R11, R13]
depends: [01-tab-changed-event, 02-name-field-and-rules]
size: 8
---
# Task: Rename a tab from the palette

## What to build

Step 3 of the plan (spec R3, R5, R7 to R11, R13, the palette half of R1, the keys of R4 and the Return half of R6). Task 04 adds the double click and saving by a press elsewhere. Read the spec (`intent/rename-tabs-and-sessions-in-the-window/spec.md`) before building. It uses `crates/app/src/rename.rs` and `crates/ui/src/molecules/name_field.rs` from task 02 and `tab.changed` from task 01.

It is an 8 because input reaches the window by several roads (keys, committed text, marked text, paste, a held switch's replay, a disconnect), and one missed road types a name into a program. It is not split: a field that opens without spec R5 and R10 would let a name run in a program. The first commit is this task's own plan, started with `asdlc plan new rename-tabs-and-sessions-in-the-window/03-rename-tab-from-palette`, which talks that risk through.

**State.** It lives on `AppWindow`, not on `Phase` or `Attachment`: R10 holds the keyboard after the connection is lost, when the attachment is gone.

**Opening.** `crates/app/src/actions.rs` gains `Action::RenameTab`, "Tab: Rename", listed after "Tab: Close" with no key; `TABLE` and its test grow by one. If `crates/sdk/src/action.rs` exists on `main` (step 1 of `bind-your-own-keys`), also add its row `tab.rename` with no key. The action does nothing with no session open; else it closes the find field, opens on the current tab and brings it into view (a method on `tabs::Row` in `crates/app/src/tabs.rs`, since a scroll may have taken it away while the pointer is over the bar). `crates/ui/src/molecules/tab.rs` takes the field in the title's place at the same tab width.

**Keys and text.** While the state is not closed, `on_key_down` (`crates/app/src/window.rs`) asks it first, ahead of the palette, the find field, `action_for`, `press_return` and `type_key`, and consumes every key. Cmd-Q stays GPUI's and sends no name. `replace_text_in_range`, `replace_and_mark_text_in_range`, `bounds_for_range`, `Phase::paste` and `type_text_in_overlay` go to the field or nowhere. `crates/app/src/ime.rs` gives out the marked text so the field can draw it. `typing_target` includes the field, so a tab arriving after the first click does not drop a composition. While composing, the first Return or Escape ends the composition only. The key that opens or closes the field is spent, as `SpentKey` does for the palette. A close refused by the server asks nothing while the field is open (`handle_close_reply`, as with the palette). Switching app changes nothing.

**Saving and leaving.** Return sends `tab.set` or `tab.unset` with `tab_target(session, tab)` of the tab the field opened on, and waits: success closes the field; a refusal puts it back to editing with what was typed. Escape closes and sends nothing. Until task 04, the listener in `hear_first` that hears every press closes the field and sends nothing when a press is outside it, and lets the press go on. A press inside the field does nothing yet: it does not close the field, and it counts as a control (`Strip::press_on_control`, `crates/app/src/strip.rs`), so it never moves or zooms the window. Each refusal's reason is kept in the state; drawing it is step 6 of the plan, which is not cut.

**Going away (R10).** After every client event, and on `tab.closed` and `session.closed` as they arrive, the window checks that the connection is up, the session is the one the field opened in and still open, and the tab is still in it. If not, the field closes, nothing is sent and the keyboard is held until Return, Escape (spent) or any mouse press.

**Tests and scenarios.** Window tests go in `crates/app/src/window/attachment_tests/rename.rs` (new), declared beside `palette`. The test against one real server goes in `crates/app/src/startup.rs`. The new palette row changes the row counts and lists in `palette-actions`, `palette-actions-listed`, `palette-help`, `session-colour`, `session-colour-dark`, `session-end`, `session-wash` and `session-wash-dark` under `crates/app/scenarios/`; run those again and post no stills of them. New `rename-tab.toml` and `rename-tab-dark.toml` open the field through the palette. Rebase on `main` first: many other plans change `window.rs`.

## Done when

- This task's own plan is the first commit and talks through the missed input road.
- "Tab: Rename" opens the field on the current tab, brings a scrolled-away tab into view, and does nothing with no session open.
- Window tests with a silent server show that a key, committed text, a composition, Cmd-V, Cmd-W and Cmd-D, with the field open and after Return, and Return and Escape held, write no byte to any pane.
- Window tests show Return sends the identifier the field opened on, an unchanged field sends nothing, Escape sends nothing, an emptied field unsets, and a name holding `.` stays in its field.
- Window tests show that when another client closes the tab or ends the session, or the connection drops, nothing is written or sent, and Return, Escape or a press releases the keyboard.
- A test against one real server sends what `rename.rs` decides for a set and an unset of a tab and reads them back with `tab.list`.
- The pull request carries light and dark stills of a tab being renamed, compared with the card, and a window test holds the tab's width while a long name is typed.
- The pull request says whether a person composed with a Japanese or Pinyin input method and switched apps and back.
- `just check` passes and the owner's app is rebuilt, or the pull request says why not.
