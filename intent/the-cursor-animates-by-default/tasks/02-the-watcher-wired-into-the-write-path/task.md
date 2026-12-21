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
   needed), **plus the first and second review round's own named cases "Amended 2026-12-20"
   below adds**, and seeded random splits of each (a small deterministic generator, the same
   way task 16's own property tests avoid a `rand` dependency - none exists in the workspace,
   confirmed by grep across every `Cargo.toml`). Feed each input, and each of its random
   splits, through a real `Terminal::write` call (so it goes through this task's own new
   wiring) and compare the watcher's own fact (via this task's test-only accessor) against the
   engine's own raw `blinking` for the same pane, read through `Terminal::screen()` (not
   `changes_since`, and not through `Cursor::blink_request`, which does not exist on the wire
   until task 03) - "Amended 2026-12-20" below states exactly which reader and why, and the
   comparison's own agreement rule in full: spec.md's own one-directional implication
   (`Blinking` implies `blinking == true`; `Steady` implies `blinking == false`), applied with
   no exemption in either direction - this task's own corpus is expected to agree with the
   engine outright, with nothing to triage. No by-name exclusion of `?12l` is needed, in the
   corpus or its random splits - "Amended 2026-12-20" confirms why, rather than carrying the
   old exclusion forward unexamined.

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
   took). A second measurement, after `the-cursor-animates-by-default/07-differential-run-
   and-string-state-high-bytes`'s own further change to the watcher, is that task's own job,
   compared against this task's numbers, not repeated here.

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
- The differential test exists and passes against the corpus, the first and second review
  round's own named cases "Amended 2026-12-20" below adds, and their random splits, under
  spec.md's own one-directional comparison rule applied with no exemption in either direction
  - no case is excluded by name, and nothing here is triaged as a residual: this task's own
  corpus agrees with the engine outright. Its negative control (fallback changed to guess
  `Steady`) was run, shown to fail, and reverted - posted on the pull request.
- The throughput test extends `kernel_write_throughput.rs` with a before/after pairing on a
  below-cap and an at-cap pane, and is judged, once `09-skipping-sequences-that-cannot-matter`
  is `done` and merged into this task's own branch ("Amended 2026-12-21: a second fast path
  first, and the budget judged on three measurements" below), on three measurements - the
  below-cap and at-cap panes plus `throughput_alternate_screen_redraw_with_no_resize` - by the
  median of at least five same-commit, with/without-`observe` pairings per measurement, posted
  on the pull request against the task convention `kernel_write_throughput.rs`'s own module
  comment states (quoted in full in "Amended 2026-12-21: a second fast path first, and the
  budget judged on three measurements"). **Met, per "Amended 2026-12-21 (second part)"
  below:** the below-cap and at-cap panes are inside the 10% convention (median +3.6% and
  +4.5%); the escape-heavy measurement is still outside it (median +30.4%) and is accepted by
  the owner at the figure measured, as a known cost rather than a met budget - this is no
  longer a stop-and-report, now that the owner has decided.
- The accepted escape-heavy cost is guarded against quietly growing, without a clock in the
  kernel and without a flaky timing gate: the watcher's own deterministic step-count tests in
  `09-skipping-sequences-that-cannot-matter` (merged, `crates/kernel/src/cursor_blink_
  request.rs`), on the two fixture-shaped streams, plus the wall-clock numbers already recorded
  on this pull request, stand as that guard - see "Amended 2026-12-21 (second part)" below;
  nothing further is added by this amendment.
- The question of asking the vendored engine directly for what a program asked of the cursor's
  blink, instead of watching for it, is carried to a new intent - not yet opened, and not
  waited on by this task or by anything else in the current chain.
- `just test -p steg-sdk -p steg-kernel -p steg-server` passes (or whatever `just
  show-affected` selects for the real diff). `just check` passes on this task's own branch,
  built on top of task 01 - including the removal of task 01's `#[expect(dead_code, ...)]`
  now that `observe` has a real caller.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, and both are
  posted on the pull request, along with the pull request's own verified push.

## Amended 2026-12-20

This amendment follows pull request 182's third review
(https://github.com/bruk-io/steg/pull/182#issuecomment-7898396132) and the orchestrator's
decision on it (https://github.com/bruk-io/steg/pull/182#issuecomment-7898408946), the last of
three review rounds that merged task 01, each of which found a different input on which the
watcher and the real engine disagree. The decision there: stop reading the source for corners
one at a time; make this task's own differential test against the real engine the instrument
instead, and say so here, before this task is built. The owner's rule - a change to what a task
must build goes into its own `task.md` by its own pull request first - makes this that pull
request. The orchestrator stands in for the owner in deciding what it records, below.

### 1. The named cases this task's differential test must carry, one per review round

Each is a disagreement a round's review found by scratch test against the real engine, reverted
before that round's own commit; each becomes a permanent, named test in this task, not merely a
random input the run below might happen to generate:

- **The first review's cases** (https://github.com/bruk-io/steg/pull/182#issuecomment-7896487551
  - closed within task 01 by removing the 64-byte buffer cap, not carried forward as a
  disagreement, but kept here as named differential tests since nothing before this task ran
  them against the real engine through `Terminal::write` rather than the watcher alone): a
  23-parameter mode-12-set sequence (`CSI ?999;999;...;12h`, 23 parameters, one under the
  engine's own 24-parameter cutoff) dispatches mode 12 in the engine; a single parameter padded
  with a hundred leading zeros (`CSI ?` + 100 zeros + `12h`) accumulates to 12 under the
  engine's own saturating accumulator and dispatches mode 12 too.
- **The second review's case**
  (https://github.com/bruk-io/steg/pull/182#issuecomment-7897438195 - closed within task 01 by
  `CsiState::saw_colon_separator`): a colon in a mode-12 sequence after an explicit steady
  request (`CSI 2 q` then `CSI ?12:25h`) dispatches nothing in the engine, so the prior `Steady`
  fact survives - fed here through `Terminal::write` across two calls (the steady request, then
  the colon-separated mode-12 sequence), not only through the watcher directly as task 01's own
  tests already do, since this task's job is proving the two agree through the real write path.
- **The third review's case** (https://github.com/bruk-io/steg/pull/182#issuecomment-7898396132)
  is **not** built here. A raw `0x9B` inside an SOS, PM or APC string, or inside a DCS still in
  its own header, followed by a mode-12 set, is a disagreement this task's own corpus does not
  anticipate and this task's own wiring alone cannot fix without reopening the watcher's own
  module (task 01's). Split out, by the orchestrator's own decision, 2026-12-20 (standing in for
  the owner, his own rule that a task doing two real things is split in two): `the-cursor-
  animates-by-default/07-differential-run-and-string-state-high-bytes`, depending on this task,
  carries the fix, this named case as its own differential test, the randomised run that found
  the shape of case this task's own hand-written corpus cannot be trusted to anticipate, and the
  rule for any further disagreement that run finds. This task's own differential test (below) is
  unchanged by that split except in one respect: it no longer names or excludes that case at all
  - there is nothing here for it to name.

### 2. The comparison's own agreement rule, defined precisely

The engine's own fact read for comparison is a single boolean, `blinking`, read through
`Terminal::screen()` (`crates/kernel/src/terminal.rs:850-878`) after each `Terminal::write` call
- not `changes_since` (`:931-` on), whose `Dirty::Clean` arm reports `None` when nothing visible
changed, which would silently skip the comparison on exactly the inputs (a mode change with no
cell change) this test exists to check; and not through `Cursor::blink_request`, which does not
exist on the wire until task 03. `screen()` and `changes_since` share this `Terminal`'s one
render state and must not be mixed by two callers acting as if each had an independent view (this
file's own module doc, above `Terminal`) - this task's differential test uses `screen()` alone,
never `changes_since`, for exactly this reason.

spec.md's own rule (`spec.md:442-444`) is one-directional, not a round-trip equality: `Blinking`
implies `blinking == true`; `Steady` implies `blinking == false`; `NoRequest` constrains nothing
at all - it is consistent with `blinking` being either `true` (the ordinary case: nothing
requested, the engine's own default is to animate) or `false` (after a reset, or before any
output at all, depending on the pane's own configured default blink). This task's own
differential test applies that rule exactly as spec.md states it, in both directions, with **no
exemption of either**: a `Blinking` fact whose `blinking` reads `false`, or a `Steady` fact whose
`blinking` reads `true`, each fail this task's own test outright, every time. (An earlier draft
of this amendment carved the second of those two out as an always-tolerated "miss", matching the
orchestrator's own words for a *found* disagreement loosely rather than precisely - checked
against this task's own negative control and found wrong: the control's fallback-guesses-`Steady`
bug produces exactly a `(Steady, true)` pair whenever nothing else has set the fact away from the
engine's own ordinary default of animating, which is the common case, not a rare one - a blanket
exemption for that pair would make the control pass *unchanged*, silently defeating the one
negative control this task owes. The orchestrator's own direction-aware language is a rule for
*triaging a disagreement once one is found and named*, in `07-differential-run-and-string-state-
high-bytes` below, not a standing exemption built into what counts as agreement here.)

`NoRequest` paired with either value of `blinking` is unconstrained and always passes - this is
"what the comparison cannot see": it can never confirm that a `NoRequest` fact is correct in the
sense of "the program truly made no request" (an engine default of `blinking == true` with
nothing ever sent looks identical, under this rule, to an engine mid-way through a request this
watcher failed to notice entirely, with no `Blinking`/`Steady` excursion at all) - it can only
ever catch a *confident* wrong assertion, never a silent, complete miss that never moves the
watcher off `NoRequest` in the first place. This is also why no by-name exclusion of `?12l` is
needed: `?12l` always resolves the watcher to `NoRequest` (`CsiOutcome::Mode12Reset`'s own
`into_fact`, `cursor_blink_request.rs`), which this rule leaves unconstrained regardless of what
`blinking` reads afterward - the deliberate departure spec.md names for `?12l` is invisible to
this comparison by construction, not by a special case this task must carry. The same reasoning
covers coverage "after a reset to default after an explicit steady choice" (RIS, DECSTR, or
DECSCUSR default): the watcher's own fact becomes `NoRequest` (its own `into_fact` mapping),
unconstrained either way - not a separate case, named here only because the task's own original
"Checked" text asked for that coverage, confirming what it can and cannot show.

This task's own corpus - the hand-written transcripts, the first and second review round's own
named cases (part 1, above), and their random splits - is expected to agree with the engine
outright, producing neither kind of violation: the merged watcher, with task 01's own fixes,
already resolves every one of them correctly, confirmed directly against the engine, not assumed.
`07-differential-run-and-string-state-high-bytes` is where a violation this task's own corpus
does not produce might first appear (its own randomised run goes well beyond this corpus), and
where the rule for triaging one - fixed, or named as a residual and never in the intolerable
direction - is built and applied; this task's own assertion carries no such rule, because it does
not need one.

### 3. This task's own size, re-confirmed after the split

`size: 5` is unchanged - the frontmatter is never hand-edited by this amendment. With the third
review's own fix, its named case, the randomised run and the fix-or-residual rule all moved to
`07-differential-run-and-string-state-high-bytes`, this task is left with exactly what "Why this
is sized 5" above already justified before any of this amendment existed: the write-path wiring
(small, two call sites), and the differential test's own corpus-and-random-split machinery plus
the throughput measurement's own before/after pairing - "real work with a real chance of a
surprising result... not merely plumbing," as that section already says, now carrying two more
named cases (part 1, above) than it did when first cut, which does not change its own shape of
risk. `5` still holds, honestly, for the reason already on record, not a new one.

## Amended 2026-12-20 (second part): the fast path moves to its own task

Draft pull request 198 built everything the amendment above and "What to build" ask for and
found one acceptance criterion unmet: with the watcher wired into every `vt_write` call site,
the throughput test's two named measurements came in roughly 2.1-2.6x slower than before the
watcher existed (minimum of five runs: below cap 11847 -> 27097 microseconds, +128.7%; at cap
11874 -> 24897 microseconds, +109.7%) - against doc-9's own R19 and the 10% budget this task's
own text already judges by. Pull request 198's own same-commit diagnostic (all four `observe`
call sites commented out at the final commit, everything else unchanged) found every number
returning to its pre-watcher range, including the two alternate-screen redraw measurements this
task's text never named as one of the two judged panes - the cost is a flat per-byte toll at
every call site, not noise and not specific to the cap or pruning logic.

The orchestrator's decision, standing in for the owner (his own standing rule: a task doing two
real things is split in two): the fix - a fast path over the watcher's own ground state, plus
its own equivalence proof and its own measurement - is not built inside this task. It is
`08-the-watchers-own-fast-path`, depending on task 01 alone, built and merged first, so `main`
never carries the slower write path at all.

**This task is not to be marked ready until `08-the-watchers-own-fast-path` is `done` and
`origin/main` (carrying that task's own merge) is merged into this task's own branch.**
`asdlc task` has no command to add a dependency to an already-cut task's own frontmatter
(`asdlc task --help`: only `list`, `new`, `show`, `start`), and frontmatter is never
hand-edited - this line is the record of that dependency instead.

Once resumed, this task's own budget (doc-9's own R19, quoted above) is judged the same way
pull request 198 already judged it: the same-commit, same-session comparison with the four
`observe` call sites present and with them commented out, at this task's own final commit,
both posted - not the across-branch-history pairing alone, which pull request 198's own numbers
show is too noisy on a shared, loaded machine to judge a budget this tight by itself. If the
budget is still missed with the fast path in place, the builder stops and reports again, with a
profile, per this task's own standing limit ("If the throughput budget is missed on either
pane, stop and report... rather than improvising a fix or merging the regression in") - the
same thing this task's own report on pull request 198 already did once.

## Amended 2026-12-21: a second fast path first, and the budget judged on three measurements

Pull request 198's review
(https://github.com/bruk-io/steg/pull/198#issuecomment-7902301589) checked the second part's own
numbers above and corroborated them - median of five same-commit pairings, below cap +4.6%, at
cap +0.4%, neither over 10% in a majority of pairings - but found that those two panes, both
built from plain filler text at roughly 0% escape-byte density, are not the workload this
task's own write path has to carry. Measured on the same write path, same method: the
repository's own pre-existing `throughput_alternate_screen_redraw_with_no_resize` fixture
(`crates/server/tests/kernel_write_throughput.rs:162`, an htop/vim-shaped full-screen redraw,
roughly 10% escape-byte density from one cursor-position sequence per row) regressed +98.3% and
+66.6% across two pairings; a synthetic colour-on-every-cell redraw (not a named fixture, a
scratch one) regressed +104.3% and +82.9%. `cursor_blink_request`'s own test-only step counter
(task 08's own instrumentation) showed why: roughly 91% of the colour stream's bytes were
stepped one at a time through `observe_byte`, since task 08's own fast path only ever helps in
`ScanState::Ground`, and an escape-heavy stream spends most of its life in `ScanState::Csi`
instead.

The orchestrator's decision, standing in for the owner (the same standing rule the second part
above already applied to the ground-state fast path): the fix - a lazy, lookahead fast path over
`ScanState::Csi` itself, proved exact by construction against every CSI final byte the watcher
could possibly act on - is not built inside this task. It is `09-skipping-sequences-that-cannot-
matter`, depending on task 08 alone, built and merged first.

**This task is not to be marked ready until `09-skipping-sequences-that-cannot-matter` is `done`
and `origin/main` (carrying that task's own merge) is merged into this task's own branch** - the
same record-in-the-body `asdlc task` has no command to add a dependency to an already-cut task's
own frontmatter, stated the same way the second part above already states it for task 08.

Once resumed, this task's own budget is judged the same same-commit method the second part above
already uses, refined by what pull request 198's review found necessary and what it found this
task's own text had left loose: the median of **at least five** same-commit, same-session
pairings (`observe` present, then absent, alternating), with the machine's own load (`uptime`)
recorded alongside each run - not posted on the pull request itself (the standing limit against
pasting raw environment output), but confirmed by the builder as part of judging the spread, the
way pull request 198's own review already did. A single pairing is not the method: both the
builder's own report on pull request 198 and its reviewer found one pairing unreliable on a
busy, shared machine (the reviewer's own round 1, taken alone, read as a clear miss on both
panes; the median of five did not).

The budget is judged on **three** measurements, not two: the below-cap and at-cap panes this
task's own text already names, and `throughput_alternate_screen_redraw_with_no_resize` - added
because pull request 198's review found it is not covered by the other two at all (0% versus
roughly 10% escape-byte density), not because the other two stopped mattering. If the
escape-heavy measurement is still outside the allowance after `09-skipping-sequences-that-
cannot-matter`'s own fix, the builder stops and reports, with the absolute times per megabyte
as well as the percentages - not only the percentages, since a percentage alone does not say
whether the absolute cost is still small against a 12 ms frame budget - and the orchestrator
takes the decision to the owner, rather than improvising a further fix inside this task.

**The allowance, corrected:** this task's own second part above (and pull request 198's own
review comment) each call this "doc-9's own R19['s] 10% budget" or say the budget is judged
"against doc-9's own R19 (quoted above)" - but R19 was never literally quoted anywhere in this
task's text, and checked at its source (`docs/spec/doc-9 - Spec-terminal.md`, the R19 bullet in
full), it states no percentage at all:

> R19 (M1). Typing in a local pane is drawn into the next frame the app builds within 12 ms at
> the 95th percentile, measured from the key event to the end of the paint. Including the wait
> for the display's refresh, the time from key to frame is within 20 ms at the 95th percentile
> on a 120 Hz display. Both are measured with the app's own instrumentation. Printing a 100 MB
> file does not freeze the app or delay input to other panes; to hold that, the app caps what it
> feeds the emulator in one frame and carries the rest over. These replace the first proposal of
> 16 ms, which did not say where the clock stops; decision-3 section 5 has the measurements.

The 10% figure this task is actually judged against is the convention `crates/server/tests/
kernel_write_throughput.rs`'s own module comment states in full:

> Not a pass/fail gate in this file: the task's own 10% regression budget is checked by hand, by
> running this at two different points in the branch's history (`origin/main`'s own `Terminal::
> write`, and this task's own final commit) and comparing the printed numbers, reported on the
> task's own pull request against doc-9 R19.

That is, "the task's own" convention, reported *against* R19 as the product-level reason it
matters (a slower `write` shrinks how much the app can feed per 12 ms frame, R19's own budget),
never as a number R19 itself states. This is exactly how `a-terminal-to-use-every-day/16-exact-
prune-accounting/task.md` (`:196-204`), the task that first set this convention, already puts
it: "The product spec names no separate throughput number in bytes or rows per second... the
number this task is held to is doc-9's own R19... which is the product-level reason the 10%
budget above matters, **not a number this task invents independently of R19**." This task's own
wording above ("this task's own budget (doc-9's own R19, quoted above)") lost that distinction
along the way; this amendment restores it for how this task's budget is reported from here on:
against R19, by name, as the reason it matters - never as R19's own figure, and never claimed as
quoted when it was only cited.

## Amended 2026-12-21 (second part): merged, the escape-heavy cost accepted as a known cost, and the engine-direct question carried onward

Pull request 198 did exactly what this task's own standing limit calls for ("If the throughput
budget is missed on either pane, stop and report on the pull request with the measured numbers,
rather than improvising a fix or merging the regression in") once `09-skipping-sequences-that-
cannot-matter` was merged and the budget re-judged on all three measurements per "Amended
2026-12-21: a second fast path first, and the budget judged on three measurements" above: it
stopped, posted the numbers below, and did not mark the pull request ready. The orchestrator
took that finding to the owner rather than attempting a further fix inside this task.

**The measurements**, read at their source
(https://github.com/bruk-io/steg/pull/198#issuecomment-7904311978, posted 2026-12-21, the
measurement taken after `09-skipping-sequences-that-cannot-matter` merged): the below-cap pane's
median across five same-commit pairings is +3.6%, the at-cap pane's is +4.5% - both inside the
10% convention `kernel_write_throughput.rs`'s own module comment states (quoted in full above);
neither is, or is claimed to be, a figure doc-9 R19 itself states - R19 (quoted in full above)
states no percentage at all. `throughput_alternate_screen_redraw_with_no_resize`'s median across
five pairings is +30.4%, every one of the five between +23% and +33%, still outside that
convention: 0.989 ms/MiB with the watcher against 0.758 ms/MiB without, +0.230 ms/MiB extra. The
same comment confirms the watcher's own byte-stepped share on this fixture matches
`09-skipping-sequences-that-cannot-matter`'s own claimed figure exactly (3.47%), so the remaining
~30% wall-clock cost is not explained by bytes stepped at all; its cause is not established - the
builder's own hypothesis, unconfirmed and not measured here, is the fixed, per-invocation cost of
the lookahead/search machinery itself, run far more often (relative to the plain text between
sequences) on this fixture than on the two plain-text panes.

**The owner's decision.** Asked on 2026-12-21 how to proceed between accepting this cost and
merging, or holding the pull request for a further fix, the owner answered, in his own words
(relayed by the orchestrator; there is no further source for this exchange, the same way the
owner's "im not looking to get this sooner" is recorded above with no other source): "Lets merge
and then add an intent to take on at a later date that looks at 3 as an option." Option 3, as put
to him: reconsider patching the vendored engine directly - drop this hand-written watcher
entirely and ask the engine itself what a program requested, at no per-byte cost at all, at the
price of carrying a patch to third-party code (which the owner chose against earlier, when this
intent began) and removing the three watcher tasks already merged (01, 08, 09). That trade is why
it is carried as its own intent rather than decided, or built, inside this one.

**What "done" now means, for this task's own throughput acceptance criterion:**

1. The two plain-text measurements (below-cap, at-cap) are inside the 10% convention by the
   median of at least five same-commit pairings - met, at +3.6% and +4.5%.
2. The escape-heavy measurement (`throughput_alternate_screen_redraw_with_no_resize`) is
   reported with both its percentage (+30.4%, every one of five pairings between +23% and +33%)
   and its absolute cost (0.989 ms/MiB with, 0.758 ms/MiB without, +0.230 ms/MiB extra), and is
   accepted by the owner at the figure measured - a known cost carried forward, not a budget this
   task is being called on to meet.
3. **A regression guard, so the accepted figure cannot quietly grow.** No clock is added to the
   kernel and no flaky timing gate is added to this task's own tests or to CI - consistent with
   `kernel_write_throughput.rs`'s own module comment (quoted above: "Not a pass/fail gate in this
   file... checked by hand... reported on the task's own pull request against doc-9 R19") and
   with `.claude/rules/kernel.md`'s standing rule against the kernel reading the clock itself
   (cited in `09-skipping-sequences-that-cannot-matter`, part 5). The guard this task relies on
   instead is what `09-skipping-sequences-that-cannot-matter` already built and merged
   (`crates/kernel/src/cursor_blink_request.rs`, confirmed present at `origin/main` by `git
   grep bytes_stepped`): its deterministic, non-timing step-count tests on the two fixture-shaped
   streams that stand in for the measurements above - the cursor-addressing stream
   (`b"\x1b[1;1Habc\x1b[2;1Hdef"`, `bytes_stepped == 4` fed whole), shaped like
   `throughput_alternate_screen_redraw_with_no_resize`'s one-cursor-position-sequence-per-row
   redraw, and the three-colour-sequence stream (`b"\x1b[31mX\x1b[32mY\x1b[0mZ"`,
   `bytes_stepped == 6` fed whole), shaped like the informational colour-per-cell measurement -
   plus the wall-clock numbers already recorded on pull request 198, read above. If a later
   change steps more bytes on either shape, these exact assertions fail before any wall-clock
   number would need to be re-run to notice. Nothing new is added by this amendment: the guard is
   exactly these two things, already built and already posted, stated plainly rather than built
   again.
4. The question of asking the vendored engine directly, instead of watching for what it asked,
   is carried to a new intent - not yet opened, to be named in its own document, and not waited
   on by this task or by anything else in the current chain. `the-cursor-animates-by-default`'s
   own requirements (R1-R7) and this task's own "Done when" stand as they are regardless of how,
   or whether, that intent is later taken up.
