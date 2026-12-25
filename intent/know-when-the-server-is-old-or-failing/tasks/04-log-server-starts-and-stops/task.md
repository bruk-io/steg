---
kind: task
step: 4
delivers: [R14, R17, R18, R19, R20]
depends: [01-server-show-gives-build-identity]
size: 5
---
# Task: The server writes when it started and stopped

## What to build

This is step 4 of `plan.md` in `intent/know-when-the-server-is-old-or-failing/`; its `spec.md` there holds the requirements. It builds on task 01, whose `BuildIdentity` the start record carries. It is a 5: it changes how the server starts and stops and adds files in the person's home. It is not split because the folder rules, the writer and the two records prove nothing apart.

The state folder is shared with `intent/restore-layout-after-restart/plan.md` step 1 and is as that step describes it, under its names. If it is on `main`, use its `state_dir.rs`, its file-name function and `ServerConfig.state_dir`. If not, add them exactly as described there, and that plan uses them.

- `crates/sdk/src/paths.rs`: two pure functions, the state folder (`$XDG_STATE_HOME/steg/`, or `~/.local/state/steg/` when unset or not absolute) from `XDG_STATE_HOME` and `HOME`, and a file name for a socket: a fixed stem when the socket is what `socket_path` gives with no explicit value, else `<stem>-<hash>`, here `server.log` or `server-<hash>.log`. The hash is written out (FNV-1a), since std's may change between releases.
- `crates/server/src/state_dir.rs` (new): makes the folder with mode 0700 and each file with mode 0600 and `O_NOFOLLOW`, from creation; refuses a link, a file that is not regular, another owner and write access for group or others, on the folder and on each file, for reading and writing.
- `ServerConfig` (`crates/server/src/config.rs`) gains `state_dir: Option<PathBuf>`, `None` by default, so that tests and examples that call `listen::run` or `serve` write nothing. `run_server_start` (`crates/steg/src/main.rs`) sets it from the server's environment. The log's path is that folder and the file name; there is no second field for it.
- `crates/server/src/log.rs` (new): a pure formatter of one record to one line with a UTC time, and a writer that appends, moving `server.log` to `server.log.1` before it would pass 1 MiB. A record is a closed enum, so no caller can pass free text: here a start (process id, build identity, on demand) and a stop (asked or idle). Write failures are dropped. A process that did not become the server never rotates the file.
- `crates/server/src/listen.rs` records the start and the stop; `Stopper` carries why it stopped, set by `server.stop` in `connection.rs` and by the checker in `idle.rs`. If the signal handlers of `restore-layout-after-restart` are there, their stop records as asked. A hang or a kill writes nothing.
- No test or capture may write into the person's state folder: each file in `crates/steg/tests` that runs the binary sets `XDG_STATE_HOME` to a temporary folder through a helper in `tests/support/mod.rs`, and `just capture-scenario` sets it to the run's socket folder.
- `crates/steg/tests/server_log_process.rs` (new) holds the proofs that need the real binary. It is declared in `crates/steg/Cargo.toml` with `required-features = ["fixtures"]`, and the `check-packages` line in the justfile that runs `steg`'s fixture tests names it, or it never runs.

A logging fault must never end a session or stop the server starting.

## Done when

- `crates/server/tests/server_log.rs` (new) shows start and stop records for an asked stop and an idle stop, with the start's on-demand flag both ways.
- `server_log_process.rs` shows no stop record after `SIGKILL` of a spawned `steg server start`, and it runs under `just check`.
- A unit test of rotation shows two files, each at most 1 MiB, after many writes.
- Tests of the path function (unset, relative, absolute) and of `state_dir.rs`: modes 0700 and 0600, a symlink as file and as folder refused with its target unchanged. Ownership by another user is checked by a unit test of the pure decision.
- With `XDG_STATE_HOME` a plain file the server starts, a session runs and `server stop` works.
- A unit test covers the names for the default socket, the same path given explicitly and another; two servers on two sockets leave two files, each with one start.
- Every test file that runs the binary, and `just capture-scenario`, sets `XDG_STATE_HOME` to a temporary folder.
- `just check` passes.
