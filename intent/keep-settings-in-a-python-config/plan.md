---
kind: plan
---
# Plan: A person can keep their settings in one Python file, check it, and reload it

Nothing has to land first. No decision record changes. `appearance` is the only setting on `main`, so every step is built and proved with it, and written over the registry (`steg_sdk::settings()`), which gives a later setting its field in the file. A later setting with a narrower range of values, or something to do when its value changes, adds that to the two places named below.

This work owns what neighbouring specs share: `steg.Config` and the module `steg` (`python/steg/`, which `extend-steg-with-a-python-program` grows into its library and `bind-your-own-keys` adds a field to), the lookup of uv and Python (plugins reuse it), the palette's error report (R23, which `bind-your-own-keys` R10 adds to), and the mark and keeping row every settings row gets. Each is written once, for them to call.

It also owns load and reload, and two things every way of changing a setting goes through:

- **One value check.** A kernel function takes a setting's name and a value's wire text. `set` and `load` both call it, so a file cannot set what `setting set` refuses. It checks the kind (`accepts`) and then any check of that setting alone, such as the ranges `choose-the-terminal-font-and-text-size` and `keep-more-scrollback` add.
- **One place a change is applied.** A runtime function, `settings_changed_locked` in `crates/server/src/runtime/config.rs`, is given each setting whose value changed, with the value before. It sends `setting.changed`, and `set`, `unset`, the load at start and `config reload` all call it. `keep-more-scrollback` calls its `apply_scrollback_limit_locked` from there and `turn-off-programs-copying-to-the-clipboard` its `program_clipboard_changed`. `choose-terminal-colour-themes` reads theme files in the load, before anything is applied, and adds a theme setting whose colours changed to that list. Whichever of these lands second makes the call.

The config folder is found by one function in `crates/server/src/paths.rs`, which `choose-terminal-colour-themes` calls for its `themes/` folder.

## Files that change

- python/steg/config.py (new)
- python/steg/load.py (new)
- tools/src/steg_tools/affected.py
- tools/tests/unit/test_affected.py
- crates/sdk/src/description/methods/config.rs (new)
- crates/sdk/src/description/methods/mod.rs
- crates/sdk/src/description/methods/nouns.rs
- crates/sdk/src/description/methods/errors.rs
- crates/sdk/src/description/methods/setting.rs
- crates/sdk/src/description/methods/tests.rs
- crates/sdk/src/description/shapes.rs
- crates/sdk/src/record.rs
- crates/sdk/src/lib.rs
- crates/kernel/src/setting.rs
- crates/server/src/config.rs
- crates/server/src/paths.rs
- crates/server/src/config_file.rs (new)
- crates/server/src/editor.rs (new)
- crates/server/src/login_env.rs
- crates/server/src/listen.rs
- crates/server/src/connection.rs
- crates/server/src/lib.rs
- crates/server/src/dispatch/mod.rs
- crates/server/src/dispatch/config.rs (new)
- crates/server/src/dispatch/setting.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/config.rs (new)
- crates/server/src/runtime/events.rs
- crates/server/tests/config.rs (new)
- crates/server/tests/dispatch/setting.rs
- crates/steg/src/main.rs
- crates/steg/src/cli/output.rs
- crates/steg/Cargo.toml
- crates/steg/tests/fixtures/fixture_server.rs
- crates/steg/tests/cli_config.rs (new)
- crates/app/src/actions.rs
- crates/app/src/palette.rs
- crates/app/src/config_file.rs (new)
- crates/app/src/lib.rs
- crates/app/src/window.rs
- crates/app/src/window/attachment_tests/palette.rs
- crates/app/src/window/attachment_tests/palette/config.rs (new)
- crates/app/scenarios/palette-config-differs.toml (new)
- crates/app/scenarios/palette-config-error.toml (new)
- justfile
- docs/spec/doc-2 - Spec-CLI.md

## Order of work

### Step 1: The server holds a file's values, loaded by an interpreter it is given
- delivers: R2, R5, R6

Groundwork for step 2. The shipped server does not load a file yet.

**Python.** `python/steg/config.py` builds the `Config` dataclass from a list of fields the server hands it (name with `-` written `_`, kind, choices), so the registry is not restated in Python. `python/steg/load.py` creates the module `steg` from that source, compiles the file's text with its real path, runs it, and writes one JSON reply on a descriptor it duplicated before pointing standard output elsewhere, so the file's own `print` cannot spoil it. The reply is either the fields the file set, with their line numbers and the closing line of the `steg.Config(...)` call (read with `ast`, for R19), or the error with its traceback and line. It catches `BaseException`, so `sys.exit` is an error. The server holds both files with `include_str!` and writes neither to disk. `tools/src/steg_tools/affected.py` learns that `python/` belongs to `steg-server`, with a test, so `just test` does not select nothing for a Python-only change.

**Server.** `crates/server/src/paths.rs` gains the one function for steg's config folder: `$XDG_CONFIG_HOME/steg` from `LoginShell::base_env`, else `.config/steg` under the login home; an empty value counts as unset. `crates/server/src/config_file.rs` takes the path and an interpreter, reads the file's text and passes it to the loader, which is run with `-I -B`, standard input closed and the working directory set to the login home. No file means return at once (R4).

**Kernel.** `Settings` in `crates/kernel/src/setting.rs` gains the file's values beneath the overrides: `value_of` is override, else file, else default, and `unset` removes only the override. A `load` method validates every value with the check `set` uses (Python booleans and integers arrive as JSON and are written as the wire's text), applies all or none, and returns what changed. `set` and `unset` report their change the same way, and all three reach `settings_changed_locked`.

**Wiring.** `ServerConfig` gains where the config is and which interpreter runs it: off by default, so neither a shipped server nor an in-process test reads a real person's file. `crates/server/src/listen.rs` loads after `Runtime::new` and before the accept loop, so the first request sees the values. A failed load leaves the defaults. It is silent: nothing reports it until step 3.

R6's second half, a steady focused cursor while `cursor-animation` is off, belongs to whichever change adds that setting: `the-cursor-animates-by-default` task `06-the-cursor-animation-setting-end-to-end`, not yet built. Nothing here adds it.

`setting unset`'s summary in `crates/sdk/src/description/methods/setting.rs` and in doc-2 becomes "to the file's value, or its default".

### Step 2: The file is read when the server starts
- delivers: R1, R3, R4, R10, R11, R13, R15

A person can write `config.py`, restart the server, and see the window and `steg setting show appearance` follow it. A broken file, or no Python, gives the defaults with no message until step 3.

**Server**, all in `crates/server/src/config_file.rs` unless named:
- the ownership and mode check of R15 on the file, its folder and, after resolving a symlink, the target and its folder, before the text is read, so what was checked is what runs.
- `PATH` from the person's interactive login shell: `capture_login_environment` in `login_env.rs` gains an interactive variant (`-l -i -c`), with the same marker, deadline and group kill. Panes keep the non-interactive capture.
- the interpreter: `uv python find --system --no-project --no-python-downloads '>=3.14'`; without uv, a `python3` on that `PATH` that reports 3.14 or later. `--system` is needed: `--no-project` does not stop uv taking a `.venv` in the working directory or a parent of it. uv and the loader both run with the working directory set to the login home, never the server's own, which is that of whichever client started it. Both get the login environment with that `PATH`, and no `VIRTUAL_ENV` or `PYTHON*`. Neither found is an error naming both and the version.
- one deadline of 3 s over the shell, the lookup and the run, each in its own process group, killed when done or late, success included. Identity (2 s), environment (3 s) and this load (3 s) stay under the 10 s handshake limit.

**Turning it on.** `run_server_start` in `crates/steg/src/main.rs` and `fixture_server.rs` set `ServerConfig`'s config. `crates/steg/Cargo.toml` gives `cli_config` a `[[test]]` entry with `required-features = ["fixtures"]`, and `--test cli_config` is added to the fixtures line of `check-packages` in `justfile`.

### Step 3: Check, reload and show, from the command line
- delivers: R7, R8, R9, R10, R12, R14, R16

A person can check a file, reload it with the app open and watch the window change, and read what went wrong, the load at server start included. The server now remembers a failed load for `config show`, so R12's message reaches the person.

`crates/sdk/src/description/methods/config.rs` describes `config.check`, `config.reload` and `config.show`; `nouns.rs` gets the noun's line; `record.rs` gets the show record: path, present, loaded, error, error line, earlier config in force, editor (`ValueKind::Argv`), takes a line. `shapes.rs` and `errors.rs` gain `ErrorCode::BadConfig`, exit status 1, for `check` and `reload` of a bad file; its message carries the path, line and traceback. The CLI follows from the description; `crates/steg/src/cli/output.rs` changes only if a list field does not print readably.

`crates/server/src/runtime/config.rs` is one thread that owns loading and takes requests from a channel in the order asked, so two loads never overlap and the last asked is applied last. It runs no process under the state lock. `connection.rs` hands the three methods to it, as it does `pane.wait`, and it queues the reply on the connection's `Outbound`; they join `INTERCEPTED_BEFORE_DISPATCH` in `dispatch/mod.rs`, and `dispatch/config.rs` builds the records. `check` loads and discards. `reload` loads, calls `Settings::load` under the lock and gives what changed to `settings_changed_locked`, which broadcasts `setting.changed` through `events.rs`; a failure changes nothing and is kept with whether an earlier config is in force. A missing file clears the file's values. The window needs no change to follow a reload.

`crates/server/src/editor.rs`, pure: split `VISUAL`, else `EDITOR`, as a shell splits words, with quotes and no expansion; and say whether the program's base name is one of R22's eight. The two variables come from step 2's interactive capture, read on the first `config show` and again on each `reload`; a failed read reports no editor.

doc-2's noun table and command section gain `config check`, `reload` and `show`.

### Step 4: Settings say how they differ from the file
- delivers: R17

`SettingRecord` and `setting_fields` gain `file`, `differs`, `line` and `line_number`, all defaulted when absent so a new app reads an old server. The kernel works them out, with no I/O: `differs` is false when no config is loaded; the line is `appearance="light",` for the value in force, in Python's form for its kind; its number is the field's line, else the call's closing line. With no call seen, the line is `config.appearance = "light"` and the number is one past the file's end, so what is shown is still valid where it is put. `dispatch/setting.rs` fills the record.

### Step 5: Open the config file from the palette
- delivers: R20, R21, R22, R24

`crates/app/src/actions.rs` and `palette.rs` gain "Settings: Open the config file"; `window.rs` runs it. It is listed only with a window session open. The palette asks `config.show` when settings are listed. `crates/app/src/config_file.rs`, pure, builds the program from the reply: the editor's words, `+<line>` only when it takes one, then the path, each a separate argument; or `/usr/bin/printf`, `%s\n`, the message and the path. `window.rs` sends `tab.new` with the label `settings`, focused.

When there is no file, the folder may be missing and the editor could not save. The same function then prefixes `/bin/sh -c '(umask 022; mkdir -p -- "$1") && shift && exec "$@"' sh <folder>`, with the folder and editor as separate arguments. That is the one thing steg creates (R13), only when asked, and a CLI user does the same with `mkdir -p`, so no API is added.

### Step 6: The palette marks a setting that differs, and shows the line to add
- delivers: R18, R19

`palette.rs` reads `setting.list` when settings are listed. `value_of` returns the row's text, "light, not in your config" when it differs. The follow-up step gains, for a differing setting, a last row whose title is the line itself, drawn as `palette_row::Kind::Choice` with no swatch and no note; choosing it opens the file at `line_number` through step 5's function. Both are keyed by setting name, not written for the theme. The words and colours are the existing ones; nothing is added to `steg-ui`.

For the pictures, the capture needs a server with a throwaway config and never the person's: `justfile`'s `capture-scenario` starts the `fixture_server` binary with a throwaway home holding the scenario's config, as it already starts `zsh_server` for some scenarios.

The design draws neither this row nor its place (C2). Build to R19 as written; a later drawing is a later change.

### Step 7: The palette says the file has an error
- delivers: R23

From `config.show`'s error, the "Open the config file" row says at its far end that the file has an error, with the error's last line and line number, in the hint of `palette_row::Kind::Action`, which truncates; Return opens at that line. It takes a message and an optional line, so `bind-your-own-keys` can pass a binding error. This also waits on no answer (C2). `palette-config-error.toml` pictures it.

## Risks

- **Step 2 is the riskiest (C4).** An interactive shell started by a server with no terminal can be slow, noisy or try to take the terminal. In a foreground `steg server start`, a shell in a background process group may be stopped, which the deadline turns into an error. If so, start it in its own session (`setsid` before `exec`, in one small `unsafe` block with its reason); the group kill still reaches it. Try this by hand first. A heavy `.zshrc` or a cold uv can fail a good file at start; 3 s is the spec's number and is not raised without the owner.
- **Real config in local tests (C1).** Tests and captures that start the shipped `steg` binary will read the developer's own `config.py` once one exists, because R1 allows no other path. New tests use `ServerConfig` or `fixture_server` with a throwaway home. An existing test that fails for this reason is moved to the fixture, not given an override.
- **C1:** the file is code run with the person's rights. Steps 2 and 3 keep to one path, three moments, no watching and the ownership check.
- **C3:** built as the spec says, `steg.Config(appearance=...)`, not the drawing's module assignments.
- **C5:** an override hides an edit until `setting unset`; the mark in step 6 shows it.
- A person with umask 002 gets a group-writable file from their editor, which R15 refuses, naming the path.
- A file that starts a process in a new session can outlive the group kill, the same gap `capture_login_environment` accepts.
- A follow-up merge: `the-cursor-animates-by-default` task 06 touches `settings()` and `theme_setting.rs`; no file of it is planned here except through the registry.

## Proof

Python is run for real in server tests (CI installs uv and Python), with a temporary home, never mocked. Every UI step's pull request carries pictures.

- R1: `crates/server/tests/config.rs`: the file is found under a throwaway home and under `XDG_CONFIG_HOME` from its login profile; one set only in the server's own environment is ignored.
- R2: unit tests in `setting.rs`: `-` to `_`, booleans and integers, an omitted field. `config.rs`, with an interpreter the test gives: each registry entry is accepted by the real loader, and a value `setting set` refuses is refused from a file.
- R3: `crates/steg/tests/cli_config.rs` with `fixture_server`: write the file, start, the first `setting show` is the file's value; stop, start, the same.
- R4: `config.rs`: with no file and a `PATH` shim for `uv` and `python3` that leaves a marker, no marker appears, nothing differs and `show` has no error. The existing test suite passes unchanged.
- R5, R6: kernel unit tests for the three layers, unset, and reload keeping an override; `runtime/config.rs` tests that `set`, `unset` and a load each send `setting.changed` for what changed and nothing else. R6's cursor half is checked by the task that adds `cursor-animation`.
- R7: `cli_config.rs`: good and absent files exit 0 with no output; a raising one exits 1 with path and line; `setting show` is unchanged after each.
- R8: `config.rs`: a watcher sees `setting.changed`, a running program is still running, and removing the file returns the default. By hand: the open window changes.
- R9: `config.rs`, one case each: unreadable, raises, `sys.exit`, no `config`, unknown field, refused value, one good field beside a bad one, over the limit; with and without an earlier load.
- R10: `config.rs`: a sleeping file fails near 3 s and its child process is gone; `setting show` and pane output answer meanwhile; two reloads answer in order and the second's values stand.
- R11: `config.rs`: a shim on a `PATH` added only in the throwaway `.zshrc` is the interpreter used; one in the client's environment is not; uv's arguments forbid downloads and ask for a system Python. `cli_config.rs`: `fixture_server` is started from a folder below one holding a `.venv` whose `python` leaves a marker, and the marker never appears.
- R12: `config.rs`: a `PATH` with neither gives the message naming uv, `python3` and 3.14; an earlier config stays.
- R13: `config.rs`: after start, check and reload, the folder lists what it did before and the file's bytes and time are unchanged. App test: the wrapper is used only with no file.
- R14: `config.rs`: editing the file changes nothing until `reload`; the three methods take no path (description test).
- R15: unit tests for the check over owner and mode, and `config.rs` with a group-writable file, folder and symlink target; a sound symlink loads.
- R16: unit tests in `editor.rs`; `cli_config.rs`: `config show` and `--json` after a good start, a failed one and a kept config, with `VISUAL` set in the throwaway `.zshrc`.
- R17: kernel unit tests for each case of differs, line and number; `crates/server/tests/dispatch/setting.rs` for the fields.
- R18: app test in `palette/config.rs`: the row's text after listing. `palette-config-differs.toml` pictures it.
- R19: app test: the step's last row is the line and choosing it sends `tab.new` with that line number; the same scenario pictures it.
- R20: app test: the exact `tab.new` parameters, and no row without a session. By hand: `vim` opens, and saving with no folder beforehand works.
- R21: app test: the `printf` arguments. By hand: the pane stays and shows the path.
- R22: tests of the app's function with a path holding spaces, quotes and `;`, and of each listed editor and one unlisted.
- R23: app test for the row's text and Return; `palette-config-error.toml`.
- R24: the person runs, from the CLI, `config show`, `setting show appearance` and the `tab new` they give, and gets what the palette does; each app function reads only those replies.
