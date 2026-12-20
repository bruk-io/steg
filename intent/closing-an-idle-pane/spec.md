---
kind: spec
---
# Spec: Rough edges in pane close and pane list

## Requirements

### R1: A plain shell pane with no foreground job closes without `--force`

A shell idling at its own prompt, or running only a background job (`sleep 100 &`), does
not refuse `pane close`. Today it always does: `crates/kernel/src/pane.rs`'s
`Pane::start_program` (`:309-326`) sets `program_status` to `Running` the instant the
shell process starts and never clears it until the shell itself exits (`:342-355`), and
`dispatch::any_pane_running` (`crates/server/src/dispatch/lookup.rs:173-185`), which
`pane.close`'s refusal reads, only ever looks at `program_status`. A test in
`crates/server/tests/attach.rs` (`:593-597`, the comment itself at `:596`) already says this in words: "a shell left
running counts as still running from the kernel's own point of view." This requirement
replaces that reading, for a shell pane only, with "has a foreground job" (Q1): the pane's
pseudo-terminal's foreground process group is not the shell's own. The pane's shell is
started exactly as `crates/server/src/runtime/start.rs`'s `launch_spec` starts it today -
the bare `argv0`, no `-i`, no `-l` (`:241-244`) - not with an interactive flag added for
the test's own convenience, since whether that bare invocation has job control on at all,
attached to a real pty, is the fact this requirement rests on. Confirmed directly, not
assumed: forking a child into a fresh pty exactly the way `portable-pty`'s own
`spawn_command` does (`setsid()` then `TIOCSCTTY`, `unix.rs:256-271`) and exec'ing this
machine's `/bin/zsh` with no arguments at all gives a shell with job control already on
(`$-` includes `m`) and a foreground external command its own process group, distinct
from the shell's - a simple foreground `sleep` taking the pty's foreground process group
away from the shell for as long as it runs, and the shell getting it back the moment the
command ends or is backgrounded. Checked by a real-pty functional test: an idle shell
pane, started the same way `launch_spec` starts one, closes with no `--force`; a pane
running `sleep 100 &` at the prompt, then returned to the prompt, closes with no `--force`
too.

### R2: A plain shell pane with a foreground job still refuses without `--force`

The protection the intent's second outcome asks to keep: while a foreground job (`sleep
100`, with no `&`) holds the pane's pseudo-terminal, `pane close` refuses exactly as today,
with `ErrorCode::ProgramRunning` (`crates/server/src/dispatch/mod.rs:201-206`). Checked by
a real-pty functional test: a shell pane with a foreground job running refuses `pane close`
with no `--force`, and still has the job running afterwards. This test is also this
change's own negative control (`.claude/rules/testing.md`): it must be seen to fail (the
close must be seen to succeed) with R1's foreground-job check removed and the old,
program-status-only check left in its place - proving the new check is what refuses, not
something else.

### R3: A pane started with its own program keeps today's refusal

Q2's decision: nothing changes for a pane whose program is not a shell
(`steg_kernel::Pane::closes_on_exit() == false` - `crates/kernel/src/pane.rs:290-292`).
`pane close` refuses it without `--force` for as long as `program_status()` reads
`Running`, whether or not the program has anything that could be called a foreground job of
its own. Checked by a real-pty functional test: a pane started with `-- sleep 100` refuses
`pane close` with no `--force`, unchanged from today.

### R4: `tab close` and `session close` apply R1 and R2 the same way, per pane

Q3's decision: the rule is one rule, not three. `tab.close`'s and `session.close`'s own
refusals already share `pane.close`'s exact check, over every pane their own scope reaches
(`crates/server/src/dispatch/tab.rs:166-174`, `crates/server/src/dispatch/session.rs:92-
108`, both calling the same `any_pane_running`/`panes_in_close_scope` pair
`pane.close` does). This requirement carries that sharing forward: a tab or session with
every shell pane idle, or busy only with background jobs, and no command pane still
running, closes without `--force`; one with any pane a foreground job or a still-running
command pane blocks, as R2/R3. Checked by a real-pty functional test, one level up from
R1/R2's: a tab whose only pane is an idle shell closes with no `--force`; a tab with a
foreground job in any one of its panes does not.

### R5: `pane send` to an idle shell still succeeds

`pane.send`'s own refusal (`ErrorCode::ProgramNotRunning`, "nothing is currently running in
this pane") reads the exact same `any_pane_running` helper R1 touches
(`crates/server/src/dispatch/pane.rs:363-370`), but asks a different question: not "is a
job running," but "is there a live shell or program to deliver bytes to at all." This
requirement is the one guard against the obvious way to get R1 wrong: `any_pane_running`
itself keeps its current meaning (`program_status() == Running`), untouched, so typing or
pasting into an idle shell - the single most ordinary use of `pane send` - still works
exactly as today. R1's new, separate foreground-job test is used nowhere near `pane.send`.
Checked by a functional test: `pane send --text` into an idle shell pane still succeeds
(a regression test, since this is existing, unchanged behaviour the fix must not break).

### R6: Every negated switch's help text describes what turning it off does

Not only `--no-force`: `crates/steg/src/cli/tree.rs`'s `add_switch` (`:168-185`) builds
the `--no-<flag>` `Arg` from the exact same `param.summary` as the `--<flag>` `Arg`, for
every parameter the API description gives `Role::Switch` - at least `client.list`'s/
`event.watch`'s `all`, `server.stop`'s `force`, `pane.close`'s/`tab.close`'s/
`session.close`'s `force`, `pane.split`'s/`session.new`'s/`tab.new`'s `focus`,
`pane.set`'s/`pane.unset`'s `zoomed`, `pane.unset`'s `label`, and `pane.capture`'s
`scrollback` (an exact count is the task's own, read off the description directly, not
guessed here - the requirement is already phrased to cover every one of them, by role, not
by a number that could be wrong). `steg pane close --help`'s `--no-force` line is wrong in
the way Bruk found - it restates "Close it even though a program is still running," the
`--force` side - but the defect itself is the shared mechanism, so the fix is written once
and reaches every one of them. Checked by a CLI test over the whole generated tree, shaped like
`crates/steg/tests/cli_drift.rs`: for every parameter with `Role::Switch`, the `--no-`
form's help text is not identical to the plain form's.

### R7: A target that was given, but is incomplete, gets a message that says so

Q5, kept. `steg pane list 00000002`, run outside a steg pane, fails today with "no target
given, and this connection has no session context to fall back on" - wrong, since a target
was given; it was only missing the session part this connection has no default for.
`crates/server/src/dispatch/lookup.rs`'s `missing_context` (`:70-76`) is reached by two
different situations and says the same sentence for both: `target_session`/`target_tab`/
`target_pane`'s own fallback when `request.params` has no `target` key at all (`:78-123`,
"no target given" is true there), and `resolve_tab_str`/`resolve_pane_str`'s own fallback
when a `target` string was given but is too short for this connection's context to
complete (`:222-264`: one segment naming only a tab, or one or two segments naming a pane,
with no session - or, for one segment, no tab - default). This requirement separates the
two: the first keeps its current message; the second names the part it was given and what
it is missing. Status and error code stay `BadRequest`/2 (doc-2 section 6) - only the
wording changes. Checked by a unit test over `dispatch` (`.claude/rules/testing.md`: logic,
no doubles, no server and no pty): `pane list` given a bare tab identifier, with a
connection context that has no default session, gets a message naming that target and the
missing session, not "no target given."

## Design

### The foreground-job check (R1, R2, R4)

`portable_pty::MasterPty` - already a dependency (`crates/server/Cargo.toml:19`) - has its
own method for exactly this, `process_group_leader(&self) -> Option<libc::pid_t>`
(`portable-pty` 0.9.0, `src/lib.rs:105-107`), implemented on Unix as `tcgetpgrp` on the
master fd (`src/unix.rs:374-379`) - the same OS-level fact tmux and most terminals read to
decide "is something running," with no cooperation needed from the shell (unlike the
OSC 133 marks area of concern C1 discusses). Confirmed directly, not assumed: the same
file's own `spawn_command` (`src/unix.rs:256-271`) calls `setsid()` then `TIOCSCTTY` for
the spawned child before anything else runs, so a freshly started shell is already its own
session leader and its pty's foreground process group the moment it starts - its own pid
is the answer `process_group_leader()` gives while idle. A foreground job's own process
group takes the terminal while it runs (the shell's job control hands it over) and the
shell gets it back the moment that job either ends or is backgrounded - which is exactly
Q1's "foreground job, not background" line, for free, with no new tracking of child
processes and no change to anything OSC-133-based.

`crates/server/src/pty.rs`'s `SpawnedProgram` gains a field alongside `resize`
(`:342-355`, built the same way: `resize` already closes over `master` after taking the
writer and the reader from it) - call it `foreground_pgid: Box<dyn Fn() -> Option<i32> +
Send>`, implemented in `RealLauncher::spawn` as `master.process_group_leader().map(|pid|
pid as i32)` (or the `pid_t`/`i32` conversion the build actually needs). `ProgramLauncher`
gains no new trait method - this is a field on the struct `spawn` already returns, the same
shape `resize` and `child` already use - so every existing `FakeLauncher` test double
(`crates/server/tests/idle_stop.rs:240-256`, `crates/server/tests/program.rs:128-144`, and
any other in-crate one the plan finds) needs one new field, defaulting to a closure a test
can override.

`crates/server/src/pane.rs`'s `PaneHandle` carries this closure next to the child's own pid
(already read at `spawned.child.process_id()`, `pane.rs:760`) and exposes
`pub(crate) fn has_foreground_job(&self) -> bool`: true unless `foreground_pgid()` is
`Some` and equal to the shell's own pid. `None` - the pty already gone, a race right at
spawn or exit, or a platform that cannot answer - counts as "has a foreground job," the
conservative read (area of concern C2): the cost of guessing wrong this way is an
unnecessary `--force`, not a protection that silently disappears.

The refusal itself moves. `dispatch::pane::close`/`tab::close`/`session::close`
(`crates/server/src/dispatch/pane.rs:244-256`, `tab.rs:166-174`, `session.rs:92-108`) are
pure over `&mut Tree`, with no route to a `PaneHandle` at all - `pane.rs`'s own doc
comment on `send` says so directly (`:360-362`: "this function's own signature ... has no
way to reach a `PaneHandle` at all"), and the live foreground-job fact can only come from
one. `Runtime::close_and_dispatch` (`crates/server/src/runtime/close.rs:32-45`) is the one
place that already holds both the locked `tree` and `state.panes` (the live
`PaneHandle`s) before `dispatch::dispatch_raw` runs, and it is the *only* way any of these
three methods are ever reached - `Runtime::handle` always routes `"pane.close"`,
`"tab.close"` and `"session.close"` there (`crates/server/src/runtime/mod.rs:298-300`),
including a call that arrived through `api.call`, since that is resolved to its inner
method before this match runs (`runtime/mod.rs:285-292`). So the check can move there
whole, with nothing left depending on the old location: before calling `dispatch_raw`,
`close_and_dispatch` computes the scope (`dispatch::panes_in_close_scope`, unchanged) and,
for `force == false`, refuses with `ErrorCode::ProgramRunning` (`dispatch::program_
running()`, unchanged) the moment any pane in scope blocks - a command pane
(`Pane::closes_on_exit() == false`) blocks on `program_status() == Running`, exactly
`any_pane_running`'s own per-pane test today; a shell pane blocks only when its
`PaneHandle::has_foreground_job()` is true. The three dispatch arms drop their own
`any_pane_running` call entirely, since nothing else ever reaches them without going
through this check first.

`dispatch::any_pane_running` (`lookup.rs:165-185`) itself is not touched, in name or
meaning - R5 depends on this. `pane.send`'s refusal (`dispatch/pane.rs:363-370`) keeps
calling it exactly as it does today.

A plain close that this change newly allows through still ends the live shell process:
`close_and_dispatch`'s own `force_end(to_force, self.force_grace)` (`close.rs:133`) already
runs unconditionally, for every pane the close removed from the tree, whether or not
`--force` was given - its own comment says so directly (`:124-132`), and names this as the
existing fix for "the adjacent gap a *plain* close of an already-ended pane used to leave
behind." An idle shell a plain close now lets through is ended the same way a `--force`
close already ends one: nothing here adds a new case of a pane's worker thread or handle
outliving its close.

### Non-shell panes (R3)

Nothing new to build: a command pane's `program_status()` already is exactly "is the one
program this pane runs still alive," and a command pane has no shell job control to
background anything with, so there is no foreground/background distinction to make for it.
`close_and_dispatch`'s new per-pane check reads `closes_on_exit()` to choose which rule
applies, and for a command pane that is the same `program_status() == Running` test
`any_pane_running` already ran for it today - bit for bit the same outcome.

### Every negated switch's help (R6)

`crates/sdk/src/description/shapes.rs`'s `Param` (`:136-148`) gains a second, optional
field, `off_summary: Option<String>`. `crates/steg/src/cli/tree.rs`'s `add_switch`
(`:168-185`) reads it for the `--no-<flag>` `Arg`'s own `.help(...)`, falling back to
`summary` when it is `None` - which is every switch whose on-state wording already reads
sensibly negated (`zoomed`, `label`, `all`, `scrollback`, `focus`: none of these describes
an action only the "on" side takes). `crates/sdk/src/description/methods/shared.rs`'s
`switch()` (`:71-78`) keeps its two-argument shape for those; a new, explicit `off_summary`
is given only where the on-state text does not read sensibly negated: `pane.close`'s,
`tab.close`'s and `session.close`'s own `force` ("Close it even though a program is still
running" is the `--force` line; `--no-force`'s own line becomes something like "Refuse
while a program is still running (the default)," the opposite fact, not the same
sentence) and `server.stop`'s `force` the same way. Exact wording is the task's, not
guessed here.

Wire shape: `Param` already derives `Serialize`/`Deserialize` and is exactly what
`api show`/`api list` return over the wire, so this is not "no wire shape changes" in the
literal sense - it is one new, optional field. Doc-2 section 6's own `--json` contract
("fields only ever added") is written for exactly this: an older client reading a newer
server's `api show` still gets every field it already reads; a newer client reading an
older server sees the field simply absent (`None`), which is the same fallback `add_switch`
already uses for a switch that chose not to set it. Nothing else changes shape: `force`'s
own role, value kind and requiredness are the same; `pane.close`'s request and response,
`ApiError::ProgramRunning`'s own message, and `pane.show`'s `program_status`/`status`
fields all mean exactly what they mean today, read by an app or a plugin built against
either the old or the new description.

### A partial target's error (R7)

`crates/server/src/dispatch/lookup.rs`'s `missing_context(kind)` (`:70-76`) is split into
two. The existing one stays, used only by `target_session`/`target_tab`/`target_pane`'s own
`None` arm (`:78-123`) - no `target` parameter at all, so "no target given" is accurate. A
new `incomplete_target(part, kind)` is used by `resolve_tab_str`'s (`:222-236`) and
`resolve_pane_str`'s (`:245-264`) own fallback, in place of `missing_context`, naming the
string that was given and the part it is missing: something like `` target `{part}` has no
{kind}, and this connection has no {kind} context to fall back on ``. This reaches every
tab-targeted command run with a one-segment target and no default session (`tab show`,
`tab close`, `tab move`, `tab set`/`unset`, `tab focus`, `tab declare-size`, `pane list`,
and `tab move`'s own `--to`) and every pane-targeted command run with a one- or
two-segment target missing a default session, or a one-segment target missing a default
tab (`pane show`, `pane split`, `pane close`, `pane move`, `pane set`/`unset`, `pane
focus`, `pane resize`, `pane swap`, `pane send`, `pane capture`, `pane wait`, `pane
attach`, `pane detach`, `pane page`, and `pane swap`'s own `--with`) - every one of them
outside a steg pane, with a target shorter than the context can complete. `ErrorCode::
BadRequest` and exit status 2 (doc-2 section 6) are unchanged; only the sentence changes.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| Nothing else about `pane close` changes. | R1/R2 change only what counts as "a program is still running" for a shell pane, and only there - `--force`'s own meaning, `pane.close`'s request and response shape, its exit statuses, and `pane.send`'s and `server.stop`'s own refusals (R5, and `server.stop`'s own rule, which this intent never touches - doc-2 section 9: it asks about sessions existing, never about programs) are unchanged. |
| The product spec's requirement numbers for `pane close` in `docs/spec/` still hold, or the spec that follows this intent says which one changes. | No numbered requirement governs this rule today (Q4): doc-2 section 8's command table and section 9's 2026-11-13 decision are unnumbered prose, not a decision record, and doc-15 R97 is only about a shell pane closing when it exits, not about what counts as running before then. This intent's own task adds a new, numbered requirement to doc-15, directly under "A pane's program," stating the foreground-job rule R1/R2 describe (the number is assigned by that task, from whatever is next free, to avoid a collision with any other spec minting one at the same time), and rewords doc-2 section 9's prose to match in the same task. No requirement number already in force changes meaning, and no decision record needs a pull request of its own - `docs/decisions/decision-2` and `decision-7` were checked and neither restates this rule. |

## Open questions from intent

### Q1: What exactly counts as "something still running" in a pane?
- answer: answered

A foreground job: the pane's pseudo-terminal has a foreground process group that is not
the shell's own (R1, R2). Confirmed from the code, not guessed: `crates/kernel/src/
pane.rs` tracks only `program_status` (alive or not) for a shell pane, set once at start
and never read again until exit (`:309-355`) - the kernel has no notion of a foreground
job today, and a test already says in words that "a shell left running counts as still
running from the kernel's own point of view" (`crates/server/tests/attach.rs:593-597`).
The pane does have a cheap, already-dependable way to learn this live, though not from
the kernel: `portable_pty::MasterPty::process_group_leader()`, already a dependency,
already confirmed sound for this (Design, "the foreground-job check"). A background job
does not block a close, matching tmux and most terminals, because the shell's job control
hands the terminal back to the shell itself the moment a job is backgrounded - nothing
extra has to be built to get that half of the answer. See area of concern C1 for the
mechanism this spec did not choose and why.

### Q2: Should a non-shell pane (one started with its own program) keep behaving as it does today?
- answer: answered

Yes (R3), exactly as the question's own framing expected - this intent does not touch it.

### Q3: Does the same running-program check guard `tab close`, `session close`, and `server stop`, and should it change there too if it changes for `pane close`?
- answer: answered

`tab.close` and `session.close`: yes, already the same check in the code today
(`any_pane_running`/`panes_in_close_scope`, shared), and it changes the same way, for the
same reason (R4). `server.stop`: no - confirmed from doc-2 section 9, its own refusal is
about whether any session exists, never about a program running, so there is nothing here
for this intent to change. `pane.send`: also guarded by the same helper
(`any_pane_running`) today, but asking a different question ("is there anything to send
bytes to," not "is a job running") - deliberately *not* changed, named as its own
requirement (R5) precisely so this does not happen by accident.

### Q4: Which numbered requirement, if any, governs the `pane close` refusal and the meaning of "a program is still running", and does this intent's spec change it or add a new one?
- answer: answered

None today (see the constraints table above). This intent's task adds one, to doc-15,
beside R97; it does not change any requirement already in force.

### Q5: (On the orchestrator's addition, struck if that item is) Is the `pane list 00000002` message wrong only for `pane list`, or does the same "no target given" message, for an incomplete rather than missing target, appear on other commands too?
- answer: answered

Kept, not struck (the requester's own instruction). Every other tab- or pane-targeted
command has the same defect, for the same reason - the full list is in R7's design
section above, and the fix (splitting `missing_context` in two) corrects all of them at
once, the same way R6's fix reaches every negated switch at once.

## Areas of concern

### C1: A second, future mechanism for "is something running" could disagree with this one
- owner: Bruk

`crates/kernel/src/pane.rs` already has a second idea of "is a shell pane busy," built for
status (doc-11), not for `pane close`: `status` is `None` at the prompt and
`StatusKind::CommandRunning` between an OSC 133 `C` mark and its matching `D`
(`:357-407`). This already distinguishes idle from busy, with no pty work at all, and
would answer Q1 just as well in principle. It does not work today for this intent's
purpose because nothing makes those marks arrive: no shell steg starts sources any
integration script, and `crates/server/src/runtime/events.rs`'s own test comment says so
directly - "no shell integration exists yet" (`:828-829`) - naming TASK-1.85 (on the old
board, status "To Do" when the board was frozen) as the unbuilt feature that would change
this. This spec deliberately builds on the pty's own foreground process group instead,
which needs no shell integration and so also covers a shell a person starts by hand inside
a pane, or over `ssh`, where no mark would ever reach this server either way. The concern:
if and when shell integration is built, steg will have two mechanisms that can each answer
"is something running in this shell," built for different questions, which could disagree
in a case neither author anticipated (for instance, a program that emits its own OSC 133
marks without being the pty's foreground process, R97's "a command pane's own program
printing OSC 133 is ignored" shows this kind of mismatch is already known to be possible in
one direction). Nothing here resolves that; it is raised so whoever builds TASK-1.85, if it
is ever picked up again, reads this first.

### C2: An unreadable foreground process group is treated as "still running"
- owner: Bruk

`PaneHandle::has_foreground_job()` reads `None` from `process_group_leader()` (pty
already closed, a race at spawn or exit, or a platform `tcgetpgrp` cannot answer on) as
"yes, something is running" - refusing the close, asking for `--force`. The alternative -
treat `None` as idle - was not chosen, because it would let a close through at exactly the
moment the kernel has the least grounds to say nothing is running. The cost of the choice
made here is an occasional unnecessary `--force`, never a close that goes through when it
should not have.

### C3: An existing test may no longer exercise the real refusal
- owner: whoever reviews the task that builds this (`.claude/rules/testing-rust.md`)

Moving the refusal from the pure `dispatch::pane::close`/`tab::close`/`session::close`
arms into `Runtime::close_and_dispatch` (Design) means any existing test that proves the
refusal by calling `dispatch`/`dispatch_raw` directly, with no real `Runtime` and no real
pty, stops exercising the real check once this change lands - it would still pass, but for
the wrong reason, since the arm it calls no longer refuses anything itself. The plan for
this intent's task should find any such test (`crates/server/tests/dispatch/pane.rs` is
the likely place) and move or rewrite it as a functional test driving a real `Runtime`,
the same shape as the four real-pty tests R1/R2/R3/R4 already ask for.
