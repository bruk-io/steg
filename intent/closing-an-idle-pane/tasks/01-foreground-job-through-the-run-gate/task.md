---
kind: task
step: 1
delivers: [R1, R2, R3, R4, R5]
size: 5
---
# Task: The pty's real foreground process group, read through PaneHandle, with no behaviour change yet

## What to build

This is the first of two tasks cut from the plan's step 1 (R1 to R5, "the close rule"),
split because the step's own twelve files separate cleanly along one seam: this task
only exposes a new fact, with nothing in production code acting on it yet, so `main`
stays exactly as it behaves today; the second task (`02-close-refusal-moves-to-runtime`,
which depends on this one) is the only one that changes what `pane close`/`tab close`/
`session close` actually do. `delivers` on both tasks is the whole step's (R1 to R5), as
the plan and skill say for a split step - this task's own tests prove the mechanism in
isolation, not the end-to-end behaviour R1 to R5 describe; task 02's tests are what
actually prove R1, R2, R4 and R5 (R3, the command-pane case, needs no new test at all,
since nothing about a command pane changes in either task).

**Settle the `Sync` risk first, by compiling, not by reading.** The plan's own risk
section names this: `pty.rs`'s existing `RealLauncher::spawn` (`crates/server/src/pty.rs`,
around `:300-362`) already moves `pair.master` into the `resize` closure
(`Box<dyn Fn(u16, u16) -> Result<(), Error> + Send>`). A second closure reading
`master.process_group_leader()` needs either to share that same `master` with `resize`
(which only compiles if `portable-pty` 0.9.0's Unix `MasterPty` is `Sync`, not only
`Send`) or a different split of the two closures over the master. Write the smallest
possible probe - a scratch function or test that holds one `Box<dyn MasterPty>` behind an
`Arc` and calls a method on it from two closures - and let the compiler answer. Delete the
probe once the real code is written; it is not itself one of this task's committed tests.

- If `Arc`-sharing compiles: add `foreground_pgid: Box<dyn Fn() -> Option<i32> + Send>` to
  `SpawnedProgram` (`crates/server/src/pty.rs:58-74`, beside `resize`). In
  `RealLauncher::spawn`, wrap `pair.master` in `Arc` once, build `resize` from an `Arc`
  clone exactly as it builds it today, and build `foreground_pgid` from another clone as
  `master.process_group_leader().map(|pid| pid as i32)` (or the exact `pid_t`/`i32`
  conversion the build needs).
- If it does not compile (`MasterPty` is `Send` but not `Sync`): restructure so one
  closure answers both calls - for example a single closure over the one `master` that
  takes an enum argument (`Resize(u16, u16)` or `ForegroundPgid`) and returns the right
  `Result`/`Option`, with `resize` and `foreground_pgid` each a thin wrapper calling it.
  State on this task's own pull request which shape was needed and why.
- If neither compiles - sharing needs `Sync` and no single-closure restructuring is
  possible either - stop and report that finding, with what was tried, instead of
  inventing a third design.

**Carry the fact from the pty up to a pane's own handle, without a new `PaneCommand`.**
`close_and_dispatch` (task 02) will need this fact synchronously, while already holding
`Runtime`'s one state lock, and three existing doc comments on `PaneHandle`
(`attach_sender`/`capture_sender`/`page_sender`, `crates/server/src/pane.rs`, roughly
`:659-684`) exist specifically to forbid blocking that lock on a reply from a pane's own
worker thread. `RunGate` (`pane.rs`, around `:184-230`) is the existing precedent for
exactly this shape of per-run state, read synchronously under its own short-lived
`Mutex`, never through the worker's command queue - `signal_if_alive`/`await_exit` already
work this way, and `GateState` (around `:184-187`) already holds one piece of live-run
state (`pid: Option<u32>`), set fresh on every `begin_run` (around `:208-213`).

- Add `foreground_pgid: Option<Box<dyn Fn() -> Option<i32> + Send>>` to `GateState`.
- Give `begin_run` a second parameter (the closure, taken from `spawned.foreground_pgid`)
  and have it set the new field alongside `pid`. Its two existing call sites - `start`
  (`pane.rs`, around `:1038-1067`) and `restart` (around `:748-760`) - both pass it; the
  parameter is always given even though a shell pane never restarts, because `begin_run`
  is the one call every pane's spawn goes through.
- Add `RunGate::has_foreground_job(&self) -> bool`, `signal_if_alive`'s own shape (lock,
  read, done, no I/O under the lock): `true` unless `state.pid` and
  `state.foreground_pgid` are both `Some` and the closure's current answer equals the
  recorded pid. `None` either way (no current run, or the pty already gone) answers
  `true` - the conservative read the spec's area of concern C2 chose, so an unreadable
  foreground group is treated as "something is running," never as idle.
- Add `pub(crate) fn has_foreground_job(&self) -> bool` on `PaneHandle`, a one-line
  forward to `self.gate.has_foreground_job()`.

**This task adds no production caller of `PaneHandle::has_foreground_job` - that is task
02's job.** `cargo clippy --all-targets --all-features -- -D warnings` (`just lint`, part
of `just check`) lints the plain lib build (no production caller: dead code) and the
unit-test build (this task's own tests, below, do call it: no dead code there)
separately, so a bare `#[allow(dead_code)]` would either be wrong in one of the two builds
or forbidden outright (`.claude/rules/rust.md`: "never `#[allow]`"). Use
`#[cfg_attr(not(test), expect(dead_code, reason = "wired into \
Runtime::close_and_dispatch by closing-an-idle-pane/02"))]` on `has_foreground_job`
instead: present only in the non-test build, where the lint actually fires and the
expectation is fulfilled; absent in the test build, where the method already has a
caller and no suppression is needed either way. Confirm `just check` is green with this
in place before calling the task done - do not guess that the attribute is right without
running it.

**This task's own real-pty tests, inline, not in `tests/`.** `PaneHandle` has no public
way yet to make a close decide anything from this fact, so there is nothing an
integration test in `crates/server/tests/` could observe through the server's own API -
the existing precedent for proving a `pub(crate)` `PaneHandle` method against a real
process is inline, in `pane.rs`'s own `#[cfg(test)] mod tests` (see
`signal_hangup_ends_a_real_program_through_the_public_handle` and its neighbours, around
`:2113-2150`, each calling `pane::start` with a real `RealLauncher`). Add tests the same
way, each starting a real shell pane (`start(...)` with a `LaunchSpec` whose `argv` is a
bare shell, `RealLauncher::default()`, exactly as `launch_spec` starts a shell pane today
- no `-i`, no `-l`) and asserting on `handle.has_foreground_job()`:
- An idle shell, freshly started, answers `false` (no foreground job: the shell itself
  owns the pty's foreground process group).
- A shell sent `sleep 100\n` (through the handle's own input path), polled until the
  output shows the command actually started, answers `true`.
- The same shell, once the foreground `sleep` ends or is sent `sleep 100 &\n` instead and
  returns to its prompt, answers `false` again.
- This task's own negative control for its one real mechanism: with the closure that
  reads `process_group_leader()` replaced by one that always returns the shell's own
  pid, the foreground-job test above must be seen to fail (it would wrongly answer
  `false` while the job is running). Record this on the pull request, not only describe
  it.

Run these against a real `zsh` (`argv: ["/bin/zsh"]` or an equivalent `LaunchSpec`), the
same shell the spec's own design confirmed has job control on when bare-invoked into a
fresh pty - not this crate's shared `/bin/sh` test helpers, whose behaviour here is
exactly what is unconfirmed.

**Update every `FakeLauncher` the moment `SpawnedProgram` gains the field**, so `just
check-packages`/`just check` keep compiling: `crates/server/tests/idle_stop.rs` (two
`FakeLauncher`s, around `:240-270` and `:490-...`) and `crates/server/tests/program.rs`
(around `:128-150`). Give each a closure returning `None` by default (no foreground job),
overridable the way their existing fields already are, so a later test (task 02's, or
any other) can set a specific answer without editing the double's own definition again.

**Do not touch:** `crates/server/src/runtime/close.rs`, `dispatch/pane.rs`,
`dispatch/tab.rs`, `dispatch/session.rs`, `crates/server/tests/runtime.rs`,
`crates/server/src/runtime/attach.rs`, or either spec document - all of those are task
02's. Nothing in this task changes what `pane close`/`tab close`/`session close`/`pane
send` do; it only makes a new fact readable.

Why this is sized 5, not split further: it bundles a real, unconfirmed-until-compiled
risk (the `Sync` question, which decides the shape of everything after it), a second
layer of plumbing (`GateState`/`RunGate`/`PaneHandle`) that only makes sense once the
first is settled, and four existing test doubles that must change in lockstep with the
new struct field - splitting the pty-level fact from the run-gate exposure would leave an
unusable half built (a `foreground_pgid` field nothing reads, or a `has_foreground_job`
with nothing under it), the same reasoning the house style already uses for a one-function
kernel change.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or
  comment.

## Done when

- The `Sync` question for `portable-pty` 0.9.0's Unix `MasterPty` was settled by compiling
  a probe, not by reading the source, and the pull request states which of the two
  designs (`Arc`-sharing, or one closure answering both calls) was needed, or that neither
  works and this task stopped and reported instead.
- `SpawnedProgram` carries `foreground_pgid`, built in `RealLauncher::spawn` from
  `process_group_leader()`.
- `GateState` carries `foreground_pgid`, set by `begin_run` (now taking it as a parameter)
  at both of its call sites; `RunGate::has_foreground_job` and
  `PaneHandle::has_foreground_job` exist, read it under the gate's own lock, with no new
  `PaneCommand` and no round trip through a pane's worker thread.
- `PaneHandle::has_foreground_job` has no production caller yet, and `just check` is
  green anyway: the dead-code lint is suppressed only in the build where it would
  otherwise fire, via `#[cfg_attr(not(test), expect(dead_code, reason = "..."))]`, not a
  bare `#[allow]`.
- New real-pty tests, inline in `pane.rs`'s own `#[cfg(test)] mod tests`, against a real
  `/bin/zsh`: an idle shell answers `false`; a shell with a foreground `sleep` answers
  `true`; the same shell back at its prompt (job ended, or backgrounded) answers `false`
  again.
- This task's own negative control - the closure forced to always return the shell's own
  pid - makes the foreground-job test fail, recorded on the pull request.
- Every existing `FakeLauncher` (`tests/idle_stop.rs`, two of them, and
  `tests/program.rs`) gained the new field with a default answer of "no foreground job,"
  overridable the way its other fields already are.
- Nothing in `runtime/close.rs`, `dispatch/pane.rs`, `dispatch/tab.rs`,
  `dispatch/session.rs`, `tests/runtime.rs`, `runtime/attach.rs`, or either spec document
  changed - `pane close`/`tab close`/`session close`/`pane send` behave exactly as they
  do on `main` today.
- No image is owed on this pull request: nothing here changes a drawing.
- `just check` passes on this task's own branch.
