---
kind: task
step: 3
delivers: [R2, R3, R5, R14, R16]
depends: [02-action-list-command]
size: 5
---
# Task: The window looks every key up in the server's list

## What to build

Plan step 3. It is a 5 because every key in the window goes through it: a fault leaves a dead keyboard or closes a pane from the wrong key. It is not split, because the keys can only leave the table when the lookup, the startup read and every caller that replaces them arrive together.

- `crates/app/src/actions.rs` keeps each entry's action and palette title and loses its keys. `Action` gains the three palette openings and Quit; a `match` with no wildcard gives each its name from the sdk's list. A `Keys` value, made from `action.list`'s records, answers `action_for` and `shortcut_of`, and ignores a name or key it does not know.
- Matching what macOS sends: a chord with `shift` and a punctuation mark or digit matches the US shifted character with no shift, as the table's `{` and `}` do now. This US table is a pure function in `actions.rs`.
- `window.new` comes from `open-more-than-one-window`, which by the build order is on `main` first. A press of its key is handled only by the app's GPUI binding (`NewWindow` in `application.rs`), which also works with no window open and ignores a held key. `on_key_down` never runs it for a key press (if the press gets there it is taken and does nothing), so one press opens one window. The palette row still runs it.
- `startup.rs` reads `action.list` with the other first reads and carries it in `Attached`. A server that refuses the method (an older one) gives the sdk's shipped list.
- `window.rs` holds `Option<Keys>` on the window, not on `Phase`, so a lost connection keeps them (R14). With none, `on_key_down` takes the press and does nothing; Cmd-Q is GPUI's and still quits. `on_key_down`, `find::meaning`, `palette::opened_by` and `palette::meaning` are given the keys. A bound key is consumed whether or not its action has anything to do, as now; every other key goes on to `press_return` and `type_key` unchanged (R5). The lookup is local (R16).

With no config a person sees no change: every key must act as before. The test servers in `window.rs` and `startup.rs` must answer the new read. The tests that pin today's keys (`actions.rs`, `palette.rs`, `find.rs`, `tooltip.rs`, `ended.rs`) keep their expectations and change only how the keys are supplied. Quit's binding and the menu are task 05; the words that draw keys beyond `shortcut_of` are task 04.

Requirements named here are in `intent/bind-your-own-keys/spec.md`; this is from `plan.md` in the same folder. The plan says nothing in this intent starts before `keep-settings-in-a-python-config` is built (spec C5); steps 1 to 4 read nothing of it and start earlier only if the owner says so.

## Done when

- A test shows every name in the sdk's list maps to an `Action` and back, and the two sets are equal; a `window.rs` test binds each name to a key and sees its action.
- `window.rs` tests press `cmd-shift-[`, `cmd-shift-1`, `ctrl-alt-left` and `f5` as macOS sends them.
- A `window.rs` test shows the program receives nothing for a bound `ctrl-k`, `0x0b` for it unbound, and nothing for a removed Cmd-D.
- With the `action.list` answer held back and Cmd-W removed, nothing closes and nothing is typed; after a disconnect the keys still hold.
- A bound key acts while the test server answers nothing more.
- With the shipped keys every existing key test passes with the same expectations.
- `just check` passes.
