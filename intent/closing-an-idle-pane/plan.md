---
kind: plan
---
# Plan: Rough edges in pane close and pane list

## Files that change

- crates/server/src/pty.rs
- crates/server/src/pane.rs
- crates/server/src/runtime/close.rs
- crates/server/src/runtime/attach.rs
- crates/server/src/dispatch/pane.rs
- crates/server/src/dispatch/tab.rs
- crates/server/src/dispatch/session.rs
- crates/server/tests/runtime.rs
- crates/server/tests/idle_stop.rs
- crates/server/tests/program.rs
- docs/spec/doc-15 - Spec-domain.md
- docs/spec/doc-2 - Spec-CLI.md
- crates/sdk/src/description/shapes.rs
- crates/sdk/src/description/methods/shared.rs
- crates/sdk/src/description/methods/pane.rs
- crates/sdk/src/description/methods/tab.rs
- crates/sdk/src/description/methods/session.rs
- crates/sdk/src/description/methods/server.rs
- crates/steg/src/cli/tree.rs
- crates/steg/tests/cli_drift.rs
- crates/server/src/dispatch/lookup.rs

## Order of work

Three independent parts, each landing `main` green on its own, in any order: step 1 is R1
to R5 (the close rule), step 2 is R6 (negated-switch help), step 3 is R7 (the partial-target
message). They touch disjoint files on purpose: step 1 removes the three `any_pane_running`
calls from `dispatch::pane::close`/`tab::close`/`session::close` but leaves `lookup.rs`
itself untouched (`any_pane_running`'s own body, `panes_in_close_scope`, and every other
function in it); step 3 edits only `lookup.rs`. `any_pane_running` keeps a caller after step
1 (`pane::send`, R5), and `panes_in_close_scope` keeps its one caller
(`Runtime::close_and_dispatch`), so nothing in `lookup.rs` goes dead.

### Step 1: The foreground-job check, and the refusal's move into `Runtime` (R1, R2, R3, R4, R5)
- delivers: R1, R2, R3, R4, R5

**The pty-level fact.** `portable_pty::MasterPty::process_group_leader(&self) ->
Option<libc::pid_t>` (`portable-pty` 0.9.0, already a dependency - `crates/server/
Cargo.toml:19`; no new crate or `boundaries.toml` entry is needed, since naming the return
type's own conversion to `i32` does not require `steg-server` to depend on `libc` directly).

Add `foreground_pgid: Box<dyn Fn() -> Option<i32> + Send>` to `SpawnedProgram`
(`crates/server/src/pty.rs:58-74`), beside `resize`. `RealLauncher::spawn` builds it as
`master.process_group_leader().map(|pid| pid as i32)` (or the exact `pid_t`/`i32`
conversion the build needs) right beside where it already builds `resize` from the same
`master` (`pty.rs:342-353`).

**A real risk the spec's design does not address, to resolve before writing the closure, not
guess at:** `pair.master` is already moved into the `resize` closure at that exact spot
(`move |cols, rows| { master.resize(...) }`, `pty.rs:343-353`), so a second closure over the
same `master` needs either `Arc`-sharing it between the two (which compiles only if
`portable-pty` 0.9.0's own Unix `MasterPty` implementation is `Sync`, not only `Send` -
confirm this directly against the pinned version's source, the same way the spec confirmed
`process_group_leader`'s own behaviour, rather than assuming it) or restructuring so one
closure answers both calls. Settle this empirically before the rest of the step.

**Where the live state lives - not the worker's command queue.** `close_and_dispatch` calls
this check while holding `Runtime`'s one state lock, before `dispatch_raw` runs
(`runtime/close.rs:32-45`), and three separate doc comments in `pane.rs`
(`attach_sender`/`capture_sender`/`page_sender`, `:659-661`/`:671-673`/`:682-684`) exist
specifically to forbid blocking that lock on a worker's own reply: a pane whose worker is
busy (a flooding run's own `PtyBytes` backlog) must never stall every other request on the
server behind it. A `PaneCommand::HasForegroundJob` sent to the worker and awaited would be
exactly that mistake. `gate: Arc<RunGate>` (`pane.rs:560-565`) is the existing precedent for
per-run state a `PaneHandle` method reads *without* the queue, synchronously, under
`RunGate`'s own short-lived `Mutex` - `signal_hangup`/`signal_kill`/`await_exit` already work
this way (`:808-...`/`:814-...`/`:827-...`), and `GateState` (`:184-187`) already holds one
piece of current-run state (`pid: Option<u32>`) set fresh on every `begin_run`
(`:208-213`). This is the same shape `foreground_pgid` needs, so it goes there, not through
`PaneCommand`.

Add `foreground_pgid: Option<Box<dyn Fn() -> Option<i32> + Send>>` to `GateState`
(`:184-187`), set by `begin_run` (`:208-213`, which gains a second parameter) from
`spawned.foreground_pgid` - called from both `start` (`pane.rs:1065`) and `restart`
(`pane.rs:760`, in practice only ever for a command pane: a shell pane's own `closes_on_exit`
makes it close outright on exit rather than restart, but `begin_run` is one shared call for
every pane, so the parameter is always given). Add `RunGate::has_foreground_job(&self) ->
bool`, `signal_if_alive`'s own shape (`:223-228`: lock, read, done, no I/O under the lock) -
true unless `state.pid` and `state.foreground_pgid` are both `Some` and the closure's current
answer equals the recorded pid; `None` either way (no current run, or the pty already gone)
answers `true`, same as `signal_if_alive` already treats "no pid recorded" as nothing to
signal. `PaneHandle::has_foreground_job(&self) -> bool` is a one-line forward to
`self.gate.has_foreground_job()` - no new `PaneCommand`, no new worker-thread arm, and
`close_and_dispatch` can call it directly while still holding `Runtime`'s state lock, the
same way it already reads `state.tree` under that lock.

**The refusal's move.** `dispatch::pane::close`/`tab::close`/`session::close`
(`dispatch/pane.rs:244-256`, `dispatch/tab.rs:166-174`, `dispatch/session.rs:92-108`) each
drop their own `if !force && super::any_pane_running(...)` block - every one of the three
already has exactly that block, word for word, so this is a three-line deletion in each
file, not new logic. `Runtime::close_and_dispatch` (`runtime/close.rs:32-45`), the one place
`Runtime::handle` ever routes `"pane.close"`/`"tab.close"`/`"session.close"` to
(`runtime/mod.rs:296-299` - `api.call` is resolved to its inner method first, so this still
covers it), gains the check in their place: before calling `dispatch::dispatch_raw`, for
`force == false`, walk `panes_in_close_scope` (already computed there, line 42, for the
close-event machinery) and refuse with `super::program_running()` (`dispatch/mod.rs:196-205`,
unchanged) the moment any pane in scope blocks - a pane with `Pane::closes_on_exit() ==
false` (a command pane, R3) blocks on `pane.program_status() == Running` (bit for bit
`any_pane_running`'s own per-pane test today); a shell pane (`closes_on_exit() == true`,
R1/R2) blocks only when `state.panes.get(&pane).is_none_or(PaneHandle::has_foreground_job)`
(a pane with no live handle counts as blocking too, same conservative read). This needs a
kernel-side read (`Pane::closes_on_exit`/`program_status`, via `state.tree`) and a
server-side read (`PaneHandle::has_foreground_job`, via `state.panes`) for the same pane in
the same pass, both already reachable from `close_and_dispatch` under its one lock
acquisition, before `dispatch_raw` runs.

`dispatch::any_pane_running` (`lookup.rs:165-185`) itself is untouched, in body and in
meaning - R5 depends on this. `pane.send`'s own refusal (`dispatch/pane.rs:363-370`) keeps
calling it exactly as today, so typing or pasting into an idle shell still works. Add a
regression test for this alongside the others this step adds (R5: `pane send --text` into an
idle shell pane still succeeds).

**The comment this step makes false.** `crates/server/src/runtime/attach.rs:593-597`'s own
test comment ("a shell left running counts as still running from the kernel's own point of
view") is no longer true once this step lands; that test's own `pane.close` call already
passes `"force": true` (so its own behaviour does not change), but the comment is reworded to
state why `--force` is still used there (the race it is actually testing, not "a shell pane
always needs it").

**Decided by the orchestrator, standing in for Bruk ("please leverage fable in my place for
okaying merge requests and other decisions") - recorded here as delegated acceptance, not as
Bruk's own review:**
- **C1 (two mechanisms once shell integration exists):** accepted. This step's new code (the
  `RunGate::has_foreground_job`/`PaneHandle::has_foreground_job` doc comments above) says
  directly that the pty's foreground process group is the one source of "something is
  running" for close, and that a shell-integration mark (OSC 133, doc-11's `StatusKind`),
  when shell integration is eventually built, does not gate a close. The same line goes into
  doc-15's new requirement (below).
- **C2 (an unreadable foreground group counts as still running):** accepted as the spec has
  it - built into `has_foreground_job` above exactly that way.
- **C3 (a dispatch-level test moving to a functional test):** the premise does not hold
  against this codebase, so nothing moves. `crates/server/tests/dispatch/pane.rs` (the file
  C3 names as "the likely place") has no refusal test at all today - only
  `pane_close_removes_the_pane`, a success path. The three existing refusal tests
  (`crates/server/tests/runtime.rs:432-517`,
  `pane_close_refuses_while_its_program_is_running_and_touches_nothing`/
  `tab_close_refuses_while_any_of_its_panes_is_running`/
  `session_close_refuses_while_any_pane_in_any_of_its_tabs_is_running`) already drive
  `Runtime::handle` with a `RealLauncher` - already the exact seam the check moves *to* - and
  each one's pane runs an explicit `program: ["sh", "-c", "sleep 100"]` (a command pane, R3's
  branch), so they stay green, unmodified, proving the moved check for R3 rather than
  anything that needs rewriting. `crates/server/tests/dispatch/cross_cutting.rs:269-390`
  calls `pane.close`/`tab.close`/`session.close` through `dispatch` directly too, but on
  panes built straight from the kernel (`tree.new_session`/`new_tab`/`split_pane`) that never
  had `Pane::start_program` called - `any_pane_running` already answers `false` for them
  today, so dropping the per-arm check changes nothing there either. No test is "weakened":
  none of these three ever exercised a *shell* pane's refusal in the first place.

**New tests, real pty throughout (`.claude/rules/testing-rust.md`): `crates/server/tests/
runtime.rs`, beside the existing three.** These need a login shell confirmed to have job
control on when bare-invoked into a fresh pty - the spec's own confirmation
(`portable-pty`'s `spawn_command` calling `setsid()` then `TIOCSCTTY`) was run specifically
against `/bin/zsh`, never against `/bin/sh`. This file's own shared `login_for_force_tests()`
(`runtime.rs:62-69`) and `runtime/testing.rs`'s shared `login()` both set `argv0: "/bin/sh"`
- on this macOS build that is bash in POSIX/`sh` mode, and whether a *non-interactive* bash
started this way turns job control on at all is not the fact the spec confirmed. These new
tests build their own `LoginShell` with `argv0` pointing at a real `zsh` (the same kind of
file-local override `login_for_force_tests` already is, and the same precedent the sibling
intent's own plan sets in its Step 1 for exactly this reason), not the shared `/bin/sh`
helper. If a real run shows `zsh` bare-invoked this way does *not* have job control on either,
R1/R2 cannot be built as the spec's design describes, and that goes back to the spec, not
guessed around here.

- R1: a shell pane (`session.new` with no `program`) idling at its prompt closes with no
  `--force`; one sent `sleep 100 &\n` through `pane.send`, polled (via `pane.capture`, bounded,
  no sleep-to-wait) until the prompt returns, also closes with no `--force`.
- R2: a shell pane sent `sleep 100\n` (no `&`) through `pane.send`, polled until the output
  shows the command actually started, refuses `pane.close` with no `--force` with
  `ErrorCode::ProgramRunning`, and the job is still running afterwards (polled, not asserted
  once). **This test is also its own negative control (`.claude/rules/testing.md`):** run
  again with this step's `has_foreground_job` check removed and the old
  `any_pane_running`-only check left in `close_and_dispatch`'s place, the close must be seen
  to succeed - recorded on the pull request, not only described.
- R3: unchanged existing coverage, confirmed still green (`tests/runtime.rs:432-451`); add a
  shell-pane sibling proving the two branches really differ: the same `sleep 100` foreground
  job, but as a *command* pane (`session.new --` program), still refuses - same as today,
  same as before this step.
- R4: a tab whose only pane is an idle shell closes with no `--force`
  (`tab.close`/`session.close`, mirroring R1); a tab with a foreground job in one of several
  panes does not (mirroring R2), with its own negative control the same way as R2's.
- R5: `pane send --text "echo hi\n"` into an idle shell pane still succeeds (a regression
  test: this is existing, unchanged behaviour the step must not break).

**Product-spec edits, same task:**
- `docs/spec/doc-15 - Spec-domain.md`: a new, numbered requirement directly under "A pane's
  program" (after R97, `:111-125`), stating the foreground-job rule R1/R2 describe and C1's
  line (the pty's foreground process group is the one source of "something is running" for
  close; a shell-integration mark does not gate it). Its number is whichever is next free
  across `docs/spec/` when this step is actually built - found by scanning every `docs/spec/
  *.md` file for its highest `R<n>` (doc-15's own status note already does this by hand: "R109
  ... R112 ... R113 ... R114 and R115 ... were added on 2026-11-15"), not picked here, since
  another spec could mint one at the same time.
- `docs/spec/doc-2 - Spec-CLI.md`, section 9 (`:310-314`): rewords the "`close` refuses while
  programs are still running" bullet to say, for a shell pane, that this means a foreground
  job, not the shell itself - citing the new doc-15 requirement rather than restating its
  text. Section 8's own command-table rows (`:261`, `:277`, "`--force` if a program is
  running") stay as they are: they never defined what "running" means, so they do not go
  stale.

### Step 2: Every negated switch's help text (R6)
- delivers: R6

`crates/sdk/src/description/shapes.rs`'s `Param` (`:134-148`) gains `#[serde(default)] pub
off_summary: Option<String>` - `#[serde(default)]` to match this crate's own existing
precedent for an additive, optional wire field (`ClientHello`'s `label`/`session`/`tab`/
`pane`, `crates/sdk/src/wire/handshake.rs:46-52`), not left to serde's bare `Option`
handling. **Confirmed, not merely argued, that this is additive in both directions:**
`Description`/`Method`/`Param` carry no `#[serde(deny_unknown_fields)]` anywhere in the sdk,
so an older client reading a newer server's `api show`/`api list` output ignores the unknown
key; `#[serde(default)]` is what makes a newer client reading an older server's output (which
lacks the key) deserialise it as `None`, the same fallback `add_switch` already uses for a
switch that never sets it. This is never gated by the handshake either way: the handshake's
own version check (`crates/sdk/src/wire/handshake.rs:126-131`, R39) compares the wire
`protocol: u32`, which this step does not touch; `ServerHello.api`'s own doc comment says
directly "a client can be newer in methods without a framing mismatch" - the API description
is read after the handshake, as an ordinary call, not compared for equality by either side.
The CLI's own `--help` is generated from whichever description its own binary was compiled
with, so an old CLI talking to a new server never shows the new wording either way - the only
wire-visible surface this field has is `api show`/`api list`'s own JSON.

Add a small builder, `impl Param { pub(super) fn with_off_summary(mut self, off_summary: &str)
-> Self { self.off_summary = Some(off_summary.into()); self } }`, so `switch()`
(`methods/shared.rs:71-78`) keeps its existing two-argument shape, and every other `Param`
constructor in that file (`target_of_kind`, `method_target`, `flag`, `program`) adds
`off_summary: None` to its literal, the only change the new field forces on them.

Four call sites get `.with_off_summary(...)`, where the on-state wording does not read
sensibly negated - the task's own exact wording, not guessed here:
- `pane.close`'s `force` (`methods/pane.rs:133`): on-text "Close it even though a program is
  still running"; off-text the opposite fact, e.g. "Refuse while a program is still running
  (the default)".
- `tab.close`'s `force` (`methods/tab.rs:122`) and `session.close`'s `force`
  (`methods/session.rs:104`): the same wording, each file's own switch.
- `server.stop`'s `force` (`methods/server.rs:61`): the same shape, "Stop it even though
  sessions exist" → the refusal fact negated.

Every other `Role::Switch` param in the description keeps `off_summary: None` (the fallback,
below) - confirmed by reading every `switch(...)` call in `crates/sdk/src/description/
methods/`: `client.list`'s/`event.watch`'s `all`, `server.start`'s `on_demand`, `pane.split`'s/
`session.new`'s/`tab.new`'s `focus`, `pane.focus`'s `wrap`, `pane.set`'s/`pane.unset`'s
`zoomed`, `session.unset`'s/`tab.unset`'s/`pane.unset`'s `label`, and `pane.capture`'s
`scrollback` - every one of these already reads sensibly negated as plain description text,
which is why R6's test (below) still has to prove it for them too, not take the spec's own
list on faith.

`crates/steg/src/cli/tree.rs`'s `add_switch` (`:166-184`) reads `param.off_summary.as_deref()
.unwrap_or(&param.summary)` for the `--no-<flag>` `Arg`'s own `.help(...)`, in place of
`param.summary.clone()` it uses today - the on-flag's own `.help(...)` is untouched.

**Out of this step's scope, named so the builder does not guess:** `--autostart`/
`--no-autostart` (`tree.rs:27-28`, `47-60`) and `--json`/`--quiet`/`--verbose`/`--colour` are
hand-written `Arg`s, not generated from a `Param` at all (`description::methods`'s own
`no_method_declares_a_cli_only_flag_as_a_parameter` test already confirms this) - they
already have genuinely different on/off help text today (`"Start a server that is not
running..."` vs `"Exit 4 instead of starting a server that is not running"`) and are outside
`add_switch`'s own mechanism, so R6's fix does not reach them and does not need to.

**Test, `crates/steg/tests/cli_drift.rs`, beside the existing switch tests
(`:132-...`):** build the tree with `build(&api)`; for every method and every one of its
`Role::Switch` params, find the generated subcommand, then the two `Arg`s by id
(`param.name.as_str()` and `format!("{}__no", param.name)` - `add_switch`'s own id scheme),
and assert `on.get_help() != off.get_help()`. This is vacuous unless at least one switch in
the description actually sets `off_summary` - true once the four call sites above are in
place, so order the edits so the test is written and seen to fail first (no `off_summary` set
anywhere), then passes once they land.

### Step 3: A partial target's error names what it is missing (R7)
- delivers: R7

`crates/server/src/dispatch/lookup.rs`'s `missing_context(kind)` (`:70-74`) is untouched and
keeps its callers: `target_session`/`target_tab`/`target_pane`'s own `None` arm (`:78-115`,
"no `target` key at all") - "no target given" stays accurate there. A new `incomplete_target
(part: &str, kind: &str) -> ApiError`, beside it, returns a `BadRequest` naming both: ``
target `{part}` has no {kind}, and this connection has no {kind} context to fall back on ``
(the task's own exact wording, not guessed further here). `resolve_tab_str`'s own fallback
(`:227-233`) and `resolve_pane_str`'s own two fallbacks (`:250-261`) call `incomplete_target
(part, "session")`/`incomplete_target(part, "tab")` in place of `missing_context("session")`/
`missing_context("tab")` - `ErrorCode::BadRequest` and exit status 2 (doc-2 section 6)
unchanged, only the message.

**Test, `crates/server/src/dispatch/lookup.rs`'s own `#[cfg(test)] mod tests`** (logic only,
no server, no pty, no doubles - `.claude/rules/testing.md`): extend the two existing tests
that already reach this exact branch, `a_partial_tab_target_omitting_the_session_part_from_
context_none_is_bad_request` (`:479-486`) and `a_partial_pane_target_omitting_the_tab_part_
from_context_with_no_tab_is_bad_request` (`:519-530`), to also assert on `error.message`:
it names the target string given (`tab`/`pane`, respectively) and the missing part
("session"/"tab"), and is not the literal `missing_context` text ("no target given..."). Add
the `pane list` case the spec names directly (a bare tab identifier, a context with no
default session) alongside them, to the same shape `target_tab`'s own existing test already
uses.

## Risks

- **C3's premise does not hold** (step 1): no test actually moves. This is a real finding
  against the spec, not a planning choice - see step 1's own write-up. If a review disagrees
  and finds a dispatch-level refusal test this search missed, it is the same mechanical fix
  (delete the now-redundant assertion there, confirm the same case is still covered through
  `Runtime`), not a different one.
- **The `master`-capture conflict in `pty.rs`** (step 1): `resize`'s own closure already moves
  `pair.master`; a second closure for `foreground_pgid` needs `Arc`-sharing it (which needs
  `portable-pty` 0.9.0's Unix `MasterPty` to be `Sync`, unconfirmed here) or a different split.
  Settle this first; it decides the shape of the rest of the step.
- **The login shell for the new real-pty tests** (step 1): the spec's own confirmation that a
  bare-invoked shell has job control on was run against `/bin/zsh`, not `/bin/sh` - the shell
  every existing helper in `tests/runtime.rs`/`runtime/testing.rs` actually uses. If a real
  `zsh` bare-invoked into a fresh pty by this server does not, in fact, behave the way the
  spec's design section describes, R1 and R2 cannot be proved as designed, and that is a
  finding for the spec, not something to paper over in the test.
- **Doc-2 section 9 is a dated, decided bullet** ("Decided by Bruk on 2026-11-13"), reworded
  in step 1 under delegated authority, not Bruk's own re-decision - worth a reviewer's own
  look specifically at that line, since every other bullet under that heading stays exactly
  as Bruk wrote it.
- **R6's test is vacuous until all four `off_summary` call sites exist** (step 2) - named
  above, with the order that avoids it silently passing for the wrong reason.
- Steps 1 to 3 touch disjoint files by construction (see "Order of work"), so no merge-order
  risk between them; step 1 is the only one with real, unconfirmed implementation risk in it.

## Proof

- R1: new real-pty tests in `crates/server/tests/runtime.rs` (idle shell closes with no
  `--force`; a backgrounded job, then idle again, closes with no `--force`); control:
  restoring the old program-status-only check in `close_and_dispatch` in place of
  `has_foreground_job` must make the idle-shell-closes test fail (the idle shell would be
  refused, since `program_status()` is `Running` for as long as the shell itself is alive).
- R2: the same file's foreground-job refusal test, with its own negative control (the check
  removed, the close must be seen to succeed) recorded on the pull request.
- R3: the three existing refusal tests in `tests/runtime.rs` stay green unmodified, plus a new
  shell-pane sibling proving the branch split; control, R3's own (not R1's): make
  `close_and_dispatch` decide every pane by `has_foreground_job` instead of branching on
  `closes_on_exit` first - the `-- sleep 100` command-pane refusal test must then fail, since
  that foreground `sleep` is the pty's own foreground process group and `has_foreground_job`
  would wrongly answer "idle".
- R4: new `tab.close`/`session.close` real-pty tests, one level up from R1/R2, with R2's own
  negative control repeated at this scope.
- R5: a new `pane send` regression test into an idle shell pane; control: pointing `pane.send`
  at the new `has_foreground_job`-based check instead of `any_pane_running` must make it fail
  (typing into an idle shell would then be refused).
- R6: `crates/steg/tests/cli_drift.rs`'s new switch test, over every `Role::Switch` param;
  control: reverting `add_switch` to read `param.summary` for both `Arg`s must make it fail on
  `force` (and the other three `off_summary` sites).
- R7: the extended `lookup.rs` unit tests; control: reverting `resolve_tab_str`/
  `resolve_pane_str` to call `missing_context` must make the new message assertions fail.
- All requirements together: `just check` passes on each step's own branch; `asdlc document
  check` and `asdlc branch check` print nothing on this plan's own branch.
