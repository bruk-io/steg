---
kind: spec
---
# Spec: A person can bind any action to a key of their own

An agent drafted this spec for an intent an agent drafted. Where an answer below takes the drafter's recommendation, the owner has not confirmed it.

## Requirements

### R1: The config file sets the keys of any action, by the action's name

For each action it names, the config gives a list of keys that replaces the keys that action ships with. An empty list leaves the action with none. An action it does not name keeps its shipped keys. With no config file, every action has the keys it has on `main` today.

Checked by: a test of the keys in force with no file, with one action given one key, two keys and none.

### R2: Every action of the window, opening the palette and quitting included, can be bound

That is: each entry of the table in `crates/app/src/actions.rs`, the nine that pick a tab by number and the four with no shipped key among them; opening the palette at its panes, at its actions and at its settings; and quitting the app. An action added to the app later is in the same list, or a test fails.

Checked by: a test that binds each name to a key and sees that action run; a test that fails when the app has an action with no name.

### R3: Pressing a key as the config writes it does the action bound to it

A key is written as modifiers and a key name joined by "-": `cmd`, `ctrl`, `alt`, `shift`, then a letter, a digit, a punctuation mark, an arrow (`left`, `right`, `up`, `down`), `enter`, `tab`, `escape`, `space`, `backspace`, `delete`, `home`, `end`, `pageup`, `pagedown` or `f1` to `f20`. A punctuation mark or digit with `shift` is written as the key pressed (`cmd-shift-[`), not as the character it types. A key matches only with exactly the modifiers written.

Checked by: a unit test of reading each form; app tests of `cmd-shift-[`, `cmd-shift-1`, `ctrl-alt-left` and `f5`; and a person on a real Mac with a US keyboard, because a test keystroke does not show what macOS sends.

### R4: A binding cannot take ordinary typing, and only a Cmd key can close or end something

A key bound by the config holds `cmd` or `ctrl`, or is a function key. A key for "Pane: Close", "Tab: Close" or "Session: End" holds `cmd`. A binding that breaks either rule is an error of the config (R8). This is the safest rule until the owner answers C1.

Checked by: a test that `a`, `shift-a`, `enter`, `alt-b` and `tab` are refused for any action, `ctrl-w` and `f10` for each of the three that close or end, and `ctrl-k` and `f5` accepted for another.

### R5: A bound key is taken from the program, and every other key reaches it as before

A key in force never reaches a program, whether or not its action has anything to do. A key not in force sends a program the bytes steg sends for that key when no action is bound to it, which `type-as-in-any-mac-terminal` (pull request #433) and `press-shift-return-and-other-exact-keys` (pull request #436) define, a shipped key the config removed included.

Checked by: app tests that a pane's program receives nothing for a bound `ctrl-k`, receives `0x0b` for it unbound, and receives nothing for Cmd-D once it is removed.

### R6: Two bindings of the person's on one key are a clash, and an error

Two actions the config names that list the same key are reported with the key and both actions. Modifiers written in another order are the same key.

Checked by: a test of the report for two actions on one key, and for `shift-cmd-d` against `cmd-shift-d`.

### R7: The person's key wins over a shipped one, and the check says what lost it

When the config gives one action a key another action ships with, and does not name that other action, the key does the person's action only. The config loads, and the check says which action no longer has that key.

Checked by: a test that `cmd-d` given to "Tab: New" opens a tab, splits nothing, and is reported.

### R8: A binding that names no action, or that cannot be read or bound, is an error

The report says which action or key, and why: no action of that name (with the nearest names), a key that is not of R3's form, or R4's rule. All the errors of the bindings are reported at once.

Checked by: a test of each report, and of three errors reported together.

### R9: A config with a binding error changes no key

The check that R48 asks for reports the errors of R6 and R8. A load or reload that finds one leaves the keys of the previous config in force, and at a server's first load leaves the shipped keys (see C2).

Checked by: a server test of a good load then a bad reload, and of a bad first load.

### R10: The palette says that the config's bindings were not loaded, and why

The report is `keep-settings-in-a-python-config.R23`'s (pull request #439), which that spec owns: while ">settings" is listed, the "Settings: Open the config file" row says the file has an error, with the first binding error (R8) shown with it, and Return opens the file. A binding error that names no line is shown without a line number. A window open when the load fails and one opened afterwards both show it, until a load succeeds. Nothing else in the window reports it (C2).

Checked by: window tests of both.

### R11: A reload changes the keys of open windows, with no restart

After a good load every open window uses the new keys for its next key press. No session ends and no program is restarted.

Checked by: an app test against a server that reloads while a window is open.

### R12: Wherever steg shows an action's key, it shows the key in force

The palette's rows, the palette's list of what it can do, the tooltips, the empty window's "New session" button, the lines under an ended program and the app's menu show the first key the action has in force, in the design's symbols and order (`project/Atoms.dc.html`, card 04: "control, option, shift, command"). An action with none shows none, and the words that offered it are left out: a removed "Pane: Close" leaves no "close" under an ended program. An action with no key is still listed in the palette and keeps its button.

Checked by: tests of each place with the key changed and removed.

### R13: The keys that open the palette and paste follow their bindings while the palette or find is open

The palette's three opening keys, pressed in an open palette, start it afresh as they do today, and the key in force for "Pane: Paste" pastes into the palette and the find field. Return, Escape, Backspace and the arrows inside the palette, the find field, a question and an ended pane are keys of those, not actions, and stay as they are.

Checked by: window tests with each of the four rebound.

### R14: No key does the wrong thing while the window does not yet know the person's keys

A window does no action and sends no key to a program until it has the server's keys, except to quit. A window that loses the server keeps the keys it last had. A removed shipped key never acts in the gap.

Checked by: a window test with the keys' answer held back and Cmd-W removed; a test of a lost connection.

### R15: Quitting keeps working with no window open, under whatever key is bound

A key given to quitting quits with a window open or none, and the menu shows it. With its keys removed, the menu's "Quit steg" still quits.

Checked by: app tests of each with no window open.

### R16: A key press never waits on Python or on the server to learn what it is bound to

The app holds the keys in force and looks a press up in them.

Checked by: a test that a bound key acts while the server answers nothing further.

### R17: Any client can list every action with its title and the keys in force, and none can set one

The API has a method that returns them, and `steg action list` prints it, `--json` included. It works with no window open. Keys come from the shipped list and the config alone.

Checked by: a CLI test of the list before and after a reload.

### R18: doc-10 and doc-1 put R28 in the release after M1

doc-10 marks R28 "(M2)", and doc-1 section 6 lists it under M2 and not M1. R29 stays in M1. This takes Q1's recommendation, which the owner has not confirmed.

Checked by: reading both.

## Design

**What this ends or changes.** It ends no requirement of an earlier intent spec. `a-window-to-work-in` names keys in R20, R30, R32, R34, R36, R41, R53, R61 and elsewhere, and its Q2 chose Cmd-held defaults: from here those are the keys steg ships with, true with no config, and a person's own may differ, Ctrl ones included. R53's and R50's words are shown with the key in force (R12). In `docs/spec`, it builds doc-10 R28 and doc-12 R40's key bindings, and changes R28's release (R18). No decision record needs changing: decision-9's file is the only source of bindings, bindings are not settings and the palette overrides none, and decision-10 stands with C4 carried.

**Today.** `crates/app/src/actions.rs` holds one table of 29 entries, each with at most one key. `palette.rs` holds the opening keys (`opened_by`), Cmd-V inside the palette and the two key strings it shows. `application.rs` binds Cmd-Q. `empty.rs` and `ended.rs` write "⌘N" and "⌘W" into their words.

**The list of actions, in the sdk.** `crates/sdk/src/action.rs` (new), beside the settings' registry in `setting.rs`: each action's name, title and shipped keys, with the reading of a written key (R3) and the merging and errors of R4 and R6 to R8 as pure functions. The server, the CLI and the app then read one list (doc-16 R105), and a check can name an unknown action with no app open. Names follow the titles: `pane.split-right`, `pane.split-down`, `pane.close`, `pane.go-left`, `pane.go-right`, `pane.go-up`, `pane.go-down`, `pane.copy`, `pane.paste`, `pane.find`, `tab.new`, `tab.close`, `tab.previous`, `tab.next`, `tab.show-1` to `tab.show-9`, `session.new`, `session.previous`, `session.next`, `session.set-colour`, `session.end`, `settings.theme`, `palette.go-to`, `palette.actions`, `palette.settings`, `app.quit`.

**The config.** One field more in the object `keep-settings-in-a-python-config` defines: a mapping from an action's name to a list of keys, such as `{"tab.close": ["cmd-shift-w"], "pane.close": []}`. Keyed by action and not by key, because Python drops a repeated dictionary key without a word, which would hide the clash R6 reports. How the file is written and evaluated is that intent's (C5).

**Server.** The process that evaluates the config hands the mapping over as data. The server validates it with the sdk's functions, holds the keys in force, answers `action.list` (`crates/sdk/src/description/methods/`, `crates/server/src/dispatch/action.rs` (new)) and sends `action.changed` when a load changes them. This spec owns `action.list` and `action.changed`; `extend-steg-with-a-python-program` (pull request #447) adds its actions to them.

**App.** `actions.rs` keeps what each name does; its keys come from the server's answer instead of the table, read with the first reads of a connection (`client.rs`, `startup.rs`). `action_for` and `shortcut_of` look them up, and `palette.rs`, `tooltip.rs`, `find.rs`, `empty.rs`, `ended.rs` and `window.rs` ask them instead of holding a key. For quitting, `application.rs` rebinds with GPUI's `clear_key_bindings` and `bind_keys` and sets the menu again. An older server with no `action.list` leaves the shipped keys; a name the app does not know is ignored. `steg-ui` draws the key text it is given.

Not checked: what macOS and GPUI report for a shifted digit or punctuation mark, or on another keyboard layout (C7).

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| A key that is not bound reaches the terminal unchanged (doc-10 R29). | R5 |
| Steg is fully usable with no config file, with the keys it ships with (doc-10 R22, R28). | R1 |
| The Python config is the only file a person's settings are kept in, and steg never writes to it (decision-9). | R17: the shipped list and the config are the only sources, and nothing writes either |
| A config with errors leaves the previous one in force (doc-12 R48). | R9 |
| Quitting the app still works with no window open. | R15 |

## Open questions from intent

### Q1: Which release is R28 in?
- answer: answered

The intent's recommendation is taken: M2, with doc-1 and doc-10 changed (R18). The owner has not confirmed it, and if he does not, M1 is not finished without this intent (C8).

### Q2: What does "any action" cover?
- answer: answered

The intent's recommendation is taken, not confirmed by the owner: opening the palette and quitting can be bound, and an action added later can be bound like any other (R2). No resize action is added here.

### Q3: Where is a clash or an unknown action reported?
- answer: answered

The intent's recommendation is taken, not confirmed by the owner: by the check R48 asks for (R9), and in the palette's settings after a failed load (R10).

### Q4: Are the bindings a plugin registers part of this?
- answer: answered

The intent's recommendation is taken, not confirmed by the owner: no. The config binds by name, and this spec's names are the built-in actions only. What a config naming a plugin's action means while that plugin is not running, which R8 would call an error, belongs to `extend-steg-with-a-python-program` and must change R8 there.

## Areas of concern

### C1: A binding can take a key a program needs, or close something from an everyday key
- owner: Bruk Habtu

The intent says a key of their own for any action, and doc-10 R29 protects only unbound keys. A plain letter or Return bound to an action could no longer be typed, and closing an idle pane asks nothing and loses its history. R4 is the safest rule meanwhile. It refuses some keys a person may want, such as `alt-h`, and still lets `ctrl-c` be taken for an action that closes nothing. Proposed: keep R4, and widen it only when asked.

### C2: A broken config after a server restart brings shipped keys back, and says so only in the settings
- owner: Bruk Habtu

R48 keeps "the previous one", and a server that has just started has none, so a key the person removed or moved, Cmd-W among them, acts again. Keeping the last good keys would need steg to save a second file, which decision-9 forbids. The person sees that the file was not loaded only on opening the settings (R10). Closing something running still asks (`a-window-to-work-in` R37); an idle pane closes without asking. If a report that is always in view is wanted, it is added to `keep-settings-in-a-python-config` (pull request #439), which owns the report.

### C3: A program in a pane can change what the person's keys do
- owner: Bruk Habtu

An agent or script runs as the person, so it can edit the config and reload it. This is not new access, since the config is itself code, but a key could come to do something else with nothing said. Meanwhile no API request sets a key (R17) and R4 limits what a key can be made to do, though "Pane: Paste" can still be moved to another Cmd or Ctrl key. Whether a change of keys should be announced is for the owner.

### C4: The design draws no report of a bad binding
- owner: Bruk Habtu

The artifact (decision-10, version 1798168242-fe7a) was searched on 2026-12-25 in `project/App.dc.html`, `Atoms`, `Molecules`, `Organisms`, `States` and `Storyboards`: none draws a report of a config error, and the file mocked in `App.dc.html` sets no keys. R10 adds nothing to what `keep-settings-in-a-python-config.R23` shows on the palette's drawn row, and that spec carries the same silence.

### C5: The config this adds to has no accepted spec
- owner: Bruk Habtu

That intent is on `main`; its spec is not. The form of the config object (R40's dataclass, or the design's `steg.theme` assignments), `config check`, `config reload` and how an error is kept are its to decide. This spec should be accepted after it, and its plan must not start before that one is built.

### C6: `steg action list` is also part of another intent
- owner: Bruk Habtu

`extend-steg-with-a-python-program` adds `action list` and `action run` for plugin actions (doc-2). R17 needs the list so a person can learn the names to bind. This spec owns `action.list` and `action.changed`, and that one adds its actions to them.

### C7: A written key may not be the key macOS reports
- owner: Bruk Habtu

With Shift, macOS reports punctuation as the shifted character, which `actions.rs` already works around for `{` and `}`, and other layouts differ. A key macOS keeps for itself never reaches the app and is not detected. Proposed: promise a US layout first, and say so in the reference page.

### C8: The release of R28 is not confirmed
- owner: Bruk Habtu

R18 moves a requirement out of M1 on the drafter's and an audit's recommendation, the audit not being in this repository. If it is not confirmed, R18 is dropped and M1 waits for this intent and for the Python config, which doc-1 puts in M2.
