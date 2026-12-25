---
kind: spec
---
# Spec: A person can keep their settings in one Python file, check it, and reload it

An agent wrote this spec. Where the intent gave a recommendation, it is taken here, and the owner has not confirmed it. Choices marked "drafter's choice" are not in any accepted document either.

## Requirements

### R1: The config is one Python file that builds a `steg.Config`

It is `config.py` in `steg` under `$XDG_CONFIG_HOME`, or `~/.config/steg/config.py` when that is unset, with `XDG_CONFIG_HOME` taken from the person's login environment and never from the client that started the server. It sets a module-level `config`, a `steg.Config` dataclass that steg provides, with nothing to install:

```python
import steg

config = steg.Config(appearance="light")
```

### R2: The file can set every entry of the server's setting registry, under its name and with its values

A field is the setting's name with each `-` written as `_`. It takes exactly the values `steg setting set` takes, a boolean or whole number being also accepted as Python's own. A field left out means the file says nothing about that setting.

### R3: After the server stops and starts again, the file's values are in force

A client's first answered request already sees them, when the file runs within R10's time limit.

### R4: With no file, steg behaves as it does today

No Python or uv is looked for or run, no setting is marked, and no error is shown.

### R5: An override wins over the file, and the file wins over the default

`setting set` and the palette make an override, kept in the server's memory until the server stops. A reload keeps every override.

### R6: `unset` returns a setting to the file's value, or the default, and switching `cursor-animation` off keeps a focused cursor steady
- replaces: the-cursor-animates-by-default.R3

`setting unset` clears a setting's override, leaving the file's value, or the default when the file names none. This holds for every setting, and is checked here with `appearance`.

`cursor-animation` is not built yet: `the-cursor-animates-by-default`'s task `06-the-cursor-animation-setting-end-to-end` builds it, and this work does not. Whichever adds that setting must also keep a focused cursor steady while it is off, which is what stays of the requirement replaced here. That half is checked once the setting exists.

### R7: `steg config check` says whether the file would load, and changes nothing steg holds

It exits 0 and prints nothing for a good file or for no file. For a bad one it exits 1 and says what is wrong, with the file's path and, where Python gives one, the line and traceback. It runs the file, so whatever the file's own code does still happens.

### R8: `steg config reload` applies the file without restarting the server or ending a session

Every open window shows each changed value without being reopened, and `event watch` reports a `setting.changed` for each. With the file gone, a reload returns to R4.

### R9: A file with errors changes nothing, and the config loaded before stays in force

The file is applied whole or not at all. These are errors: the file cannot be read or run, raises, exits, sets no `steg.Config` named `config`, names an unknown field or gives a value its setting refuses, or passes R10's time limit. With nothing loaded before, the defaults are in force. `config reload` then exits 1 with the error. An error ends no session and blocks no typing (doc-12 R46).

### R10: The file is run in a short-lived process of its own, ended after 3 seconds

No Python runs in the server or the app. The limit covers finding the interpreter and running the file, and everything the process started is ended with it (drafter's choice of number). While it runs, typing, terminal output and every other request carry on. Two loads never overlap, and the one asked for last is the one in force.

### R11: The file is run by the Python the person's own shell would find, and steg downloads nothing

That is uv, or else a `python3` of 3.14 or later (doc-1), found on the `PATH` a new shell pane would have, including what `.zshrc` adds. It is not taken from the environment of the client that asked, or from a virtual environment active in a pane.

### R12: With a file that cannot be run for lack of uv and Python, steg works with its defaults and says what is missing

The message names what was looked for and the version needed. It is reported as R9's error, so a config loaded earlier stays in force.

### R13: Steg never writes to the file

It also creates no starter file and leaves no cache file beside it. The one thing it may create is the file's folder, when the person asks to open the file (R20).

### R14: Steg runs only the file at R1's path, and only at server start, `config check` and `config reload`

No request names another path. Steg does not watch the file or run it again by itself.

### R15: Steg refuses to run a file that another user could have written

The file, the folder holding it, and, through a symlink, the target and its folder must each be owned by the person or by root and not be writable by group or others. A refusal is R9's error and names the path. A symlink that passes is followed.

### R16: `steg config show` says where the file is, how the last load went and which editor would open it

It reports the path, whether there is a file, whether the last load succeeded, the error when it did not, and whether an earlier config is still in force. A load at server start reports here too. It also reports the editor as a list of separate arguments, the words of `VISUAL`, or else `EDITOR`, or nothing when neither is set, and whether a line is passed to it, as `+<line>` before the path (R22). The value is split into words as a shell splits them, quotes honoured, and nothing in it is expanded or run (drafter's choice). The server reads both variables from the interactive login shell of R11 when first asked, and again at each `config reload`; a read that fails reports no editor. `--json` carries the same.

### R17: `setting list` and `setting show` say what the file holds and whether the present value differs

Each record gains the file's value, empty when the file names none, and whether the value in force differs from the file's, or from the default when the file names none. Nothing differs when no config is loaded. For a setting that differs, the record also gives the line to add and the line number it belongs at.

### R18: The palette marks a setting whose value differs from the file

The row says so beside its value, in the form the design gives: "light, not in your config" (`project/States.dc.html`, "Settings", "differs from the file"). The mark is right after a reload, and after a change made by another client, the next time the settings are listed.

### R19: For a setting that differs, the palette shows the line to add and opens the file at its place

The action is reached from that setting's follow-up step (`project/States.dc.html`: "Return opens a follow-up step with the choices"; "keeping it"). Its row shows the line itself, drawn as the step's other rows are. Where the file already sets the field inside `steg.Config(...)`, the place is that line; where it does not, it is the call's closing line; where no such call can be seen, it is the file's end.

### R20: "Settings: Open the config file" opens the file in the person's editor, in a new pane

The row is the design's (`project/States.dc.html`, "Settings"). It opens a new tab titled "settings" with one pane, as the design's page does (`project/App.dc.html`, `openSettingsFile`). The editor is `VISUAL`, or else `EDITOR`, as the person's shell sets it. With no file, the editor opens on its path and nothing is written unless the person saves. With no window session open, the row is not listed.

### R21: With no editor set, the pane says so and gives the file's path

It opens no editor of its own choosing. The new pane runs `/usr/bin/printf` with the format `%s\n`, then the message and the path as separate arguments, so neither is read as a format or as shell code. It is a command pane, so it stays after the command ends.

### R22: The path and line reach the editor as separate arguments, and a line number only to an editor that takes one

No part of the path is read as shell code. `+<line>` is passed to `vi`, `vim`, `nvim`, `emacs`, `emacsclient`, `nano`, `micro` and `kak`; any other editor is given the file alone, so it cannot take `+12` for a second file name.

### R23: After a load that failed, the palette says so and gives the reason

While ">settings" is listed, the "Settings: Open the config file" row says at its far end that the file has an error, the error's last line with its line number is shown with it, and Return opens the file at that line. It uses the palette's drawn row and adds no new surface.

### R24: Everything the palette does with the config, the CLI does through the same API

The mark and the line come from R17, the error from R16, and opening is a `tab new` running what `config show` gives: the editor's arguments, `+<line>` when it takes one, and the path, or R21's command when there is no editor.

## Design

**The file and its evaluation.** The server starts a short-lived process and feeds it a small program on standard input or `-c`; steg writes no script to disk. That program supplies the `steg` module holding `Config`, runs the file, and hands back the fields as data, apart from anything the file prints. It reads the source of the `steg.Config(...)` call for R19's line numbers. It runs isolated (`-I`, `-B`), with no standard input of the person's, the login environment the server already captures (`capture_login_environment`, `crates/server/src/login_env.rs`) and `PATH` taken from the login interactive shell for R11, under the same kind of deadline and process-group kill that file uses. uv is run so that it resolves no project and downloads nothing.

**When.** At server start the load finishes before requests are answered. The server already waits there for the login environment; the 2 s, 3 s and 3 s limits stay under the 10 s handshake limit (`crates/server/src/config.rs`). `check` and `reload` run off the runtime's state lock (`crates/server/src/runtime/mod.rs`) and answer when done, as `pane.wait` is answered apart from dispatch in `crates/server/src/connection.rs`.

**Layers.** `steg_kernel::Settings` (`crates/kernel/src/setting.rs`) gains the file's values beneath the overrides and works out the value, the difference and what a reload changed, with no I/O. After a reload the server sends `setting.changed` for each change, as `crates/server/src/runtime/events.rs` does for `set` today.

**API and CLI.** `steg-sdk` gains the noun `config` with `show` (R16's fields, the editor included), `check` and `reload`, and the new setting record fields (`crates/sdk/src/record.rs`, `crates/sdk/src/description/methods/setting.rs`, `crates/sdk/src/description/methods/config.rs` (new)). Fields are only added, and an app reading an older server's records treats them as absent. The CLI is generated from the description. The server's arm is `crates/server/src/dispatch/config.rs` (new), and the loading itself `crates/server/src/config_file.rs` (new); the existing `crates/server/src/config.rs` is the server's start-up parameters and is not the person's config.

**App.** `crates/app/src/palette.rs` gains the "Open the config file" row, the mark, the keeping row and the error row, and reads `setting.list` and `config.show` when the settings are listed. `crates/app/src/theme_setting.rs` needs no change to follow a reload. Today only "Settings: Theme" is listed; the design's other rows come with the intents that add their settings, and each gets the mark and the keeping row with it.

**Documents.** The plan updates `docs/spec/doc-2 - Spec-CLI.md`: the `setting` row of the noun table and `setting unset` ("returns to its default" becomes "to the file's value, or its default"), and the `config` commands, of which `config show` is new. doc-12's two open questions on the config's fields and on where overrides live are answered by R2 and R5. doc-12 R40, R47, R48, R72 and R73 are built here as far as settings go, not changed; doc-10 R22 and R80 stand. No decision record needs changing: decision-9 is followed, its point 4 included.

**Not here.** Key bindings, key modes, viewers and plugins. Each is added to `steg.Config` by its own intent; until then naming one is R9's unknown field.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| The server, the app and built-in bindings work on a host with no Python installed; Python is needed only once there is a config file or a plugin (R47). | R4, R12 |
| No Python runs inside the server or the app (R72). | R10 |
| A key press never waits on Python (R73). | R10 |
| Steg is fully usable with no config file (R22). | R4 |
| Checking or reloading the file ends no session (R48). | R7, R8, R9 |
| Steg never writes to the config file (decision-9). | R13 |
| There is no settings window and no second settings file (R80, decision-9). | R1, R5, R18 to R23; overrides are in memory only |
| Anything the palette can do with the config, the CLI can do through the same API (doc-1, principles 1 and 3). | R24 |

## Open questions from intent

### Q1: What are the config's fields, and which of them are settings?
- answer: answered

Taken from the intent's recommendation; the owner has not confirmed it. R2: every registry entry, same names and values, and other intents add their own fields. R40's dataclass wins over the module assignments drawn in `project/App.dc.html` (`steg.theme = "system"`), and the registry's `appearance` over the drawing's `theme` (C3).

### Q2: How is the file evaluated?
- answer: answered

Taken from the intent's recommendation; the owner has not confirmed it. A short-lived process at load and reload that hands its data to the server (R10). `check` uses the same.

### Q3: Where do overrides live once there is a file, and what does a reload do to them?
- answer: answered

Taken from the intent's recommendation; the owner has not confirmed it. In the server's memory as today; a restart drops them and a reload keeps them (R5).

### Q4: Which Python runs the file, and what happens on a Mac with no uv or no suitable Python?
- answer: answered

The failure case is the intent's recommendation, which the owner has not confirmed (R12). Which interpreter is the drafter's choice (R11, C4).

### Q5: What is in force when the file is broken and nothing was loaded before it?
- answer: answered

Taken from the intent's recommendation; the owner has not confirmed it. The defaults, with the error shown (R9, R16, R23).

### Q6: Where does a person see what is wrong with the file?
- answer: answered

As the intent recommends, unconfirmed by the owner: the CLI through `check`, `reload` and `config show` (R7, R9, R16), the window through R23. The design artifact draws no config error, so the window's part is C2.

### Q7: What opens the file, and at which line?
- answer: answered

Taken from the intent's recommendation, unconfirmed: a new pane running the person's editor from their environment, and no starter file (R13, R20). The new tab is the design page's; the lines are R19 and R22; no editor set is R21 (drafter's choice).

### Q8: Does this wait for the rest of M2?
- answer: answered

Taken from the intent's recommendation; the owner has not confirmed it. It stays M2, and no change of order is asked for.

## Areas of concern

### C1: The config is code that steg runs with the person's full rights, and an agent in a pane can change it
- owner: Bruk (the intent's author)

Anything running as the person can write the file, then have it run by `config reload`, `config check` or the next server start. It gains no rights it did not have, but the code runs outside the pane, later, with nobody watching. `check` reads as harmless and is not. doc-12 accepts that Python is not sandboxed. Until the owner says otherwise the safest behaviour is required: one fixed path, three fixed moments, no watching (R14), and no file another user could have written (R15). The owner decides whether that is enough, or whether a changed file should need a person's yes before it runs.

### C2: The design does not draw what R19 and R23 show
- owner: Bruk

`project/States.dc.html` asks for "an action that opens the config file at the right place, with the line to add" and draws neither the action's row nor where the line appears. No page found draws a config error. R19 and R23 use the palette's drawn rows and invent no value, but their wording and placing are not the design's. The line is seen in the palette before the editor opens, not beside the editor. Proposal: draw both states before the app task is built. Until the settings are opened, a failed load at server start shows nowhere in the window.

### C3: The design's page draws a different file from the one specified
- owner: Bruk

`project/App.dc.html` draws `steg.theme`, `steg.bar`, `steg.font` and `steg.font_size` as assignments on the module. R40 asks for a dataclass, and the registry's name is `appearance`. Both cannot hold. This spec follows R40 and the registry; the owner accepts the departure or renames the setting, and the drawing should follow.

### C4: The server may not find the Python a person's shell finds
- owner: Bruk

The server has a login environment, which does not read `.zshrc`, where version managers are often switched on. R11 asks the interactive login shell, which can be slow or noisy, and counts against R10's 3 seconds; a heavy shell setup, or uv starting cold, could fail a good file at server start. The owner may prefer a fixed interpreter path, or a longer limit. No number here has been measured.

### C5: An override can hide an edit to the file
- owner: Bruk

With "light" chosen in the palette, editing the file to "dark" and reloading changes nothing on screen (R5). The row says "light, not in your config", and `steg setting unset` returns to the file's value, but the design draws no way to clear an override from the window. Nothing is lost. decision-9 asks for this order.
