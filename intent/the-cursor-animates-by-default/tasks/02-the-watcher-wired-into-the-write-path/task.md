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
   compared against this task's numbers, not repeated here. Re-run once more at this task's
   own final commit, once the fast path (item 7, below) exists - "Amended 2026-12-20 (second
   part)" part 6 below has the full pairing, including the same-commit, observe-calls-disabled
   diagnostic that now judges the budget alongside this across-branch-history pairing, not in
   place of posting it.

7. **The fast path over the watcher's ground state** ("Amended 2026-12-20 (second part)"
   below, parts 1 and 2, has the full specification): while `CursorBlinkRequest`'s own scan is
   in its ground state, it searches ahead for the next `ESC` (`0x1B`) - proven there, from the
   watcher's own `transition_ground` and the real engine's own ground-state handling alike, to
   be the only byte that can leave ground - using the same eight-bytes-at-a-time search
   `Terminal::find_byte` already has, rather than stepping one byte at a time until it is
   found. Only from that byte until the state machine returns to ground does it step per
   byte, exactly as it already does today. Whether the string states (OSC, DCS, SOS, PM, APC)
   get the same treatment, and whether this `ESC` search can share one pass over the buffer
   with `might_leave_the_alternate_screen`'s own `?` search, are each measurement-led calls
   "Amended 2026-12-20 (second part)" parts 3 and 4 answer on their own - not required by this
   item by itself.

8. **Proof that the fast path and stepping one byte at a time always agree** ("Amended
   2026-12-20 (second part)" part 5 has the full specification): a test, separate from and in
   addition to the differential test against the real engine (item 5, above, which stays and
   must still pass unmodified), comparing the fast path against a `#[cfg(test)]`-only
   reference that steps one byte at a time with no fast path at all, over whole buffers and
   random splits of a deterministic, seeded corpus covering plain text, UTF-8 text, high
   bytes, and escape sequences at every offset relative to the eight-byte word boundary and
   split across calls at every position - asserting the recorded fact is identical after every
   stream. Negative control: break the fast path's own resume position by one byte, confirm
   the test then fails, revert before committing, post both on the pull request.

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
  below-cap and an at-cap pane - four numbers, posted on the pull request against doc-9's
  R19, with the 10% threshold honoured, or a stop-and-report if it was missed. This pairing is
  re-run once more at the final commit once the fast path exists, alongside the same-commit,
  observe-calls-disabled diagnostic pull request 198 already used - "Amended 2026-12-20
  (second part)" part 6 states which of the two now judges the budget, and both are posted.
  Not met: stop and report again, with the profile, same as before.
- The fast path exists in `CursorBlinkRequest`'s own ground state, searching for `ESC` alone
  with the same eight-bytes-at-a-time search `Terminal::find_byte` already has ("Amended
  2026-12-20 (second part)" parts 1 and 2) - `find_byte` given whichever visibility or
  location lets both modules use the one scanner, never a second copy of it.
- The equivalence-proof test exists and passes, against a deterministic, seeded corpus of
  whole buffers and random splits covering plain text, UTF-8 text, high bytes and escape
  sequences at every word-boundary offset and every split-call position, with the fast path
  and the byte-at-a-time reference agreeing on the recorded fact after every stream; its
  negative control (the fast path's own resume position broken by one byte) was run, shown to
  fail, and reverted - posted on the pull request ("Amended 2026-12-20 (second part)" part
  5). The existing differential test against the real engine still passes, unmodified.
- If a string-state fast path was built (optional, "Amended 2026-12-20 (second part)" part 3):
  it is named on the pull request together with the measurement that justified building it,
  and a note that `the-cursor-animates-by-default/07-differential-run-and-string-state-high-
  bytes` must re-prove it against that task's own change to the string states' treatment of
  high bytes.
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

## Amended 2026-12-20 (second part): a fast path for the watcher's ground state

This is a second, separate addition to the amendment above, made the same day but after it and
for a different reason - it does not rewrite anything above. It follows pull request 198
(https://github.com/bruk-io/steg/pull/198), which built everything the amendment above and
"What to build" ask for and found one acceptance criterion unmet: with the watcher wired into
every `vt_write` call site, the throughput test's two named measurements - below cap and at
cap - came in roughly 2.1-2.6x slower than before the watcher existed (minimum of five runs:
below cap 11847 -> 27097 microseconds, +128.7%; at cap 11874 -> 24897 microseconds, +109.7%),
against doc-9's own R19: "Typing in a local pane is drawn into the next frame the app builds
within 12 ms at the 95th percentile, measured from the key event to the end of the paint...
Printing a 100 MB file does not freeze the app or delay input to other panes; to hold that, the
app caps what it feeds the emulator in one frame and carries the rest over" (`docs/spec/doc-9 -
Spec-terminal.md`). R19 names no throughput number of its own in bytes or rows per second; the
10% figure this task's text already judges by is this project's own derived budget on top of
R19 - the same reading `intent/a-terminal-to-use-every-day/tasks/16-exact-prune-accounting/
task.md` already gives it ("a slower `write` directly shrinks how much the app can feed per 12
ms frame while still holding that cap") - not a number R19 states outright, and nothing here
changes that reading.

Pull request 198's own same-commit diagnostic (posted there, reverted before any commit) is
what the orchestrator treats as decisive, not the across-branch-history pairing alone:
commenting out all four `observe` call sites at the final commit, with nothing else changed,
returned every measurement to its pre-watcher range, including the two alternate-screen
redraw measurements this task's text never named as one of the two judged panes. The cost is a
flat per-byte toll at every call site - exactly the shape `might_leave_the_alternate_screen`'s
own doc already measured and designed around, for a different, unrelated scan over the same
hot path (`crates/kernel/src/terminal.rs:516-540`: a per-byte loop "costs about as much as the
`vt_write` this optimisation is meant to be cheap next to").

The decision, by the orchestrator standing in for the owner (an architecture decision,
2026-12-20): the watcher keeps its design - a hand-written scanner in the kernel, chosen over
patching the vendored engine - and gains a fast path, the standard technique for terminal
parsers, so that ordinary text costs almost nothing. What follows is specified now, before this
task resumes building it, per the owner's own rule that a change to what a task must build goes
into its `task.md` first.

### 1. The fast path itself

While `CursorBlinkRequest`'s own scan (`crates/kernel/src/cursor_blink_request.rs`) is in
`ScanState::Ground`, it does not call `observe_byte` once per byte. It searches the remainder
of the piece for the next byte that can leave ground (part 2, below, establishes which byte
that is), using the same eight-bytes-at-a-time search `Terminal::find_byte` already has
(`crates/kernel/src/terminal.rs:593-628`, the SWAR "haszero" trick cited there) rather than a
byte-at-a-time loop - `Terminal::might_leave_the_alternate_screen`'s own doc (`:500-564`) is the
measurement this leans on: a per-byte loop over this exact shape of hot path "costs about as
much as the `vt_write` this optimisation is meant to be cheap next to," and `find_byte` itself
measured "over six times faster than the single-byte loop on the same input." Everything the
search skips over makes no change to the fact (part 2 proves this, so skipping it is safe, not
merely fast); only from the found byte until the state machine returns to `ScanState::Ground`
does the scan step one byte at a time again, exactly as `observe_byte` already does today.

`find_byte` is private to `Terminal`'s own `impl` block in `terminal.rs`; `CursorBlinkRequest`
is a different module (`cursor_blink_request.rs`) with no access to it as written. The builder
gives it `pub(crate)` visibility (`.claude/rules/rust.md`: "reach for `pub(crate)` before
`pub`") or moves it to a module both can import from - whichever leaves `terminal.rs`'s own use
of it unchanged - rather than writing a second, duplicate SWAR scanner: one eight-bytes-at-a-
time byte search in this crate, not two.

### 2. Which bytes can leave ground - established from the code, not assumed

`CursorBlinkRequest::transition_ground` (`cursor_blink_request.rs:390-396`) is the whole answer
on the watcher's own side:

```rust
fn transition_ground(byte: u8) -> ScanState {
    if byte == 0x1B {
        ScanState::Escape
    } else {
        ScanState::Ground
    }
}
```

It takes `byte: u8` and returns `ScanState` - no `&mut self`, so it cannot touch `self.fact`
either: every byte other than `ESC` (`0x1B`) is a no-op by construction, not by omission. So,
inside the watcher: `ESC` certainly leaves ground. `CAN` (`0x18`) and `SUB` (`0x1A`) do not,
since `transition_ground` only branches on `0x1B`. Every other C0 control (`0x00`-`0x17`,
`0x1C`-`0x1F`) does not, for the same reason. Every raw byte `0x80`-`0xFF` does not, for the
same reason.

That the watcher's ground state ignores all of those is not merely a simplification worth
re-checking against the real engine - it is correct against it, found by reading `stream.zig`,
not assumed. `parse_table.zig`'s "anywhere" block (`:56-86`) does list transitions out of
*every* state, ground included, for `CAN`/`SUB` (`:62-63`, to ground with `.execute` - a no-op
from ground, already there) and for `0x9B`/`0x90`/`0x9D`/`0x98`/`0x9E`/`0x9F` (`:74-85`, to
`csi_entry`/`dcs_entry`/`osc_string`/`sos_pm_apc_string` - these would leave ground if the
table ran literally). But `stream.zig`'s own ground-state fast path (`:832-866`) never
consults that table for ground: it hands the bytes to `simd.vt.utf8DecodeUntilControlSeq`,
decodes them as UTF-8, executes C0 controls (`:853-855`), and explicitly discards any C1
control a decoded codepoint resolves to (`:856-863`, `logUnsupportedOnce("ignoring
UTF-8-decoded C1 controls, first: 0x{x}", ...)`) rather than dispatching it. `parse_table.zig`'s
own comment on this, beside its DCS-passthrough block, states the same thing plainly: "Ghostty
doesn't honor 8-bit C1 controls in the ground state either (they go through UTF-8 decoding)"
(`parse_table.zig:261-262`). A raw single byte in `0x80`-`0xFF` is not a valid lone UTF-8 lead
byte either, so it cannot even decode to one of those ignored C1 codepoints on its own - it is
simply not a form the real engine's ground state reacts to, which is exactly what
`transition_ground` already assumes.

So: only `ESC` matters, and the search in part 1 is for one byte - exactly as
`might_leave_the_alternate_screen`'s own search is for one byte (`?`, `terminal.rs:565-577`)
rather than several.

### 3. The string states - named, not required

`CursorBlinkRequest::transition_string` (`cursor_blink_request.rs:543-550`) is the parallel
answer for the five string states (OSC, DCS, SOS, PM, APC):

```rust
fn transition_string(kind: StringKind, byte: u8) -> ScanState {
    match byte {
        0x1B => ScanState::Escape,
        0x18 | 0x1A => ScanState::Ground, // CAN/SUB: abort
        0x07 if kind == StringKind::Osc => ScanState::Ground, // bare BEL
        _ => ScanState::String(kind),     // payload - not scanned
    }
}
```

Also no `&mut self`: nothing inside a string can change `self.fact` either, so a fast path here
would only ever skip ahead to the next `ESC` (`0x1B`), `CAN` (`0x18`) or `SUB` (`0x1A`) -
always - plus `BEL` (`0x07`), only while `kind == StringKind::Osc`. Unlike part 2, this is
knowable precisely from the code today, not merely assumed; it is **not specified as required
by this amendment**, because whether it is worth building depends on how much of the
throughput test's own corpus is string payload rather than plain text or short escape
sequences, which is a measurement, not a reading of the code. If the builder measures that
strings matter to the budget and builds this, it searches for the needles named above (several
single-byte `find_byte` passes, or one combined table/bitmap test per byte -
`might_leave_the_alternate_screen`'s own doc (`:516-540`) already measured that three
independent single-needle passes over the same buffer cost about as much as the `vt_write` they
sit beside, which is the reason to prefer one combined test over three or four separate scans
if this is built at all). If the builder measures that strings do not matter, payload stays
per-byte and this amendment's text says so on the pull request, rather than building it
unmeasured. Either way: `the-cursor-animates-by-default/07-differential-run-and-string-state-
high-bytes` changes the string states' own treatment of high bytes (case 3 in the first
"Amended 2026-12-20" section, above), so a fast path built here, over these bytes, must be
re-proved once that task lands, not assumed to survive it.

### 4. Sharing the scan with `might_leave_the_alternate_screen` - not possible as `write_piece` is built

Pull request 198's own `write_piece` (`crates/kernel/src/terminal.rs:513-527` on that branch) is:

```rust
fn write_piece(&mut self, bytes: &[u8]) {
    if !self.alternate_screen().unwrap_or(false) {
        self.reanchor();
        self.engine.vt_write(bytes);
        self.blink_request.observe(bytes);
    } else if self.prune_anchor.is_none() && Self::might_leave_the_alternate_screen(bytes) {
        self.feed_settling_an_owed_anchor_if_the_alternate_screen_is_left(bytes);
    } else {
        self.engine.vt_write(bytes);
        self.blink_request.observe(bytes);
    }

    self.drain_events();
    self.reconcile_prune();
}
```

`observe(bytes)` runs on the whole piece only in the first and third branches - exactly the two
branches that never call `might_leave_the_alternate_screen` at all. The one branch that does
call it delegates to `feed_settling_an_owed_anchor_if_the_alternate_screen_is_left`, which
calls `observe` one byte at a time inside its own loop and once more on `remaining` ("What to
build" item 3, above) - never on the whole piece `might_leave_the_alternate_screen` just
scanned. So there is no call, anywhere in `write_piece` as pull request 198 built it, where a
`?` search and an `ESC` search run over the same whole buffer in the same pass: the two scans
are never actually candidates for sharing under this task's own wiring, not merely awkward to
share. Sharing one would mean restructuring `write_piece` itself to compute both needles
together before branching, which is a larger change to a function this task's own plan already
treats as fixed shape, and would tie the prune-anchor's own alternate-screen concern to the
cursor-blink concern for a saving that, on this evidence, does not exist in the hot paths that
failed the budget (the below-cap and at-cap panes are not shown to be on the alternate screen at
all). Left as the builder's own judgement if a real opportunity turns up once the fast path is
measured, but not assumed here, and not required.

### 5. Proof of equivalence - required

A test, alongside the differential test against the real engine ("What to build" item 5, above,
which stays and must still pass unmodified), that proves the fast path and a byte-at-a-time
reference always land on the same fact. The reference is a second, `#[cfg(test)]`-only
implementation that calls `observe_byte` once per byte with no fast path at all - never
reachable from production code, the same way task 16's own byte-at-a-time reference for prune
accounting is kept only as what the real mechanism is checked against
(`intent/a-terminal-to-use-every-day/tasks/16-exact-prune-accounting/task.md`).

The test feeds the same byte streams through both:

- whole buffers, and the same buffers split at random boundaries;
- long runs of plain text, UTF-8 text, and high bytes (`0x80`-`0xFF`, outside any escape
  sequence);
- escape sequences placed at every offset relative to the eight-byte word boundary `find_byte`
  scans in (so the needle falls at the start, middle, and end of a word, and spanning two
  words) - the same shape of boundary `find_byte_agrees_with_a_plain_scan_at_every_boundary_
  that_matters` (`terminal.rs:1957`) already proves for the alternate-screen scan, cited here
  as the precedent for why these offsets are required cases, not padding;
- the same sequences split across separate `observe` calls at every position, including
  inside the escape introducer itself, so the fast path's own carried state (where in the
  buffer the next search should resume) is proven to resolve identically whether fed in one
  call or many.

All of it is generated from a small, deterministic generator seeded from a fixed value - no
`rand` dependency, the same standing limit this task already holds to for the differential
test's own random splits - so the run is reproducible, not merely "ran clean once."

Negative control, required: break the fast path's own resume position by exactly one byte (for
example, resume the per-byte step one byte early or late after a skip) and confirm the
equivalence test now fails on at least one stream, then revert before committing. Posted on the
pull request, the same way this task's existing differential-test negative control already is.

### 6. The budget, re-measured - supersedes the across-branch-history pairing as what judges

The throughput test's two named measurements (below cap, at cap), minimum of five runs each,
re-run at the final commit with the fast path built, paired the same way pull request 198
already paired them: with the four `observe` call sites present, and once more with them
commented out at the identical commit (the load-independent, same-commit diagnostic pull
request 198 used - not the across-branch-history pairing alone, which that pull request's own
numbers show is too noisy on a shared, loaded machine to judge a budget this tight by itself).
Both pairs are posted, with the machine's load at the time of each run, against doc-9's own R19
and this project's own 10% budget on it (above). The two alternate-screen redraw measurements
`kernel_write_throughput.rs` also prints are posted alongside, since they are what first
confirmed the cost was a flat per-byte toll rather than something specific to the cap or
pruning logic - reported, but, as before, not among the two measurements the budget is judged
against.

If the fast path (and, if built, the string-state fast path of part 3) brings both named
measurements inside the 10% allowance: done. If not, stop and report again, with the profile,
per this task's own standing limit ("If the throughput budget is missed on either pane, stop
and report... rather than improvising a fix or merging the regression in") - a second fast path
over the fast path is not this task's job either.

### 7. This module came from task 01; this task's own size, after this amendment

`crates/kernel/src/cursor_blink_request.rs` was delivered by `the-cursor-animates-by-default/
01-the-watcher-and-its-direct-tests`, merged as pull request 182; this task (`02`) already
changed it once, by wiring `observe` into `Terminal`, and now changes its *design* - a fast
path inside `transition_ground` and, maybe, `transition_string` - which pull request 198
itself explicitly called "a design change to task 01's own module, which is out of this task's
scope" before this amendment existed. This amendment reverses that: the design change is now
this task's own scope, by the owner's own rule that a scope change goes into `task.md` first,
which this amendment is.

`size: 5` is not changed by this amendment - the frontmatter is never hand-edited here. The
orchestrator's own view, given in the pull request body that carries this amendment rather than
in this file: this now reads as two real pieces of work bundled into one task - the wiring plus
its two proofs (what task 02 already built, sized 5 and already at risk for exactly the reasons
"Why this is sized 5" above gives), and a new, non-trivial change to a hand-written parser's own
hot path plus its own equivalence-proof harness (parts 1 through 5, above) - closer in shape to
the risk "Why this is sized 5" already named for the *whole* of plan.md's Step 1 before it was
split in two (sized 8, "at this plan's own ceiling"). The default this orchestrator otherwise
holds to - a task that is two real changes is split in two - argues for splitting the fast path
and its proof out into its own task, depended on by whatever finishes task 02's wiring. The
owner decides; this task's own frontmatter stays as it is until he does.
