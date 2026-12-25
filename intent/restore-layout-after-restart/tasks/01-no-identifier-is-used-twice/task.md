---
kind: task
step: 1
delivers: [R12]
size: 5
---
# Task: No identifier is used twice, and the server has a state folder

## What to build

Step 1 of `intent/restore-layout-after-restart/plan.md` (R12; spec "Design" and C3).

Identifiers start at zero in every server today (`crates/kernel/src/ids.rs`). Make a new server start above everything an earlier one on the same socket used.

- `crates/sdk/src/paths.rs`: two pure functions. One gives the state folder from `XDG_STATE_HOME` and `HOME` (`$XDG_STATE_HOME/steg/`; unset or relative gives `~/.local/state/steg/`). The other gives a file name for a socket: a fixed stem when the socket is what `socket_path` gives with no explicit value, else `<stem>-<FNV-1a of the path>`. Write the hash out; std's may change between releases.
- `crates/server/src/state_dir.rs` (new): makes the folder with mode 0700 and each file with mode 0600 and `O_NOFOLLOW`, from creation. It refuses a link, a non-regular file, another owner and write access for others, on the folder and on each file, for reading and writing. It writes atomically (temporary file, `fsync`, rename, `fsync` of the folder). Later tasks save the layout through it.
- `crates/kernel/src/ids.rs`: `Ids::starting_at(u64)` and a read of the next value; `Tree` (`tree.rs`) takes the starting value. The kernel reads no clock or file.
- `crates/server/src/id_mark.rs` (new): the start is the larger of the mark on disk and the seconds since 1970 times 256. The mark written is the start plus 2^20, before the accept loop (`listen.rs`). When half the block is used, checked after each request and each new client, the next block is written from a thread of its own. An unreadable or refused mark leaves the time.
- `ServerConfig` (`config.rs`) gains `state_dir: Option<PathBuf>`, `None` by default, so in-process tests and `examples/zsh_server.rs` write nothing. `run_server_start` (`crates/steg/src/main.rs`) sets it from the server's environment.
- No test or capture may write into the person's folder: every test in `crates/steg/tests` that starts the binary sets `XDG_STATE_HOME` through `support/mod.rs`, and `just capture-scenario` (`justfile`) sets it under `$sock_dir`.

The plan of `know-when-the-server-is-old-or-failing` (step 4) uses the same state folder. If its task is already on `main`, use its functions and module; if not, write them here under the names above.

## Done when

- Two servers started one after the other on one socket mint no identifier in common, also with the mark file removed between them; an identifier held from the first gives exit status 3 against the second.
- Unit tests cover the start in `ids.rs` and `id_mark.rs` (mark ahead of time, time ahead of mark, unreadable mark).
- The folder is 0700 and each file 0600; a linked file or folder and one writable by others are neither read nor written and the target is unchanged; another owner is covered by a unit test of the pure check.
- Two sockets use two mark files, and the default socket has the fixed name also from a shell where `STEG_SERVER` is set to it.
- No test in `crates/steg/tests` and no capture scenario writes outside its own temporary folder.
- `just check` passes.
