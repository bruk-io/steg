---
kind: spec
---
# Spec: A person can tell that the running server is out of date, or find out why it failed

An agent drafted this spec on 2026-12-25. Where an open question of the intent had a recommendation, the spec takes it; the owner has not confirmed any of them. It ends no requirement in force.

## Requirements

### R1: Every build of steg has a build identity, the same in the app, the CLI and the server built together

A build identity is the source commit, whether the source had uncommitted changes, and the time it was built. The app, the `steg` binary and the server from one `just build-app` report the same identity. Two builds from different source report different identities, although both are package version `0.1.0`.

### R2: `server show` gives the running server's build identity

It is there for the CLI, Python and any other API client, with and without `--json`. `version` keeps its present value.

### R3: Which side is older follows from the two identities

Two identities are the same build when their commits match and neither has uncommitted changes, or when commit, changes and time all match. Otherwise the side built earlier is the older. A server that gives no build identity is older than any client that has one.

### R4: A CLI command that connects to an older server says so on standard error

Once for each invocation, `event watch` included. Standard output and the exit status are what they would have been, with and without `--json` and `-q`.

### R5: A CLI command that connects to a newer server says on standard error that the CLI is the older side

It names no restart step. Standard output and the exit status are unchanged.

### R6: The window says when the server it is connected to is older than the app, and offers to restart it

The notice is there after opening the app and after "Start again". It does not stop typing from reaching a pane. Its words, place and look are the design artifact's once drawn (C4).

### R7: The window says when the app is older than the server, and offers no restart

### R8: No server is stopped or restarted because of its build unless the person asks

Not by the app, the CLI or the server itself, on demand or not.

### R9: A restart from the window always asks first, and says what will end

It asks even when no program is running. It says how many sessions will end and how many programs are running, counted across the whole server, not only the window's session. A program is running when its pane blocks a close (`blocks_close`, `a-window-to-work-in` R40), and the count is worded as R38's is: "2 programs are still running", or that nothing is running. From a server that does not say, or when a read fails, with any pane unknown no exact number is claimed: "At least 2 programs are still running", or "Programs may be running". A count of sessions that could not be read is left out, and the question is still asked. Keeping the server is the selected choice, and Escape keeps it, as the design's close question does (`project/States.dc.html`, "Closing something that is still running").

### R10: What is said before a restart is true of the build the person has

What comes back after a stop is `restore-layout-after-restart`'s to say, and the words here follow the running server, the one that is about to stop, not the app or the CLI. While that server does not restore, they say that every session, tab, split and running program ends and that none of them comes back. Once it does, they say that running programs end and the layout returns; a server that does not say it restores, or says that saving is failing, is not said to bring the layout back. A change that restores the layout changes these words with it.

### R11: A confirmed restart stops the server and starts the app's own build

The window then opens a session by the rule for the session shown last (`a-window-to-work-in` R23). It starts a server here because the person asked. If none can be started, the window says the server has stopped and why, and offers to try again.

### R12: A refused `server stop` says what would end

With sessions and no `--force`, the message says how many sessions and running programs would end, and what comes back as R10 has it for the refusing server, as well as naming `--force`. It does so when the refusing server is from an older build. Running programs are counted and worded as R9 has it: "at least N" or "programs may be running" when any pane is unknown. When a read behind a count fails, the refusal is still printed, claims no exact number that was not read, and says that programs may be running. The exit status stays 1.

### R13: The CLI's older-server notice never names a command that ends sessions without asking

It names `steg server stop`, which refuses while a session exists, and says what restarting ends as R10 has it for the running server: every session and program while that server does not restore, and every running program, with the layout returning, once it does. It does not print `--force`.

### R14: A server records when it started and when it stopped

A start records the time, the process id, the build identity and whether it was started on demand. A stop records the time and why: asked to, or idle. This holds whether the app, the CLI or a person started it. A start with no stop, from a server no longer running, means it did not end normally.

### R15: A server records its errors and its panics

An error is recorded as steg's own fixed wording with the kind of failure and any operating system error number. A panic is recorded with the source file, as a path inside the repository or a dependency's name and file, and the line. Neither carries the message text of a panic or of an error from elsewhere (C1).

### R16: The log holds no pane contents, typed text, environment values, folder names, commands, labels or names

### R17: The log is at most 1 MiB, with one earlier file of at most 1 MiB kept

### R18: The log is a file under the XDG state folder that only its owner can read

It is in `$XDG_STATE_HOME/steg/`, or `~/.local/state/steg/` when that is unset or not an absolute path. The folder is made with mode 0700 and the files with mode 0600. A path that is a symbolic link, not a regular file or owned by another user is not written to.

### R19: A log that cannot be written ends no session and no program, and does not stop a server starting

### R20: Two servers on different sockets never write to the same log file

### R21: `steg log show` gives where the log is and what it holds, with or without a server, and starts none

What it holds is both files, oldest first. With no log yet, it names the path and succeeds. `log.show` is an API method that answers the same for a running server.

### R22: `log show` says whether the server is running now

So a last start with no stop can be read as either still running or ended abnormally.

## Design

Two slices, the notice first (Q1). R1 to R13 are the notice and the restart; R14 to R22 are the log. Each can be used alone.

**Build identity.** A build script, `crates/sdk/build.rs` (new), stamps the commit, the uncommitted flag and the time into `steg-sdk`, which the server, the CLI and the app all link. It reruns when anything under `crates/` or `Cargo.lock` changes; the cost is that such a change rebuilds the sdk and what depends on it, and the plan measures that. Outside a git checkout the commit is empty and only the time tells builds apart. This reads files at build time only, so doc-16 R102 (the sdk does no I/O) is untouched.

**How it travels.** `ServerHello` (`crates/sdk/src/wire/handshake.rs`) gains an optional build identity. decision-2 section 7 freezes only `steg` and `protocol` and says unknown keys are ignored, so an older client ignores it, a newer client reads its absence as an older server (R3), and `PROTOCOL_VERSION` and doc-8 R39 stay as they are. `ServerRecord` (`crates/sdk/src/record.rs`, `crates/sdk/src/description/methods/server.rs`, `crates/server/src/dispatch/server.rs`) gains the same fields. The comparison of R3 is one pure function in the sdk. No extra request is made on a command's path.

**CLI.** `connect_and_handshake` (`crates/steg/src/cli/connect.rs`) reads the hello it already receives and prints the notice. On a refused `server.stop` the CLI counts for R12 by asking `session.list`, then `tab.list` for each session, then `pane.list` for each tab, all of which existing servers answer, though an older one gives no `blocks_close`. If `session.list` fails, the message gives no numbers and says that sessions exist and programs may be running. If a later read fails, it keeps the count of sessions, gives the programs already known as "at least N", or says programs may be running when none is. The window reads the same way for R9.

**Window.** `crates/app/src/startup.rs` already parses the hello and keeps nothing from it; it keeps the identity. The question of R9 is built like the close question (`crates/app/src/closing.rs`). The restart is `server.stop` with `force`, then the start the window already does with the `steg` beside its own binary (`resolve_binary`). A server started explicitly is replaced by one started on demand. A window left open across a rebuild is still the old app talking to the old server, so it shows nothing until the app is reopened or a newer server appears.

**Log.** `crates/server/src/log.rs` (new) formats records (pure) and appends and rotates them (shell). `crates/server/src/listen.rs` records the start and the stop, and the sites in the server that now drop an error record it. `crates/steg/src/main.rs` installs the panic hook and records what `run_server_start` now only prints. The crate still prints nothing. The file is `server.log` for the socket steg would use with no `STEG_SERVER`, which a pane's `STEG_SERVER` also names, and `server-<hash of the socket path>.log` for any other (R20); tests use the latter and a temporary state folder.

**Reading it.** `log` is a new noun with the verb `show`, both in the API description (`crates/sdk/src/description/methods/log.rs`, new), so the CLI command is still generated (doc-2 section 2). Like `server start`, the CLI handles it itself: it asks a running server, without autostart, and reads the files when none answers or the server is too old to know the method. A server takes `XDG_STATE_HOME` from the environment of whoever started it; with no server running, a person who sets it in only one of the two may be shown the other folder, and the path printed says which.

**Not recorded.** A hang or a kill writes nothing, and the log does not record requests that have not finished (Q7).

**Documents that change.** `docs/spec/doc-2 - Spec-CLI.md`: section 3 gains the noun `log`, and section 8 gains `log show`, the build fields of `server show` and what a refused `server stop` says. No requirement number in `docs/spec` changes, and no decision record needs changing.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| A log holds no pane contents, no typed text and no environment values. | R15, R16 |
| A log does not grow without limit. | R17 |
| Neither an old server nor a failure to write a log ends a session or a program. | R8, R19 |
| A client and a server from different builds that work together today still work together (doc-8 R39). | An optional hello field and record fields; the protocol version is unchanged |
| `--json` and `-q` output on standard output are not changed by the notice. | R4, R5 |
| The window never starts a server by itself after it has stopped (`a-window-to-work-in` R62). | R11 starts one only after the person confirms; R8 |
| What the person is told before a restart is true of the build they have. `restore-layout-after-restart` proposes that sessions, tabs and splits come back and that running programs do not. If it is built first, the words say the programs end and the layout returns; if this is built first, that intent changes the words. | R9, R10, R12, R13 |

## Open questions from intent

### Q1: Is this one piece of work or two?
- answer: answered

One intent in two slices, the notice first. The intent's recommendation; the owner has not confirmed it.

### Q2: Is this wanted in M1?
- answer: answered

Yes. The intent's recommendation; the owner has not confirmed it.

### Q3: What makes a server "older"?
- answer: answered

A build identity (R1, R3), with the protocol version and doc-8 R39 left as they are. The intent's recommendation; the owner has not confirmed it.

### Q4: What if the server is newer than the app or the CLI?
- answer: answered

Say which side is older, with no restart step (R5, R7). The intent's recommendation; the owner has not confirmed it.

### Q5: How are the notice and the restart step drawn?
- answer: answered

In the design artifact, before their look is fixed. The intent's recommendation; the owner has not confirmed it. They are not drawn yet (C4).

### Q6: Where does the log live, how large may it grow, and how is it reached?
- answer: answered

Under the XDG state folder (R18), 1 MiB and one earlier file (R17), read with `steg log show` (R21). The first and last are the intent's recommendation; the size is this spec's choice. The owner has not confirmed either.

### Q7: What goes into the log?
- answer: answered

Starts and stops with the build, errors and panics, and nothing about unfinished requests, so a hang leaves no record of where it stopped (R14, R15). The intent's recommendation; the owner has not confirmed it. Which personal names may appear: none (R16), the safest choice, carried in C1.

## Areas of concern

### C1: A useful error or panic message can carry what a log must not hold
- owner: Bruk Habtu

The intent asks for "any error or panic it reported" and also forbids pane contents, typed text and environment values. A panic message can quote the text being handled, such as terminal output in a string slicing panic, and error messages carry paths. steg cannot tell which message is safe. Until decided, R15 and R16 keep the place and kind and drop the message and every personal name. This meets the outcome only in part: a fault is harder to diagnose. The alternative is to record messages in the owner-only file and accept that they may hold such text.

### C2: A restart destroys work, and nothing brings it back yet
- owner: Bruk Habtu

`restore-layout-after-restart` is not built, so a restart loses every session and program, and even with it, programs. Offering a restart beside a notice makes that one confirmation away. R9 and R10 require the question every time, with keeping selected. Whether the window should offer a restart at all before layout restore exists is the owner's call; the spec offers it, as the intent does.

### C3: An agent that reads the notice may restart the server and end the person's work
- owner: Bruk Habtu

Coding agents run the CLI in panes of the server the notice is about. A forced stop from one ends every session, the agent's own included. The CLI never prompts, so no question can stand in the way. R13 keeps `--force` out of the notice and R12 says what would end, but an agent can still pass `--force`, as it can today.

### C4: The design draws no older-server notice and no restart question
- owner: Bruk Habtu

Version 1798168242-fe7a draws "The steg server has stopped" (`project/States.dc.html`, "Empty window") and the close question, and a search of its pages for an older or newer server, a restart or a log found nothing. No look or wording is invented here. The notice and the question are drawn in the artifact before a window task is cut for R6, R7, R9 and R11; the CLI and log work does not wait.
