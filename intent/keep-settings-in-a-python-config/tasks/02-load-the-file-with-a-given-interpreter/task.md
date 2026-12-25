---
kind: task
step: 1
delivers: [R2, R5, R6]
depends: [01-values-from-a-file-beneath-the-overrides]
size: 3
---
# Task: The server loads a config file with an interpreter it is given

## What to build

Part of plan Step 1: the Python loader and the server's load at start, with an interpreter the caller gives. The shipped server still loads no file. Read plan Step 1 and R2, R5 and R6 in the spec first (`intent/keep-settings-in-a-python-config/`).

- `python/steg/config.py` (new) builds the `Config` dataclass from a list of fields the server hands it (name with `-` written `_`, kind, choices), so the registry (`steg_sdk::settings()`) is not restated in Python.
- `python/steg/load.py` (new) creates the module `steg` from that source, compiles the file's text with its real path, runs it, and writes one JSON reply on a descriptor it duplicated before pointing standard output elsewhere. The reply is either the fields the file set, with their line numbers and the closing line of the `steg.Config(...)` call (read with `ast`, for R19), or the error with its traceback and line. It catches `BaseException`, so `sys.exit` is an error. No `config`, a `config` that is not a `steg.Config`, and an unknown field are errors.
- The server holds both files with `include_str!` and writes neither to disk.
- `tools/src/steg_tools/affected.py` learns that `python/` belongs to `steg-server`, with a test in `tools/tests/unit/test_affected.py`.
- `crates/server/src/paths.rs` gains the one function for steg's config folder: `$XDG_CONFIG_HOME/steg` from `LoginShell::base_env`, else `.config/steg` under the login home; an empty value counts as unset. The file is `config.py` there. Later theme work calls the same function.
- `crates/server/src/config_file.rs` (new) takes the path and an interpreter, reads the file's text and passes it to the loader, run with `-I -B`, standard input closed and the working directory the login home. No file means return at once. Python booleans and integers arrive as JSON and are written as the wire's text, then go to `Settings::load`.
- `ServerConfig` (`crates/server/src/config.rs`) gains where the config is and which interpreter runs it, off by default. `crates/server/src/listen.rs` loads after `Runtime::new` and before the accept loop, and gives what changed to `settings_changed_locked`. A failed load leaves the defaults and is silent.

## Standing limits

- Run project commands only through `just`. Do not launch the app in a window, inject input or touch the clipboard; the headless `just capture-scenario` is allowed.
- No test or capture writes the developer's own `config.py`. New tests use `ServerConfig` or `fixture_server` with a throwaway home, never the shipped `steg` binary, which reads the real one.

## Done when

- `crates/server/tests/config.rs` (new) runs a real Python against a throwaway home: every registry entry is accepted by the loader, and a value `setting set` refuses is refused from a file.
- A test shows the first request sees the file's value, and that a file which raises, exits or names an unknown field leaves every default.
- A test shows a file's own `print` does not spoil the reply.
- With `ServerConfig::default()` no file is read and no process is started.
- If `scrollback-lines` is on `main`, a server test shows `scrollback_lines=50000` in the file in force at start: a new pane gets that limit.
- If `program-clipboard` is on `main`, a server test shows `program_clipboard="off"` in the file holds at start, and `unset` of an override returns to it.
- `tools/tests/unit/test_affected.py` shows a change under `python/` selects `steg-server`.
- `just check` passes.
