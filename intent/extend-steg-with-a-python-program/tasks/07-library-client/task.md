---
kind: task
step: 6
delivers: [R7, R8, R9, R10, R11, R14, R15]
depends: [05-plugin-logs]
size: 5
---
# Task: A script can call the API and follow events with the steg library

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

Plan step 6, first part: the library itself (R10, R11, R15's handler exception). Task `08-plugin-connection` does the server's side (proving a plugin, idle counting, exit on close, R7 to R9). Size 5: the framing and handshake are written a second time.

- `python/steg/wire.py` (new): the frames and control messages of decision-2 sections 3 and 7, and the socket-path rule of `crates/sdk/src/paths.rs`. Standard library only.
- `python/steg/client.py` (new): `steg.connect()`, `server.call("pane.split", ...)`, `@server.on("<event>")`, `server.run()`. It asks for the server's description (`api.list`) and refuses a method or event it does not name. One thread only reads the socket and hands events to a queue that handlers run from. An exception in a handler is printed with its traceback and the loop goes on. It sends `force` only when the caller passes it. It never starts a server. In a script it sends `STEG_SESSION`, `STEG_TAB` and `STEG_PANE` when set, as the CLI does.
- **Wire test.** `crates/server/tests/python_wire.rs` (new) runs `wire.py` through `uv run --no-project --no-config --python ">=3.14"`, never a bare `python3`: it decodes frames the sdk encodes, and the sdk decodes what it encodes, a socket path included.
- A script imports the library from the folder `server show` prints; the server already writes `python/steg/*.py` there (include any new file in `crates/steg/src/main.rs`).
- Settle doc-12's first open question and doc-16's: the library exists and is pure Python.

Try it: a script that lists sessions, and one that subscribes to `pane.exited` and sets the session's colour.

## Done when

- `crates/steg/tests/plugins.rs` (new): a script given `server show`'s folder calls a method and follows an event; with no socket it fails and starts no process.
- A plugin that declares nothing imports `steg` and gets the server's copy, even with a `steg` of another version in its dependencies.
- `crates/server/tests/python_wire.rs` passes both directions.
- `just test-python` covers: an unknown method or event is refused, a sleeping handler does not stop events being read, `force` is sent only when passed.
- A handler's exception appears in the plugin's log and the plugin keeps running.
- doc-12 and doc-16 no longer hold the open question.
- `just check` passes.
