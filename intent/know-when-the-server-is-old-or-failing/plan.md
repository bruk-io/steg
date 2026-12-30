---
kind: plan
---
# Plan: A person can tell that the running server is out of date, or find out why it failed

## Files that change

- crates/sdk/build.rs (new)
- crates/sdk/src/build_info.rs (new)
- crates/sdk/src/ending.rs (new)
- crates/sdk/src/lib.rs
- crates/sdk/src/paths.rs
- crates/sdk/src/record.rs
- crates/sdk/src/wire/handshake.rs
- crates/sdk/src/wire/connection.rs
- crates/sdk/src/local_socket.rs
- crates/sdk/src/description/methods/server.rs
- crates/sdk/src/description/methods/log.rs (new)
- crates/sdk/src/description/methods/mod.rs
- crates/sdk/src/description/methods/nouns.rs
- crates/sdk/src/description/methods/tests.rs
- crates/sdk/tests/connection.rs
- crates/sdk/CLAUDE.md
- .claude/rules/sdk.md
- crates/server/src/connection.rs
- crates/server/src/dispatch/mod.rs
- crates/server/src/dispatch/outcome.rs
- crates/server/src/dispatch/server.rs
- crates/server/src/config.rs
- crates/server/src/listen.rs
- crates/server/src/idle.rs
- crates/server/src/pane.rs
- crates/server/src/program_input.rs
- crates/server/src/lib.rs
- crates/server/src/log.rs (new)
- crates/server/src/state_dir.rs (new)
- crates/server/tests/dispatch/server.rs
- crates/server/tests/server_log.rs (new)
- crates/steg/src/main.rs
- crates/steg/src/cli/connect.rs
- crates/steg/src/cli/mod.rs
- crates/steg/src/cli/log.rs (new)
- crates/steg/tests/support/mod.rs
- crates/steg/tests/cli_server_age.rs (new)
- crates/steg/tests/cli_log.rs (new)
- crates/steg/tests/server_log_process.rs (new)
- crates/steg/tests/fixtures/panic_fixture.rs (new)
- crates/steg/Cargo.toml
- crates/steg/tests/cli_api_call.rs
- crates/steg/tests/cli_restore.rs
- crates/steg/tests/cli_connection_arbitration.rs
- crates/steg/tests/cli_error_candidates.rs
- crates/steg/tests/cli_exit_statuses.rs
- crates/steg/tests/cli_no_server.rs
- crates/steg/tests/cli_output_formats.rs
- crates/steg/tests/cli_send_and_watch.rs
- crates/steg/tests/cli_target_error_messages.rs
- crates/steg/tests/cli_target_grammar.rs
- crates/steg/tests/cli_terminal_context.rs
- crates/steg/tests/idle_stop.rs
- crates/steg/tests/login_environment.rs
- crates/steg/tests/server_show_stop.rs
- crates/steg/tests/server_start.rs
- crates/app/src/startup.rs
- crates/app/src/window.rs
- crates/app/src/closing.rs
- crates/app/src/server_age.rs (new)
- crates/app/src/lib.rs
- justfile
- docs/spec/doc-2 - Spec-CLI.md

## Order of work

Steps 1 to 6 need nothing that is not on `main` and no drawing. Steps 7 and 8 wait on C4, and step 8 also on work outside this plan. The notice comes first for the CLI; the log (steps 4 to 6) can be used before the window half.

### Step 1: A build identity, shown by `server show`
- delivers: R1, R2, R3

`crates/sdk/build.rs` (new) emits, as `cargo:rustc-env`, the commit, whether `git status --porcelain` shows anything, and the build time in milliseconds since 1970. It uses std only. It reruns on `crates/`, `third_party/`, `Cargo.toml`, `Cargo.lock` and, so that a commit alone is seen, on the paths `git rev-parse --git-path` gives for `HEAD`, `logs/HEAD` and the current branch's ref, or `packed-refs` where there is no loose ref (these differ in a worktree). It emits `rerun-if-changed` only for a path that exists, since cargo treats a missing one as always changed; `git rev-parse --git-path` prints a path either way. `logs/HEAD` is written by every commit, which catches the one that first makes a loose ref beside a packed one. It does not watch `index`, and runs git with `--no-optional-locks` so that `git status` does not rewrite it. Outside a checkout, or with no `git`, the commit is empty and nothing fails. The script runs a process and reads the clock, which `crates/sdk/clippy.toml` forbids the sdk's code, so it carries its own `#![expect]`; `.claude/rules/sdk.md` and `crates/sdk/CLAUDE.md` gain a sentence naming the build script beside the local-socket provider.

`crates/sdk/src/build_info.rs` (new) holds `BuildIdentity { commit, changed, built }`, the constant for this build, and the one pure comparison of R3 (`Same`, `ServerOlder`, `ServerNewer`), taking the server's identity as an `Option`. An empty commit never matches by commit alone. None is `ServerOlder`. Equal times that are not the same build count as `Same`, since neither is earlier. `work-in-sessions-on-another-mac` R14 uses this function and does not write another.

`ServerHello` (`wire/handshake.rs`) gains `build`, optional and defaulted. `Connection::accept_or_refuse` takes the identity as a parameter, so that tests can stand in for an older or newer server; `crates/server/src/connection.rs` passes the real one, and the callers in the tests of `wire/connection.rs`, `local_socket.rs`, `tests/connection.rs`, `crates/app/src/startup.rs` and `crates/steg/tests/cli_exit_statuses.rs` change with it. `ServerRecord` and `server_fields()` gain `build_commit`, `build_changed` and `build_time`, optional on the record (`.claude/rules/sdk.md`), filled in `dispatch/server.rs` and `dispatch/outcome.rs`'s test. `version` is unchanged. `PROTOCOL_VERSION` is unchanged. doc-2 section 8 gains the fields.

`work-in-sessions-on-another-mac`'s plan (pull request 484, its step 7) owns `ServerHello.started`; `a-window-to-work-in` plan step 45, which first described it, is never to be cut. The two fields are independent; whichever is second keeps both.

The task checks that a second `cargo build -p steg` with nothing changed recompiles nothing, once with the branch ref packed and once in a worktree. It also records, on its pull request: the time of an incremental `cargo build -p steg` after touching one server file, before and after this step; and that `built` does not change between `cargo build -p steg` and a following `cargo build -p steg-app` on a tree with uncommitted changes (`just run` and `just capture-scenario` build that way).

A person can try: `steg server show --json` gives the three fields.

### Step 2: The CLI says which side is older
- delivers: R4, R5, R8, R13

`connect_and_handshake` (`crates/steg/src/cli/connect.rs`) compares the hello it already parses and writes one line to standard error when the two are not the same build. Every command that talks to a server, `api call` and `event watch` included, goes through it once, so there is one notice per invocation; `server start` with a server already running is the exception, and `keep_server_up`, which asks that server to stay up, says the same line. No request is added, and nothing on standard output or the exit status changes. For an older server the line names `steg server stop`, never `--force`, and says what a restart ends. For a newer one it says the CLI is older and names no step.

What a restart ends and what comes back is worded by one pure function in `crates/sdk/src/ending.rs` (new), used here, in step 3 and by the window. It takes what the running server says comes back. Today the only value is "nothing": every session, tab, split and running program ends. `restore-layout-after-restart` owns the rule, and its work adds the other values.

Nothing added here stops or restarts a server.

A person can try: run the new `steg` against a server left running from before.

### Step 3: A refused `server stop` says what would end
- delivers: R10, R12

In `connect.rs`, when `server.stop` is refused, the CLI reads `session.list`, `tab.list` for each session and `pane.list` for each tab, on the same connection, and prints its own message in place of the server's: the counts, what comes back (step 2's function, for the refusing server) and `--force`. A pane counts as running when `blocks_close` is true and as unknown when it is absent. The counting and the wording ("2 programs are still running", "At least 2 programs are still running", "Programs may be running", or that nothing is running) are pure functions in `ending.rs`; `count` in `crates/app/src/closing.rs` calls them for its non-zero cases, so the close question and this agree. A failed read follows R12: no exact number that was not read, "programs may be running", and the refusal is still printed with exit status 1. It works against older servers. The server's own error and `api call server.stop` are unchanged. doc-2 section 8 says what the refusal says.

A person can try: `steg server stop` with a session open.

### Step 4: The server writes when it started and stopped
- delivers: R14, R17, R18, R19, R20

The state folder is shared with `restore-layout-after-restart`'s plan (pull request 479, its step 1) and is as that step describes it, under its names. If it is on `main`, this step uses its `state_dir.rs`, its file-name function and `ServerConfig.state_dir`. If not, this step adds them exactly as described there, and that plan uses them. `work-in-sessions-on-another-mac` uses the same.

- `crates/sdk/src/paths.rs`: two pure functions, the state folder from `XDG_STATE_HOME` and `HOME` (R18), and a file name for a socket: a fixed stem when the socket is what `socket_path` gives with no explicit value, else `<stem>-<hash>`, here `server.log` or `server-<hash>.log`. The hash is written out (FNV-1a), since std's may change between releases and old logs must still be found.
- `crates/server/src/state_dir.rs` (new): makes the folder with mode 0700 and each file with mode 0600 and `O_NOFOLLOW`, from creation; refuses a link, a file that is not regular, another owner and write access for group or others, on the folder and on each file, for reading and writing.
- `ServerConfig` gains `state_dir: Option<PathBuf>`, `None` by default, so that tests and examples that call `listen::run` or `serve` write nothing. `run_server_start` (`crates/steg/src/main.rs`) sets it from the server's environment. The log's path is that folder and the file name; there is no second field for it.
- `crates/server/src/log.rs` (new): a pure formatter of one record to one line with a UTC time, and a writer that appends, moving `server.log` to `server.log.1` before it would pass 1 MiB. A record is a closed enum, so no caller can pass free text: here a start (process id, build identity, on demand) and a stop (asked or idle). Write failures are dropped (R19). A process that did not become the server never rotates the file.
- `listen.rs` records the start and the stop; `Stopper` carries why it stopped, set by `server.stop` in `connection.rs` and by the checker in `idle.rs`. If `restore-layout-after-restart`'s signal handlers are there, their stop records as asked. A hang or a kill writes nothing.
- So that no test or capture writes into the person's state folder, each file in `crates/steg/tests` that runs the binary sets `XDG_STATE_HOME` to a temporary folder through a helper in `tests/support/mod.rs`, and `just capture-scenario` sets it to the run's socket folder.
- `crates/steg/tests/server_log_process.rs` (new) holds the proofs that need the real binary. It is declared in `crates/steg/Cargo.toml` with `required-features = ["fixtures"]`, and the `check-packages` line in the justfile that runs `steg`'s fixture tests names it, or it never runs.

A person can try: restart the server and read the file under `~/.local/state/steg/`.

### Step 5: The server writes why it failed
- delivers: R15, R16

- `log.rs` gains two records: an error (one of steg's fixed wordings, the `ErrorKind`, the OS error number) and a panic (file and line). The file path of a panic is cut to the path inside the repository, or the dependency's folder name and the path inside it; anything it cannot cut becomes the file name alone. No payload and no error's own message is taken (C1). The function that installs the panic hook is public in `log.rs`, so that a fixture can call it.
- `run_server_start` installs the panic hook once this process has become the server, and records what it now only prints: a fallback login environment, a failed detach and an `Err` from `run`. A process that did not become the server appends its failure to start.
- `listen.rs` records the accept errors it retries or ends on; `pane.rs` records a failed read from a pseudo-terminal and a failed wait for its program, and `program_input.rs` a failed write, all of which are dropped now.
- `panic_fixture` (`crates/steg/tests/fixtures/panic_fixture.rs`, a `[[bin]]` in `crates/steg/Cargo.toml` with `required-features = ["fixtures"]`) installs the hook for a log in a folder it is given and panics with a marker message. `server_log_process.rs` runs it.

A person can try: start a server that cannot bind its socket, and read why in the log.

### Step 6: `steg log show`
- delivers: R21, R22

`description/methods/log.rs` (new) declares `log.show`, a record of `path`, `running` and `text` (both files, oldest first), with `path` first so `-q` prints it. `nouns.rs` gains `log`, `mod.rs` includes it, and `dispatch/mod.rs` lists it among the methods intercepted before dispatch, because reading a file is I/O. `crates/server/src/connection.rs` answers it with `running` true, reading through `log.rs` on the connection's thread, outside the runtime's lock. `crates/steg/src/cli/log.rs` (new), dispatched from `main.rs` as `server.start` is, connects without autostart; when no server answers, or it refuses the method, it reads the files itself with the same function, with `running` false in the first case and true in the second. With no log the text is empty, the path is named and the status is 0. A plain `log show` prints the text as lines. doc-2 sections 3 and 8 gain `log show`.

A person can try: `steg log show` with the server stopped and running.

### Step 7: The window says which side is older
- delivers: R6, R7

Waits on C4: the notice is drawn in the design artifact (decision-10) first, and its task takes words, place and look from there.

`attach_over` (`crates/app/src/startup.rs`) keeps the hello's identity on `Attached`, where it now discards it. `crates/app/src/server_age.rs` (new) holds what is decided without a window from step 1's comparison, and `window.rs` draws it. Every new attachment sets it, so it is there after opening and after "Start again". It takes no focus, so typing reaches the pane. An older app is told so with no restart offered.

A person can try: open a rebuilt app on a running server.

### Step 8: Restart from the window
- delivers: R9, R11

Waits on C4, and on `restore-layout-after-restart`'s plan (pull request 479), steps 5 (its R17, the session shown last) and 7 (its R18, the stopped screen and "Start again"). Those replace `a-window-to-work-in` plan steps 45 and 47, which are not to be cut as tasks.

The offer on step 7's notice opens a question built like the close question (`closing.rs`, `server_age.rs`), asked every time. It reads `session.list`, `tab.list` and `pane.list` for all sessions over the window's connection, counts and words with `ending.rs`, leaves out a count that could not be read, and selects keeping; Escape keeps (C2). Confirmed, the window sends `server.stop` with `force`, waits for the connection to close and then does what "Start again" does, without a click: it starts the `steg` `resolve_binary` finds and opens a session by the rule for the one shown last. A failure shows that plan's stopped screen with the reason and its button. A connection that closes without a confirmed restart starts nothing.

A person can try: restart an old server from the window.

## Risks

- Steps 4 and 5 are the riskiest: they touch how the server starts and stops, add a panic hook and files in the person's home. A logging fault must not end a session, so every write ignores its error and nothing in the hook may panic.
- The build script makes every change under `crates/` recompile the sdk and all that depends on it, which is everything. Step 1 measures it; if it is too slow, stop and tell the owner.
- Two separate cargo invocations that gave the sdk's build script two units would make a dirty build look older than itself, and put the notice in capture stills. Step 1 checks this.
- The old server holds the arbiter's lock while it ends programs. The new one waits for it (`attempt`, `arbiter.rs`), but only for `arbitration_timeout`; step 8 tests a restart with a program that ignores the first signal, and the failure shows "Start again".
- C1: the plan keeps place and kind and drops every message, the safer choice until the owner decides. A fault is harder to diagnose for it.
- C2: until layout restore exists a confirmed restart loses everything.
- C3: an agent in a pane can read the notice and pass `--force`; step 2 keeps `--force` out of the notice, and nothing more stops it.
- C4: steps 7 and 8 cannot be cut into tasks until the artifact draws them.

No decision record changes.

## Proof

- R1: a test in `cli_server_age.rs` that `server show --json` from the test's own binary equals the sdk's constant; on the task's pull request, `server show` after `just build-app`, and the two-invocation check of step 1. After step 7, the owner opens a freshly built app and sees no notice.
- R2: `server_show_stop.rs`: the three fields with and without `--json`, and `version` as before; `record.rs`'s test that fields and keys match, and that a record without them still decodes.
- R3: unit tests in `build_info.rs`: same commit clean; same commit dirty at two times; empty commits; no server identity; each side earlier. `handshake.rs`: a hello without `build` decodes.
- R4: `cli_server_age.rs` against a fake server built from `accept_or_refuse` with an older identity and with none: one line on standard error for a plain command, `--json`, `-q` and `event watch`; standard output and status equal to the same run with a same-build server. Negative control: a same-build server prints nothing.
- R5: the same test with a newer identity: says the CLI is older, names no restart.
- R6: unit tests in `server_age.rs`; a window test that attaches to an older and a same-build server and that a key typed with the notice up reaches the pane; stills on the pull request against the drawing.
- R7: the same with a newer server: no restart offered.
- R8: `cli_server_age.rs`: after each command the fake or real old server has had no `server.stop`; a window test that attaching sends none and that keeping sends none.
- R9: unit tests of the wording for zero, one, several, unknown panes and each failed read; a window test with two sessions that the counts cover both, keeping is selected and Escape sends nothing.
- R10: unit tests of `ending.rs`: a server that says nothing about restoring is told as losing everything, from the CLI and the window alike.
- R11: a window test against a real server: confirm, the old server ends, one new server answers, the session is chosen by the rule; with a binary that cannot start, the stopped screen shows why and offers again; a connection closed without confirming starts nothing.
- R12: `server_show_stop.rs`: two sessions with a running and an ended program, exact words and status 1; `cli_server_age.rs`: a fake old server with no `blocks_close` and one whose `session.list` or `pane.list` fails.
- R13: `cli_server_age.rs`: the older-server line names `steg server stop`, not `--force`, and says every session and program ends.
- R14: `server_log.rs`: start and stop records for an asked stop and an idle stop, the start's on-demand flag both ways, and, in `crates/steg/tests/server_log_process.rs`, no stop record after `SIGKILL` of a spawned `steg server start`.
- R15: unit tests of the formatter and path cutting; `cli_log.rs` with a forced failure to start finds the fixed wording and error number; a test in `crates/steg/tests/server_log_process.rs` that a panic in `panic_fixture` is logged with file and line and without its message.
- R16: `server_log.rs`: run a session with a marker in the label, folder, command, typed text, output and environment, cause an error, and find no marker in the log. The record type takes no free text.
- R17: unit test of rotation at the limit: two files, each at most 1 MiB, after many writes.
- R18: tests of the path function (unset, relative, absolute) and of `state_dir.rs`: modes 0700 and 0600, a symlink as file and as folder refused and its target unchanged. Ownership by another user is checked by a unit test of the pure decision.
- R19: `server_log.rs`: with `XDG_STATE_HOME` a plain file the server starts, a session runs and `server stop` works.
- R20: unit test of the names for the default socket, the same path given explicitly and another; two servers on two sockets leave two files, each with one start.
- R21: `cli_log.rs`: no log, server stopped, server running, both files in order, `-q` and `--json`, `api call log.show`, a fake server that refuses the method, and that no server was started.
- R22: the same tests check `running` in each case.

Each step ends with `just check`.
