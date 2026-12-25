---
kind: task
step: 6
delivers: [R7, R8, R9, R10, R11, R14, R15]
depends: [07-library-client, 06-reload-plugins]
size: 5
---
# Task: A plugin connects as itself and does not keep the server up

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

Plan step 6, second part: R7, R8's library half and R9. Size 5: idle counting can stop a server under a connected window if it subtracts twice.

- **Handshake.** `ClientHello` in `crates/sdk/src/wire/handshake.rs` gains one optional key, the token, carried into `Handshake::Accept`; `PROTOCOL_VERSION` stays. `crates/server/src/connection.rs` matches it to a live entry and records the connection as that plugin's, with kind `plugin` and the name as label. The library sends it and takes `STEG_PLUGIN_TOKEN` out of `os.environ` as it connects.
- **States.** `running` while connected, `disconnected` if the process lives with its connection lost (a plugin that stops reading is closed by the bounded queue of `outbound.rs`). Each change sends `plugin.changed`.
- **Idle.** An accepted connection is counted before its hello is read, so `connection.rs` sends a new `ConnectionEvent` when a hello proves a plugin, `crates/server/src/idle.rs` takes it off the count, and its disconnect is not subtracted again. Only a proven plugin is left out: a client that merely says `plugin` still counts.
- **Exit.** When the connection closes, a plugin process exits, after a short grace even if a handler is stuck.
- **R14.** A plugin's hang holds up neither the server nor anyone's input. This is the first task where all three cases exist, so it proves it: a plugin that loops, one that connects and never reads its socket (write it against `wire.py`, with no reader thread), and one whose start is held by a sleeping fake uv. The fake sleeps for that plugin only and passes the others to the real uv.
- A plugin has no default target, so a call that acts names what it acts on.
- doc-14: the hello's optional key. doc-8 R99: plugins do not keep an on-demand server running.

If `read-reference-docs-for-the-cli-and-api` is built on `main` when this is built: run `just generate-reference` and commit the pages (the hello gains a key). If `crates/sdk/src/environment.rs` is there, any variable name this task writes in Rust goes in it.

Try it: list a plugin that subscribes to `pane.exited`, run `steg client list` and `steg plugin list`.

## Done when

- `crates/server/tests/plugins.rs`: a plugin calls a method and receives an event; `client list` shows it as `plugin` with its name; a call with no target is refused.
- With a short idle time an on-demand server with only a connected plugin stops and the plugin is gone; unit tests in `idle.rs` include a self-declared `plugin` being counted and no double subtraction.
- `crates/steg/tests/plugins.rs`: after `kill -9` of the server a library plugin exits, with a handler stuck too.
- `plugin list` shows `running` and `disconnected` in those cases.
- R14, in `crates/server/tests/plugins.rs`: with the three plugins above listed, server start and `config reload` answer at once and a pane takes input and returns output; the one that never reads ends up `disconnected`.
- R14, by a person: typing in the window with the looping plugin listed is not held up; the pull request records it.
- A plugin's child does not see `STEG_PLUGIN_TOKEN`.
- doc-14 and doc-8 R99 are updated.
- `just check` passes.
