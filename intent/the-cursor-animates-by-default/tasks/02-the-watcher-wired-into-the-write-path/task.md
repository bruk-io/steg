---
kind: task
step: 1
delivers: []
depends: [01-the-watcher-and-its-direct-tests]
size: 5
---
# Task: The watcher wired into Terminal::write_piece, with the differential test against the engine and the throughput measurement

## Why this is sized 5, and not split further

This is the second half of plan.md's Step 1 (sized 8 as a whole, "at this plan's own
ceiling"), the half the plan itself names: "called from the write path, with the
differential and throughput proof." The wiring itself (two call sites) is small, but this
task carries the same risk plan.md's "Risks" section names for the step as a whole - task 01
built a second, hand-written parser against the vendored engine's own grammar; this task is
where that parser is first proven to agree with the real engine, over a corpus and its random
splits, and where the one-per-piece anchor cost is first measured on the real write-path hot
path. The differential test's own corpus-and-random-split machinery and the throughput
measurement's own before/after pairing are each real work with a real chance of a
surprising result (a disagreement, or a missed budget), not merely plumbing - which is why
this half stays its own task rather than folding into task 01 (where the watcher has no
caller to run the differential test against yet) or task 03 (which is the wire change, not
the write-path proof). Depends on task 01: this task needs the watcher module to exist before
it can call `observe` from anywhere real.

**The fixed order, stated plainly:** this task exists before task 03 or 04 precisely because
`main` must never carry a cursor that animates regardless of an explicit steady request, even
briefly between two merged pull requests - the owner declined that interim state, 2026-12-20
("im not looking to get this sooner"). The watcher and its proof land, with no behaviour
change, before anything reads its fact.

## What to build

This task wires the watcher into the write path, with no reader of its own fact yet outside
this task's own tests (task 03 is where `read_cursor` and `Cursor` first read it) - still no
behaviour change, no wire change.

1. `crates/kernel/src/terminal.rs`'s `Terminal` struct (`:80-` on) gains a field holding one
   watcher - task 01's struct from `cursor_blink_request` - constructed fresh alongside
   `Terminal::new` ("one watcher per pane, matching one engine per pane", spec.md's Design).

2. `write_piece` (`:486-498`) gains a call to the watcher's `observe` alongside each of its
   own two direct `self.engine.vt_write(bytes)` calls: the `if !self.alternate_screen()...`
   branch (`:487-489`) and the final `else` branch (`:492-493`) - the exact same `bytes` slice
   passed to `vt_write`, in the same order, never altering or delaying it (the same read-only
   relationship `might_leave_the_alternate_screen`'s own scan already has to this path,
   `:480-485`'s own doc). The middle branch (`:490-491`), which delegates to `feed_settling_
   an_owed_anchor_if_the_alternate_screen_is_left`, gets no call here - that function's own
   calls, below, cover it.

3. `feed_settling_an_owed_anchor_if_the_alternate_screen_is_left` (`:641-668`) gains a call to
   `observe` alongside each of its own `vt_write` calls: inside its byte-at-a-time loop
   (`:644`, `self.engine.vt_write(std::slice::from_ref(&byte))`), call
   `observe(std::slice::from_ref(&byte))` with that same single byte; and alongside its own
   final `vt_write(remaining)` (`:666`), call `observe(remaining)` with that same slice. The
   watcher's own scan already carries partial-sequence state across calls (task 01), so being
   fed one byte at a time here and a whole slice elsewhere resolves identically either way -
   confirmed by this task's own differential test below, not merely assumed.

4. Nothing reads the watcher's own fact back out of `Terminal` yet outside this task's own
   tests - `read_cursor` (`:1823-1833`), `Cursor`, and every existing test that would observe
   a behaviour change are untouched (task 03's job). Add a test-only accessor on `Terminal`
   (`#[cfg(test)]`-gated) for this task's own tests to read the watcher's current fact back.

   Remove task 01's own `#![expect(dead_code, reason = "wired into Terminal::write_piece by
   ...")]` at the top of `cursor_blink_request.rs` once this task's own calls give it a real,
   non-test caller - an `#[expect]` that no longer fires is itself a build error
   (`.claude/rules/rust.md`), so leaving it in place after this task fails `just check` on
   its own.

5. **The differential test** (unit - logic, no doubles: the vendored engine is a compiled-in
   dependency this crate's own Rust API already treats as pure computation,
   `crates/kernel/CLAUDE.md`, not an outside-world boundary to fake; following `find_byte_
   agrees_with_a_plain_scan_at_every_boundary_that_matters`'s and task 16's own
   differential-test precedent, `intent/a-terminal-to-use-every-day/tasks/16-exact-prune-
   accounting/task.md`): build a small, self-contained corpus of real escape-sequence
   transcripts (printed text, cursor addressing, DECSCUSR variants, mode 12 toggling, RIS,
   DECSTR, mixed with ordinary output - no new dependency, no capture from a real program
   needed), and seeded random splits of each (a small deterministic generator, the same way
   task 16's own property tests avoid a `rand` dependency - none exists in the workspace,
   confirmed by grep across every `Cargo.toml`). Feed each input, and each of its random
   splits, through a real `Terminal::write` call (so it goes through this task's own new
   wiring) and compare the watcher's own fact (via this task's test-only accessor) against
   the engine's own raw `blinking` for the same pane, read directly from the engine (not
   through `Cursor::blink_request`, which does not exist on the wire until task 03) - assert
   agreement wherever the two are defined to agree (`Blinking` implies `blinking == true`;
   `Steady` implies `blinking == false`), for every input and every random split of it,
   **except `?12l`**, excluded by name, already covered by task 01's own direct `cnorm` test.

   Negative control: change the fallback to report `Steady` on an unresolved input instead of
   leaving the fact unchanged, confirm the differential test now disagrees with the engine on
   at least one corpus input or random split, then revert before committing. Post the
   before/after on the pull request.

6. **The throughput test**, extending `crates/server/tests/kernel_write_throughput.rs`'s own
   existing `measure_one_write`/`measure_five_times` pattern (`:47-80`) with a before/after
   pairing across this task's own write-path change, on a pane below the scrollback cap and
   one at/over it - the same four-number shape `throughput_below_cap`/`throughput_at_cap`
   already measure (`:81-107`). If either "after" number is more than 10% slower than its own
   "before" pairing, stop and report per doc-9's own R19 (cited the same way task 16 cites
   it), rather than merging the cost in - do not average the two cases or report only the
   better one. No scratch-edit negative control for this one: run once before this task's own
   commit, once after, both posted (the same exemption task 16's own throughput test already
   took).

## Standing limits

- Run project commands only through `just`; never run Zig by hand, and never edit anything
  under `third_party/`.
- No `unsafe`; no new workspace dependency, including no `rand` crate for the differential
  test's random splits - write a small deterministic generator instead.
- Never paste raw environment output or raw failing test output into a commit, pull request
  or comment.
- If the throughput budget is missed on either pane, stop and report on the pull request with
  the measured numbers, rather than improvising a fix or merging the regression in.
- The branch and the task document come only from `asdlc` (`asdlc task start
  the-cursor-animates-by-default/02-the-watcher-wired-into-the-write-path`, never a branch or
  file made by hand); frontmatter is never hand-edited.
- Every skill this task's own work touches is followed in full, with the orchestrator
  standing in for the requester wherever a skill would otherwise ask the requester something
  - in particular the `testing` skill before writing or changing any test, and before this
  task is called done.
- This task delivers no requirement (confirm with `asdlc requirement list`, not assumed).
- The tree is never edited while `just check` is running.
- Anything found beyond this task's own text, or beyond `the-cursor-animates-by-default`'s
  plan and spec, stops work and is reported rather than built around - the task document or
  the spec is amended first, by its own pull request.
- The pull request's push is verified before this task is called done (e.g. `gh pr view <n>
  -R bruk-io/steg --json headRefOid,changedFiles`).

## Done when

- `Terminal` holds one watcher per pane, constructed alongside `Terminal::new`.
- `write_piece` and `feed_settling_an_owed_anchor_if_the_alternate_screen_is_left` each call
  `observe` with the exact same byte slice passed to `vt_write` at every one of their own
  `vt_write` call sites, alongside it, never instead of it. No existing behaviour changes:
  `read_cursor`, `Cursor`, and every pre-existing kernel/server/app test still pass
  unmodified.
- The differential test exists and passes against the corpus and its random splits
  (excluding `?12l`); its negative control (fallback changed to guess `Steady`) was run,
  shown to fail, and reverted - posted on the pull request.
- The throughput test extends `kernel_write_throughput.rs` with a before/after pairing on a
  below-cap and an at-cap pane - four numbers, posted on the pull request against doc-9's
  R19, with the 10% threshold honoured, or a stop-and-report if it was missed.
- `just test -p steg-sdk -p steg-kernel -p steg-server` passes (or whatever `just
  show-affected` selects for the real diff). `just check` passes on this task's own branch,
  built on top of task 01 - including the removal of task 01's `#[expect(dead_code, ...)]`
  now that `observe` has a real caller.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, and both are
  posted on the pull request, along with the pull request's own verified push.
