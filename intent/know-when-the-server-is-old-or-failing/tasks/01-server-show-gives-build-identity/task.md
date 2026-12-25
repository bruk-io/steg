---
kind: task
step: 1
delivers: [R1, R2, R3]
size: 5
---
# Task: Every build has an identity, shown by server show

## What to build

This is step 1 of `plan.md` in `intent/know-when-the-server-is-old-or-failing/`; its `spec.md` there holds the requirements. It is a 5: a build script that decides when the whole workspace rebuilds, git paths that differ in a worktree, and a handshake parameter with callers in several crates.

`crates/sdk/build.rs` (new) emits, as `cargo:rustc-env`, the commit, whether `git status --porcelain` shows anything, and the build time in milliseconds since 1970. It uses std only. It reruns on `crates/`, `third_party/`, `Cargo.toml`, `Cargo.lock` and, so that a commit alone is seen, on the paths `git rev-parse --git-path` gives for `HEAD`, `logs/HEAD` and the current branch's ref, or `packed-refs` where there is no loose ref. It emits `rerun-if-changed` only for a path that exists (cargo treats a missing one as always changed, and `--git-path` prints a path either way). It does not watch `index`, and runs git with `--no-optional-locks` so that `git status` does not rewrite it. Outside a checkout, or with no `git`, the commit is empty and nothing fails. The script runs a process and reads the clock, which `crates/sdk/clippy.toml` forbids the sdk's code, so it carries its own `#![expect]`; `.claude/rules/sdk.md` and `crates/sdk/CLAUDE.md` gain a sentence naming the build script beside the local-socket provider.

`crates/sdk/src/build_info.rs` (new, exported from `lib.rs`) holds `BuildIdentity { commit, changed, built }`, the constant for this build, and the one pure comparison of R3 (`Same`, `ServerOlder`, `ServerNewer`), taking the server's identity as an `Option`. An empty commit never matches by commit alone. None is `ServerOlder`. Equal times that are not the same build count as `Same`. `work-in-sessions-on-another-mac` R14 will use this function.

`ServerHello` (`crates/sdk/src/wire/handshake.rs`) gains `build`, optional and defaulted. `Connection::accept_or_refuse` takes the identity as a parameter, so that tests can stand in for an older or newer server; `crates/server/src/connection.rs` passes the real one, and the callers in the tests of `crates/sdk/src/wire/connection.rs`, `crates/sdk/src/local_socket.rs`, `crates/sdk/tests/connection.rs`, `crates/app/src/startup.rs` and `crates/steg/tests/cli_exit_statuses.rs` change with it. `ServerRecord` (`crates/sdk/src/record.rs`) and `server_fields()` (`crates/sdk/src/description/methods/server.rs`) gain `build_commit`, `build_changed` and `build_time`, optional on the record (see `.claude/rules/sdk.md`), filled in `crates/server/src/dispatch/server.rs` and in the test of `dispatch/outcome.rs`. `version` and `PROTOCOL_VERSION` are unchanged. `docs/spec/doc-2 - Spec-CLI.md` section 8 gains the fields. No requirement number in `docs/spec` changes.

`work-in-sessions-on-another-mac` (its plan step 7) adds `ServerHello.started`. The two fields are independent; whichever is second keeps both.

The build script makes every change under `crates/` recompile the sdk and everything on it. Measure it, and if it is too slow, stop and tell the owner.

## Done when

- `steg server show` gives `build_commit`, `build_changed` and `build_time`, with and without `--json`, and `version` is as before (`crates/steg/tests/server_show_stop.rs`).
- A test in `crates/steg/tests/cli_server_age.rs` (new) shows that `server show --json` from the test's own binary equals the sdk's constant.
- `record.rs`'s test that fields and keys match passes, and a record without the three fields still decodes.
- Unit tests in `build_info.rs` cover: same commit clean; same commit dirty at two times; empty commits; no server identity; each side earlier.
- A test shows that a hello without `build` decodes.
- The pull request records that a second `cargo build -p steg` with nothing changed recompiles nothing, once with the branch ref packed and once in a worktree.
- The pull request records the time of an incremental `cargo build -p steg` after touching one server file, before and after this change.
- The pull request records that `built` does not change between `cargo build -p steg` and a following `cargo build -p steg-app` on a tree with uncommitted changes, and the output of `server show` after `just build-app`.
- `just check` passes.
