---
kind: intent
author: Bruk Habtu
---
# Intent: A person can keep their settings in one Python file, check it, and reload it

## Problem

An agent drafted this intent from steg's own documents and code. Bruk has not described this problem or these outcomes in his own words for it; merging it is how he accepts them. Its basis is that accepted requirements ask for it (M2: R40, R47, R48, R72, R73), and R80 and decision-9 settle how it meets the settings palette.

There is no config file. A setting changed from the palette or with `steg setting` is an override the server remembers, and `docs/spec/doc-2 - Spec-CLI.md` says it holds "until changed again or until the server stops". So every setting is forgotten when the server stops, and nothing shows how the present values differ from what the person wants to keep.

What the accepted documents already say:

- R40: "Configuration is a Python file in steg's config directory that builds a config object, a dataclass. It is data".
- R48: "The config can be validated without applying it, and reloaded without restarting the server or ending a session. A config with errors leaves the previous one in force."
- decision-9, decided by Bruk on 2026-11-15: the Python config is the only file; a setting changed in the palette "lasts for this run of the server" and is "an override on top of the config"; "steg never writes to the config file"; "When a value differs from the config, the palette says so, and an action opens the config at the right place with the line to add."
- The Settings card in the Design artifact (decision-10), `project/States.dc.html`: the settings "are the same values the Python config file sets", a row that differs says so beside its value, "for example \"light, not in your config\"", and the palette has a row "Settings: Open the config file".
- doc-2 names the commands `config check` and `config reload` as later additions.

## Proposed outcome

- A person can write one Python file with their settings, and after the server stops and starts again those values are in force.
- A person can check the file for mistakes without applying it.
- A person can reload the file without restarting the server or ending a session, and an open window shows the new values.
- A file with errors leaves steg working, with the previously loaded config still in force, and says what is wrong.
- The palette marks a setting whose value differs from the file.
- From the palette, a person can open the file, and for a setting that differs, open it at the place for the line to add, with that line shown.
- Steg never writes to the file.
- With no file, steg works as it does today.

## Affected users and systems

- Bruk, using the app's window and the `steg` CLI.
- Coding agents in steg's panes, which reach the same commands through the CLI.
- The settings the server remembers today (the `appearance` entry, and any added before this is built).
- The layers this is expected to touch: Python (the file), steg-sdk (the setting registry and the API description), steg-kernel (overrides), steg-server (loading and reloading), steg (the commands), steg-app and steg-ui (the palette's rows).

Not part of this intent: what key bindings, key modes, viewers and plugins listed in the file then do (R28, R30, R31, R41, R69). R40 puts them in the same file.

## Constraints

- The server, the app and built-in bindings work on a host with no Python installed; Python is needed only once there is a config file or a plugin (R47).
- No Python runs inside the server or the app (R72).
- A key press never waits on Python (R73).
- Steg is fully usable with no config file (R22).
- Checking or reloading the file ends no session (R48).
- Steg never writes to the config file (decision-9).
- There is no settings window and no second settings file (R80, decision-9).
- Anything the palette can do with the config, the CLI can do through the same API (doc-1, principles 1 and 3).

## Open questions

### Q1: What are the config's fields, and which of them are settings?

R40 lists key bindings, key modes, viewers and plugins, and names no settings, while decision-9 and the design say the settings are values the file sets. doc-12 leaves the fields open. Recommendation: the file can set every entry of the server's setting registry, under the same names and accepting the same values, and each other intent that adds something to the file adds its own field.

The design's App page (`project/App.dc.html`) draws the file as `~/.config/steg/config.py` with module assignments: `steg.theme`, `steg.bar`, `steg.font`, `steg.font_size`. R40 asks for a dataclass config object, and the server's registry calls the theme setting `appearance`. The spec must say which form and names win, and the owner accepts the departure.

### Q2: How is the file evaluated?

doc-12 leaves this open and offers "most simply a short-lived process at load and reload that hands its data to the server". Recommendation: take that. It meets R72 and R73.

### Q3: Where do overrides live once there is a file, and what does a reload do to them?

doc-12 records that it does not yet say this. decision-9 says an override lasts for this run of the server and sits on top of the config. Recommendation: the server keeps overrides in memory as today, a restart drops them, and a reload keeps them.

### Q4: Which Python runs the file, and what happens on a Mac with no uv or no suitable Python?

doc-1 says Python 3.14 or later. R45 has uv resolve plugins' dependencies, and nothing says whether the config file needs uv too. Recommendation: if there is a file and it cannot be run, steg works with its defaults and says what is missing.

### Q5: What is in force when the file is broken and nothing was loaded before it?

R48 covers a broken file only when there is a previous config, and a server that has just started has none. Recommendation: the defaults, with the error shown.

### Q6: Where does a person see what is wrong with the file?

`config check` and `config reload` can print it, but the file is also read when the server starts, with nobody waiting on a command. Recommendation: the spec says how the CLI and the window each show the last load's error, and takes any new appearance from the design artifact rather than inventing it.

### Q7: What opens the file, and at which line?

The design's card says the last row "opens it in a pane" and names no program. Recommendation: a new pane running the person's editor from their environment; the spec says what happens when none is set, and when there is no file yet. With no file, steg writing a starter one would break "steg never writes to the config file".

### Q8: Does this wait for the rest of M2?

The release table puts the config in M2, while R80's remembered settings are M1 and M1 requirements are still unbuilt, such as more than one window (doc-10 R20) and the kitty keyboard protocol (doc-9 R14). Recommendation: keep it M2; this intent records it and asks for no change of order.
