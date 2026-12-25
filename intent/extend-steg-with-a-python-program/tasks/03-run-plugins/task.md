---
kind: task
step: 3
delivers: [R1, R4, R5, R6, R8, R13, R24]
depends: [02-plugin-list]
size: 5
---
# Task: A listed plugin starts with the server and stops with it

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

**Must be on `main`, built, first** (another intent's work; if it is not, stop and say so): `keep-settings-in-a-python-config` (its uv lookup) and the log slice of `know-when-the-server-is-old-or-failing` (the state folder rules in `crates/server/src/log.rs`), both built.

Plan step 3, first part: the command, the environment, supervision and states. Task `04-plugin-environments` does the rest of the step (changed declarations, lock files and the proof of R4 to R6). Size 5: real processes, threads and an outside program (uv).

- **The command.** A pure function in `crates/server/src/plugins.rs` (new) builds it from the config entry, the uv path, the login environment and the plugin's directories. The uv path is the one `keep-settings-in-a-python-config` R11 finds on a new shell pane's `PATH`; write no second lookup. The entry file is the path, or `<folder>/__main__.py`.
  - With a PEP 723 block: `uv run --no-project --no-env-file --python ">=3.14" --script <entry>`. No `--exact`: it would resolve again on every start.
  - With no block: `uv run --no-project --no-env-file --isolated --python ">=3.14" -- python <entry>`.
- **The environment** is the login environment (`crates/server/src/login_env.rs`) less `VIRTUAL_ENV`, every `PYTHON*` variable and every variable `crates/server/src/env.rs` gives a pane (export their names from there; `STEG_ZDOTDIR` and `ZDOTDIR` only where steg set them), plus `PYTHONPATH` (the library), `PYTHONPYCACHEPREFIX` in a directory steg owns, `PYTHONUNBUFFERED=1`, `STEG_SERVER`, `STEG_PLUGIN_NAME` and `STEG_PLUGIN_TOKEN` (16 random bytes, new for each start). The working directory is the plugin's own state directory, never its folder.
- **The library's files.** `crates/steg/src/main.rs` includes `python/steg/*.py` with `include_str!` and passes them in `ServerConfig` (`crates/server/src/config.rs`). The server writes them at start to a per-socket directory under its state folder.
- **Supervision.** Each plugin starts on its own thread after the server is listening (`crates/server/src/listen.rs`), so no request waits for the lookup or for uv. Each child has its own process group. Stop is SIGTERM to the group, then SIGKILL after the server's `force_grace`; `server stop` and the idle stop go through it. With no plugin listed nothing is looked for. The supervisor never restarts a plugin. Standard output and error go to the null device until task `05-plugin-logs`.
- **State** in `plugin.list`: `starting` from spawn (until the library's connection exists a live plugin stays `starting`), `stopped` on exit 0 or when steg ends it, `failed` on any other exit or when it could not be started. A missing uv, or one that cannot give a Python, gives `failed` with a message naming what was looked for and where.

Server tests run real uv with a temporary state folder and cache, `UV_NO_CONFIG=1`, `UV_PYTHON_DOWNLOADS=never` and `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` set to a closed port; the only doubles are a fake uv for slowness and absence.

If `read-reference-docs-for-the-cli-and-api` is built on `main` when this is built: run `just generate-reference` and commit the pages. If `crates/sdk/src/environment.rs` is there, add `STEG_PLUGIN_NAME`, `STEG_PLUGIN_TOKEN`, the `PYTHON*` and `UV_*` names and any other capitals-and-underscores literal this task writes to its table, or to its test's list of names that are not variables.

Try it: list a script that loops and one that exits 1, restart the server, run `steg plugin list`, then `steg server stop` and check neither process is left.

## Done when

- `crates/server/tests/plugins.rs`: a listed file and a listed folder run (the folder's `__name__` is `__main__`), and an unlisted file beside them never runs.
- A unit test of the command and environment shows the variables removed and added as above.
- A test shows a plugin that starts a child and ignores SIGTERM is gone with its child after `server stop` and after an idle stop.
- With no uv, then with a fake uv that cannot give a Python, the state is `failed` with the message; with nothing listed the lookup is never called.
- Server start does not wait for uv: a test with a sleeping fake uv and a looping plugin answers at once, and a pane takes input and returns output.
- `just check` passes.
