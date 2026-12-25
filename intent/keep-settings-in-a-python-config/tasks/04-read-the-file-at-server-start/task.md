---
kind: task
step: 2
delivers: [R1, R3, R4, R10, R11, R13, R15]
depends: [03-find-the-persons-python]
size: 3
---
# Task: The file is read when the server starts

## What to build

Part of plan Step 2: the ownership check, and turning the load on. After this a person can write `config.py`, restart the server, and see the window and `steg setting show appearance` follow it. A broken file, or no Python, gives the defaults with no message until task 05. Read plan Step 2 and R1, R3, R4, R13 and R15 in the spec first (`intent/keep-settings-in-a-python-config/`).

- `crates/server/src/config_file.rs`: the ownership and mode check of R15 on the file, its folder and, after resolving a symlink, the target and its folder. Each is owned by the person or root and not writable by group or others. It runs before the text is read, so what was checked is what runs. A refusal names the path.
- `run_server_start` in `crates/steg/src/main.rs` and `crates/steg/tests/fixtures/fixture_server.rs` set `ServerConfig`'s config, with the interpreter found as in task 03.
- `crates/steg/tests/cli_config.rs` (new): `crates/steg/Cargo.toml` gives it a `[[test]]` entry with `required-features = ["fixtures"]`, and `--test cli_config` is added to the fixtures line of `check-packages` in `justfile`.

Once a real `config.py` exists, tests that start the shipped `steg` binary read it. An existing test that fails for that reason moves to the fixture; it gets no override.

## Standing limits

- Run project commands only through `just`. Do not launch the app in a window, inject input or touch the clipboard; the headless `just capture-scenario` is allowed.
- No test or capture writes the developer's own `config.py`. New tests use `ServerConfig` or `fixture_server` with a throwaway home, never the shipped `steg` binary, which reads the real one.

## Done when

- Unit tests cover the check over owner and mode; `crates/server/tests/config.rs` refuses a group-writable file, folder and symlink target, and loads a sound symlink.
- `cli_config.rs` with `fixture_server`: write the file, start, the first `setting show` is the file's value; stop, start, the same.
- `cli_config.rs`: `fixture_server` started from a folder below one holding a `.venv` whose `python` leaves a marker leaves no marker.
- A test shows the file is found under a throwaway home and under `XDG_CONFIG_HOME` from its login profile, and one set only in the server's own environment is ignored.
- After a start, the config folder lists what it did before and the file's bytes and time are unchanged.
- The existing tests pass, and `just check` passes.
