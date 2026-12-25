---
kind: task
step: 4
delivers: [R12, R13, R15]
depends: [03-window-looks-keys-up]
size: 3
---
# Task: Every key shown, and the palette's own keys, follow the keys in force

## What to build

The part of plan step 4 that draws keys and reads the palette's own keys (R12 and R13). Quit's binding and the menu (R15, and the menu's part of R12) are task 05. The step is split in two along that line because they share nothing but the `Keys` value from task 03.

- `crates/app/src/actions.rs` draws a chord in the order and symbols of `project/Atoms.dc.html` card 04 of the design artifact (decision-10; read it first), `↵` for Return and `esc` for Escape as that card's stories show, and the arrows as now. `home`, `end`, `pageup` and `pagedown` are shown as `↖`, `↘`, `⇞` and `⇟`: `move-through-scrollback-from-the-keyboard` owns those four (its R13, and step 2 of its plan adds them to `Entry::shortcut`). Keep them if that step is on `main`, and add them here if not. The card is silent on `tab`, `space`, `backspace`, `delete` and the function keys: show each as its written name in capitals, and invent no symbol.
- `tooltip.rs` (`Button::text`), `palette.rs` (action rows and the `MODES` rows, replacing `KEYS`), `empty.rs` ("New session" and "... to go to anything") and `ended.rs` (`Offer::words` becomes a function of the close key) take the first key in force. With none, the words that offered it are left out; rows and buttons stay.
- R13: in an open palette and find field, the three openings and `pane.paste` are read from `Keys` in place of the literal `cmd-p`, `cmd-shift-p`, `cmd-,` and `cmd-v`. Return, Escape, Backspace and the arrows are unchanged.

A UI change: the pull request carries an image.

Requirements named here are in `intent/bind-your-own-keys/spec.md`; this is from `plan.md` in the same folder. The plan says nothing in this intent starts before `keep-settings-in-a-python-config` is built (spec C5); steps 1 to 4 read nothing of it and start earlier only if the owner says so.

## Done when

- Tests in `tooltip.rs`, `palette.rs`, `empty.rs` and `ended.rs` show each place with the key changed and with it removed.
- Window tests in the open palette and find field pass with each of the three openings and Paste rebound.
- No literal shortcut string or literal palette or paste key is left in `palette.rs`, `find.rs`, `empty.rs` or `ended.rs`.
- With the shipped keys, what is drawn is unchanged.
- The pull request carries an image of the palette's rows.
- `just check` passes.
