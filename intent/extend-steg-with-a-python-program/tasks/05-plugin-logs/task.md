---
kind: task
step: 4
delivers: [R13, R15]
depends: [03-run-plugins]
size: 3
---
# Task: Plugin logs, and plugin show

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

**Must be on `main`, built, first** (another intent's work; if it is not, stop and say so): The log slice of `know-when-the-server-is-old-or-failing` (R14 to R22), built.

Plan step 4: R13's `show` and R15's log for output and uncaught tracebacks. A handler's exception comes with task `07-library-client`, an action's with task `10-run-action`.

- **Logs.** In `crates/server/src/plugins.rs`, read standard output and error through pipes as they arrive and append them to `plugins/<server log name>/<name>.log` under the state folder, 1 MiB with one earlier file, using the functions of `crates/server/src/log.rs` (make them public to the crate if need be). The log is not cleared at the next start.
- **Last error**: the last Python traceback in the recent output, or the last lines when a process failed without one. Finding it is a pure function.
- **API and CLI.** `plugin.show` beside `plugin.list` (`methods/plugin.rs`, `record.rs`, `dispatch/plugin.rs`) with name, path, state, exit code, last error, recent output and log path. `server show` gains the library's folder (`methods/server.rs`, `dispatch/server.rs`).
- Add `plugin show` to doc-2.

If `read-reference-docs-for-the-cli-and-api` is built on `main` when this is built: run `just generate-reference` and commit the pages and, if `crates/steg/tests/reference_marks.rs` is there, give each new method parameter an entry in its table (a case that shows its effect, or a pointer to its mark). Add any mark the tests ask for on the new reply fields.

Try it: list a script that prints a line and raises, restart the server, run `steg plugin show`.

## Done when

- `plugin show` gives the exit code, traceback, recent output and log path of a plugin that raised.
- Tests show log modes 0600 in a 0700 folder, the size limit holding under a flood, the log kept after exit, and separate logs for two sockets.
- `server show` prints the library's folder.
- doc-2 names `plugin show`.
- `just check` passes.
