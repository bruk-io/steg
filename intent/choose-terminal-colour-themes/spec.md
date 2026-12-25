---
kind: spec
---
# Spec: A person can choose the terminal's colours, one theme for light and one for dark

## Requirements

These are doc-10 R27 (M2), "Terminal colour themes are selectable separately for light and dark", made checkable. R27 stays in force and is not rewritten. "Steg's own theme" below means "steg light" for a light window and "steg dark" for a dark one. The drafter's recommendations are taken as the answers to the intent's questions; the owner has not confirmed them.

### R1: A person can choose one terminal theme for light windows and another for dark ones

Two settings of the server: `terminal-theme-light`, "steg light" by default, and `terminal-theme-dark`, "steg dark" by default. A value is a theme's name. Any theme may be chosen for either, a dark one for light windows included. `steg setting list` and `setting show` read them, `setting set --value` chooses, and `setting unset` clears that choice, going back to the config file's value (R13), or to steg's own where the file names none or there is no file. A name that is no usable theme is refused and changes nothing. A choice lasts until the server stops, as every setting does (decision-9). Steg writes no file for it.

Checked by: kernel and server tests of the defaults, a choice, an unset and a refused name; a CLI test of the four commands.

### R2: A Ghostty theme file in steg's themes folder is a theme steg offers, named for the file

The folder is `steg/themes/` under `$XDG_CONFIG_HOME`, or `~/.config/steg/themes/` when that is unset, on the server's machine (doc-13 R60: config follows XDG paths). The variable is taken from the person's login environment, never from the client that started the server, so the folder is beside the config file of `keep-settings-in-a-python-config` R1. A person imports a theme by putting its file there. Steg never creates, writes, renames or removes anything in it. The only themes built in are "steg light" and "steg dark"; a file with either name does not replace them. A file added while the server runs is offered without a restart. With no folder, or an empty one, only the built-in two are offered and nothing is reported as wrong.

Checked by: server tests with a temporary home, for no folder, an added file, a file named "steg dark", and `XDG_CONFIG_HOME` set in the login environment; a test that the folder's contents are unchanged after every theme method.

### R3: A theme file gives its background, foreground, selection background and sixteen colours, or it is not usable

The lines read are `background`, `foreground`, `selection-background` and `palette = N=COLOR` for N from 0 to 15, in Ghostty's `key = value` form, with `#` starting a comment line (https://ghostty.org/docs/config/reference and https://ghostty.org/docs/features/theme, read 2026-12-25). A colour is `#RRGGBB` or `RRGGBB`. When a key is given twice the last wins. A file that lacks any of the nineteen, or gives one in another form (a named colour or `cell-foreground` among them), is listed as not usable with the reason. Steg fills in no colour of its own. Every other line is ignored, `cursor-color`, `cursor-text`, `selection-foreground` and palette entries 16 to 255 among them.

Checked by: kernel tests of the parser, a case for each rule above.

### R4: Reading a theme file does nothing but read colours

No line of a theme file runs anything, sets any other setting, or makes steg open another file (Ghostty's `config-file` among them). An entry in the folder that is a symbolic link, is not a regular file, or is over 64 KiB is not read and is listed as not usable. A reason names the line number and the key at fault and never quotes the file. A bad file leaves the other themes, the server and the windows working.

Checked by: server tests with a linked file, a named pipe, an over-size file, a file of binary bytes, and a file with `command` and `config-file` lines; a test that a reason holds none of the file's text.

### R5: The CLI lists the themes, shows one's colours, and says why a file is not usable

`steg theme list` gives each theme's name, whether it is built in or from a file, whether it is usable and, if not, why. `steg theme show <name>` gives the nineteen colours. Both take `--json` as other list and show commands do, and both are API methods, `theme.list` and `theme.show`.

Checked by: a CLI test of both, with one good and one broken file.

### R6: A theme's colours are read when it is chosen

A theme is chosen by `setting set`, and by the config file when the server loads it, at start and at `config reload` (R13). The server keeps the colours it read with the choice. A file that is later edited, removed or broken changes nothing on screen; choosing the theme again reads it again, and a file that is then not usable is refused with the earlier colours kept. `theme show` of a chosen theme gives the colours kept.

Checked by: a server test that chooses, edits, shows, chooses again, and removes.

### R7: The palette chooses both, from the settings

Two actions among the settings, "Settings: Light terminal theme…" and "Settings: Dark terminal theme…", each with the chosen theme's name at the far end. "Settings: Theme…" keeps its name and still chooses light, dark or macOS's own. Each new action opens a second step that behaves as that one's does (`a-window-to-work-in.R61`): the chip is the action's name, the rows are the usable themes, built in first and then by name, the one in force says "current", typing narrows them, and Return or a click chooses. Nothing matching shows "No theme matches "x"" and no second line. A file that is not usable has no row. No key reaches a pane meanwhile.

Checked by: unit tests of the rows and the match; window tests of a choice by key and by click and of a refusal; stills of the settings and of one step, in light and in dark.

### R8: A choice shows at once in every window of the server, running panes and scrollback included

Whether it was made from the palette, the CLI or the API, no program is restarted and the server sends no screen again. A light window and a dark window on the same pane each use their own choice. A window that is opening reads both choices before it draws its first pane. A window on a server that has no such settings draws steg's own. Where the app tells the server the colours it draws with (`trust-full-screen-programs` R14), it tells it again when the theme in force changes.

Checked by: window tests of a change from outside, on a live screen and on a page of scrollback, and of an older server; once `trust-full-screen-programs` is built, a test that a program asking after a change is told the new colours; a capture-scenario that chooses a file theme from outside the window, with stills before and after.

### R9: The sixteen colours are the chosen theme's

- replaces: a-window-to-work-in.R26

Text, background or underline that a program gives one of the sixteen colours is drawn with that colour from the theme chosen for the window's light or dark. With nothing chosen that is the design's "steg dark" or "steg light" (`project/Details.dc.html`, boards 01 and 02). Default text and the selection are the theme's too. When the window changes between light and dark, everything in it changes, scrolled-back output included, with nothing sent by the server. A light and a dark window on the same pane are both right.

Checked by: the kernel test that a cell keeps its colour's number; app tests that one run resolves to each theme's values for foreground, background and underline, inverse included, and that a run shaped under one theme is not reused under another; stills of the sixteen colours with nothing chosen, in light and in dark, unchanged.

### R10: A colour a program sets for itself is drawn as the program set it, whatever the theme

- replaces: a-window-to-work-in.R27

This covers a 24-bit colour, one of the 240 colours above the sixteen, and one of the sixteen that the program has changed with OSC 4. After OSC 104 puts a changed colour back, it is the chosen theme's again. The 240 stay the standard ones; a theme file does not change them.

Checked by: the kernel tests for each case; app tests of each under a file theme; a still under a file theme showing a 24-bit colour and one of the 240.

### R11: The ground takes the session's colour, a custom one included, and a theme other than steg's own fills each pane's terminal area
- replaces: give-a-session-any-colour.R13

The colour fades from the window's top left corner into the plain ground (`project/App.dc.html`, `ground`; `project/Tokens.dc.html`, card 03 and "Rules: colour"). For a session with one of the five words:

| | Dark | Light |
|---|---|---|
| Top left: how much of the session's colour, in its dark form, is mixed into `surface.ground` | 20% | 30% |
| Plain `surface.ground` from | 75% of the way | 75% of the way |
| A pane's fill | white at 4% | white at 50% |
| The active pane's fill, and the selected tab's | white at 10% | white |

It changes with the session shown and with its colour. With no session open it is violet; while the window is still connecting, the ground is plain. Text, and a background colour that a program sets, are drawn as R9 and R10 say.

A session with a custom colour is the exception to the wash, in two ways only. A hex colour is mixed in as given where a word's dark form is (`give-a-session-any-colour.R7`), from a darker or lighter form where `give-a-session-any-colour.R9` requires. A gradient runs through its colours as `give-a-session-any-colour.R10` says. The percentages, the 75% and the pane fills are the same.

With steg's own theme in force the panes' fills are see-through, the wash shows behind their text, and the window looks as it does now. With any other theme in force, the terminal area of every pane, its padding included and its caption not, is filled with the theme's background, opaque. The caption, the gaps, the ground, the bar and the palette are unchanged. The focused pane is then told apart by its caption (the lighter fill and the ramp) and its filled cursor.

Checked by: a unit test of the values for each word in light and in dark; a unit test of the contrast under steg's own themes where the wash is strongest, for each word, of at least 7:1 for the terminal's default text and 4.3:1 for the design's secondary text, with `give-a-session-any-colour.R9`'s test for custom colours; stills of the five words in light and in dark, with two panes, unchanged; stills of two panes under a dark file theme in a light window and a light one in a dark window.

### R12: Under another theme, what steg draws on the terminal area can still be seen

The cursor keeps the session's colour, filled or hollow as today, except that under a theme other than steg's own the hollow outline and the words under an ended program are drawn in the theme's foreground. The letter under a filled cursor is drawn in the theme's background. Find matches keep their own fill and text colours.

Checked by: app tests of the colour chosen in each case; stills of an unfocused pane, an ended pane and a find match under a dark file theme in a light window.

### R13: A theme the config file names is read with the file, and an unusable one is an error in the file

This applies once `keep-settings-in-a-python-config` is built, which owns the file, its fields and where its folder is. Its R2 makes the two settings fields of the file. The server reads the colours of each theme the file names when it loads the file, at start and at `config reload`, whether or not a choice made with `setting set` is in force over it, so that `setting unset` can return to them. A name that is no usable theme (no such file, or a file R3 or R4 refuses) is a value its setting refuses (R1). So it is an error under `keep-settings-in-a-python-config.R9`: nothing in the file is applied, the config loaded before stays in force with the theme colours it had, and with nothing loaded before, the defaults are in force, steg's own themes among them. The error names the field, the theme's name and the reason. See C6.

Checked by: server tests of a start and a reload with a file naming a good theme, a missing one and a broken one, with another setting in the same file applied only in the good case; a test that a failed reload keeps the earlier colours; a test of `unset` returning to the file's theme.

## Design

**The shape and the parser.** `crates/sdk/src/theme.rs` (new) holds a theme's record: name, source, usable, reason and the nineteen colours.

**Steg's own two, for the server.** The server may not depend on `steg-ui` (doc-16), where their colours are today. `tools/src/steg_tools/foundations_generate.py`, which writes `crates/ui/src/foundations/generated.rs` from `crates/ui/design/foundations.json`, also writes each built-in theme's nineteen colours from the same file into `crates/sdk/src/theme_builtin.rs` (new, generated). `just check-foundations` fails when either generated file differs from the data file (doc-17 R121), and runs for a change to either. `theme.list` and `theme.show` answer for the built-in two from the sdk's file. `crates/sdk/src/description/methods/theme.rs` (new) adds `theme.list` and `theme.show`, and `description/methods/nouns.rs` the noun. doc-2's nouns table has no `theme` noun; this adds one with verbs it already uses. `crates/kernel/src/theme.rs` (new) turns a file's text into colours or a reason, with no I/O.

**The settings.** `crates/sdk/src/setting.rs` gains two `Text` entries. The kernel's `Settings` (`crates/kernel/src/setting.rs`) accepts any text for that kind, so the server checks the name against the themes before it calls `set`, keeps the colours with the choice, and drops them on `unset`. A name from the config file does not come through `set`: the load checks it against the themes and reads its colours, and an unusable one fails the load (R13).

**The server.** `crates/server/src/themes.rs` (new) lists and reads the folder, applying R4 before the parser sees anything. `crates/server/src/dispatch/theme.rs` (new) answers the two methods; `dispatch/setting.rs` gains the check. `setting.changed` already reaches every watcher (`crates/server/src/runtime/events.rs`), and is sent when the same name is chosen again.

**The CLI.** Commands come from the description; `crates/steg/src/cli/output.rs` prints the new records.

**The app.** Nothing new reaches the kernel's screen data: the server already sends a cell's colour number only while the program has not changed that entry (`resolved_cell_style` and `ansi_number`, `crates/kernel/src/terminal.rs`), and the app resolves it from a `TerminalTheme`. `crates/app/src/window.rs` picks `steg_dark` or `steg_light` today, and still does when the theme in force is steg's own, so what is drawn with nothing chosen does not come over the API. For any other theme it builds the `TerminalTheme` from its colours, read with `theme.show` at the opening (`crates/app/src/startup.rs`) and after `setting.changed`. A file theme's `bg_inactive` equals its `bg`, and its `cursor` is the session's colour. `crates/app/src/window.rs` draws the fill of R11 under `terminal_element`; `crates/app/src/terminal_element.rs` takes R12's colours. `crates/app/src/palette.rs` gains the two actions and their step. The row cache already keys on the resolved colours (`run_key`). `steg-ui` needs no new component; the palette row and input are reused, and `TerminalTheme`'s fields are already public.

**What it leaves alone.** doc-17 puts loading values at run time in M2, which this is; no named value changes. `a-window-to-work-in.R6` speaks of `bg` and `bg_inactive` for a pane's fill, which `a-window-to-work-in.R59`, and after it `give-a-session-any-colour.R13`, had already overtaken with see-through fills; it is not touched. R61 calls the theme "the only setting for now", which was true when written and is not rewritten. No decision record is changed; see C2 for the one that might need to be.

**Not in this spec.** Making a theme inside steg, iTerm files, the config file itself, a session's colour (doc-10 R81), and answering a program that asks for the colours (`trust-full-screen-programs`). The release is M2, built after M1 and, as recommended, after `keep-settings-in-a-python-config`.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| With nothing chosen, the terminal looks as it does now, and works with no config file (doc-10 R22). | R1's defaults; R9 and R11 leave steg's own themes drawn as now; no config file is needed |
| The colours a program sets for itself win over the theme: 24-bit colours, the 240 above the sixteen, and any of the sixteen it has changed (`intent/a-window-to-work-in/spec.md` R27). | R10 |
| A light window and a dark window on the same pane are both right (the same spec, R26). | R8 and R9 |
| There is no settings window: a setting is changed from the palette and applies at once (doc-10 R80). | R7 and R8 |
| Steg never writes to the config file (doc-10 R80, decision-9). | R1, R2 and R13: nothing is written at all |
| A choice made in the window can also be made through the API and the CLI (doc-1). | R1 and R5 |
| No theme or theme file is copied from Rex. | R2: only steg's two are built in, and other files are the person's own |
| No visual value is invented where the design is silent. | R3 takes every colour from the file; R11 and R12 use only the design's values and the theme's; C4 |

## Open questions from intent

### Q1: Which themes ship with steg?
- answer: answered

Only "steg light" and "steg dark" (R2). The drafter's recommendation; the owner has not confirmed it.

### Q2: Is importing Ghostty or iTerm themes wanted?
- answer: answered

Ghostty theme files only, taken as files a person puts in steg's themes folder, with no import command (R2 to R4). The recommendation was to import them; the folder is this spec's way of doing it. The owner has not confirmed either. See C1 and C2.

### Q3: Does the theme change the window around the panes, or only the terminal?
- answer: answered

Only the terminal, as `project/Details.dc.html` says: "a theme can be swapped without touching the chrome" (R11). The drafter's recommendation; the owner has not confirmed it.

### Q4: What becomes of a theme's background and cursor colours?
- answer: answered

A pane's terminal area takes the theme's background, the focused pane stays different, and the cursor keeps the session's colour (R11, R12). The drafter's recommendation; the owner has not confirmed it. The design draws neither case, so see C4.

### Q5: What is this setting called, beside "Settings: Theme"?
- answer: answered

"Settings: Theme" stays; the new rows are "Settings: Light terminal theme" and "Settings: Dark terminal theme" (R7). The drafter's recommendation; the owner has not confirmed it.

### Q6: Is it enough that the choice is lost when the server stops?
- answer: answered

No second place to keep settings is added. Build this after `keep-settings-in-a-python-config`; built before it, the choice is lost when the server stops (R1). The drafter's recommendation; the owner has not confirmed it. See C3.

### Q7: Is this wanted before the rest of M1?
- answer: answered

No: accepted now, built after M1. The drafter's recommendation; the owner has not confirmed it.

## Areas of concern

### C1: A theme file from someone else is untrusted input
- owner: Bruk

Ghostty's docs warn that a theme can set any option, and a person will download these files. Required meanwhile, as the safest behaviour: only the colour lines are read, nothing is run or included, links are not followed, size is bounded and no file text is quoted back (R3, R4). The cost is that a theme linked into the folder from a dotfiles repository is not read, though the folder itself may be a link. Whether to follow links is Bruk's to decide. A theme can still make text hard or impossible to read, such as a foreground equal to the background; steg does not check, and `steg setting unset` from another terminal undoes it.

### C2: A themes folder beside "the Python config is the only file"
- owner: Bruk

decision-9 says "The Python config is the only file. There is no separate settings file." This spec reads that as being about settings: a theme file holds colours and no choice, and steg only reads it. On that reading no decision record changes. If Bruk reads it as ruling out any other file steg reads, R2 needs either a change to decision-9, by its own pull request, or an import that holds themes only in the server's memory and is repeated after every restart.

### C3: The choice is forgotten when the server stops
- owner: Bruk

Until the config file exists. The theme files stay; only which one was chosen is lost, and the window comes back in steg's own colours without a word.

### C4: The design draws no chosen theme
- owner: Bruk

`project/Details.dc.html` draws only steg's two, on the pane's see-through fill. Under another theme the wash no longer shows behind text, the focused pane loses "the lighter surface" (`project/Organisms.dc.html`) in its terminal area, and the session-coloured cursor may be faint on some backgrounds. R11 and R12 invent no value, but the look is undrawn. Proposed: a drawing of one dark and one light file theme, with two panes, before this is planned.

### C5: A program that asks for the colours depends on another spec
- owner: Bruk

With a dark theme in light windows, a program may pick colours for the wrong ground. `trust-full-screen-programs` R14 has the server answer a program's colour question with the theme the window draws, which under this spec is the chosen one, provided the app tells the server again when it changes (R8). Until that spec is built, a program that asks is told nothing.

### C6: One moved or broken theme file stops the whole config file
- owner: Bruk

`keep-settings-in-a-python-config.R9` applies the file whole or not at all, and R13 follows it. So a theme file that was moved or broken also stops the file's other settings from loading, and at server start they are all at their defaults until the file or the theme is put right. The error says why. Loading the rest and using steg's own theme would be an exception to R9. No outcome of this intent asks for one, so none is made here. If Bruk wants it, a requirement has to replace R9.

### C7: Lightening the cursor's fill cannot keep a light letter readable
- owner: Bruk

`give-a-session-any-colour.R8` lightens a hex colour's fill in a dark window until the character on it has 3:1. It takes that character to be dark. Under a light file theme in a dark window, R12 draws the letter in the theme's light background, so lightening the fill makes the letter harder to read, and 3:1 may be out of reach. Both cannot hold for such a theme. Proposed: the fill is moved away from the letter's colour, darker or lighter, by a requirement that replaces that R8. Until that is decided, this spec does not replace it.
