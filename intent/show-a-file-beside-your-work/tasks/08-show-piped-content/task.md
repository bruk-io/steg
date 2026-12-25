---
kind: task
step: 6
delivers: [R11, R12, R13, R14, R19]
depends: [06-reuse-the-pane-showing-a-file]
size: 5
---
# Task: pane split --file - shows what is piped in

## What to build

Plan step 6. `steg pane split --file - --type <name>` shows what is piped in, in a new pane (R11 to R14).

**Before this can be built**, a change to decision-1's parameter table (`docs/decisions/decision-1 - The-one-description-stegs-API-is-defined-in.md`) must be merged as its own pull request holding only that record: a field `stdin` (boolean, false by default), "the CLI declares no flag; it fills this from standard input". Without it `content` would become a `--content` flag, which puts private text on a command line and lets `--type` be used without `--file -`. It is a field that defaults to false, not a fifth `Role`, so an older reader of a description still reads it. If the row is not on `main`, open that pull request first and stop.

Then:

- `stdin` on `Param` (`crates/sdk/src/description/shapes.rs`, `methods/shared.rs`), skipped by `add_param` in `crates/steg/src/cli/tree.rs`. The tests in `description/request.rs` and `wire/connection.rs` build a `Param` and need the field.
- `content` (text, `stdin`) and `type` (text) on `pane.split`; a shared `MAX_VIEWER_CONTENT` of 1 MiB in the sdk (`lib.rs`). 1 MiB escaped as JSON is at most about 6 MiB, under `MAX_PAYLOAD`.
- `cli/show_file.rs` turns `--file -` into `content`: it requires `--type` before reading, never reads a terminal, reads at most one byte over the limit, and refuses over-limit or non-UTF-8 input with status 1. It refuses `--file -` without `--type`, and `--type` without `--file -`, with status 2 before reading input. The server checks size and zero bytes again for API callers.
- For placement and focus, `content` counts as `file` (tasks 03, 05 and 06, which say `file`): `direction` defaults to right and `focus` to false (R3), and dispatch accepts a split with `content` and no `direction`. `--tab`, `--direction`, `--focus`, `--reuse` and `--no-reuse` are accepted with it, with the same refusal of `--tab` with `--direction`; reuse has no effect (R14).
- The kernel holds only `Viewing::Piped { type }`. The bytes are an `Arc<[u8]>` on the pane's `PaneHandle` (`crates/server/src/pane.rs`), so every way of closing a pane, a replacement and a server stop drop them. The writer of task 02 escapes and feeds them. Nothing writes them to a file or a log, and no error message repeats them.
- The argv shown is `/usr/bin/less`, the folder is home. Reuse never applies to content. `pane start` feeds the same bytes again, with no file to check.
- The server refuses with status 2: `content` with `program`, `cwd` or `file`; `content` without `type`, or the reverse. It refuses `content` with `env` too, if `env` is on `pane.split` (task 03).
- Tests go in a new `crates/steg/tests/cli_show_piped.rs`.

It is a 5: the description, the CLI's reading of input, the server's memory and restart all change. It is not split because the only separable part, the `stdin` field, does nothing and proves nothing until `content` uses it.

## Done when

- The decision-1 `stdin` row is on `main`, merged in a pull request of its own.
- `cli_show_piped.rs`: piped text is shown in a new pane; a zero byte or non-UTF-8 input is refused with status 1 and nothing is made (R11).
- `cli_show_piped.rs`: exactly 1 MiB is shown and one byte over is refused with status 1 and a message saying the limit, from the CLI and from `api call` (R12).
- `cli_show_piped.rs`: a marked string is found in no file under the server's temporary, runtime and home folders while the viewer runs, after it ends and after the pane closes; the reviewer reads the path of `content` and finds no write or log of it (R13).
- `cli_show_piped.rs`: the same content piped twice makes two panes (R14), and `pane start` on an ended one shows it again.
- `cli_show_piped.rs`: `--file -` without `--type`, `--type` without `--file -`, and `content` with `program`, `cwd` or `file`, or with `env` if `pane.split` has it, exit 2 with the tree unchanged (R19).
- `cli_show_piped.rs`: piping with no `--direction` opens the pane to the right and leaves the current pane and tab unchanged, from the CLI and from `api call` with `content` and no `focus` (R3).
- `cli_show_piped.rs`: `--focus` moves focus to the new pane, and `--file - --tab` opens it in a new tab (R2, R3).
- `cli_drift.rs` passes and there is no `--content` flag.
- `just check` passes.
