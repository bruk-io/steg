---
kind: plan
---
# Plan: A person can add their own Python program that reacts to steg and adds actions

An agent wrote this plan. It was read against `main` at ee68ec83.

## Files that change

- python/steg/__init__.py (new)
- python/steg/config.py (new)
- python/steg/wire.py (new)
- python/steg/client.py (new)
- python/tests/test_wire.py (new)
- python/tests/test_client.py (new)
- python/pyproject.toml (new)
- python/reference.py (new)
- crates/sdk/src/action.rs (new)
- crates/sdk/src/description/methods/action.rs (new)
- crates/sdk/src/description/methods/plugin.rs (new)
- crates/sdk/src/description/methods/mod.rs
- crates/sdk/src/description/methods/nouns.rs
- crates/sdk/src/description/methods/event.rs
- crates/sdk/src/description/methods/server.rs
- crates/sdk/src/record.rs
- crates/sdk/src/tree_event.rs
- crates/sdk/src/wire/handshake.rs
- crates/sdk/src/lib.rs
- crates/sdk/tests/python_wire.rs (new)
- crates/server/src/plugins.rs (new)
- crates/server/src/dispatch/plugin.rs (new)
- crates/server/src/dispatch/action.rs (new)
- crates/server/src/dispatch/mod.rs
- crates/server/src/dispatch/server.rs
- crates/server/src/runtime/actions.rs (new)
- crates/server/src/runtime/show.rs (new)
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/lifecycle.rs
- crates/server/src/runtime/events.rs
- crates/server/src/config_file.rs (new)
- crates/server/src/config.rs
- crates/server/src/connection.rs
- crates/server/src/idle.rs
- crates/server/src/listen.rs
- crates/server/src/env.rs
- crates/server/src/log.rs (new)
- crates/server/src/lib.rs
- crates/server/tests/plugins.rs (new)
- crates/server/tests/plugin_actions.rs (new)
- crates/steg/src/main.rs
- crates/steg/src/cli/connect.rs
- crates/steg/src/cli/watch.rs
- crates/steg/src/cli/output.rs
- crates/steg/src/reference.rs (new)
- crates/steg/examples/generate_reference.rs (new)
- crates/steg/tests/plugins.rs (new)
- crates/steg/tests/reference.rs (new)
- crates/app/src/actions.rs
- crates/app/src/palette.rs
- crates/app/src/window.rs
- crates/app/src/startup.rs
- crates/app/src/client.rs
- crates/app/scenarios/palette-plugin-action.toml (new)
- crates/ui/src/molecules/palette_row.rs
- tools/src/steg_tools/affected.py
- tools/tests/unit/test_affected.py
- justfile
- docs/spec/doc-2 - Spec-CLI.md
- docs/spec/doc-8 - Spec-server-and-sessions.md
- docs/spec/doc-12 - Spec-Python-config-and-plugins.md
- docs/spec/doc-14 - Spec-wire-protocol.md
- docs/spec/doc-16 - Spec-repository-architecture.md
- docs/reference/python.md (new)

## Order of work

### What must be on `main`, built, first

This work extends things other intents own. None of them is built at ee68ec83. Each file they create is marked (new) above; if it exists when a step starts, change it and do not make a second one.

| Before | Work | What this plan uses, and who owns it |
|---|---|---|
| Step 1 | `keep-settings-in-a-python-config` | `steg.Config`, the evaluation that hands data to the server (`crates/server/src/config_file.rs`), `config reload`, and the lookup of uv on a new shell pane's `PATH` (its R11). This plan calls that lookup and writes no second one. |
| Step 1 | `know-when-the-server-is-old-or-failing`, its log slice (R14 to R22) | the rules for the state folder, modes, refusing symlinks and one log per socket (its R18 and R20), in `crates/server/src/log.rs`. Plugin logs call the same functions, made public to the crate if need be. |
| Step 4 | `bind-your-own-keys` | `crates/sdk/src/action.rs`, `action.list`, its record, `action.changed`, and the app reading keys from the server |
| Step 4 | `bring-work-in-front-of-the-person` | sending one event to one client's subscription, past its filters (`crates/server/src/runtime/show.rs`). `action.invoked` uses the same function. |
| Step 7 | `read-reference-docs-for-the-cli-and-api` | the renderer, `just generate-reference` and its comparing test |

`keep-settings-in-a-python-config` supplies `steg.Config` to the config file from a program it feeds to Python. This spec makes that class part of the library. If its build puts `Config` in `python/steg/config.py` from the start, step 1 adds one field; if not, step 1 moves it there and the evaluation reads that file. There is one definition either way.

No decision record changes.

### Step 1: A listed plugin runs, and the person can see what it is doing
- delivers: R1, R4, R5, R6, R8, R13, R15, R24

Try it: list a script that prints a line, restart the server, run `steg plugin list` and `steg plugin show`.

- **Config.** `python/steg/config.py` gains `Plugin(name, path)` and `Config.plugins`, a list of them, empty by default. `crates/server/src/config_file.rs` reads the list as data. A name that is not lower-case letters, digits and hyphens, a name used twice, or a path that is neither absolute nor starts with `~` is a config error, so it changes nothing. `~` is the login environment's home.
- **The command.** A pure function in `crates/server/src/plugins.rs` (new) builds it from the entry, the uv path, the login environment and the plugin's directories. The entry file is the path, or `<folder>/__main__.py`.
  - With a PEP 723 block: `uv run --no-project --no-env-file --python ">=3.14" --exact --script <entry>`. uv keys a script's environment by its path, so two entries with the same declaration get two (tried with uv 0.12.15). `--exact` removes a dependency taken out of the declaration, and uv does not upgrade what already satisfies it (R6).
  - With `<entry>.lock` present, add `--locked`. Without it uv rewrites the person's lock file, which R5 forbids; with it a stale lock makes the plugin `failed` with uv's message and nothing written (tried).
  - With no block, uv would run the file in the shared base interpreter, which breaks R4. Use `uv run --no-project --no-env-file --isolated --python ">=3.14" -- python <entry>`: a fresh empty environment each start, nothing to resolve.
- **The environment** is the login environment (`crates/server/src/login_env.rs`) less `VIRTUAL_ENV`, every `PYTHON*` variable and every variable `crates/server/src/env.rs` gives a pane (export their names from there, `STEG_ZDOTDIR` and `ZDOTDIR` included only where steg set them), plus `PYTHONPATH` (the library), `PYTHONPYCACHEPREFIX`, `PYTHONUNBUFFERED=1` (so recent output is recent; the spec does not name it), `STEG_SERVER`, `STEG_PLUGIN_NAME` and `STEG_PLUGIN_TOKEN`, 16 random bytes made new for each start. The working directory is the plugin's own state directory, never its folder.
- **The library's files.** `crates/steg/src/main.rs` includes `python/steg/*.py` with `include_str!` and passes them in `ServerConfig` (`crates/server/src/config.rs`). The server writes them at start to a per-socket directory under its state folder, so the copy always matches the server.
- **Supervision.** `plugins.rs` starts each plugin on its own thread after the server is listening (`crates/server/src/listen.rs`), so no request waits for the lookup or for uv. Each child gets its own process group. Stop is SIGTERM to the group, then SIGKILL after the server's `force_grace`. `server stop` and the idle stop go through it. With no plugin listed nothing is looked for. A plugin is never restarted by the supervisor.
- **State.** `starting` from spawn until the plugin first connects, `running` while connected (step 3 adds the connection, so until then a live plugin shows `starting`), `disconnected` if the process lives with its connection lost, `stopped` on exit 0 or when steg ends it, `failed` on any other exit or when it could not be started. A missing uv gives `failed` with what was looked for and where.
- **Logs.** Standard output and error are read through pipes as they arrive and appended to `plugins/<server log name>/<name>.log` under the state folder, 1 MiB with one earlier file, by the functions of `log.rs`. The log is not cleared at the next start. The last error is the last Python traceback in the recent output, or the last lines when a process failed without one; finding it is a pure function.
- **API and CLI.** `plugin.list` and `plugin.show` in `crates/sdk/src/description/methods/plugin.rs`, their records in `record.rs`, the noun in `nouns.rs`, the arm in `crates/server/src/dispatch/plugin.rs`. The CLI follows the description. `server show` gains the library's folder (`methods/server.rs`, `dispatch/server.rs`).
- **Checks.** `python/pyproject.toml` and a `just test-python` recipe that `check` runs. `tools/src/steg_tools/affected.py` counts a change under `python/` as `steg-server`'s, so `steg` is selected with it, with a case in `tools/tests/unit/test_affected.py`.

### Step 2: A reload makes the running plugins match the config, and says when one changes
- delivers: R2, R3

Try it: keep `steg event watch --all` open, add and remove entries, run `steg config reload`.

A pure function in `plugins.rs` takes the old entries, their states and the new entries and answers what to stop, start and keep: new or not running is started, unlisted is stopped, a changed path is stopped then started, a running unchanged one is kept. It is called only after a load that succeeded, and `reload` answers without waiting for uv. Nothing watches any file. `plugin.changed` (name and state) goes into `methods/event.rs` and `tree_event.rs` and is broadcast from `runtime/events.rs`.

### Step 3: A plugin and a script can call the API and follow events
- delivers: R7, R9, R10, R11, R14

Try it: a plugin that subscribes to `pane.exited` and sets the session's colour; a script that lists sessions.

- **Library.** `wire.py`: the frames and control messages of decision-2 sections 3 and 7, and the socket-path rule of `crates/sdk/src/paths.rs`. `client.py`: `steg.connect()`, `server.call("pane.split", ...)`, `@server.on("<event>")`, `server.run()`. It asks the server for its description (`api.list`) and refuses a method or event it does not name. One thread only reads the socket and hands events to a queue that handlers run from. An exception in a handler is printed with its traceback and the loop goes on. It sends `force` only when the caller passes it. It never starts a server. It takes `STEG_PLUGIN_TOKEN` out of `os.environ` as it connects, so the plugin's children do not inherit it. When the connection closes, a plugin process exits, after a short grace even if a handler is stuck. In a script it sends `STEG_SESSION`, `STEG_TAB` and `STEG_PANE` when set, as the CLI does; a plugin has none of them.
- **Handshake.** `ClientHello` in `crates/sdk/src/wire/handshake.rs` gains one optional key, the token, carried into `Handshake::Accept`. `PROTOCOL_VERSION` stays. `crates/server/src/connection.rs` matches it to a live entry and then records the connection as that plugin's, with kind `plugin` and the name as label.
- **Idle.** An accepted connection is counted before its hello is read, so `connection.rs` sends a new `ConnectionEvent` when a hello proves a plugin, `idle.rs` takes it off the count, and its disconnect is not subtracted again. Only a proven plugin is left out; a client that merely says `plugin` still counts (R7).
- **A plugin that stops reading** is closed by the bounded queue of `outbound.rs`, as any subscriber is, and shows `disconnected`.
- **Wire test.** `crates/sdk/tests/python_wire.rs` runs `python3` on `wire.py`: it decodes frames the sdk encodes, and the sdk decodes what it encodes, a socket path included.

### Step 4: A plugin adds an action, and the command line lists and runs it
- delivers: R12, R13, R16, R17, R18, R23

Try it: `steg action list`, `steg action run git-tools:hello`.

- **Names.** Pure rules in `crates/sdk/src/action.rs`: `<plugin>:<name>`, both parts lower-case letters, digits and hyphens; a title of one line, at most 80 characters (the length is this plan's), with no control characters. No built-in name holds ":", so none can be taken.
- **Registry.** `plugins.rs` holds which connection registered which action. A second registration of a name replaces the first. Dropping the connection, or the process ending, removes them and sends `action.changed`.
- **Methods**, in `methods/action.rs`: `action.run` (name, `--pane`, `--timeout`), `action.register`, `action.unregister`, `action.finish`; `action.list`'s record gains `plugin`. All four are answered in `connection.rs` with `runtime/actions.rs`, outside `dispatch`, since they need the calling connection. Add them to `INTERCEPTED_BEFORE_DISPATCH` in `dispatch/mod.rs`, and route them the same when called through `api.call`. The last three fail with status 1 from a connection that is not a proven plugin, saying so.
- **Running.** `run` records a pending invocation with a new id and sends `action.invoked` (id, action, session, tab, pane) to the owner's subscription alone. The reply to the caller is queued when `action.finish` arrives, so no read loop blocks, the caller's own other requests included. It answers the result, the traceback as an error, or an error when the owner goes away first. It is sent once; nothing retries it. A name no running plugin holds is `no_such_target`; a built-in name's message says only plugin actions can be run. A connection of kind `plugin` is refused any action but one registered under its own proven name (R18).
- **Context.** With `--pane`, that pane and its tab and session; otherwise the caller's defaults; otherwise none.
- **CLI.** `--timeout` is kept by the client, as for a watch (`cli/connect.rs`, `cli/watch.rs`): it exits with the `TimedOut` status and says the action may still be running. `cli/output.rs` prints the returned value, and nothing for none.
- **Library.** `@server.action(name, title, key=None)`, the handler taking the context and returning a JSON value or None. It never reconnects or registers again: a lost connection ends the plugin.
- `plugin.list` gains the number of actions, and `plugin show` the refused keys of step 6, empty until then.

### Step 5: The palette offers plugin actions and runs them
- delivers: R19, R20

Try it: open the window, type `>` in the palette, choose the plugin's row.

- The window already reads `action.list` and follows `action.changed` (from `bind-your-own-keys`). `crates/app/src/palette.rs` appends a row for each record with a plugin, after the built-in ones, matched on its title as they are, with `steg_ui`'s `Kind::Action`: title at the plain weight, the key in a cap if it has one, then `plugin · <name>` as the hint. That is what the design draws (`project/Molecules.dc.html` card 05, "an action from a plugin", and `project/Organisms.dc.html` card 05, artifact version 1798168242-fe7a, read on 2026-12-25). Only the comment in `palette_row.rs` that says it is not drawn changes. The Icon set's "Plugin" icon is not drawn, as neither row draws it (C10). Nothing is drawn for a failure (C8).
- A row's identity is an id given once to a full name and never reused in that window, not its place. When the list changes under an open palette, the row that Return would run is pinned first: today `selected_in` falls back to the first row while no arrow has been pressed. If the pinned row has gone, Return does nothing until the selection moves.
- Choosing closes the palette and sends `action.run` with the shown pane through `client.call` (`window.rs`), and the window ignores the reply when it comes. Nothing waits for it.
- A capture scenario, `crates/app/scenarios/palette-plugin-action.toml`, gives the picture the pull request needs.

### Step 6: Keys for plugin actions, from the config and suggested by the plugin
- delivers: R21, R22, R26, R27

Try it: bind `cmd-shift-g` in the config; press it with the plugin running, then stopped.

- **Checking the config** (`sdk/src/action.rs`): the functions that report an unknown action take the listed plugin names, and accept `<plugin>:<name>` for a listed one, whether or not it runs (R26). Every other rule of `bind-your-own-keys` is unchanged and errors are reported together.
- **Keys in force** (same file, pure): shipped keys, then the config, then suggestions in the order actions were registered. A suggestion is refused, with the reason, if it lacks Cmd, or is any key a built-in action ships with or has in force, or one the config binds, or one an earlier running plugin's action holds. The server works them out again on every registration, removal and load, so a key the config takes later is taken back.
- **A bound action that is not registered.** The app must swallow its key (R21) but `list` shows only running plugins' actions (R16). `action.list` gains a switch that also returns each name the config binds that nobody has registered, with an empty title. The app passes it and lists no row for those. The switch is this plan's addition to the spec's design.
- **App.** `actions.rs` and `window.rs` look a press up among built-ins, then plugin bindings. A match sends `action.run` as step 5 does, or nothing when nobody has registered it; either way no program receives the key.
- `steg action list` shows the keys; no method sets one (R27).

### Step 7: The library has reference pages
- delivers: R25

Waits on C9: there is no generator until `read-reference-docs-for-the-cli-and-api` is built. It goes last.

`python/reference.py` renders `docs/reference/python.md` from the library by `inspect` (public classes, functions, signatures and docstrings) and from the description, given to it as JSON by the Rust generator: each method's call form and each event's handler form. It reads nothing else from the machine. `crates/steg/examples/generate_reference.rs` writes it with the other two pages, `crates/steg/src/reference.rs` holds what they share, and `crates/steg/tests/reference.rs` compares it, so `just check` fails when it differs.

### Documents, with the step that makes each true

- doc-2: `plugin show` (step 1); `action run`'s flags, the `action list` switch, and `action register`, `unregister` and `finish` in sections 3 and 8, failing from the command line (steps 4 and 6).
- doc-8 R99: plugins do not keep an on-demand server running (step 3).
- doc-12's first open question and doc-16's, and `python/` in doc-16's package table (step 3).
- doc-14: the hello's optional key, `action.invoked` and `plugin.changed` (steps 2 to 4).

## Risks

- **Riskiest: step 4.** It adds a request answered by another client, so it has ordering to get wrong: the plugin going away, finishing twice, a caller that has gone, a timeout that leaves the action running, a re-registration mid-run. Keep the pending invocations in one place with a test for each.
- Step 1 is large (server, sdk, CLI, tools). If it is cut into tasks, the config field and `plugin list` can go before the process supervision.
- Idle counting (step 3): a double subtraction would stop an on-demand server under a connected window. The predicate in `idle.rs` is pure and gets the cases.
- The uv behaviour relied on was tried with 0.12.15 and local wheels; CI pins 0.13.8. The tests in step 1 run real uv, so a change in it fails them. The environment for a file with no block is remade each start and left in uv's cache if uv is killed.
- A folder plugin's own `steg.py` or `steg/` would shadow the library, since a script's folder comes before `PYTHONPATH`. It breaks only that plugin, and its traceback shows.
- The library's event queue is unbounded, so a plugin whose handler is stuck for hours grows in memory rather than losing events. No budget is set (C13).
- The framing and handshake exist twice (Q1). The test of step 3 and the protocol number are what hold them together.
- A process a plugin moves to another group outlives it. So does a plugin that does not use the library when the server is killed; R8 promises nothing for it.
- C1: a misspelt action of a listed plugin is silent; its key does nothing.
- C2: a plugin is not sandboxed. A subprocess it starts connects as an ordinary client, so R18 stops mistakes only. Kept: only listed plugins run, none is restarted, no invocation repeats, the library forces nothing unasked.
- C3: nothing starts from a file change alone, and `plugin list` shows every path. Approval of a new plugin is not built.
- C4: only declared dependencies, no newer versions by themselves; a cleared cache may resolve newer ones, and uv may download a Python.
- C5: logs are mode 0600 in a 0700 folder, bounded, and sent only by `plugin show` and a failed `action run`.
- C6: a config can load with `python3` while every plugin fails for want of uv; R24's message says so.
- C7: a suggested key needs Cmd and must be free.
- C11: `action run` runs less than `action list` shows.
- C12 (Q7, carried): no plugin has been named, so the shapes `call`, `on` and `action` are a guess. No requirement waits on it. Naming one before step 3 is the cheap time to change them.

## Proof

Server tests run real uv with a temporary state folder, cache and `UV_FIND_LINKS` of small wheels the test writes, with `UV_NO_INDEX`, so nothing is downloaded from outside. The only doubles are a fake uv for slowness and absence.

- R1: `crates/server/tests/plugins.rs`: a listed file and a listed folder run, the folder's `__name__` is `__main__`; an unlisted file beside them never runs.
- R2: same file: after editing the config and a plugin's file, and after killing a plugin, nothing starts until `config reload`.
- R3: unit tests of the reload function for each case; `plugins.rs`: a kept plugin keeps its process id, a changed one gets a new one, a config with errors changes none.
- R4: `plugins.rs`: two files with the same declaration and two with none each print a different `sys.prefix`; `VIRTUAL_ENV` and a `PYTHONHOME` set in the login environment are not seen; unit test of the command and environment.
- R5: `plugins.rs`: a folder plugin importing a second module, with a current and then a stale lock file: the folder's files and their bytes are unchanged, and no `__pycache__` appears.
- R6: `plugins.rs`: start, add a newer wheel, start again: same version; change the declaration: resolved again.
- R7: `plugins.rs` with a short idle time: an on-demand server with only a connected plugin stops and the plugin is gone; unit tests in `idle.rs`, a self-declared `plugin` counted.
- R8: `plugins.rs`: a plugin that starts a child and ignores SIGTERM, both gone after `server stop`, an idle stop and a removal; `crates/steg/tests/plugins.rs`: kill -9 the server, a library plugin exits; a library with no socket fails and starts no process.
- R9: `plugins.rs`: a plugin calls a method and receives an event; `client list` shows it as `plugin` with its name; a call with no target is refused.
- R10: `plugins.rs`: a plugin imports `steg` declaring nothing and gets the server's copy, with a `steg` of another version in its dependencies; a handler that sleeps does not stop events being read; `just test-python` for the client.
- R11: `crates/steg/tests/plugins.rs`: a script given `server show`'s folder calls a method and follows an event; `action.register` from it is refused.
- R12: `plugin_actions.rs`: register, replace, bad names and titles, a wrong token, and removal on exit, crash and lost connection with sessions unchanged.
- R13: `plugins.rs` for each state, the exit code, the traceback, recent output and log path; `plugin_actions.rs` for the count; step 6's test for a refused key.
- R14: `plugins.rs`: with one plugin looping, one that never reads, and a fake uv that sleeps, server start and `config reload` answer at once and a pane takes input and returns output. A person types in the window with the looping one listed.
- R15: `plugins.rs`: modes, the size limit under a flood, the log kept after exit, separate logs for two sockets, a handler's exception logged with the plugin still running.
- R16: `plugin_actions.rs` and `crates/steg/tests/plugins.rs`: result, no result, raise, owner gone, `--timeout`, unknown and built-in names with their statuses, and one invocation counted per run.
- R17: `plugin_actions.rs`: from inside a pane, with `--pane`, and from outside with none.
- R18: `plugin_actions.rs`: a plugin running another's action is refused, directly and through `api.call`; its own works.
- R19: palette tests in `palette.rs` for order, hint, key, appearing and going, and Return after the list changes; the capture, looked at beside the two cards.
- R20: an app test: a run that is never answered, then typing and another action still happen.
- R21: app test: a bound key runs the action, and after it goes the pane receives nothing for the key.
- R22: unit tests of each refusal in `sdk/src/action.rs`; `plugin_actions.rs`: `plugin show` gives the reason, the action is registered, and a config key replaces it.
- R23: `plugin_actions.rs`: no registration changes a built-in record; the palette test sees the built-in rows unchanged with plugin rows present.
- R24: `plugins.rs`: with a lookup that finds no uv, then a fake uv that cannot give a Python: the state and message; with nothing listed the lookup is never called.
- R25: `crates/steg/tests/reference.rs` fails when a public function of the library is added without regenerating; `just check`.
- R26: unit tests of a listed plugin's unregistered name, an unlisted one, and three errors reported together.
- R27: `crates/steg/tests/plugins.rs`: `action list --json` with no window, with a shipped, a config and a suggested key; `cli_drift.rs` shows no method that sets one.
