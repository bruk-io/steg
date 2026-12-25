---
kind: plan
---
# Plan: A person or agent can show a file in a pane beside the current one

An agent drafted this plan. It is Large: it crosses the CLI, the server and the kernel and adds
ordering between requests.

## Files that change

- crates/sdk/src/description/shapes.rs
- crates/sdk/src/description/methods/pane.rs
- crates/sdk/src/description/methods/shared.rs
- crates/sdk/src/description/methods/errors.rs
- crates/sdk/src/description/methods/tests.rs
- crates/sdk/src/record.rs
- crates/sdk/src/description/request.rs
- crates/sdk/src/wire/connection.rs
- crates/sdk/src/lib.rs
- crates/kernel/src/pane.rs
- crates/kernel/src/tree.rs
- crates/kernel/src/lib.rs
- crates/server/src/viewer.rs (new)
- crates/server/src/lib.rs
- crates/server/src/pane.rs
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/start.rs
- crates/server/src/dispatch/pane.rs
- crates/server/src/dispatch/outcome.rs
- crates/steg/src/main.rs
- crates/steg/src/cli/mod.rs
- crates/steg/src/cli/connect.rs
- crates/steg/src/cli/tree.rs
- crates/steg/src/cli/show_file.rs (new)
- crates/steg/tests/cli_drift.rs
- crates/steg/tests/cli_show_file.rs (new)
- crates/steg/tests/cli_viewer_safety.rs (new)
- crates/steg/tests/cli_show_piped.rs (new)
- crates/app/src/caption.rs
- crates/app/src/startup.rs
- crates/app/src/window/attachment_tests/palette/closing.rs

`request.rs` and `wire/connection.rs` change only because their tests build a `Param`, and the
three files under `crates/app` only because they build a `PaneRecord`, field by field.
The app's behaviour and appearance do not change. The spec records that the design artifact
(version `1798168242-fe7a`) draws no viewer; this plan takes nothing from it.

## Order of work

Nothing that shows a file ships without the safety work: step 1 builds the escaper and the
checks before anything calls them, and step 2 carries the safety tests of the whole path.

### Step 1: The escaper and the file checks
- delivers: R5, R16

Groundwork: nothing calls it yet. `crates/server/src/viewer.rs` (new, declared in `lib.rs`) gets
the two pure parts, with their unit tests.

**The content is escaped, for files too** (the spec's first way; turning option keys off was not
found in `man less`). One pure function, streaming: every C0 control but newline
and tab, DEL, U+0080 to U+009F and any byte that is not UTF-8 are written as visible text (`^[`,
`<9B>`). The CR of a CRLF pair is dropped. A character split across chunks is carried over.

**The checks (R5).** The path must be absolute; open it once with `O_NONBLOCK`; require a regular
file from the open handle (so a named pipe or device cannot hang the server); read 64 KiB and
require no zero byte and UTF-8, a cut last character allowed. The function returns that open
handle, which is what is fed to the viewer. Refusals use `program_failed` (status 1) with a
message that says which; widen that code's summary in `errors.rs`.

### Step 2: Show a text file beside you
- delivers: R1, R3, R4, R5, R6, R15, R16, R17, R19

`steg pane split --file notes.txt` works and can be tried. R19 here is `--file` with a program or
`--cwd`.

**What was tried, and changes the spec's design.** macOS `/usr/bin/less` (less 668) was run in
a pseudo-terminal on 2026-12-25, outside steg.

- Given a named pipe, it never sees the end of it: after `G` then `g` it stays at "Waiting for
  data". With `--no-poll` and `--exit-follow-on-close` it did the same. So the spec's proposal
  of a named pipe opened by `less` does not work.
- Given an anonymous pipe on standard input, it read keys from the terminal, and `G`, `g`, `R`
  and a search worked.
- With `LESSSECURE=1`, standard input a pipe, a lesskey file and `VISUAL`/`EDITOR` set, the keys
  for edit, shell, pipe and examine answered "Command not available", a lesskey binding did
  nothing and no file appeared.

`portable-pty` always gives a program the terminal as standard input, so a small launcher is
needed:

- `crates/server/src/viewer.rs`: `pub fn exec(fifo)` starts `/bin/cat <fifo>` with its output
  piped, in a process group of its own (so ctrl-C in `less` does not cut the feed), then replaces
  itself with `/usr/bin/less`, that pipe as standard input. No shell. `less` is then the pane's
  process, so closing and exit codes are as for any command pane.
- `crates/steg/src/main.rs`: when the first argument is `__viewer`, call it before the command
  tree is built. It is not a command: it is in no help, completion or description.
- `viewer.rs` also makes a mode-0700 folder under the temporary folder, holding one named pipe
  per run, and a writer thread. The thread opens the pipe without blocking until `cat` has it
  or the run ends, removes the name and the folder, then copies in chunks. No open or write
  happens under the server's lock.

Both the escaper and the check of step 1 are used here. The check is made before the server's
lock, and `launch_spec`, which runs under it, is handed the checked handle and opens nothing.

**The API and the pane.** `pane.rs` (sdk): `file` (path) on `pane.split`; `direction` stops being
required in the description, and dispatch still refuses a split with neither `direction` nor
`file`. With `file`, direction defaults to right and `focus` to false; without, nothing changes.
`--focus` with a file calls `Tree::focus_pane`, so the pane's tab becomes current too. The kernel
`Pane` gains `viewing: Option<Viewing>`, holding the canonical path; its `Program::Command` argv
is `/usr/bin/less -- <path>`, which is what the record's `program` and the title show, and its
working directory is the file's folder. `Runtime::launch_spec` (`runtime/start.rs`) builds the
launcher's argv and the environment for a viewing pane: the usual one with every `LESS*` variable
removed, then `LESSSECURE=1` and `LESSCHARSET=utf-8`. `pane start` on a viewer is refused with status 1
until step 3.

The server refuses `file` with `program` or `cwd` with `bad_request` (status 2), before anything
is made.

**CLI.** `crates/steg/src/cli/show_file.rs`, called from `connect.rs`, makes a relative `--file`
absolute against the CLI's folder. The help of `--file` says it shows a text file read-only and
that focus stays.

### Step 3: Start an ended viewer again
- delivers: R8

`pane start`, and Return in an ended viewer, show the file again, checked again first. Only the
pane holds the viewer's path, and `try_run_again` (`runtime/start.rs`) takes the state lock before
it finds the pane, so a viewer takes two locks:

1. Under the lock, find the pane, make today's checks, and read its `viewing` path and run number.
2. Release the lock. Open and check the file.
3. Take the lock again. Confirm that the pane is still there, its path and run number are the
   same and it is still ended; otherwise refuse, as for a pane that is gone or running. Then
   start, handing `launch_spec` the checked handle.

No open or read of the file happens under the lock, so a file on a hung mount stalls only its own
request. The two halves are two functions, so that a test can close or restart the pane between
them. A command pane that is not a viewer keeps today's single lock.

### Step 4: A new tab, and reuse of the pane already showing a file
- delivers: R2, R7, R8, R19

R19 here is `--tab` with `--direction`, and `--tab` or `--reuse` without `--file`.

`--tab` and `--reuse`/`--no-reuse` switches on `pane.split` (`reuse` defaults on). `--tab` uses
`Tree::new_tab` in the target pane's session, keeps the current tab unless `--focus`, and emits
`tab.created` and `pane.created`; `rollback_mint` closes the tab when the start fails.

Reuse: under the server's one lock, the first pane of the target's tab, in `Tab::panes` order,
whose `viewing` is the same canonical path. A running one is returned untouched. An ended one is
started again as in step 3, keeping identifier and place, with the handle this request already
checked before the lock. Finding and
making happen under one lock acquisition, so two requests at once make one pane.

The server refuses `tab` with `direction`, and `tab` or `reuse` given without `file`, with status 2.

### Step 5: Replace what a viewer pane shows
- delivers: R9, R10

`--file` on `pane.set`, handled in `runtime/mod.rs` as a method that starts a program, not by the
plain `dispatch` arm. In order:

1. Check the file (R5) and that the pane has `viewing`; otherwise refuse with status 1, before
   any other property (label, zoomed) is applied.
2. Take a `replacing` lock of the runtime, taken before the state lock, so two replacements and
   a reuse restart cannot interleave.
3. If the viewer is running, signal it as a close does (hang up, then kill after the grace),
   without the state lock, and wait until the **tree** shows the pane ended. Waiting only for the
   process (`PaneHandle::await_exit`) is not enough: the old run's exit may still be queued
   behind the new run's `Resume` and would mark the new viewer ended.
4. Under the state lock, check the pane still exists, set `viewing` and the program
   (`Tree` gains a method for this, allowed only on a viewing pane that has ended), restart
   through `PaneHandle::restart`, then apply the other properties.

`pane.wait` on the old viewer ends with its exit code, and `pane.exited` is emitted, as for any
ended run.

### Step 6: Show what is piped into a new pane
- delivers: R11, R12, R13, R14, R19

`pane split --file -`. R19 here is the mixes of `--type` and `--file -` on `pane split`.

Needs first, as its own pull request: a change to decision-1's parameter table adding a field
`stdin` (boolean, false by default): "the CLI declares no flag; it fills this from standard
input". Without it `content` would become a `--content` flag, which puts private text on a command
line and lets `--type` be used without `--file -`. A field that defaults to false, not a fifth
`Role`, so an older reader of a description still reads it.

Then: `stdin` on `Param` (`shapes.rs`, `shared.rs`), skipped by `add_param` in `cli/tree.rs`;
`content` (text, `stdin`) and `type` (text) on `pane.split`; a shared
`MAX_VIEWER_CONTENT` of 1 MiB in the sdk. `show_file.rs` turns `--file -` into `content`: it
requires `--type` before reading, never reads a terminal, reads at most one byte over the limit,
and refuses over-limit or non-UTF-8 input with status 1. The server checks size and zero bytes
again for API callers.

The kernel holds only `Viewing::Piped { type }`. The bytes are an `Arc<[u8]>` on the pane's
`PaneHandle` (`server/src/pane.rs`), so every way of closing a pane, a replacement and a server
stop drop them. The writer of step 2 escapes and feeds them; nothing writes them to a file or a
log, and no error message repeats them. The argv shown is `/usr/bin/less`, the folder is home.
Reuse never applies to content. `pane start` feeds the same bytes again, with no file to check.

1 MiB escaped as JSON is at most about 6 MiB, under `MAX_PAYLOAD`.

The server refuses with status 2: `content` with `program`, `cwd` or `file`; `content` without
`type` or the reverse. `show_file.rs`
refuses, with status 2 and before reading input, `--file -` without `--type` and `--type` without
`--file -`.

### Step 7: Replace a viewer pane's content with what is piped in
- delivers: R11, R12, R13, R19

`pane set --file -`. `content` and `type` on `pane.set`, with the refusals and limits of step 6,
replacing through step 5's path. The replaced bytes are dropped.

### Step 8: Records and help
- delivers: R18, R20

`PaneRecord` and `pane_fields` gain `file` (the resolved path), `piped` (true for piped content)
and `type`, added after the existing fields; `record_for` fills them. Content is in no record or
event. Finish the help of both commands: what `--file` shows, that focus does not move by default
with it, and how `-` and `--type` are used; reword `--focus`, whose help says it is on by default.

## Risks

- **Riskiest: step 5.** A stale exit of the replaced run, or a close arriving while the lock is
  dropped, would leave a live viewer marked ended or a process with no pane. Test both.
- **The launcher.** The server runs its own binary with `__viewer`. The intent forbids a new
  verb; this is not offered as one, but it is an argument the binary accepts. A binary replaced
  by an upgrade while the server runs must still understand it.
- **C2.** The escaping is steg's own code and is what stands between a hostile file and the
  terminal. `-r` typed in `less` then has nothing raw to pass. Bidirectional formatting
  characters are not control characters and are shown as they are.
- **Large files.** `less` keeps what it has read from a pipe in memory, so paging to the end of a
  very large file costs about its size. The spec sets no limit on files; none is added.
- **A file is streamed**, so bytes after the first 64 KiB that are not UTF-8 show escaped, and a
  file that changes while being read can show a mix.
- **C1.** Piped content is in memory only and lost when the server stops, as the spec requires
  until the owner decides. The operating system may still swap memory to disk.
- **C3, C4, C5** are built as the spec says: a running viewer is left alone on reuse, every type
  is plain text, and closing a running viewer needs `--force`.
- **Neighbours.** This spec owns what a viewer pane's program and environment are, in
  `viewer.rs`. Whichever is built second of each pair does the joining work:
  `start-a-program-with-its-own-environment` refuses `--env` with `--file`;
  `restore-layout-after-restart` must not restart a viewer from its shown argv (it saves no
  command, and no piped content); `float-a-pane-above-the-splits` already refuses `pane split`
  of a floating pane, `--file` included; `let-an-agent-drive-steg-unaided` adds R70 to its skill.
  `send-a-prompt-or-interrupt-to-a-pane` also adds a field to `Param` (`repeats`); the two are
  independent, and each needs its own row in decision-1.
- **What must land first.** Only the decision-1 change, and only before step 6.

## Proof

Real-viewer tests live in `crates/steg/tests`, because the launcher is the `steg` binary; they
drive the API and the CLI of a real server. Unit tests with the fake launcher live beside the
code. `just check` passes at each step.

- R1: `cli_show_file.rs`: in a pane, with no config, `pane split --file` prints an identifier and
  `pane capture` of it shows the first line; `--direction down` places it below.
- R2: `cli_show_file.rs`: `--tab` gives a new tab in the same session with that one pane.
- R3: `runtime/start.rs` unit tests: current pane and tab before and after, for split, `--tab`,
  reuse, and `--focus` from a tab that is not current; a split with no file still takes focus.
- R4: `cli_show_file.rs`: a relative path run from a third folder.
- R5: `viewer.rs` tests for the text check, and `cli_show_file.rs` with a missing, unreadable,
  folder, device, named pipe, zero-byte and non-UTF-8 path, `pane list` equal before and after;
  a character cut at 64 KiB is accepted.
- R6: `cli_show_file.rs`: no extension, an unknown one, empty, `.md`.
- R7: `cli_show_file.rs`: same path, a symlink and a `..` path; another tab; `--no-reuse`;
  `--tab`; two concurrent requests make one pane; two panes showing it, the first wins.
- R8: `cli_show_file.rs`: send `q`, wait for exit, `pane start` (step 3) and show again (step 4), read it
  from the same identifier. A `runtime/start.rs` test closes the pane, and another restarts it,
  between the two locks: the request is refused and nothing is started.
- R9: `cli_show_file.rs`: replace a running and an ended viewer, a changed file, each refusal
  with `--label` leaving the label; replace many times in a row and concurrently, and close
  during a replacement, then no `less` or `cat` is left and the pane says running.
- R10: `cli_show_file.rs`: a shell with a foreground job and a command pane, still running.
- R11: `cli_show_piped.rs`: both commands, the recorded type, zero byte and non-UTF-8.
- R12: `cli_show_piped.rs`: exactly 1 MiB, and one byte over, from the CLI and `api call`.
- R13: `cli_show_piped.rs`: a marked string searched for under the server's temporary, runtime
  and home folders while running, ended and closed; the reviewer reads the path of `content`.
- R14: `cli_show_piped.rs`: the same content twice makes two panes.
- R15: `cli_viewer_safety.rs`: a hostile `LESS*`, lesskey file, `VISUAL` and `EDITOR` in the
  server's login environment; send the edit, examine, shell, pipe and log keys; the pane has no
  new child process and the folders no new or changed file.
- R16: `cli_viewer_safety.rs`: colour, title, OSC 8, OSC 52 and U+009B content, with `LESS=-r`
  and then `-r` and `-R` typed; screen text shows them escaped, the title is unchanged and an
  attached client receives no copy message. `viewer.rs` tests cover chunk boundaries.
- R17: `cli_show_file.rs`: `pane close` of a running viewer is refused without `--force`, and of
  an ended one succeeds. A person closes one in the window and is asked.
- R18: `cli_show_file.rs` and `cli_show_piped.rs` read `pane show` and `pane list` as JSON, and
  call `pane.split` and `pane.set` through `api call`.
- R19: each mix exits 2 and `pane list` is unchanged: `cli_show_file.rs` for those of steps 2 and 4,
  `cli_show_piped.rs` for those of steps 6 and 7.
- R20: `cli_show_piped.rs`: the two help texts; `cli_drift.rs` checks no `--content` flag.
