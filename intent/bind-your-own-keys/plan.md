---
kind: plan
---
# Plan: A person can bind any action to a key of their own

## Files that change

- python/steg/config.py
- python/steg/load.py
- crates/sdk/src/action.rs (new)
- crates/sdk/src/lib.rs
- crates/sdk/src/record.rs
- crates/sdk/src/tree_event.rs
- crates/sdk/src/description/methods/action.rs (new)
- crates/sdk/src/description/methods/config.rs (new)
- crates/sdk/src/description/methods/mod.rs
- crates/sdk/src/description/methods/nouns.rs
- crates/sdk/src/description/methods/event.rs
- crates/sdk/src/description/methods/tests.rs
- crates/server/src/dispatch/action.rs (new)
- crates/server/src/dispatch/config.rs (new)
- crates/server/src/dispatch/mod.rs
- crates/server/src/dispatch/outcome.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/events.rs
- crates/server/src/config_file.rs (new)
- crates/server/tests/events.rs
- crates/server/tests/config_keys.rs (new)
- crates/steg/Cargo.toml
- crates/steg/tests/cli_action_list.rs (new)
- justfile
- crates/app/src/actions.rs
- crates/app/src/application.rs
- crates/app/src/startup.rs
- crates/app/src/window.rs
- crates/app/src/palette.rs
- crates/app/src/find.rs
- crates/app/src/tooltip.rs
- crates/app/src/empty.rs
- crates/app/src/ended.rs
- docs/spec/doc-1 - Spec-steg-the-overview.md
- docs/spec/doc-2 - Spec-CLI.md
- docs/spec/doc-10 - Spec-app.md

## Order of work

**What must land first.** `keep-settings-in-a-python-config` must be built: the spec's C5 says this plan must not start before then, so by default no step here does. Steps 1 to 4 read nothing of it and could start earlier only if the owner says so. Step 5 needs its config load, `config check`, `config reload` and the server's record of a failed load. Step 6 needs its R23 error row in the palette. The files it creates that this plan also names (`python/steg/config.py`, `python/steg/load.py`, and `config_file.rs`, `dispatch/config.rs` and `methods/config.rs`, marked new here) are its to create; this plan adds to them, under whatever names it gives them. No decision record changes.

**Who owns what.** This plan owns `crates/sdk/src/action.rs`, the noun `action`, `action.list`, its record and `action.changed`. `keep-settings-in-a-python-config` owns `steg.Config`, the `config` noun and the error report. `extend-steg-with-a-python-program` later adds plugin actions to `action.list` and replaces R8 and R17; nothing for it is built here. Other specs add actions (`choose-the-terminal-font-and-text-size`, `use-the-window-without-a-mouse`, `move-through-scrollback-from-the-keyboard`, `open-more-than-one-window`, `fill-the-tab-with-one-pane`, `rename-tabs-and-sessions-in-the-window`, `put-the-bar-on-the-side` among them): step 1 takes every entry in the table on the day it is built, and whichever intent comes later adds its own row to the list, or step 3's test fails.

### Step 1: The list of actions and the rules for keys, in the sdk

- delivers: R4

`crates/sdk/src/action.rs`, no I/O, exported from `lib.rs`:

- The list: name, title (none for the nine `tab.show-n`) and shipped keys, in the order of `TABLE` in `crates/app/src/actions.rs`, then `palette.go-to`, `palette.actions`, `palette.settings` and `app.quit` with the keys `palette.rs` (`opened_by`) and `application.rs` give them today. Names are the spec's. That is 33 actions on `main` now. Keys are written in R3's form (`cmd-shift-[`, not `{`).
- A chord type: four modifiers and a key name. Reading a written key accepts exactly R3's forms, with modifiers in any order, `-` itself as a key (`cmd--`), and refuses a character only Shift types (`{`, `!`, `+`). Writing it gives one canonical order.
- A pure merge from a mapping of names to key lists, giving the keys in force, every error and every taken shipped key: replacement and empty lists (R1), a clash between two named actions (R6), a shipped key taken from an action not named (R7), an unknown name with its nearest names by edit distance written here (no dependency), an unreadable key (R8), and R4: `cmd`, `ctrl` or a function key, and `cmd` for `pane.close`, `tab.close` and `session.end`. All errors are collected. The same key listed twice for one action counts once.

R1, R6, R7 and R8 are finished in step 5, where a config reaches these functions. `boundaries.toml` needs no change.

### Step 2: `steg action list` shows every action and its keys

- delivers: R17

`ActionRecord` (name, title, keys as a list) in `record.rs`; `action.list` in `description/methods/action.rs`; the noun's line in `nouns.rs`; the method count (49 to 50 on `main` now) and the pair in `methods/tests.rs`. In the server, `State` (`runtime/mod.rs`) holds the keys in force, starting as the shipped ones; `Runtime` answers `action.list` itself, as it does `pane.list`, so `dispatch`'s signature does not change; `dispatch/action.rs` builds the outcome (`outcome.rs`), and `dispatch/mod.rs` lists it among the methods intercepted before dispatch. No method sets a key. The CLI is generated from the description. doc-2 gains `action list` in section 8 and drops it from "Later releases add".

`crates/steg/tests/cli_action_list.rs` runs against `fixture_server` with a throwaway home, never the shipped binary, which would read the person's own `config.py`. `crates/steg/Cargo.toml` gives it a `[[test]]` entry with `required-features = ["fixtures"]`, and `--test cli_action_list` is added to the fixtures line of `check-packages` in `justfile`.

A person can try it: `steg action list` and `steg action list --json`, with no window open.

### Step 3: The window looks every key up in the server's list

- delivers: R2, R3, R5, R14, R16

- `actions.rs` keeps each entry's action and palette title and loses its keys. `Action` gains the three palette openings and Quit; a `match` with no wildcard gives each its name. A `Keys` value, made from `action.list`'s records, answers `action_for` and `shortcut_of`, and ignores a name or key it does not know.
- Matching what macOS sends: a chord with `shift` and a punctuation mark or digit matches the US shifted character with no shift, as the table's `{` and `}` do now. This US table is a pure function in `actions.rs`.
- `startup.rs` reads `action.list` with the other first reads and carries it in `Attached`. A server that refuses the method (an older one) gives the sdk's shipped list.
- `window.rs` holds `Option<Keys>` on the window, not on `Phase`, so a lost connection keeps them (R14). With none, `on_key_down` takes the press and does nothing; Cmd-Q is GPUI's and still quits. `on_key_down`, `find::meaning`, `palette::opened_by` and `palette::meaning` are given the keys. A bound key is consumed whether or not its action has anything to do, as now; every other key goes on to `press_return` and `type_key` unchanged (R5). The lookup is local (R16).

With no config a person sees no change: every key must act as before. The test servers in `window.rs` and `startup.rs` must answer the new read.

### Step 4: Every key shown, and Quit, follow the keys in force

- delivers: R12, R13, R15

- `actions.rs` draws a chord in `project/Atoms.dc.html` card 04's order and symbols, `↵` for Return and `esc` for Escape as that card's stories show, and the arrows as now. `home`, `end`, `pageup` and `pagedown` are shown as `↖`, `↘`, `⇞` and `⇟`: `move-through-scrollback-from-the-keyboard` owns those four (its accepted R13 asks for macOS's symbols, and step 2 of its plan adds them to `Entry::shortcut`). They are kept if that step is on `main`, and used here if it is not. The card is silent on `tab`, `space`, `backspace`, `delete` and the function keys: each is shown as its written name in capitals, and no symbol is invented.
- `tooltip.rs` (`Button::text`), `palette.rs` (action rows, the `MODES` rows, replacing `KEYS`), `empty.rs` ("New session" and "… to go to anything") and `ended.rs` (`Offer::words` becomes a function of the close key) take the first key in force. With none, the words that offered it are left out; rows and buttons stay.
- R13: in an open palette and find field, the three openings and `pane.paste` are read from `Keys` in place of the literal `cmd-p`, `cmd-shift-p`, `cmd-,` and `cmd-v`. Return, Escape, Backspace and the arrows are unchanged.
- R15: `application.rs` starts with the shipped quit key and gains a function that `window.rs` calls when keys arrive: `cx.clear_key_bindings()`, `bind_keys` for each quit key in the config's order, and `set_menus` again. Each chord goes through step 3's US table before its binding is made, so `cmd-shift-[` is bound as `cmd-{`: macOS reports that press as key `{` with no shift (`gpui_macos/src/events.rs`), and `Keystroke::should_match` would not match a binding parsed from `cmd-shift-[`. GPUI's macOS menu takes its key from an action's first binding (`gpui_macos/src/platform.rs`), which is R12's first key. For a shifted punctuation mark or digit the menu therefore shows the typed character with no Shift sign (`⌘{`, where steg's own rows show `⇧⌘[`). With no quit key the menu item stays and works. Nothing else in the app binds keys through GPUI; check that before clearing them all.

### Step 5: The config file sets the keys, and a reload changes open windows

- delivers: R1, R6, R7, R8, R9, R11

- `steg.Config` gains one field, `keys`, a mapping from a name to a list of strings (the field's name is this plan's choice): in `python/steg/config.py`, where `keep-settings-in-a-python-config` defines the class, and in the reply `python/steg/load.py` writes, which hands it back as data. `config_file.rs` reads it from that reply. A value of another shape is an error. The server runs step 1's merge inside the load, before anything of the file is applied, so a binding error rejects the whole file, keeps the previous keys and settings, and at first load leaves the shipped ones (R9, C2). All errors are reported together.
- Taken shipped keys (R7) must be said by the check while the file still loads, but `keep-settings-in-a-python-config.R7` prints nothing for a good file. So `config check` (and `config reload`) return warning records, one for each taken key, exit 0, and print nothing when there are none (`dispatch/config.rs`, `methods/config.rs`, `outcome.rs`).
- A load that changes the keys sends `action.changed`, which carries no data: `event.rs`, `tree_event.rs`, the event list in `methods/tests.rs`, and `runtime/events.rs` through `broadcast_to_every_subscriber`. An unset or removed file returns to the shipped keys.
- `window.rs` reads `action.list` again on `action.changed` and uses the answer for the next press and for what is drawn, quit binding included. Its exhaustive matches on `TreeEvent` take the new variant. No session or program is touched.

This is the first step a person can bind a key with. They try `tab.close` on `cmd-shift-w`, `pane.close` with `[]`, then a clash, and run the R3 check on a real Mac. The same check puts Quit on a shifted key, such as `cmd-shift-[`, presses it with no window open and reads what the menu shows.

### Step 6: The palette says the bindings were not loaded

- delivers: R10

The row and its error come from `keep-settings-in-a-python-config.R23`. The server puts the first binding error, with no line number, where that report reads it, and that row must show a report with no line. Changes are in `palette.rs` and `window.rs` only where that step's row assumes a line. Nothing else in the window reports it.

### Step 7: R28 moves to M2 in the product's spec

- delivers: R18

doc-10 marks R28 "(M2)". doc-1 section 6 takes R28 out of M1's list and puts it in M2's; R29 stays in M1. This rests on the spec's C8, which the owner has not confirmed, so it is last and a pull request of its own: merging it is the confirmation, and closing it leaves R28 in M1 and everything else standing. doc-2 also says there that a written key is promised on a US keyboard (C7).

## Risks

- **Step 3 is the riskiest.** Every key in the window goes through it. A fault leaves a person with a dead keyboard, or closes a pane from the wrong key. The tests that pin today's keys (`actions.rs`, `palette.rs`, `find.rs`, `tooltip.rs`, `ended.rs`) must keep their expectations and only change how the keys are supplied.
- **A shifted quit key in the menu** reads as `⌘{`, not in R12's form. Drawing it otherwise needs something GPUI's menu does not take from a binding; if the owner wants that, it is a question for the spec.
- **C7.** What macOS and GPUI report for a shifted digit or punctuation mark, with or without Ctrl or Option, is not verified; only the brackets are known. A test keystroke cannot show it. If the person's check in step 5 fails, the US table in step 3 is what changes.
- **A reload with no window open** does not reach the app, which has no connection then: the old quit key acts until a window is opened again. R15 and R11 speak of the key bound and of open windows; holding a connection with no window is not planned. The owner may want it.
- **Before the keys arrive,** a person who removed Cmd-Q can still quit with it for a moment. R14 excepts quitting.
- **C1** and **C3.** R4 is the only guard: a config can still move "Pane: Paste" or take `ctrl-c` for a harmless action, and nothing announces a change of keys.
- **C2.** A broken file at server start brings removed keys back, Cmd-W included, said only in the palette's settings.
- **C4.** The design draws no report of a bad binding; step 6 adds no surface.
- **C5.** The config's plan is not accepted yet. Its file names and `config check`'s shape may differ from what steps 5 and 6 assume, and step 5 changes that method's reply.
- **C6.** `extend-steg-with-a-python-program` must add to this record, not define a second list.

## Proof

Each test runs under `just check`.

- R1: unit tests in `action.rs` of the keys in force with no mapping, and one action given one key, two and none; `crates/server/tests/config_keys.rs` reads the same through `action.list` from a real file.
- R2: in `actions.rs`, every name in the sdk's list maps to an `Action` and back, and the two sets are equal; in `window.rs`, a test binds each name to a key and sees its action.
- R3: unit tests in `action.rs` of each form and each refusal; `window.rs` tests of `cmd-shift-[`, `cmd-shift-1`, `ctrl-alt-left` and `f5`; a person on a US keyboard presses those four after step 5.
- R4: `action.rs`: `a`, `shift-a`, `enter`, `alt-b` and `tab` refused for any action, `ctrl-w` and `f10` for each closing one, `ctrl-k` and `f5` accepted.
- R5: `window.rs`: the program receives nothing for a bound `ctrl-k`, `0x0b` unbound, nothing for a removed Cmd-D.
- R6: `action.rs`: two actions on one key, and `shift-cmd-d` against `cmd-shift-d`.
- R7: `action.rs` for the merge; `window.rs`: with `cmd-d` on `tab.new`, a tab opens and nothing splits; `config_keys.rs`: `config check` exits 0 and names `pane.split-right`.
- R8: `action.rs`: each report, and three errors together.
- R9: `config_keys.rs`: a good load then a bad reload, and a bad first load.
- R10: tests in `window.rs`: a window open when the load fails, and one attached afterwards, both show the row's error.
- R11: `window.rs`: a test server sends `action.changed` and the next press follows the new answer; `crates/server/tests/events.rs`: a reload sends it, and the pane's program is the same run.
- R12: tests in `tooltip.rs`, `palette.rs`, `empty.rs`, `ended.rs` and `application.rs` with the key changed and removed.
- R13: window tests in the open palette and find field with each of the four rebound.
- R14: `window.rs`: the `action.list` answer held back with Cmd-W removed, nothing closes and nothing is typed; after a disconnect the keys still hold.
- R15: `application.rs` tests with no window: a rebound quit key, a shifted one matched against the keystroke macOS sends (key `{`, no shift), never a simulated `cmd-shift-[`, and the menu item with no key. The person's check in step 5 presses a shifted quit key.
- R16: `window.rs`: a bound key acts while the test server answers nothing more.
- R17: `crates/steg/tests/cli_action_list.rs`, with `fixture_server` and a throwaway home: the list with shipped keys, and, added in step 5, after `config reload` of a file.
- R18: reading doc-10 R28 and doc-1 section 6.
