---
kind: task
step: 4
delivers: [R17]
depends: [02-load-the-file-with-a-given-interpreter]
size: 3
---
# Task: Settings say how they differ from the file

## What to build

Plan Step 4. Read plan Step 4 and R17 in the spec first (`intent/keep-settings-in-a-python-config/`).

- `SettingRecord` (`crates/sdk/src/record.rs`) and `setting_fields` (`crates/sdk/src/description/methods/setting.rs`) gain `file`, `differs`, `line` and `line_number`, all defaulted when absent so a new app reads an old server.
- `crates/kernel/src/setting.rs` works them out with no I/O, keeping the line numbers task 02's loader returns. `file` is empty when the file names none. `differs` compares the value in force with the file's, or the default when the file names none, and is false when no config is loaded.
- `line` is `appearance="light",` for the value in force, in Python's form for its kind. `line_number` is the field's line, else the `steg.Config(...)` call's closing line. With no call seen, the line is `config.appearance = "light"` and the number is one past the file's end, so what is shown is still valid where it is put.
- `crates/server/src/dispatch/setting.rs` fills the record. `setting list` and `setting show` print the fields.

## Standing limits

- Run project commands only through `just`. Do not launch the app in a window, inject input or touch the clipboard; the headless `just capture-scenario` is allowed.
- No test or capture writes the developer's own `config.py`. New tests use `ServerConfig` or `fixture_server` with a throwaway home, never the shipped `steg` binary, which reads the real one.

## Done when

- Kernel unit tests cover each case of `differs`, `line` and `line_number`, including boolean and integer forms and no config loaded.
- `crates/server/tests/dispatch/setting.rs` checks the four fields.
- A record without the four fields still decodes.
- `just check` passes.
