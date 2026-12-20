---
kind: task
step: 1
delivers: [R1, R2, R3, R4, R5]
depends: [01-foreground-job-through-the-run-gate]
size: 5
---
# Task: The close refusal moves into Runtime::close_and_dispatch and asks about a foreground job

## What to build

This is the second of two tasks cut from the plan's step 1 (R1 to R5), and depends on
`01-foreground-job-through-the-run-gate`: it needs `PaneHandle::has_foreground_job`,
built there with no behaviour change, and is the task that actually wires it in - the
only one of the two where `pane close`/`tab close`/`session close` start behaving
differently from `main` today.

**Move the refusal.** `dispatch::pane::close` (`crates/server/src/dispatch/pane.rs`,
around `:244-256`), `dispatch::tab::close` (`dispatch/tab.rs`, around `:166-178`) and
`dispatch::session::close` (`dispatch/session.rs`, around `:92-108`) each have exactly
this block, word for word:

```rust
if !force
    && super::any_pane_running(tree, &super::panes_in_close_scope(tree, context, request)?)
{
    return Err(super::program_running());
}
```

Delete it from all three - a three-line deletion in each file, not new logic.
`Runtime::close_and_dispatch` (`crates/server/src/runtime/close.rs`, around `:32-45`) is
the one place `Runtime::handle` ever routes `"pane.close"`/`"tab.close"`/`"session.close"`
to, including a call that arrived through `api.call` (already resolved to its inner
method first). It already computes `scope` via `dispatch::panes_in_close_scope` before
calling `dispatch::dispatch_raw` (for the close-event machinery) - add the check there,
in the same place, before that call: for `force == false`, walk `scope` and refuse with
`dispatch::program_running()` the moment any pane in it blocks. A pane is a command pane
when `tree`'s own `Pane::closes_on_exit()` is `false` - it blocks on
`pane.program_status() == Running`, bit for bit `any_pane_running`'s own per-pane test
today (R3, unchanged). A shell pane (`closes_on_exit() == true`) blocks only when
`state.panes.get(&pane).is_none_or(PaneHandle::has_foreground_job)` - a pane with no live
handle counts as blocking too, the same conservative read task 01's `has_foreground_job`
already uses for an unreadable pty. This needs one kernel-side read (via `state.tree`)
and one server-side read (via `state.panes`) for the same pane, in the same pass, both
already reachable under `close_and_dispatch`'s one lock acquisition, before `dispatch_raw`
runs.

`dispatch::any_pane_running` (`dispatch/lookup.rs:173-185`) itself is not touched, in
body or in meaning - R5 depends on this. `pane.send`'s own refusal
(`dispatch/pane.rs`, around `:363-370`) keeps calling it exactly as today, so typing or
pasting into an idle shell still works.

**Reword the comment this task makes false.** `crates/server/src/runtime/attach.rs:596-597`'s
test comment ("a shell left running counts as still running from the kernel's own point
of view") is no longer true once this lands. Its own `pane.close` call already passes
`"force": true`, so that test's behaviour does not change - reword the comment to say why
`--force` is still used there (the race the test is actually exercising: the pane closing
between the attach reply and `arm_attachment`), not "a shell pane always needs it."

**New end-to-end tests, real pty, in `crates/server/tests/runtime.rs`, beside the
existing three (`pane_close_refuses_while_its_program_is_running_and_touches_nothing` and
its `tab.close`/`session.close` siblings, around `:432-517`).** These real-pty tests run
against both `/bin/zsh` and `/bin/sh`, not one or the other - `/bin/zsh` because the
spec's own confirmation that a bare-invoked shell has job control on was run against it;
`/bin/sh` because this file's own shared `login_for_force_tests()`/`runtime/testing.rs`'s
`login()` helpers use it already, and whether a *non-interactive* `sh` turns job control
on at all when bare-invoked is exactly the fact the spec never confirmed. Build a second
`LoginShell` pointed at a real `zsh` for these tests, the same kind of file-local override
`login_for_force_tests` already is - do not change the shared `/bin/sh` helper.

For each of these three behaviours, run it against both shells and require the same
outcome from both - not a choice between them:
- An idle shell pane closes with no `--force`.
- A shell pane with a foreground job (`sleep 100`, no `&`, sent and polled until the
  output shows it actually started) refuses `pane.close` with no `--force`, with
  `ErrorCode::ProgramRunning`, and the job is still running afterwards (polled, not
  asserted once).
- A shell pane sent `sleep 100 &\n`, polled back to its prompt, closes with no `--force`.

If any one of these three outcomes differs between `/bin/zsh` and `/bin/sh` - one shell
lets the close through and the other refuses it, for the same scenario - stop and report
both observed behaviours exactly, rather than picking the shell that matches the spec and
calling it done. (R3's own existing command-pane tests and R5's `pane.send` regression
test below need no second shell: neither one depends on which login shell a shell pane
uses.)

- R1/R4: the idle-shell and backgrounded-job cases above, at both the `pane.close` and
  `tab.close`/`session.close` scope (a tab/session whose only pane is an idle shell
  closes with no `--force`).
- R2/R4: the foreground-job refusal above, at both scopes (a tab with a foreground job in
  one of several panes does not close). This test is also its own negative control
  (`.claude/rules/testing.md`): run again with this task's `has_foreground_job` check
  removed and the old `any_pane_running`-only check left in `close_and_dispatch`'s place,
  the close must be seen to succeed - record this on the pull request.
- R3: confirm the three existing refusal tests (`:432-517`) are still green, unmodified;
  add one new shell-pane sibling proving the two branches really differ - the same
  `sleep 100` foreground job, but as a *command* pane (`session.new --` program), still
  refuses, same as today. This test's own negative control: make `close_and_dispatch`
  decide every pane by `has_foreground_job` instead of branching on `closes_on_exit`
  first - the `-- sleep 100` command-pane refusal test must then fail, since that
  foreground `sleep` is the pty's own foreground process group and `has_foreground_job`
  would wrongly answer "idle."
- R5: `pane send --text "echo hi\n"` into an idle shell pane still succeeds (a regression
  test for existing, unchanged behaviour). Negative control: point `pane.send`'s own
  refusal at the new `has_foreground_job`-based check instead of `any_pane_running` - the
  test must then fail (typing into an idle shell would be wrongly refused).

**The product-spec edits, same task.**
- `docs/spec/doc-15 - Spec-domain.md`: add a new, numbered requirement directly under "A
  pane's program" (after R97). Its number is whichever is next free across every
  `docs/spec/*.md` file when this task is actually built - scan for the highest `R<n>` in
  force at that time; do not reuse a number named anywhere in this task or the plan,
  since another spec could mint one at the same moment. State the rule R1/R2 describe (a
  shell pane's "program is still running" means a foreground job - the pty's foreground
  process group is not the shell's own - not merely that the shell is alive) and the line
  the spec's area of concern C1 already settled: the pty's foreground process group is
  the one source of truth for this, and a future shell-integration mark (OSC 133) does
  not gate a close.
- `docs/spec/doc-2 - Spec-CLI.md`, section 9, the bullet under "Decided by Bruk on
  2026-11-13" that reads "`close` refuses while programs are still running, and `server
  stop` refuses while any session exists". Keep that exact line as written, dated as it
  is - do not edit Bruk's own words. Add a new line directly after it, dated separately:
  "Refined on 2026-12-20 by the orchestrator standing in for Bruk (`intent/closing-an-
  idle-pane`): for a shell pane, "a program is still running" means a foreground job, not
  the shell itself - see doc-15's new requirement," with the actual requirement number
  once it is known. Section 8's own command-table rows are untouched: they never defined
  what "running" means, so they do not go stale.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or
  comment.

## Done when

- The three `any_pane_running` blocks are gone from `dispatch::pane::close`,
  `dispatch::tab::close` and `dispatch::session::close`, and the equivalent check now
  lives in `Runtime::close_and_dispatch`, reading `closes_on_exit()` to pick between a
  command pane's `program_status()` test (R3) and a shell pane's `has_foreground_job()`
  test (R1/R2/R4), over `panes_in_close_scope`'s own scope.
- `dispatch::any_pane_running`'s own body and meaning are untouched, and `pane.send`'s
  refusal still calls it exactly as before.
- `crates/server/src/runtime/attach.rs:596-597`'s comment states why that test still
  passes `"force": true` (the attach-then-close race it exercises), not that a shell pane
  always needs `--force`.
- New real-pty tests in `crates/server/tests/runtime.rs` prove R1, R2, R3 and R4, each
  run against both `/bin/zsh` and `/bin/sh` for the three behaviours that depend on the
  login shell (idle closes without force; foreground job refused; background-only
  closes), with identical outcomes recorded for both - or, if they differed, a
  stop-and-report naming the divergence instead of a task marked done.
- R2's and R4's own negative controls (the check removed, the close must be seen to
  succeed) and R3's own (deciding every pane by `has_foreground_job` alone, the
  command-pane refusal must be seen to fail) are recorded on the pull request.
- A new `pane send` regression test (R5) passes, with its own negative control recorded.
- `docs/spec/doc-15 - Spec-domain.md` has a new, numbered requirement under "A pane's
  program", numbered from whatever was next free across `docs/spec/*.md` at build time,
  stating the foreground-job rule and the "one source of truth, no shell-integration
  gating" line from area of concern C1.
- `docs/spec/doc-2 - Spec-CLI.md` section 9's 2026-11-13 bullet about `close`/`server
  stop` is unchanged, word for word, with a new line directly after it, dated
  2026-12-20, attributed to the orchestrator standing in for Bruk, citing this intent and
  doc-15's new requirement number.
- No image is owed on this pull request: nothing here changes a drawing.
- `just check` passes on this task's own branch, built on top of task
  `01-foreground-job-through-the-run-gate`.
