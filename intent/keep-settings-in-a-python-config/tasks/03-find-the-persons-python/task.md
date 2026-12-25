---
kind: task
step: 2
delivers: [R1, R3, R4, R10, R11, R13, R15]
depends: [02-load-the-file-with-a-given-interpreter]
size: 3
---
# Task: The server finds the person's Python under one deadline

## What to build

Part of plan Step 2: which Python runs the file, and the time limit. The shipped server still loads no file; task 04 turns it on. Read plan Step 2 and R10, R11 and the plan's first risk in the spec first (`intent/keep-settings-in-a-python-config/`).

All in `crates/server/src/config_file.rs` unless named:

- `PATH` from the person's interactive login shell: `capture_login_environment` in `crates/server/src/login_env.rs` gains an interactive variant (`-l -i -c`), with the same marker, deadline and group kill. Panes keep the non-interactive capture. Return the whole captured environment, since task 06 reads `VISUAL` and `EDITOR` from it.
- The interpreter: `uv python find --system --no-project --no-python-downloads '>=3.14'`; without uv, a `python3` on that `PATH` that reports 3.14 or later. `--system` is needed, since `--no-project` does not stop uv taking a `.venv` in the working directory or a parent of it.
- uv and the loader both run with the working directory set to the login home, never the server's own. Both get the login environment with that `PATH`, and no `VIRTUAL_ENV` or `PYTHON*`.
- Neither found is an error naming uv, `python3` and 3.14.
- One deadline of 3 s over the shell, the lookup and the run, each in its own process group, killed when done or late, success included. Identity (2 s), environment (3 s) and this load (3 s) stay under the 10 s handshake limit. The 3 s is the spec's number and is not raised without the owner.
- `ServerConfig`'s interpreter can now be "find it", beside a given one.

Risk (C4): an interactive shell with no terminal can be slow, noisy or stop when in a background process group. Try it by hand first. If it stops, start it in its own session (`setsid` before `exec`, in one small `unsafe` block with its reason).

## Standing limits

- Run project commands only through `just`. Do not launch the app in a window, inject input or touch the clipboard; the headless `just capture-scenario` is allowed.
- No test or capture writes the developer's own `config.py`. New tests use `ServerConfig` or `fixture_server` with a throwaway home, never the shipped `steg` binary, which reads the real one.

## Done when

- `crates/server/tests/config.rs`: a shim on a `PATH` added only in the throwaway `.zshrc` is the interpreter used, and one in the server's own environment is not.
- A test shows uv's arguments forbid downloads and ask for a system Python.
- A test shows a file that sleeps fails near 3 s and its child process is gone.
- A `PATH` with neither uv nor a new enough `python3` gives an error naming both and 3.14.
- With no file, a `PATH` shim for `uv` and `python3` that leaves a marker leaves none.
- The pull request says what was tried by hand with the interactive shell.
- `just check` passes.
