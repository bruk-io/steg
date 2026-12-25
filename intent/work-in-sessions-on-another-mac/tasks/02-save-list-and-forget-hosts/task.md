---
kind: task
step: 2
delivers: [R4, R5, R6, R7, R10, R16]
depends: [01-relay-and-ssh-command-line]
size: 5
---
# Task: host set, list, show and unset save hosts that survive a restart

## What to build

Step 2 of `intent/work-in-sessions-on-another-mac/plan.md` (R4 to R7, R10, R16 in `spec.md`). A saved host is a label, an SSH destination (the label itself when none is given) and optionally where `steg` is on that Mac. The local server owns them; no configuration file is needed or written.

Before this is started, the person has done the run on two real Macs described in task 01. If it showed that a server started over SSH cannot read the login keychain (spec C4), the owner is told before task 03.

1. New `crates/sdk/src/description/methods/host.rs`: `host.list`, `host.show`, `host.set` (`--destination`, `--binary`, `--force`) and `host.unset --label`, with `HostRecord` in `record.rs`, the noun in `nouns.rs` and the module in `methods/mod.rs`. `host.check` is task 04. The `host` commands are generated from the description.
2. `methods/errors.rs` and `description/shapes.rs` gain one code, "already saved", exit status 1, for a `set` that would change a saved destination or binary without `--force`; its message gives what is saved. A `set` that changes nothing succeeds. An unknown label is `NoSuchTarget`.
3. New `crates/server/src/hosts.rs`: pure checks and the file format, and a thin reader and writer on `state_dir.rs`.
   - A label follows `crates/kernel/src/label.rs` and is not `local`. A destination that is empty or begins with `-`, and a binary with a line break or other control character, are refused. The same checks run on what is read, so a hand-edited file gets no further.
   - The file is in `$XDG_STATE_HOME/steg/`, or `~/.local/state/steg/` when that is unset or not an absolute path. It is `hosts.json` for the default socket and `hosts-<hash of the socket path>.json` for another, by the same naming function as the server log.
   - The folder is made with mode 0700. The file is written whole to a temporary name with mode 0600 and renamed, under one lock so two clients cannot lose each other's save.
   - A file or folder that is a symbolic link, the wrong kind, another user's or writable by group or others is neither read nor written. A file that cannot be read is never overwritten. Every method answers with the path and the fault.
4. `host.*` is answered in `crates/server/src/connection.rs`, outside the runtime's lock, and listed with the intercepted methods in `dispatch/mod.rs` (`dispatch/outcome.rs` as needed). `config.rs` and `listen.rs` carry the file's path; it is `None` by default so tests write nothing.
5. Every test in `crates/steg/tests` that runs the binary sets `XDG_STATE_HOME` to a temporary folder.
6. `docs/spec/doc-2 - Spec-CLI.md` sections 3, 5 and 8 gain the `host` rows and `--force`.

`state_dir.rs`: the state folder, its functions in `crates/sdk/src/paths.rs` and `crates/server/src/state_dir.rs`, belongs to step 4 of the plan of `know-when-the-server-is-old-or-failing`, and step 1 of the plan of `restore-layout-after-restart` adds it under the same names. Call what is on `main` and write no second copy. If neither is there, add it as those two plan steps describe it.

The global `--host` flag does not exist yet; task 03 adds it and refuses it on `host` commands.

It is a 5 for a new noun through the sdk, server and CLI and a file with safety rules for links, owners, modes, failed writes and two writers. It is not split: the methods cannot be tried without the file, and the file rules are its main risk and are judged through the methods.

If `read-reference-docs-for-the-cli-and-api` is on `main` (`crates/steg/tests/reference_marks.rs` exists), run `just generate-reference`, commit the pages, and add its cases for the `host` methods and their parameters.

## Done when

- `host set work --destination me@work`, a server restart, then `host list` shows it.
- `cli_hosts.rs` (new) covers `list`, `show`, `set`, `unset --label`, bad labels and `local`.
- A changing `set` is status 1 and prints what is saved; with `--force` it changes; an unchanged one succeeds.
- Two servers on different sockets each see only their own hosts, and no configuration file is created.
- Unit tests in `hosts.rs` and `state_dir.rs` and tests in `cli_hosts.rs` cover bad JSON, a symbolic link as file and as folder, mode 0666, a non-regular file, another owner (as a pure decision) and a failed write, and the bytes on disk are unchanged in each.
- After `set`, `list`, `show` and `unset`, a stand-in `ssh` first on `PATH` was never run.
- Every `crates/steg/tests` test that runs the binary sets `XDG_STATE_HOME`.
- doc-2 has the `host` rows and `--force`.
- `just check` passes.
