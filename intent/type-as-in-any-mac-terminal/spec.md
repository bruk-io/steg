---
kind: spec
---
# Spec: Option characters and the usual Mac editing keys work in a pane

## Requirements

### R1: A setting chooses whether Option types characters or acts as Alt, and it types characters until changed

The setting is `option-key`, with the values `characters` (the default) and `alt`. It is one choice for both Option keys. It is listed, read, set and unset with `steg setting` and through the same API methods, and lasts until changed or until the server stops (decision-9).

Checked by: a test of each of `setting list`, `show`, `set` and `unset` against a real server, an unknown value refused.

### R2: With Option typing characters, Option with a printable key sends the character the keyboard layout gives

This includes Option with Shift, and Option with Space. No Escape is sent before it. Where the layout gives no character for the combination, nothing is sent.

Checked by: tests of the key mapping, and a live run on a UK layout typing `#` with Option-3 and `£` with Shift-3, and on a US layout typing `£` with Option-3.

### R3: With Option typing characters, a dead key composes

Option-E then E sends `é` once, and nothing is sent for Option-E alone. The same holds for the layout's other Option dead keys.

Checked by: a live run of Option-E E, Option-U U and Option-N N at a prompt. A test that hands the window composed text does not prove that macOS composes it.

### R4: With Option as Alt, Option with a printable key sends Escape and then that key's own character

The character is the one the key gives without Option, upper case for a letter held with Shift. Option with Space sends Escape and a space. No dead key composes.

Checked by: tests of the key mapping for a letter, a letter with Shift, a digit, a punctuation key, Space, and Option-E.

### R5: Ctrl, Shift and Option reach the program together with a named key, whichever way Option is set
- replaces: a-terminal-to-use-every-day.R9

With the arrows, Home, End, Page Up, Page Down and Delete, the combination sends the xterm modifier form, `CSI 1 ; n <letter>` or `CSI <code> ; n ~`, with `n = 1 + shift + 2 x option + 4 x ctrl`. Option alone with Left, Right and Backspace is the exception: it sends `ESC b`, `ESC f` and `ESC DEL`, to move and delete by word. Shift with Tab sends `CSI Z`. These bytes are the same under both values of `option-key`. What Option does with a printable key is R2 to R4, not this requirement.

Checked by: the existing table of named keys and modifiers in `crates/app/src/keys.rs`, run under both values.

### R6: A change of the setting reaches every open window at once

A window opened later, or reconnected, starts with the server's value. No restart of the app or of a pane is needed.

Checked by: a test that sets the value from another client while a window is attached, then types.

### R7: The palette shows the Option key setting and changes it

It is an action, "Settings: Option key…", listed with the other settings, showing the current value on its right, and Return opens a step with the two choices, as "Settings: Theme…" does.

Checked by: window tests of the row and the step, and a still of the palette at ">settings".

### R8: Cmd with Left or Right sends the start-of-line or end-of-line key

On the main screen Cmd-Left sends Ctrl-A and Cmd-Right sends Ctrl-E. On the alternate screen they send what Home and End send, because Ctrl-A changes the file in some editors.

Checked by: tests of the key mapping on both screens, with application cursor keys on and off.

### R9: At a shell prompt, Cmd-Left moves to the start of the line and Cmd-Right to its end

This holds at a prompt of the zsh steg starts, with nothing set up by the person and zsh's emacs bindings, and at a bash prompt with its default bindings. zsh's vi bindings are not covered (C2).

Checked by: a test with a real `/bin/zsh` and one with a real `/bin/bash`, each in a throwaway home, moving from the middle of a typed line and typing a mark.

### R10: At a shell prompt, Cmd-Backspace deletes back to the start of the line and leaves what follows the cursor

This holds at a prompt of the zsh steg starts, with nothing set up by the person, in both its emacs and vi insert bindings, and at a bash prompt with its default bindings.

Checked by: a test with a real `/bin/zsh` in each binding and one with a real `/bin/bash`, with the cursor in the middle of a typed line.

### R11: Cmd-Backspace sends nothing that is known to delete beyond the start of the line or to change a file

It sends Ctrl-X then Delete (bytes `0x18 0x7f`) on the main screen, and nothing on the alternate screen. It does not send Ctrl-U, which in stock zsh deletes the whole line, including what follows the cursor. This is the safest behaviour, required until the owner decides C1.

Checked by: tests of the key mapping on both screens.

### R12: steg's part of zsh binds Ctrl-X Delete only where nothing else has

It binds it to delete back to the start of the line, after the person's own files have run. A binding the person made for those keys is kept, and no other binding changes.

Checked by: a test with a real `/bin/zsh` whose `.zshrc` binds Ctrl-X Delete to something else, and a comparison of every other binding with and without steg's part.

### R13: The app's own Cmd shortcuts keep working, and no other Cmd combination is added

Copy, paste, find, the palette, and the pane, tab and session keys do what they do now, and no program receives them. Only Cmd alone with Left, Right and Backspace newly sends bytes; with Shift, Ctrl or Option also held, they do as before. While the palette or the find field is open, no program receives any of these.

Checked by: the existing tests of the bound keys, and tests of each new Cmd key with each further modifier.

## Design

**The setting.** One more entry in `settings()` in `crates/sdk/src/setting.rs`: `option-key`, a choice of `characters` and `alt`. The kernel's store in `crates/kernel/src/setting.rs` and the server's `setting.*` methods work from that registry, so the CLI and the API need no new word. The app follows it as it follows `appearance`: a new `crates/app/src/option_key.rs` (new) beside `theme_setting.rs`, read in `startup.rs` and updated from `setting.changed` in `window.rs`. `palette.rs` and `actions.rs` gain the action of R7. A value the app does not know counts as `characters`.

**Option.** `key_to_bytes` in `crates/app/src/keys.rs` takes the setting. Under `alt` its step 8 stays, with Space sent as a space (read in the code, today it would send the word `space` after the Escape; not tried). Under `characters`, a printable key held with Option and not Ctrl returns nothing, so `on_key_down` lets the key go on to macOS's input method, which returns the character, or holds a dead key and composes it, through `replace_text_in_range` and `replace_and_mark_text_in_range` in `window.rs`. Returning the keystroke's `key_char` instead would not do: in the pinned GPUI (`gpui_macos/src/events.rs`, `chars_for_modified_key`) a dead key's `key_char` is already the accent on its own, so R3 would fail. Text from the input method is already kept in order with keys while a pane is not ready (`Typed::Committed`). Ctrl with Option is unchanged.

**Cmd with arrows and Backspace.** Rule 1 of `key_to_bytes` today drops every Cmd key. Before it, Cmd alone with Left, Right or Backspace gets the bytes of R8 and R11. The function takes whether the pane is on the alternate screen, which the app's `Model` already holds (`alternate_screen()`). `action_for` runs first in `on_key_down`, so a bound Cmd key never gets this far.

**zsh.** Stock zsh 5.9 has no key that deletes back to the start of the line: Ctrl-U is `kill-whole-line` in its emacs bindings, and Ctrl-X Delete is unbound in both emacs and vi insert (checked with `zsh -f` on macOS). bash binds Ctrl-X Delete to `backward-kill-line` by default (its manual, and `bind -q` on macOS's `/bin/bash`). `crates/server/src/zsh/zshenv` adds a hook that runs once, before the first prompt, binds Ctrl-X Delete to `backward-kill-line` in `emacs` and `viins` where it is `undefined-key`, and removes itself. A shell where steg's part is not added, one reached over ssh, and one started from inside another program do not get the binding.

**Code comments and tests.** The module doc of `keys.rs`, which says Cmd is never sent and cites R9 for Alt, and the test rows that expect Escape before a letter are rewritten for R2 to R5 and R8 to R11. No check is weakened.

**Specs and decisions.** This ends `a-terminal-to-use-every-day.R9`; R5 keeps its named-key behaviour and R1 to R4 replace its "Alt with a printable key sends Escape" clause. No requirement in `docs/spec` is ended or changed. doc-10 R29 (M1) is unaffected: the three Cmd keys gain bytes, and other unbound Cmd keys still send nothing, as today. doc-2 lists no setting names, so it needs no change. No decision record needs changing: decision-9 already covers the setting.

**Design artifact.** Its Settings card (`States.dc.html`, "07 Settings", also in `design/canvas/gen_system.py`) says settings are actions in the palette, each row shows its value on the right, Return opens a follow-up step with the choices, and a change applies at once. R7 follows that. The card draws no Option key row, and the artifact's States, Organisms and Molecules pages say nothing about Option or these editing keys. No new visual value is introduced.

**The kitty keyboard protocol.** `press-shift-return-and-other-exact-keys` is an intent with no spec yet. R2 to R4 hold under it: with `characters` the program is sent the character, not Alt. Whichever is built second keeps the other's outcomes, and keys keep today's bytes for a program that has not asked for the protocol, except those R2, R3, R4 (Space), R8 and R11 change on purpose.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| Option with Left, Right and Backspace still moves and deletes by word, as R9 has it. | R5 |
| Ctrl, Shift and Alt with the arrows, Home, End, Page Up, Page Down and Delete still send what R9 says. | R5 |
| The app's own Cmd shortcuts, including copy, paste and those that move between panes, keep doing what they do, and no program receives them. | R13 |
| Steg works with no configuration. | R1: the default needs nothing set up. R12 needs nothing from the person |
| Nothing is copied from Rex's code, names or art (doc-13 R59 and the licence rule). | Design: written from the public xterm convention, GPUI (Apache-2.0) and the shells' own behaviour; nothing from Rex |
| `press-shift-return-and-other-exact-keys`, proposed separately, encodes keys for programs that ask for the kitty keyboard protocol. The choice made here about Option holds there too: when Option types a character, the program is sent that character, not Alt. Its constraint that keys keep sending today's bytes to a program that has not asked for the protocol does not cover the keys this intent changes on purpose: Option with a character, and Cmd with Left, Right and Backspace. Whichever is built second keeps the other's outcomes. | Design, "The kitty keyboard protocol"; R2 to R4 |

## Open questions from intent

### Q1: Does this belong in M1?
- answer: answered

Yes, M1. This takes the intent's recommendation; the owner has not confirmed it.

### Q2: With no configuration, does Option type characters or act as Alt?
- answer: answered

Option types characters by default, word motion stays on Option with Left, Right and Backspace, and Alt is the choice (R1 to R5). This takes the intent's recommendation; the owner has not confirmed it.

### Q3: Can the left and right Option keys differ?
- answer: answered

No: one choice for both Option keys (R1). This takes the intent's recommendation; the owner has not confirmed it.

### Q4: If the choice is a setting, is it acceptable that it lasts only until the server stops?
- answer: answered

Yes for M1: the setting lasts until the server stops (R1, decision-9), and the default is the one most people need. This takes the intent's recommendation; the owner has not confirmed it.

### Q5: Do the faults show in the running app as the code reads?
- answer: carried

Carried to C3. Nothing was run or tried while writing this spec.

## Areas of concern

### C1: Cmd-Backspace cannot be both safe at every prompt and useful in every program
- owner: Bruk Habtu

Deleting typed text is losing data, so this is the owner's call. Stock zsh has no default key for "delete back to the start of the line", and Ctrl-U, which bash, many programs and coding agents take to mean it, deletes the whole line in zsh, including what follows the cursor. R11 takes the safe side: Ctrl-X Delete on the main screen, which R12 and bash make exact at a shell prompt. The cost: in a program that does not bind those keys, Cmd-Backspace does not do the job and may do something else of that program's own (not tried, Claude Code included); on the alternate screen, including a shell inside tmux, it does nothing, as today; in zsh over ssh it is unbound. The other choice is Ctrl-U everywhere, which works in more programs and needs no change to zsh, and at a zsh prompt with the cursor mid-line deletes the whole line (Ctrl-Y brings it back in the emacs bindings). Proposed: keep R11, try it in the programs the owner uses, and change it only if the owner accepts that loss.

### C2: With zsh's vi bindings, Cmd-Left and Cmd-Right do not move
- owner: Bruk Habtu

zsh takes its vi bindings when `EDITOR` or `VISUAL` names vi, and there Ctrl-A and Ctrl-E insert a control character into the line. The intent asks for movement "at a shell prompt" with no such exception, and R9 does not meet it there. Binding them in steg's part of zsh would change what two keys the person may type do, against the intent of `a-window-to-work-in.R25`. Proposed: accept the gap for M1, or, if the owner uses vi bindings, send what Home and End send and bind those, which are unbound in stock zsh, in steg's part. Until then a person in vi bindings can delete the inserted character; nothing else is lost.

### C3: The faults and the fix have not been tried in the running app
- owner: Bruk Habtu

The intent's Q5 recommends trying both faults on a UK or US layout first. That was not done. The design rests on reading `keys.rs`, `window.rs` and the pinned GPUI, and on what macOS's input method does with a key the app leaves to it. The plan should try Option-3 and Option-E E before building the rest.

### C4: A dead key with no Option may not compose today, and this spec does not fix it
- owner: Bruk Habtu

Read in the code, not tried: on a layout with a plain dead key, such as `^` on a French layout, `on_key_down` sends the accent at once, so it never composes. The intent is about Option only. Proposed: check it, and file it as a fix of its own.

### C5: The default changes what Option does for someone who relies on Alt
- owner: Bruk Habtu

Alt-B, Alt-F, Alt-period and the like in shells and editors stop working until the person chooses `alt`, and the choice is lost when the server stops (decision-9). Word motion on Option with Left, Right and Backspace is unaffected.

### C6: Nothing shows while a dead key is waiting for its letter
- owner: Bruk Habtu

The app draws no preview of composed text (`crates/app/src/ime.rs`), so after Option-E nothing appears until the next key. Proposed: accept it here; drawing composed text is work of its own.
