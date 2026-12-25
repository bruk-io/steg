---
kind: spec
---
# Spec: A person can add their own Python program that reacts to steg and adds actions

An agent drafted this spec. Where it takes a recommendation, the owner has not confirmed it.

It builds R41 to R47 and R72 to R77 of doc-12 (`docs/spec/doc-12 - Spec-Python-config-and-plugins.md`). It ends no requirement in `asdlc requirement list`. It narrows doc-8 R99 (R7 below) and adds to doc-2, doc-14 and doc-16. It needs the config file of `keep-settings-in-a-python-config` (C1).

## Requirements

### R1: Each plugin the config lists runs in a process of its own, and nothing else is run as a plugin

A config entry has a name and a path. The path is a Python file, or a folder with `__main__.py`, run so that its `__name__` is `__main__` (R41). Steg starts every listed plugin when the server starts and on `config reload`. No folder is searched, and no API method, command or action starts a program that the config does not list.

### R2: Steg starts a plugin only when the server starts or a config reload is asked for

A change to the config file or to a plugin's file starts nothing by itself. A plugin that has stopped, failed or lost its connection is not started again until the next reload or server start.

### R3: A reload starts, stops and keeps plugins to match the config

A plugin that is newly listed, or listed and not running, is started. A plugin no longer listed is stopped. A plugin whose entry changed is stopped and started again. A running plugin whose entry is unchanged keeps running. A config with errors changes no plugin (R48).

### R4: A plugin declares its dependencies in its entry file, and gets an environment of its own

The declaration is PEP 723 inline metadata in the file, or in the folder's `__main__.py`. uv resolves it. No two plugins share an environment, even when their declarations are the same, and no virtual environment or `PYTHON*` setting active where the server or a pane was started reaches a plugin.

### R5: Steg writes nothing into a plugin's folder

Environments, lock files, logs and caches go in uv's cache or in directories steg owns.

### R6: An environment already resolved is used again without looking for newer packages

Starting an unchanged plugin a second time downloads nothing and changes no package version. A new resolution happens when the declaration changes, or when uv no longer holds the environment.

### R7: Plugins do not keep an on-demand server running

A server started on demand stops after 30 seconds with no sessions and no clients other than its plugins, and stops its plugins as it does. This narrows R99 of doc-8, where every connection is a client.

### R8: A plugin's processes end when its server stops

On `server stop`, on an idle stop, and on removal by a reload, steg ends the plugin and the processes it started in its process group, asking first and forcing after a short grace. If the server is killed, a plugin using the library exits when its connection closes. A plugin never starts a server.

### R9: A plugin can call every API method and subscribe to any event, and nothing more

It connects to the server that started it, with the client kind `plugin` and its name as the label, and keeps running to handle events (R42, R75). It has no default target: a call that acts names what it acts on, and is refused otherwise, as for any client outside a pane.

### R10: Steg ships a Python library that does this

It connects, calls any method the server describes, subscribes to events, registers actions and keys, and handles invocations. A plugin imports it without declaring it, and always gets the copy that matches its server. A slow or stuck handler in a plugin does not stop the library reading from the server.

### R11: A script that is not a plugin can use the same library

It calls methods and subscribes to events as any client does. It registers no actions. `server show` prints the folder the library is in, so that a script can import it.

### R12: A plugin can register an action, and it exists only while that plugin runs

An action has a name and a title. Its full name is `<plugin>:<name>`, both parts lower-case letters, digits and hyphens. A title is one line, of bounded length, with no control characters. Only a process that steg started for a config entry can register under that entry's name. A second registration of a name replaces the first. When the plugin stops, dies or loses its connection, its actions and keys are gone and nothing else changes (R44).

### R13: `steg plugin list` and `steg plugin show` say what each listed plugin is doing

`list` prints every listed plugin with its name, path, state (starting, running, stopped, failed or disconnected) and number of actions. `show` adds the exit code, the last error with its traceback, any refused key with the reason, the recent output and the path of the full log.

### R14: A plugin's exception, hang or crash ends no session and blocks no input

While a plugin is stuck, looping or being resolved, panes take input, draw output and answer the API, and built-in keys work (R46). Server start and `config reload` do not wait for uv.

### R15: A plugin's output and tracebacks are kept where only the person can read them, and are bounded

Standard output, standard error and uncaught exceptions go to a log per plugin, mode `0600`, in a directory steg owns, with a fixed size limit. It outlives the plugin's process. Steg sends it nowhere, except in replies to `plugin show` and, for a failed invocation, to whoever ran the action. An exception in an event handler or an action is logged, and the plugin keeps running.

### R16: `steg action list` lists the actions plugins have registered, and `steg action run` runs one

`list` prints each action's full name, title, plugin and bound key. `run <plugin>:<name>` waits for the plugin's answer and prints what the action returned, or nothing if it returned nothing. It exits 1 with the traceback if the action raised, or with an error if the plugin went away first. With `--timeout`, it gives up with the `TimedOut` error and says the action may still be running. An unknown name is the `NotFound` error. Steg never runs an invocation a second time.

### R17: An action is told which session, tab and pane it was run from

From the palette, these are what the window shows. From the CLI inside a pane, they are that pane's. `action run --pane <target>` names another. From a CLI outside any pane with no flag, the action gets none.

### R18: A plugin cannot run another plugin's action or reach into it

The server refuses `action run` from a connection of a plugin for any action but its own (R77). No method reads or changes another plugin's state.

### R19: The palette offers each plugin action with the plugin's name beside it

A row shows the title, then the bound key if it has one, then "plugin · <name>" at the far end, at the weight of an action row, as `project/Molecules.dc.html` card 05 ("an action from a plugin") and `project/Organisms.dc.html` card 05 draw it. Plugin actions follow the built-in ones. A plugin's rows appear and go with no restart of the window, and a list that changes while the palette is open never changes which action Return runs.

### R20: Running a plugin action from the window never makes the window wait

The palette closes at once, and no key press, drawing or other request waits for the plugin (R73).

### R21: The person's config can bind a key to a plugin action

The binding names the full action name and works whenever that action exists. When it does not exist, the key does nothing and no program receives it.

### R22: A plugin can suggest a key for its own action

The key holds Cmd. It is refused if it is a built-in key, one the config binds, or one another running plugin holds. A refused key binds nothing, the action is still registered, and `plugin show` says why. The config can give the action another key.

### R23: A plugin cannot remove or change anything built in

It adds actions and keys for them. It cannot replace a built-in action, title, key or palette row, or draw in the window (R74, R76).

### R24: Without Python or uv, steg works as before, and `plugin list` says what is missing

With no plugin listed, neither is looked for (R47). With one listed and either missing or unusable, the server, the app, the CLI and built-in keys work, and the plugin's state is `failed` with a message naming what was looked for and where.

### R25: The library has reference pages that match the build

They are generated from the library itself and the API description, and `just check` fails when they differ from what the build would generate.

## Design

**The config.** This spec adds one field to the config object of `keep-settings-in-a-python-config`: a list of plugins, each a name and a path. The key bindings of `bind-your-own-keys` take a full action name. The server takes both from the data that evaluating the file hands it, so no Python runs in the server or the app (R72).

**The library** is pure Python, standard library only, not bindings over the sdk (Q1). It is new, in `python/` (new), with its own tests run by `just check`. The `steg` binary carries it and writes it to a directory it owns when the server starts, and a plugin finds it on `PYTHONPATH`, which steg sets after removing any inherited one. Method and event names come from the description the server serves at connect, which is what decision-1 says a Python plugin reads. The library does write the framing, the handshake and the control messages a second time, from decision-2 sections 3 and 7. A test in `just check` runs it against the Rust sdk's own encoding, and the protocol number in the hello refuses a mismatch (R39). It reads the socket apart from the handlers.

**Running a plugin.** `uv run --script <entry file>`, with Python 3.14 or later (doc-1), in the server's login-shell environment (`crates/server/src/login_env.rs`) less `VIRTUAL_ENV`, the `PYTHON*` variables and the pane variables that `crates/server/src/env.rs` sets, plus `STEG_SERVER` and a value made new for each start that proves which entry the process is. The plan must show that uv gives two script files two environments (R4), and where uv is found: the login shell there does not read `.zshrc` (C6). Each plugin gets a process group.

**The server.** A new module, `crates/server/src/plugins.rs` (new), starts, watches and ends the processes and writes the logs. The registry of actions and keys and its rules (names, clashes, whose connection may do what) are logic with no I/O, in `crates/kernel/src/action.rs` (new). The hello in `crates/sdk/src/wire/handshake.rs` gains one optional key, which decision-2 section 7 allows. `crates/server/src/connection.rs` reads it, and `crates/server/src/idle.rs` stops counting a plugin's connection (R7). A plugin that stops reading has its connection closed by the bounded queue in `crates/server/src/outbound.rs`, which removes its actions (R12).

**The API.** New methods in `crates/sdk/src/description/methods/plugin.rs` (new) and `action.rs` (new): `plugin.list`, `plugin.show`, `action.list`, `action.run`, `action.register`, `action.unregister` and `action.finish`. New events: `plugin.changed`, `action.changed`, and `action.invoked`, which goes only to the connection that owns the action, as doc-14 does for asking a client to show a session. The plugin answers with `action.finish`, carrying the invocation's id and its result or traceback. `server.show` gains the library's folder. `crates/sdk/src/description/methods/nouns.rs` and `event.rs` and `crates/sdk/src/tree_event.rs` follow. The CLI's commands come from the description, and `crates/steg/src/cli` needs only what `--timeout` and the printing of a result require.

**The app.** `crates/app/src/actions.rs` holds a fixed table of built-in actions, and `crates/app/src/palette.rs` builds its action rows from it. The window reads `action.list`, follows `action.changed`, and appends those rows. A key is matched in the app from that data and the config's, and sends `action.run` without waiting for the reply. The row uses `steg_ui`'s action row, which already takes a key and a hint (`crates/ui/src/molecules/palette_row.rs`).

**Reference pages** are made and checked the way `read-reference-docs-for-the-cli-and-api` makes the CLI and API pages (C9).

**Order.** Running plugins, the library, events, limits, `plugin list` and `plugin show` come first (R1 to R11, R14, R15, R23, R24). Actions, the palette and keys come second (R12, R13's action count, R16 to R22). R25 follows the reference pages.

**Documents this changes.** doc-2: `plugin show`, `action run`'s flags, and nouns and verbs already listed there. doc-8 R99: R7. doc-12's first open question and doc-16's: the library exists and is pure Python. doc-16's package table: `python/`. No decision record changes: decision-1 already expects actions registered at run time, and the framing of decision-2 is unchanged.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| No Python runs inside the server or the app (R72). | R1, and the design: each plugin is a process of its own, and the config reaches the server as data. |
| A key press never waits on Python, and a plugin is not in the path of typing or of terminal output (R73). | R20, R14 |
| A plugin cannot draw in the app's own interface: what it shows is a terminal pane, a session colour, a label, a status or a notification (R74). | R23. The palette row of R19 is drawn by steg from the title. |
| A plugin reaches nothing the public API does not offer (R75). | R9 |
| A plugin cannot remove or alter built-in behaviour (R76). | R22, R23 |
| A plugin cannot read or change another plugin's state, call into its code or invoke its actions (R77). This guards against mistakes; it is not a security sandbox (doc-1, section 8). | R1, R4 and R18, against mistakes only (C2) |
| An action from a plugin looks as the Design artifact (decision-10) draws it: its palette row reads "plugin · git-tools" on the right in the Molecules and Organisms pages, and the Icon set page has a "Plugin" icon, "An action that comes from a plugin." | R19 for the row. The two pages draw no icon in it, and none is added (C10). |

## Open questions from intent

### Q1: Does steg offer a Python client library, and if so is it bindings over the sdk or generated from the API description?
- answer: answered

Yes, pure Python that reads the served description, taking the intent's recommendation; the owner has not confirmed it. The costs below are reasoned from the code and documents, not measured.

| | Bindings over the sdk | Pure Python from the description |
|---|---|---|
| To install | A compiled module for each Python version and Mac architecture, so a Rust toolchain or a published wheel | Files the binary carries, on the path, nothing to build |
| To keep in step | Protocol logic stays in one place (R101) | Methods and events come from the description; framing and handshake are written twice and tested against each other |

R101 names the server, the CLI and the app as holding no protocol code of their own, not Python. R106 still keeps bindings possible later.

### Q2: Can a one-off script that is not a plugin use the same library?
- answer: answered

Yes, as recommended, unconfirmed (R11). The library's reference pages belong to this intent, made and checked like the CLI and API pages (R25), also as recommended.

### Q3: Can `action run` also run the window's built-in actions?
- answer: answered

No, not in this intent, as recommended and unconfirmed. `action list` and `action run` cover plugin actions only. None of the built-in actions runs through them with no window; those that change the server's state have commands of their own. doc-2 calls an action "built in or from a plugin", so this delivers part of that noun (C11).

### Q4: Can an action ask for a line of input, or offer a list to choose from?
- answer: answered

Not in this first cut, by choice and not because R74 forbids it, as recommended and unconfirmed. Raise it again when a real plugin needs it.

### Q5: How does a person see a plugin's error and traceback?
- answer: answered

From the CLI, as recommended and unconfirmed: `plugin show` (R13) and `action run` (R16). The App, States, Molecules, Organisms, Atoms and Icon set pages of the artifact were searched on 2026-12-25 and draw nothing for a plugin failing, so the window shows nothing (C8).

### Q6: Is running a program and adding actions one piece of work, or two?
- answer: answered

One spec, built in the two parts the design's "Order" gives, running and limits first, as recommended and unconfirmed.

### Q7: Which program will the author judge it with?
- answer: carried

No program has been named. See C12.

## Areas of concern

### C1: The config file this depends on has no accepted spec
- owner: Bruk Habtu

The list of plugins (R1), reload (R3) and a key in the config (R21) need `keep-settings-in-a-python-config` and `bind-your-own-keys`, whose intents are merged and whose specs are not. This should be planned after both specs are accepted. `bind-your-own-keys` asks for a binding to an action that does not exist to be reported; a plugin's action does not exist until the plugin runs. Proposed: the config check reports a full name whose plugin is not listed, and nothing more.

### C2: A plugin is not sandboxed, and can destroy work
- owner: Bruk Habtu

A plugin has the person's full privileges and the whole API (doc-1 section 8 accepts this): it can read every screen, type into any pane and close sessions with force, on an event, with nobody watching. R18 and R12 stop mistakes, not a hostile program, which can connect as an ordinary client or read another's files. Required meanwhile: only listed plugins run (R1), a stopped one is not restarted (R2), no invocation is repeated (R16), and the library never forces a close unless the call says so.

### C3: Anything running as the person can make a program run for good
- owner: Bruk Habtu

A program in a pane, a coding agent included, can edit the config and run `config reload`, and the new plugin then starts with every server. Nothing asks the person. Required meanwhile: nothing starts from a file change alone (R2), and `plugin list` shows every plugin's path (R13). Whether a newly listed plugin should need the person's approval is for the owner.

### C4: Dependencies run third-party code that nobody reviewed
- owner: Bruk Habtu

The first start of a plugin downloads what it declares, and what those depend on, and runs it with full privileges, in the background of a server start. uv may also download a Python. Required meanwhile: only declared dependencies, and no newer versions by themselves (R6). A cleared uv cache resolves again and may get newer ones. Requiring a lock file or pinned versions is for the owner.

### C5: A plugin's log may hold secrets
- owner: Bruk Habtu

A traceback or a print can carry a token from the environment or text read from a screen. Plugins also inherit the server's login environment. Required meanwhile: R15, a private and bounded log. Any process of the person's can still read it, or ask `plugin show`.

### C6: uv may not be where the server looks
- owner: Bruk Habtu

The server's environment comes from a login shell that does not read `.zshrc` (`crates/server/src/login_env.rs`). A uv installed by a version manager that is set up there would not be found. Proposed: look on that `PATH`, then in uv's usual install places, and let the config name it. R24 makes the failure visible.

### C7: A plugin's key could take one a program or the person uses
- owner: Bruk Habtu

R43 has plugins register key bindings, and a key taken from a program breaks typing (R29). This spec allows only keys with Cmd that nothing else holds (R22), which is narrower than R43 says. `bind-your-own-keys` left plugin bindings to this work.

### C8: A failure in the window is silent
- owner: Bruk Habtu

R46 says the person sees the error and its traceback. An action run from the palette that raises, or a plugin that dies, shows nothing in the window; its rows just go. The person has to ask `plugin show`. Proposed: a design for this in the artifact, then a later spec.

### C9: The reference pages have no generator yet
- owner: Bruk Habtu

`read-reference-docs-for-the-cli-and-api` is not specified or built, and R62 names only the CLI and the API. R25 waits for it.

### C10: The design's Plugin icon has no place in the row it draws
- owner: Bruk Habtu

The Icon set page lists "Plugin: An action that comes from a plugin" among the things "a row in the palette or a setting refers to", and the Molecules and Organisms rows draw no icon. This spec follows the rows (R19).

### C11: "Action" means less here than in doc-2 and doc-1
- owner: Bruk Habtu

`action list` will not show built-in actions, although doc-2 names them as actions and doc-1 principle 3 says every UI action has an API equivalent. Those that only a window can do (copy, paste, find, the theme picker) have none.

### C12: No plugin has been named to judge this with
- owner: Bruk Habtu

Without a real one, the library's shape is a guess. "git-tools" in the design is taken as an example. The recommendation is that the owner names a plugin they would use daily before accepting this spec.

### C13: One Python process per plugin costs memory
- owner: Bruk Habtu

doc-1 section 8 asks for an idle plugin to use no CPU and for its memory to be measured before a budget is set. No budget is set here.
