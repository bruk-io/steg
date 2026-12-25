---
kind: task
step: 2
delivers: [R1, R3, R4, R5, R6, R15, R16, R17, R19]
depends: [01-escaper-and-file-checks, 02-viewer-launcher]
size: 5
---
# Task: pane split --file shows a text file beside you, safely

## What to build

Plan step 2, second piece: `steg pane split --file notes.txt` works and can be tried, with the safety tests of the whole path. It uses the check and escaper (task 01) and the launcher and writer (task 02) in `crates/server/src/viewer.rs`. Read the spec's R1, R3 to R6 and R15 to R19.

It is a 5 because it has several moving parts (description, kernel, launch, CLI, safety tests). It is not split further: nothing that shows a file ships without the safety tests.

- `crates/sdk/src/description/methods/pane.rs` (and `shared.rs` if needed): `file` (path) on `pane.split`; `direction` stops being required in the description, and dispatch still refuses a split with neither `direction` nor `file`. With `file`, direction defaults to right and `focus` to false; without it nothing changes. `--focus` with a file calls `Tree::focus_pane`, so the pane's tab becomes current too. Add to `methods/tests.rs` as needed.
- `crates/kernel/src/pane.rs`, `tree.rs`, `lib.rs`: `Pane` gains `viewing: Option<Viewing>` holding the canonical path. Its `Program::Command` argv is `/usr/bin/less -- <path>` (what the record's `program` and the title show) and its working directory is the file's folder.
- `crates/server/src/runtime/start.rs` (`Runtime::launch_spec`): for a viewing pane, build the launcher's argv and the environment: the usual one with every `LESS*` variable removed, then `LESSSECURE=1` and `LESSCHARSET=utf-8`. The file is checked before the server's lock; `launch_spec`, which runs under it, is handed the checked handle and opens nothing. See also `runtime/mod.rs`, `dispatch/pane.rs`, `server/src/pane.rs`.
- `pane start` on a viewer is refused with status 1 until task 04.
- The server refuses `file` with `program` or `cwd` with `bad_request` (status 2) before anything is made. `--env` (intent `start-a-program-with-its-own-environment`, built earlier in the build order) is expected on `main`: if `env` is on `pane.split`, the server refuses `file` with `env` the same way, so that no given variable reaches the viewer.
- CLI: new `crates/steg/src/cli/show_file.rs`, called from `connect.rs`, makes a relative `--file` absolute against the CLI's folder. The help of `--file` says it shows a text file read-only and that focus stays.
- Tests: new `crates/steg/tests/cli_show_file.rs` and `cli_viewer_safety.rs` drive a real server (the launcher is the `steg` binary).

The app's behaviour and appearance do not change.

## Done when

- `cli_show_file.rs`: in a pane, with no config, `pane split --file` prints an identifier and `pane capture` of it shows the first line; `--direction down` places it below (R1).
- `runtime/start.rs` unit tests compare current pane and tab before and after a split with a file, with and without `--focus` from a tab that is not current, and show a split with no file still takes focus (R3).
- `cli_show_file.rs`: a relative path run from a third folder shows the right file (R4).
- `cli_show_file.rs`: missing, unreadable, folder, device, named-pipe, zero-byte and non-UTF-8 paths are refused with status 1 and `pane list` is equal before and after (R5).
- `cli_show_file.rs`: files with no extension, an unknown one, empty and `.md` are shown (R6).
- `cli_viewer_safety.rs`: with a hostile `LESS*`, lesskey file, `VISUAL` and `EDITOR` in the server's login environment, sending the edit, examine, shell, pipe and log keys leaves the pane with no new child process and no new or changed file (R15).
- `cli_viewer_safety.rs`: colour, title, OSC 8, OSC 52 and U+009B content, with `LESS=-r` and then `-r` and `-R` typed, shows escaped on screen, leaves the title unchanged and sends an attached client no copy message (R16).
- `cli_show_file.rs`: `pane close` of a running viewer is refused without `--force`, and of an ended one succeeds (R17). Closing a running one in the window asks first, tried by a person.
- `cli_show_file.rs`: `--file` with a program or `--cwd`, or with `--env` if `pane.split` has it, exits 2 and `pane list` is unchanged (R19).
- `pane start` on an ended viewer is refused with status 1.
- `just check` passes.
