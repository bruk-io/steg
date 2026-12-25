---
kind: task
step: 3
delivers: [R7, R8, R9, R10, R12, R14, R16]
depends: [05-config-check-and-reload]
size: 3
---
# Task: Show where the file is, how the load went and which editor opens it

## What to build

Part of plan Step 3: `steg config show`, with the editor it would open. Read plan Step 3 and R16, R12 and R22 in the spec first (`intent/keep-settings-in-a-python-config/`).

- `crates/sdk/src/description/methods/config.rs` describes `config.show`; `crates/sdk/src/record.rs` gets the show record: path, present, loaded, error, error line, earlier config in force, editor (`ValueKind::Argv`), takes a line. Fields a server does not send are read as absent.
- `crates/server/src/dispatch/config.rs` (new) builds the record; the method goes to the config thread and joins `INTERCEPTED_BEFORE_DISPATCH`. A load at server start reports here too.
- `crates/server/src/editor.rs` (new), pure: split `VISUAL`, else `EDITOR`, as a shell splits words, with quotes and no expansion; and say whether the program's base name is `vi`, `vim`, `nvim`, `emacs`, `emacsclient`, `nano`, `micro` or `kak`.
- The two variables come from task 03's interactive capture, read on the first `config show` and again on each `reload`. A failed read reports no editor.
- `crates/steg/src/cli/output.rs` changes only if the list field does not print readably.
- doc-2 gains `config show`.

## Standing limits

- Run project commands only through `just`. Do not launch the app in a window, inject input or touch the clipboard; the headless `just capture-scenario` is allowed.
- No test or capture writes the developer's own `config.py`. New tests use `ServerConfig` or `fixture_server` with a throwaway home, never the shipped `steg` binary, which reads the real one.

## Done when

- Unit tests in `editor.rs` cover quotes, no expansion, `VISUAL` over `EDITOR`, neither set, each listed editor and one unlisted.
- `crates/steg/tests/cli_config.rs`: `config show` and `--json` after a good start, a failed one and a kept config, with `VISUAL` set in the throwaway `.zshrc`.
- With no file, `config show` reports no error and the path it would read, and runs no Python.
- doc-2 lists `config show`, and `just check` passes.
