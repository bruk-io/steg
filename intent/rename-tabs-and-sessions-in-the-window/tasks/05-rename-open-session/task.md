---
kind: task
step: 5
delivers: [R2, R3, R5, R6, R8, R9, R10, R11, R13, R14]
depends: [04-double-click-and-press-elsewhere]
size: 5
---
# Task: Rename the open session, and come back to it

## What to build

Step 5 of the plan (spec R2, R3, R5, R6, R8 to R11, R13, R14).

**Do not start until step 8 of `intent/restore-layout-after-restart/plan.md` (its R17, the app opens the session it showed last) is on `main`.** It is another intent's work, so it cannot be listed under `depends`. Without it, renaming the `steg-app` session leaves the next opening in a new, empty one (spec C5). Check `find_or_make_session` in `crates/app/src/startup.rs` before starting: if it still only looks for the label `steg-app`, stop. Use that step's record of the session shown last and write no second one. The session's lasting key has to hold over a server restart too (the earlier steps of that plan).

It is a 5 because it rests on another intent's record and changes which presses on the bar move or zoom the window, as well as renaming. It is not split: the bar's new place for the name is of no use without the session's field.

- `crates/app/src/actions.rs` gains `Action::RenameSession`, "Session: Rename", after "Session: Set colour…", with no key. If `crates/sdk/src/action.rs` exists on `main`, also add its row `session.rename` with no key.
- `crates/ui/src/organisms/bar.rs` (`open_name`) takes the field in place of the name, `name_width` wide (`crates/app/src/tabs.rs`; `crates/app/src/sessions.rs` measures it). A session called `2` gets a field that narrow (spec C4).
- `crates/app/src/strip.rs` gains a place for the name: a drag from it moves the window, two presses on it ask to rename, and a press on it and one on other empty bar ask for nothing. All other empty bar keeps today's zoom, connecting and disconnected included.
- The field, saving and going away are those of tasks 03 and 04, with `session.set` and `session.unset` through `session_params` (`crates/app/src/window.rs`). `session.changed` leaves an open field's text alone.
- The eight listing scenarios task 03 changed gain one more row. New `crates/app/scenarios/rename-session.toml` and `rename-session-dark.toml` give the stills.

## Done when

- `strip.rs` unit tests cover each pair of places, and window tests with the move and double click recorded cover a drag and a double click on empty bar, the name and each control, attached and not, and a press while the palette is open.
- "Session: Rename" and a double click on the name open the field, and both do nothing with no session open.
- Window tests show for a session what tasks 03 and 04 show for a tab: nothing reaches a pane, Return and a press elsewhere send the identifier, an emptied field unsets, a refusal is not kept, and a session that goes away holds the keyboard.
- A test against one real server sends a set and an unset of a session and reads them back with `session.list`.
- A test against one real server renames `steg-app`, runs the app's startup again with the same record of the session shown last, and finds the same session and no new one, and does so again after a new server starts on the same state folder.
- The pull request carries light and dark stills of a session being renamed.
- `just check` passes and the owner's app is rebuilt, or the pull request says why not.
