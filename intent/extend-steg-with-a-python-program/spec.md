---
kind: spec
---
# Spec: A person can add their own Python program that reacts to steg and adds actions

An agent drafted this spec. Where it takes a recommendation, the owner has not confirmed it.

It builds R41 to R47 and R72 to R77 of doc-12 (`docs/spec/doc-12 - Spec-Python-config-and-plugins.md`). It narrows doc-8 R99 (R7 below) and adds to doc-2, doc-14 and doc-16. It depends on two specs that are not accepted. `keep-settings-in-a-python-config` owns the config file, how uv and Python are found, and the Python module `steg`. `bind-your-own-keys` owns `action.list`, its record, the event for a change of keys (`action.changed` here; its Design leaves it unnamed) and the list of actions in `crates/sdk/src/action.rs`. R26 and R27 replace two of its requirements. See C1.

## Requirements

### R1: Each plugin the config lists runs in a process of its own, and nothing else is run as a plugin

A config entry has a name and a path. The path is a Python file, or a folder with `__main__.py`, run so that its `__name__` is `__main__` (R41). Steg starts every listed plugin when the server starts and on `config reload`. No folder is searched, and no API method, command or action starts, as a plugin, a program that the config does not list.

### R2: Steg starts a plugin only when the server starts or a config reload is asked for

A change to the config file or to a plugin's file starts nothing by itself. A plugin that has stopped, failed or lost its connection is not started again until the next reload or server start.

### R3: A reload starts, stops and keeps plugins to match the config

A plugin that is newly listed, or listed and not running, is started. A plugin no longer listed is stopped. A plugin whose entry changed is stopped and started again. A running plugin whose entry is unchanged keeps running. A config with errors changes no plugin (R48).

### R4: A plugin declares its dependencies in its entry file, and gets an environment of its own

The declaration is PEP 723 inline metadata in the file, or in the folder's `__main__.py`. uv resolves it, the uv found where `keep-settings-in-a-python-config.R11` looks. No two plugins share an environment, even when their declarations are the same, and no virtual environment or `PYTHON*` setting active where the server or a pane was started reaches a plugin.

### R5: Steg writes nothing into a plugin's folder

Environments, lock files, logs, compiled Python and other caches go in uv's cache or in directories steg owns, for a folder plugin that imports its own modules too.

### R6: An environment already resolved is used again without looking for newer packages

Starting an unchanged plugin a second time downloads nothing and changes no package version. A new resolution happens when the declaration changes, or when uv no longer holds the environment.

### R7: Plugins do not keep an on-demand server running

A server started on demand stops after 30 seconds with no sessions and no clients other than its plugins, and stops its plugins as it does. This narrows R99 of doc-8, where every connection is a client.

### R8: A plugin's processes end when its server stops

On `server stop`, on an idle stop, and on removal by a reload, steg ends the plugin and the processes it started in its process group, asking first and forcing after a short grace. If the server is killed, a plugin using the library exits when its connection closes. A plugin never starts a server.

### R9: A plugin can call every API method and subscribe to any event, and nothing more

It connects to the server that started it, with the client kind `plugin` and its name as the label, and keeps running to handle events (R42, R75). It has no default target: a call that acts names what it acts on, and is refused otherwise, as for any client outside a pane.

### R10: Steg ships a Python library that does this

It connects, calls any method the server describes, subscribes to events, registers actions and keys, and handles invocations. It is the module `steg` that the config file imports, `steg.Config` included. A plugin imports it without declaring it, and always gets the copy that matches its server. A slow or stuck handler in a plugin does not stop the library reading from the server.

### R11: A script that is not a plugin can use the same library

It calls methods and subscribes to events as any client does. It registers no actions. `server show` prints the folder the library is in, so that a script can import it.

### R12: A plugin can register an action, and it exists only while that plugin runs

An action has a name and a title. Its full name is `<plugin>:<name>`, both parts lower-case letters, digits and hyphens. A title is one line, of bounded length, with no control characters. Only a process that steg started for a config entry can register under that entry's name. A second registration of a name replaces the first. When the plugin stops, dies or loses its connection, its actions and keys are gone and nothing else changes (R44).

### R13: `steg plugin list` and `steg plugin show` say what each listed plugin is doing

`list` prints every listed plugin with its name, path, state (starting, running, stopped, failed or disconnected) and number of actions. `show` adds the exit code, the last error with its traceback, any refused key with the reason, the recent output and the path of the full log.

### R14: A plugin's exception, hang or crash ends no session and blocks no input

While a plugin is stuck, looping or being resolved, panes take input, draw output and answer the API, and built-in keys work (R46). Server start and `config reload` do not wait for uv.

### R15: A plugin's output and tracebacks are kept where only the person can read them, and are bounded

Standard output, standard error and uncaught exceptions go to a log per plugin under `$XDG_STATE_HOME/steg/`, kept apart for each server socket, by the rules of `know-when-the-server-is-old-or-failing.R18` and R20, with a fixed size limit. It outlives the plugin's process. Steg sends it nowhere, except in replies to `plugin show` and, for a failed invocation, to whoever ran the action. An exception in an event handler or an action is logged, and the plugin keeps running.

### R16: `steg action list` shows plugin actions after the built-in ones, and `steg action run` runs a plugin's

`list` shows the built-in actions of `bind-your-own-keys` followed by the actions running plugins have registered, each with its name, title, keys in force and plugin, which is empty for a built-in one. `run <plugin>:<name>` runs a plugin action only. It waits for the plugin's answer and prints what the action returned, or nothing if it returned nothing. It exits 1 with the traceback if the action raised, or with an error if the plugin went away first. With `--timeout`, it gives up with the `TimedOut` error and says the action may still be running. A name that is not a running plugin's action is the `NotFound` error; for a built-in action the message says that only plugin actions can be run. Steg never runs an invocation a second time.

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

### R24: Without uv or Python, steg works as before, and `plugin list` says what is missing

With no plugin listed, neither is looked for (R47). With one listed and uv not found where `keep-settings-in-a-python-config.R11` looks, or unable to give it a Python, the server, the app, the CLI and built-in keys work, and the plugin's state is `failed` with a message naming what was looked for and where.

### R25: The library has reference pages that match the build

They are generated from the library itself and the API description, and `just check` fails when they differ from what the build would generate.

### R26: A binding may name the action of a plugin the config lists, and any other binding that names no action is an error

This takes the place of `bind-your-own-keys.R8` (C1). A full name `<plugin>:<name>` whose plugin the config lists is not an error, whether or not the plugin is running or has registered it. One whose plugin is not listed is. So is any other name that is no action (reported with the nearest names), a key that is not of `bind-your-own-keys.R3`'s form, and a binding that breaks its R4. The report says which action or key, and why, and all the errors of the bindings are reported at once.

### R27: Any client can list every action with its title and the keys in force, and none can set one

This takes the place of `bind-your-own-keys.R17` (C1). The API has a method that returns them, and `steg action list` prints it, `--json` included. It works with no window open. Keys come from the shipped list, the config and, for a plugin's own action, the key a running plugin suggests under R22. No other request sets a key.

## Design

**The config.** This spec adds one field to `steg.Config` of `keep-settings-in-a-python-config`: a list of plugins, each a name and a path. The key bindings of `bind-your-own-keys` take a full action name (R26). The server takes both from the data that evaluating the file hands it, so no Python runs in the server or the app (R72).

**The library** is pure Python, standard library only, not bindings over the sdk (Q1). It is the `steg` module: the `Config` that `keep-settings-in-a-python-config` supplies to the config file is part of it. It is new, in `python/` (new), with its own tests run by `just check`. The `steg` binary carries it and writes it to a directory it owns when the server starts, and a plugin finds it on `PYTHONPATH`, which steg sets after removing any inherited one. Method and event names come from the description the server serves at connect, which is what decision-1 says a Python plugin reads. The library does write the framing, the handshake and the control messages a second time, from decision-2 sections 3 and 7. A test in `just check` runs it against the Rust sdk's own encoding, and the protocol number in the hello refuses a mismatch (R39). It reads the socket apart from the handlers.

**Running a plugin.** `uv run --script <entry file>`, with the uv that `keep-settings-in-a-python-config.R11`'s lookup finds (there is no second lookup), with Python 3.14 or later (doc-1), in the server's login-shell environment (`crates/server/src/login_env.rs`) less `VIRTUAL_ENV`, the `PYTHON*` variables and the pane variables that `crates/server/src/env.rs` sets, plus `PYTHONPATH`, a `PYTHONPYCACHEPREFIX` in a directory steg owns so that no `__pycache__` is written beside a plugin's modules (R5; tested with a folder plugin that imports a second module), `STEG_SERVER` and a value made new for each start that proves which entry the process is. The plan must show that uv gives two script files two environments (R4). Each plugin gets a process group.

**The server.** A new module, `crates/server/src/plugins.rs` (new), starts, watches and ends the processes, writes the logs, and holds the one thing that is plugin state: which connection has registered which action and key. The rules for names, clashes and keys are pure functions beside the list of actions in `crates/sdk/src/action.rs` of `bind-your-own-keys`. The hello in `crates/sdk/src/wire/handshake.rs` gains one optional key, which decision-2 section 7 allows. `crates/server/src/connection.rs` reads it, and `crates/server/src/idle.rs` stops counting a plugin's connection (R7). A plugin that stops reading has its connection closed by the bounded queue in `crates/server/src/outbound.rs`, which removes its actions (R12).

**The API.** `action.list` and `action.changed` are `bind-your-own-keys`'; this spec adds the plugin actions and a plugin field to the record. New methods, in `crates/sdk/src/description/methods/plugin.rs` (new) and beside `action.list`: `plugin.list`, `plugin.show`, `action.run`, `action.register`, `action.unregister` and `action.finish`. The last three act for the calling connection, which must be a plugin process's, so from the command line they fail with status 1 and a message that says so, as doc-2 section 8 has for the commands that need an attached client. New events: `plugin.changed`, and `action.invoked`, which goes only to the connection that owns the action, as doc-14 does for asking a client to show a session. The plugin answers with `action.finish`, carrying the invocation's id and its result or traceback. `server.show` gains the library's folder. `crates/sdk/src/description/methods/nouns.rs` and `event.rs` and `crates/sdk/src/tree_event.rs` follow. The CLI's commands come from the description, and `crates/steg/src/cli` needs only what `--timeout` and the printing of a result require.

**The app.** After `bind-your-own-keys` the window reads `action.list` for the keys in force and follows `action.changed`; `crates/app/src/palette.rs` appends a row for each plugin action in that list. A key bound to a plugin action is matched in the app from the same data, and sends `action.run` without waiting for the reply. The row uses `steg_ui`'s action row, which already takes a key and a hint (`crates/ui/src/molecules/palette_row.rs`).

**Reference pages** are made and checked the way `read-reference-docs-for-the-cli-and-api` makes the CLI and API pages (C9).

**Order.** Running plugins, the library, events, limits, `plugin list` and `plugin show` come first (R1 to R11, R14, R15, R23, R24). Actions, the palette and keys come second (R12, R13's action count, R16 to R22). R25 follows the reference pages.

**Documents this changes.** doc-2: `plugin show`, `action run`'s flags, and three verbs that are in neither of its tables, `action register`, `action unregister` and `action finish`, added to the verbs one noun owns (section 3) and to section 8, with the note that they fail from the command line. doc-8 R99: R7. doc-12's first open question and doc-16's: the library exists and is pure Python. doc-16's package table: `python/`. No decision record changes: decision-1 already expects actions registered at run time, and the framing of decision-2 is unchanged.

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

No, not in this intent, as recommended and unconfirmed. `action list` shows built-in and plugin actions (R16); `action run` runs plugin actions only. None of the built-in actions runs through it with no window; those that change the server's state have commands of their own. doc-2 calls an action "built in or from a plugin", so this delivers part of that noun (C11).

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

### C1: The two specs this depends on are not accepted
- owner: Bruk Habtu

The list of plugins (R1), reload (R3), finding uv (R4) and the `steg` module (R10) need `keep-settings-in-a-python-config`; keys and `action list` (R16, R21, R22, R26, R27) need `bind-your-own-keys`. Their intents are merged and their specs are not. This should be accepted and planned after both. R26 and R27 take the place of `bind-your-own-keys.R8` and R17. `asdlc document check` refuses a `replaces` line for a requirement that is not yet on `main`, so the two are said in words; the lines are added when that spec is accepted. R26 means a misspelt action of a listed plugin is not reported, since the check runs no plugin: the key does nothing (R21).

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

### C6: Plugins find uv only as the config does
- owner: Bruk Habtu

`keep-settings-in-a-python-config.R11` looks on the `PATH` a new shell pane would have, `.zshrc` included, so that the config and the plugins find the same uv. Its C4 concern, that asking an interactive shell can be slow or noisy, applies here too. That spec also runs a config file with `python3` where there is no uv; a plugin cannot run that way, so a person can have a config that loads and plugins that fail. R24 makes that visible.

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

`action run` will not run what `action list` shows as built in, although doc-1 principle 3 says every UI action has an API equivalent. Those that only a window can do (copy, paste, find, the theme picker) have none.

### C12: No plugin has been named to judge this with
- owner: Bruk Habtu

Without a real one, the library's shape is a guess. "git-tools" in the design is taken as an example. The recommendation is that the owner names a plugin they would use daily before accepting this spec.

### C13: One Python process per plugin costs memory
- owner: Bruk Habtu

doc-1 section 8 asks for an idle plugin to use no CPU and for its memory to be measured before a budget is set. No budget is set here.
