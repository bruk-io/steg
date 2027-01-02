---
kind: plan
---
# Plan: A person can choose the terminal's colours, one theme for light and one for dark

## Files that change

- crates/sdk/src/theme.rs (new)
- crates/sdk/src/theme_builtin.rs (new)
- crates/sdk/src/lib.rs
- crates/sdk/src/setting.rs
- crates/sdk/src/description/methods/theme.rs (new)
- crates/sdk/src/description/methods/mod.rs
- crates/sdk/src/description/methods/nouns.rs
- crates/sdk/src/description/methods/tests.rs
- tools/src/steg_tools/foundations_generate.py
- tools/src/steg_tools/check_affected.py
- tools/tests/unit/test_foundations_generate.py
- tools/tests/unit/test_check_affected.py
- crates/kernel/src/theme.rs (new)
- crates/kernel/src/lib.rs
- crates/kernel/src/setting.rs
- crates/kernel/src/terminal.rs
- crates/server/src/themes.rs (new)
- crates/server/src/paths.rs
- crates/server/src/lib.rs
- crates/server/src/dispatch/theme.rs (new)
- crates/server/src/dispatch/mod.rs
- crates/server/src/dispatch/setting.rs
- crates/server/src/dispatch/api.rs
- crates/server/src/runtime/mod.rs
- crates/server/tests/themes.rs (new)
- crates/server/tests/dispatch/setting.rs
- crates/steg/src/cli/output.rs
- crates/steg/tests/cli_themes.rs (new)
- crates/steg/Cargo.toml
- justfile
- crates/app/src/theme_colours.rs (new)
- crates/app/src/lib.rs
- crates/app/src/startup.rs
- crates/app/src/window.rs
- crates/app/src/terminal_element.rs
- crates/app/src/actions.rs
- crates/app/src/palette.rs
- crates/app/examples/capture_scenario/scenario.rs
- crates/app/examples/capture_scenario/main.rs
- crates/app/scenarios/theme-file-chosen.toml (new)
- crates/app/scenarios/theme-file-dark-in-light.toml (new)
- crates/app/scenarios/theme-file-light-in-dark.toml (new)
- crates/app/scenarios/theme-file-drawn-over.toml (new)
- crates/app/scenarios/theme-palette.toml (new)
- crates/app/scenarios/theme-palette-dark.toml (new)
- crates/server/src/config_file.rs (new)
- docs/spec/doc-2 - Spec-CLI.md

## Order of work

The steps are built in order, one at a time. Each of 1 to 6 ends in something a person can try.

Must land first: nothing, for steps 1 to 6. Step 7 needs `keep-settings-in-a-python-config` built. No decision record changes.

Who owns what is shared with a neighbouring spec:

- **The config file, its fields and its folder** belong to `keep-settings-in-a-python-config`. The server gets one function for steg's config folder, in `crates/server/src/paths.rs`: `$XDG_CONFIG_HOME/steg` from the login environment (`LoginShell::base_env`, `crates/server/src/runtime/login.rs`), else `<login home>/.config/steg`; an empty value counts as unset. Whichever work is built first adds it, and the other calls it. Themes are in `themes/` under it.
- **Custom colours and their wash** belong to `give-a-session-any-colour`. Its R13 and this spec's R11 each replace the other in words; the split is that that work owns the ground, the pane fills and the custom colour, and this one owns the opaque terminal area under another theme. Whichever is built second keeps the first's part.
- **Telling the server the drawn colours** (`session.declare-theme-colours`) belongs to `trust-full-screen-programs` R14. If that method is there when step 4 is built, step 4 calls it on a theme change; if not, that work does (its spec already names a change of the chosen theme).

### Step 1: Steg's own two themes are listed and shown

Groundwork for step 2: the record, the noun and the two methods, over the built-in themes only, which need no file.

- `crates/sdk/src/theme.rs`: the record `theme.list` and `theme.show` answer: name, source (`builtin` or `file`), usable, reason, and the nineteen colours, absent in a list and for a theme that is not usable.
- `tools/src/steg_tools/foundations_generate.py`: `main` also renders each entry of `themes` in `crates/ui/design/foundations.json` into `crates/sdk/src/theme_builtin.rs` (name and nineteen colours, no `gpui` type), and `--check` compares both files. The `generate-foundations` recipe in the `justfile` formats the new file too. `UI_FAMILY_EXTRA_PATHS` in `check_affected.py` gains the new file, so a hand edit of it runs `check-foundations`.
- `theme.list` and `theme.show` in `description/methods/theme.rs`, their noun in `nouns.rs`, their arms in `dispatch/theme.rs`, answering "steg light" and "steg dark". The CLI commands come from the description; `crates/steg/src/cli/output.rs` prints the records.
- `docs/spec/doc-2 - Spec-CLI.md`: the `theme` noun in section 3, the two rows in section 8, and the pinned list in `description/methods/tests.rs`.

A person can try: `steg theme list` and `steg theme show "steg dark"`.

### Step 2: A theme file is listed and shown
- delivers: R2, R3, R4, R5

- `crates/kernel/src/theme.rs`: a pure parser from bytes to nineteen colours or a reason. A reason names the line number and key, or the missing key, and never quotes the file.
- `crates/server/src/paths.rs`: the config folder function named above.
- `crates/server/src/themes.rs`: list the folder and read one file. An entry is checked with `symlink_metadata` (regular file, at most 64 KiB), then opened with `O_NOFOLLOW` and `O_NONBLOCK` (`nix::fcntl::OFlag`), checked again on the open file, and read to at most 64 KiB and one byte. The folder itself may be a link. Nothing is created or written. Built in names shadow files. The order is built in first, then by name. A missing folder is an empty list.
- `crates/server/src/runtime/mod.rs` now answers the two methods as it answers `pane.page`, with its own arm that reads the folder outside the state lock; `api.call` reaches the same arm, since it is resolved first.

A person can try: put a Ghostty theme in `~/.config/steg/themes/`, run `steg theme list` and `steg theme show <name>`.

### Step 3: A person can choose a theme, and the server keeps its colours
- delivers: R1, R6

- `crates/sdk/src/setting.rs`: `terminal-theme-light` and `terminal-theme-dark`, `ValueKind::Text`, defaults "steg light" and "steg dark".
- The kernel's `Settings` accepts any text for that kind, so the runtime reads the named theme before `setting.set` reaches `set`, refuses one that is missing or not usable with the setting's invalid value error (and the reason), and changes nothing then.
- The kept colours are held in the server's state beside `Settings`, by theme name, refreshed each time the name is chosen for either setting, and dropped when neither setting holds the name. A built-in theme needs none. `theme.show` of a chosen name answers from them. There is one copy for a name, so choosing it for one setting after its file was edited also changes what the other setting draws when that holds the same name: "choosing the theme again reads it again" (R6), and every window draws the same (R8).
- `setting.changed` is already sent for every successful `set` (`emit_setting_changed_event`), the same name included; a test pins it, since step 4 relies on it.

A person can try: the four `steg setting` commands on both names; edit the file and see `theme show` keep the old colours until it is chosen again. Nothing on screen changes yet.

### Step 4: Every window draws the chosen theme
- delivers: R8, R9, R10, R11

- `crates/app/src/theme_colours.rs`: the two names and their colours, and a pure function from them and the window's appearance to a `TerminalTheme`. For steg's own name it returns `steg_dark` or `steg_light` as `window.rs` does today. For a file theme `bg_inactive` equals `bg` and `cursor` is the session's colour.
- `crates/app/src/startup.rs`: before the first pane is drawn, take both names from the reply to the one `setting.list` call that reads every setting at start, and `theme.show` any name that is not built in. A name missing from the reply, or a refused `setting.list` or `theme.show`, draws steg's own.
- `crates/app/src/window.rs`: on `setting.changed` for either name, ask `theme.show` (tagged, like `send_theme`) for the changed setting, and for the other one too when both hold the same name, since no event is sent for that one and its kept colours have changed; only the latest reply per setting counts. In the render, under a theme other than steg's own, fill the terminal area of each pane, padding included and caption not, with its opaque `bg`, under `terminal_element`. The caption, gaps, ground, bar, palette and `pane_fill` stay.
- `crates/app/src/terminal_element.rs`: no change to how a colour is resolved (`drawn_colour`), only the tests of R9 and R10. The row cache already keys on resolved colours (`run_key`).
- `crates/kernel/src/terminal.rs`: the server already sends a colour's number only while the program has not changed that entry (`ansi_number`); add the tests R9 and R10 name where one is missing, and change the code only if one fails.
- The capture runner: a scenario may give theme files (`themes`, name to text) beside its `zshrc`; `main.rs` writes them under `.config/steg/themes/` of the run's throwaway home only, and `scenario.rs` refuses `themes` without a `zshrc`. That home's server is `crates/server/examples/zsh_server.rs`, so no person's folder is touched.

A person can try: `steg setting set terminal-theme-dark --value <name>` with a window open.

### Step 5: The cursor and steg's own words can be seen under another theme
- delivers: R12

In `crates/app/src/window.rs`, under a theme other than steg's own, pass the theme's `fg` as the hollow cursor's outline colour and as `EndWords::colour`, in place of `text_secondary` and `text_muted`. The letter under a filled or dissolving cursor is already drawn from `theme.bg`; `terminal_element.rs` gets a test of each case. The find match keeps `fill_quiet`, `session` and `surface_ground`. A custom session colour's fill stays as `give-a-session-any-colour.R8` draws it (C7 is open and nothing here replaces that requirement).

A person can try: unfocus a pane, end a program and find a word under a dark theme in a light window.

### Step 6: The palette chooses both
- delivers: R7

`crates/app/src/actions.rs` gains "Settings: Light terminal theme…" and "Settings: Dark terminal theme…"; `crates/app/src/palette.rs` shows each chosen name at the far end and adds one second step for both, shaped as `Step::Theme` (`app.pal.step === 'theme'`). Its rows come from `theme.list`, asked when the step opens, usable themes only; no row is drawn until it answers. No match shows `No theme matches "x"` alone. Choosing sends `setting.set`, waits for the answer and says a refusal as the theme step does. No key reaches a pane while it is open. If another intent's settings step has been made general by then, use it. `steg-ui` needs no new component. The two actions change how many rows existing capture scenarios and palette tests count, so those counts move with them.

A person can try: Cmd-comma, pick a theme by key and by click.

### Step 7: A theme the config file names is read with the file
- delivers: R13

Waits on `keep-settings-in-a-python-config` being built. In its loader (`crates/server/src/config_file.rs`), after the file has run and before anything is applied, read every theme the file names, whether or not an override is in force. One that fails makes the whole load fail (C6), with the field, name and reason, and the earlier config and colours stay. The file's colours are kept apart from those of a `setting set` choice, so `unset` returns to them; while a choice holds the same name, the choice's copy is the one drawn and shown for both settings. A reload sends `setting.changed` for a theme setting whose colours changed even when its name did not, so windows read them again.

If `keep-settings-in-a-python-config` is on `main` as code before step 3 is built, this step is built with step 3: the two new registry entries become fields of the file at once, and must not be accepted unread.

A person can try: name a theme in `config.py`, `steg config reload`, then name a missing one.

## Risks

- **Riskiest step: 4.** Two requests answer after the event, and a late reply for an earlier choice must not win; the first draw must not show steg's colours and then the theme's. Both are tested with a fake server that orders its replies.
- **C1.** The safer behaviour the spec requires is what step 2 builds: colour lines only, nothing run or included, no link followed, size bounded, no file text in a reason. A file that makes text unreadable is not checked; `steg setting unset` undoes it.
- **Reading files in the server.** A pipe or a slow folder must not stall typing: the open does not block and the folder is read outside the state lock. A stray file such as `.DS_Store` is listed as not usable, as R4 is written.
- **C2.** Planned on the spec's reading that a theme file is not a settings file. If Bruk reads decision-9 otherwise, a pull request changing only decision-9 lands before step 2.
- **C3.** Until step 7, a choice is lost when the server stops.
- **C4.** The design draws no chosen theme. `project/Details.dc.html` (artifact version `1798168242-fe7a`, read for this plan) draws only "steg dark" and "steg light" and says "a theme can be swapped without touching the chrome"; `project/Organisms.dc.html` says "The active pane is the lighter surface". Steps 4 and 5 use only the theme's values and ones the design already has. The stills are where Bruk judges it; no drawing is waited for.
- **C5.** A program that asks for colours is told nothing until `trust-full-screen-programs` is built.
- **C6.** One broken theme stops the whole config file (step 7).
- **C7.** A light file theme in a dark window with a dark custom colour can leave the letter under the cursor hard to read, once both this and custom colours are built. It is left for Bruk.

## Proof

- **R1:** tests in `crates/kernel/src/setting.rs` (defaults, choice, unset) and `crates/server/tests/themes.rs` (refused name changes nothing); `crates/steg/tests/cli_themes.rs` runs `setting list`, `show`, `set --value` and `unset`. Unset returning to the file's value is proved under R13.
- **R2:** `crates/server/tests/themes.rs` with a temporary login home: no folder, a file added while running, a file named "steg dark", `XDG_CONFIG_HOME` in the login environment, and the folder's names and contents unchanged after every theme method.
- **R3:** tests in `crates/kernel/src/theme.rs`, one for each rule, and `just check-foundations` for the built-in values.
- **R4:** `crates/server/tests/themes.rs`: a linked file, a named pipe, an over-size file, binary bytes, a file with `command` and `config-file` lines, and no reason holding the file's text.
- **R5:** `crates/steg/tests/cli_themes.rs`: `theme list` and `theme show`, with and without `--json`, with one good and one broken file.
- **R6:** `crates/server/tests/themes.rs`: choose, edit, show, choose again, break and remove; and one file theme chosen for light, edited, then chosen for dark, with `theme.show` giving the new colours.
- **R7:** unit tests of the rows and the match in `palette.rs`; window tests in `window.rs` of a choice by key, by click and of a refusal; stills `theme-palette` and `theme-palette-dark` of the settings and of one step.
- **R8:** window tests in `window.rs` of a change from outside, on a live screen and on scrollback, of replies out of order and of an older server; one with a file theme chosen for light, its colours changed, then chosen for dark, in which a light window draws the new colours; `theme-file-chosen` stills before and after; with `trust-full-screen-programs` built, a test that a program asking after a change is told the new colours.
- **R9:** the kernel test that a cell keeps its number; tests in `terminal_element.rs` of one run under two themes (foreground, background, underline, inverse, and the run key differing); `terminal-colours-light` and `terminal-colours-dark` stills unchanged.
- **R10:** kernel tests in `terminal.rs` for 24-bit, one of the 240, OSC 4 and OSC 104; tests in `terminal_element.rs` of each under a file theme; a `theme-file-chosen` still showing a 24-bit colour and one of the 240.
- **R11:** `text_can_be_read_where_the_wash_is_strongest` in `crates/ui/src/foundations/wash.rs` and the corner and fill tests beside it, unchanged; a unit test in `window.rs` of which themes fill the terminal area; `session-wash` and `session-wash-dark` stills (five session words, two panes) unchanged; `theme-file-dark-in-light` and `theme-file-light-in-dark`. The custom-colour contrast test is `give-a-session-any-colour.R9`'s, run when that work is built.
- **R12:** tests in `window.rs` and `terminal_element.rs` of the colour chosen in each case; `theme-file-drawn-over` stills of an unfocused pane, an ended pane and a find match.
- **R13:** tests in `crates/server/tests/themes.rs` of start and reload with a good, a missing and a broken theme beside another setting, a failed reload keeping the earlier colours, and `unset` returning to the file's theme.

Every step passes `just check`. Each of steps 4 to 6 puts its stills on its pull request.
