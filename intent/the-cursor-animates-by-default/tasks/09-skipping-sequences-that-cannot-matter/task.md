---
kind: task
step: 1
delivers: []
depends: [08-the-watchers-own-fast-path]
size: 5
---
# Task: The watcher's own CSI fast path: a lazy, lookahead skip over sequences no final byte it acts on can end

## Why this is cut, and depends on task 08 alone

Cut by the orchestrator's own decision, 2026-12-21, standing in for the owner (his own standing
rule that a change to what a task must do goes into its own `task.md` by its own pull request
first, and that a task doing two real things is split in two - the same rule that already cut
this task's own sibling, `08-the-watchers-own-fast-path`, out of `02-the-watcher-wired-into-
the-write-path`). Pull request 198's review
(https://github.com/bruk-io/steg/pull/198#issuecomment-7902301589) found that task 08's own
ground-state fast path does nothing for escape-heavy input: the two panes task 02's own
throughput test names are built from plain filler text with roughly 0% escape-byte density, and
task 08's fast path only ever helps in `ScanState::Ground`. Measured on the identical write
path: the repository's own pre-existing `throughput_alternate_screen_redraw_with_no_resize`
fixture (`crates/server/tests/kernel_write_throughput.rs:162`, an htop/vim-shaped full-screen
redraw, roughly 10% escape-byte density) regressed +66.6% and +98.3% across two pairings; a
synthetic colour-on-every-cell redraw regressed +82.9% and +104.3%. The watcher's own test-only
step counter (task 08's own instrumentation) showed why: roughly 91% of the colour stream's
bytes were stepped one at a time through `observe_byte`. This task is the fix for the CSI state
the reviewer named, the same shape of fix task 08 already built for the ground state.

**Built before task 02 resumes, depending on task 08 alone, changing
`crates/kernel/src/cursor_blink_request.rs` only and delivering no requirement** - the same
standing task 08 itself has, and for the same reason: everything this task builds is provable
from that module's own direct tests, with no `Terminal`, no write path, and no behaviour change
anywhere reachable from production code. This task does not depend on task 02 and does not touch
`terminal.rs` or `byte_scan.rs` - task 08 already moved `find_byte` out of `terminal.rs`, and
this task's own lookahead needs no byte search at all, only a range comparison (below).

**Sized 5, the same tier as tasks 01, 02, 07 and 08** - not a 3 and not an 8:

- This reopens the same hand-written-parser-on-a-hot-path risk plan.md's own "Risks" section
  names for the watcher as a whole, for the second time since task 08 (which reopened it for the
  ground state): a skip that must be exact by construction, not merely fast in the common case,
  over the one state (`ScanState::Csi`) this watcher spends the most per-byte work in today.
- The proof surface is larger than task 08's own: task 08's equivalence test ranges over
  `ScanState::Ground`'s one trigger byte (`ESC`) and the string states' handful of exit bytes;
  this task's must range over every CSI final byte `0x40`-`0x7E` (63 values, not one), crossed
  with parameter shapes (zero, one, several; with and without the private marker; with and
  without intermediates), word-boundary offsets, split-call positions, and each kind of
  interrupting byte the per-byte machine treats differently (`ESC`, `CAN`/`SUB`, an ordinary C0
  control or `DEL`, and the three-way `0x80`-`0x9F` split) - real work with a real chance of a
  surprising result, the same reason task 08's own equivalence-proof test was sized as real work
  rather than plumbing.
- Not an `8`: this is one bounded mechanism, not a module extraction (task 08's own move of
  `find_byte` out of `terminal.rs`) and not a wiring-and-differential-test task (task 02's and
  task 07's own shape). The lookahead itself does no semantic work at all - no accumulation, no
  saturating arithmetic, no marker or parameter tracking - only a byte-range comparison, which is
  exactly what keeps its own correctness argument short (part 2, below) despite the proof's own
  size.

## What to build

No behaviour change, no wire change, nothing reachable from production code - the same standing
tasks 01, 02, 07 and 08 already hold to. Everything below lives in and beside
`crates/kernel/src/cursor_blink_request.rs`, proved by that module's own `#[cfg(test)]` tests,
with no `Terminal` and no write path anywhere in this task's own proof.

### 1. Which CSI finals the watcher acts on - established from the code, not assumed

`CsiState::resolve` (`cursor_blink_request.rs:225-260`) is the whole answer. Its match over
`(self.marker, self.intermediate_count, final_byte)` (`:249-258`) has exactly four arms that
produce anything other than `CsiOutcome::Unrecognised`, each keyed on a final byte the watcher
acts on:

- `b'q'` (`:250`) - the cursor-style final (DECSCUSR), guarded by `first_intermediate == b' '`.
- `b'h'` (`:253`) - mode set, guarded by `saw_param_12` and the `?` marker.
- `b'l'` (`:254`) - mode reset, guarded by `saw_param_12` and the `?` marker.
- `b'p'` (`:255-257`) - soft reset (DECSTR), guarded by the `!` intermediate and
  `total_params == 0`.

Every other final byte - any of the 63 values `is_final_byte` recognises (`:626-627`,
`(0x40..=0x7E).contains(&byte)`) other than these four - falls to the catch-all `_ =>
CsiOutcome::Unrecognised` at `:258`, **regardless of marker, intermediate count, parameter
values, `params_idx`, `saw_colon_separator`, or `CsiPhase`**: none of those fields is consulted
by the catch-all, and the early return at `:226-237` (over the parameter limit, doomed, or a
colon separator) only ever produces `Unrecognised` too. So the final byte alone decides whether
*any* input could possibly change the fact: `{q, h, l, p}` may, by construction nothing else
can, however the rest of the sequence reads.

This task's own skip (part 3, below) uses exactly this: a `final_byte_may_dispatch(byte: u8) ->
bool` function, sited beside `resolve`, returning `matches!(byte, b'q' | b'h' | b'l' | b'p')` -
a deliberate over-approximation of what actually dispatches (it does not also check the marker or
intermediate that `resolve`'s own guards require), which is exactly what makes the skip's own
correctness free of those guards: the skip only ever needs to ask "could this final possibly
matter", never "does this exact sequence match one of the four arms". If `resolve` ever gains a
fifth arm on a different final byte, `final_byte_may_dispatch` must gain it too - the all-finals
equivalence test (part 4, below) is the mechanical guard that catches a mismatch between the two
if one is ever missed.

### 2. Which bytes can appear in a CSI's body without ending or aborting it - established from the code, not assumed

Four kinds of byte, read directly from `transition_csi` (`:538-613`) and `is_final_byte`
(`:626-627`):

- **Parameter and intermediate bytes - continue the scan, update only the local `csi`, never
  `self.fact`.** Digits `0x30`-`0x39` (`b'0'..=b'9'`, `:592`); separators `;`/`:` (`0x3B`/`0x3A`,
  `:582`); the private marker range `0x3C`-`0x3F` (`:577`, `:581`); intermediates `0x20`-`0x2F`
  (`:597`). Together, `0x20`-`0x3F` - the "plain parameter and intermediate range" the skip below
  scans over.
- **Final bytes `0x40`-`0x7E` (`is_final_byte`, `:626-627`) - end the sequence by dispatch**
  (`:565-569`): `csi.resolve(byte)` runs, and the state returns to `ScanState::Ground`
  unconditionally.
- **`ESC` (`0x1B`, `:540`) - ends the sequence with no dispatch**, into `ScanState::Escape`, a new
  escape sequence starting from scratch. **`CAN`/`SUB` (`0x18`/`0x1A`, `:541`) - end the sequence
  with no dispatch**, into `ScanState::Ground`, discarded. **Bytes `0x80`-`0x9F` - end the
  sequence with no dispatch**, by the same three-way partition task 08's own module doc already
  states in full (`:542-564`): 26 values (`0x80`-`0x8F`, `0x91`-`0x97`, `0x99`, `0x9A`, `0x9C`)
  land in `ScanState::Ground`; 6 values (`0x90`, `0x98`, `0x9B`, `0x9D`, `0x9E`, `0x9F`) land in a
  different live state instead (a fresh CSI, a DCS, or an SOS/PM/APC/OSC string).
- **Ordinary C0 controls (`0x00`-`0x17`, `0x1C`-`0x1F`), `DEL` (`0x7F`), and `0xA0`-`0xFF` -
  neither end nor abort the sequence, and never touch `self.fact`.** The catch-all `_ => {}` at
  `:608`, reached by every byte the match above it does not name - an ordinary C0 control or
  `DEL` by the comment directly above it (`:604-607`, "no effect, the sequence continues exactly
  as it was"), and `0xA0`-`0xFF` by `transition_csi`'s own doc on group 3 (`:559-564`, "falls
  through to the ordinary per-phase match below... and is correctly a no-op").

The skip below scans only `0x20`-`0x3F`, not this last group too, even though those bytes are
also harmless mid-CSI: a byte in `0x20`-`0x3F` is a single range check the real per-byte machine
already treats uniformly (every one of them takes some branch in `:574-609` and returns to
`ScanState::Csi(csi)` at `:612`, never `self.fact`), while folding in C0/`DEL`/`0xA0`-`0xFF` too
would need a second check with no payoff - a control byte or a byte above `0x9F` stuffed into the
middle of a parameter list is not a shape real output produces, so the skip simply declines to
special-case it and falls back to the unchanged per-byte path instead, exactly as it falls back
on any other byte outside `0x20`-`0x3F` (part 3, below).

### 3. The lazy skip

**The arming rule, stated as a single predicate, not a list of causes:** the lookahead runs
whenever `observe`'s loop reaches `ScanState::Csi(csi)` with `csi == CsiState::default()` (every
field at its `Default` value) and bytes remain in the buffer. This is true immediately after
`observe_byte` consumes the `[` right after an `ESC` (the ordinary case), but the predicate - not
that cause - is the rule, so it is also true, for the identical reason, in two other cases that
reach the same state: this `observe` call's first byte is `[`, with `ScanState::Escape` carried
in from the previous call; and `transition_csi`'s own `0x9B` arm (`:555`, `ScanState::Csi(CsiState
::default())`, restarting a fresh CSI mid-scan). It is momentarily true, and then immediately
false again, when an Entry-phase byte that matches no arm of the inner match (`:574-609`) falls
to the catch-all at `:608` and returns `ScanState::Csi(csi)` with `csi` still at its default - the
lookahead would still be correct to run there too (part 1's own proof does not depend on how the
scan arrived at a default `CsiState`, only on what it is), but the loop in part 3's own
implementation runs once per call site that produces this state, so it need not special-case this
momentary return separately from the ordinary one - both are instances of the same predicate.
Once bytes remain and the predicate holds, the watcher looks ahead instead of starting the
per-byte machine:

1. From the next byte onward, in a tight loop that does nothing but compare each byte against
   `0x20..=0x3F` (part 2, above), advance past every byte inside that range, stopping at the
   first byte outside it or at the end of the buffer.
2. If a byte outside the range was found and it is a final (`is_final_byte`, `:626-627`) for
   which `final_byte_may_dispatch` (part 1, above) is `false`: the remainder of the sequence -
   every byte the loop scanned, plus that final itself - is consumed in this one step. The
   watcher returns to `ScanState::Ground`. `self.fact` is untouched (the sequence cannot have
   changed it, part 1's own proof), and every other field of the `CsiState` built so far -
   `marker`, `intermediate_count`, `params_idx`, `param_acc`, `saw_param_12`, `saw_colon_
   separator`, all of it - is discarded along with it, since none of it was ever consulted.
3. In every other case - the byte outside the range is a final `final_byte_may_dispatch` returns
   `true` for, or is any other byte at all (`ESC`, `CAN`/`SUB`, a C0 control, `DEL`, or a byte
   `0x80`-`0xFF`), or the buffer ended before any byte left the range - this step consumes
   nothing. Control falls through to the existing per-byte machine, unmodified, starting from the
   first byte after `ESC [` (the byte the lookahead's own loop started comparing from) exactly as
   it already runs today. The outcome is, by definition, what it is today: this task changes no
   branch of `transition_csi` or `CsiState::resolve` themselves, only what decides whether they
   run at all for a given sequence.

   This also covers the buffer-ends-mid-scan case without a separate rule: nothing has been
   consumed yet, so the per-byte machine simply runs over however many bytes this call actually
   has, carrying its own state into the next call exactly as it already does - the lookahead
   never partially commits.

**The case of a sequence that began in an earlier call, already mid-scan:** when `observe`'s loop
reaches a `ScanState::Csi(csi)` where `csi` is not `CsiState::default()` - a marker, a digit, an
intermediate, or more than zero finalised parameters already recorded from a previous call's
bytes - the lookahead does not run at all; only the per-byte machine does, exactly as today.
"Just recognised `ESC [`" is a state, not a buffer position: it is true exactly once per CSI
sequence, right after `[`, and false for every byte after that for the remainder of that
sequence, however many `observe` calls it spans.

**Two-byte escapes (`ESC` followed by a byte that is not `[`):** no lookahead is built for these,
and it is not needed. `transition_escape` (`:470-494`) is an exhaustive, one-byte match: `b'['`
(`:472`, starts a CSI), `b'c'` (`:473-479`, RIS - has an effect), `b']'`/`b'P'`/`b'X'`/`b'^'`/
`b'_'` (`:480-484`, start a string state), `0x1B` (`:488`, restart the escape wait), and `_ =>
ScanState::Ground` (`:492`, every other byte - including `ESC 7` (DECSC), `ESC M` (reverse
index), and the first byte of charset selection such as `ESC (` - with no effect on `self.fact`).
Every one of these, including the catch-all, is already resolved in the single `observe_byte`
call that consumes the byte right after `ESC` - there is nothing left for a lookahead to shortcut
in a single byte. Charset selection's own second byte (`ESC ( B`, for example) is not tracked by
this watcher at all: `(` already falls to the catch-all and returns to `ScanState::Ground` before
`B` is ever seen, so `B` is then read as an ordinary, already-free `ScanState::Ground` byte,
unrelated to the `(` before it - no state carries the two together, and inventing one to make a
two-byte lookahead possible is out of scope here. This is stated exactly from the code, not
assumed: every byte reaches ground in one step already, so "leave per byte" is not a fallback,
it is already how it works, and already as cheap as a lookahead could make it.

### 4. Proof of equivalence - required

Extend task 08's own equivalence test (the byte-at-a-time reference against the fast-path scan,
`observe_byte_by_byte_reference`), rather than building a second one, to cover this skip:

- Every CSI final byte `0x40`-`0x7E` (all 63 values), each with: zero parameters, one parameter,
  and several parameters; with and without the private marker; with and without one or two
  intermediates.
- Each of those sequences placed at every offset relative to the eight-byte word boundary task
  08's own `find_byte` search already proves offsets matter for, and split at every byte position
  across separate `observe` calls - including a split right after `[` (so the lookahead's own
  "just recognised `ESC [`" case is exercised split across calls, part 3 above), and a split
  mid-lookahead (so the carried-forward, non-default `CsiState` case is exercised too).
- Each kind of interrupting byte inside the body, at every position: `ESC`, `CAN`, `SUB`, an
  ordinary C0 control, `DEL`, and one byte from each of the three `0x80`-`0x9F` groups plus one
  from `0xA0`-`0xFF` - each checked both before and after the point where the lookahead would
  otherwise have reached a final byte, so a sequence that would have been skippable except for an
  interrupting byte is proven to fall back correctly, not merely to happen to agree by luck.

All of it generated from a small, deterministic generator seeded from a fixed value - no `rand`
dependency, the same standing limit tasks 02, 07 and 08 all hold to - so the run is reproducible.

**Negative controls, required, each run, shown to fail, and reverted before committing, posted
on the pull request:**

- Treat one acted-on final (for example `b'q'`) as skippable - remove it from `final_byte_may_
  dispatch`'s own `matches!` - and confirm the equivalence test now fails on at least one stream
  that uses it.
- Disable the skip entirely (fall back to the per-byte machine unconditionally, as `observe`
  already does for every state other than `ScanState::Ground` today) and confirm the step-count
  test below now fails.

### 5. The measurement - proving the skip is taken, with no clock

The same standing task 08 already holds to (`.claude/rules/kernel.md`: "An operation that needs
the outside world - spawning a program, reading the clock - takes a trait or a callback the
server supplies; the kernel never calls the real thing itself"). This task extends task 08's own
`#[cfg(test)]`-only `bytes_stepped` counter - already present on `CursorBlinkRequest` - rather
than adding a second one: every byte this skip consumes without calling `observe_byte` is simply
never counted, exactly as task 08's own ground-state search already does not count the bytes it
skips.

Exact counts, worked by hand here so the test's own expectation is checked, not merely asserted:

- `b"\x1b[31mX\x1b[32mY\x1b[0mZ"` (three colour-change sequences, each ending `m`, interleaved
  with one printable byte each): `bytes_stepped == 6`. Each sequence costs exactly 2 - the `ESC`
  and the `[`, both already stepped by the time the lookahead runs (part 3's own "just recognised
  `ESC [`" is itself after those two steps) - and the lookahead consumes `31m`/`32m`/`0m` (3 bytes
  each) in one step apiece, for `0` further steps per sequence. The printable bytes and any plain
  text around the sequences cost `0`, as they already do today (`ScanState::Ground`'s own search,
  task 08).
- `b"\x1b[1;1Habc\x1b[2;1Hdef"` (a cursor-addressing redraw: two cursor-position sequences, each
  ending `H`, interleaved with three printable bytes each): `bytes_stepped == 4`. `H` is `0x48`,
  not `b'h'` (`0x68`) - outside `{q, h, l, p}` - so each sequence costs exactly 2, the same as the
  colour example above, and `abc`/`def` cost `0`.
- `b"\x1b[2 q"` (DECSCUSR steady - an acted-on sequence): `bytes_stepped == 5`, the sequence's
  own full length. The lookahead's loop scans `2`, ` ` (both in `0x20`-`0x3F`) and stops at `q`
  (outside the range); `q` is a final `final_byte_may_dispatch` returns `true` for, so nothing is
  consumed by the skip and the per-byte machine steps `2`, ` `, `q` in the ordinary way, on top of
  the `ESC` and `[` already stepped - unchanged from what `observe_byte_by_byte_reference` would
  also report for this input, since every byte is stepped either way.

Tests assert these three exact counts, plus the general shape task 08's own measurement already
established extended to escape-heavy streams:

- A stream of only sequences ending in a final `final_byte_may_dispatch` returns `false` for (any
  value in `0x40`-`0x7E` other than `q`/`h`/`l`/`p`) steps exactly 2 per sequence when fed whole,
  regardless of how many parameters or intermediates each one carries.
- A stream of only the four sequences the watcher acts on steps exactly as many bytes as the
  stream's own length - unchanged from before this task, confirmed by comparing against task 08's
  own pre-existing counts for the same inputs - and this total does not change when the stream is
  fed split at arbitrary boundaries across separate `observe` calls: every byte is stepped either
  way.
- For a stream of only skippable sequences fed split, the bound the "Amended 2026-12-21" section
  below states: never less than the whole-buffer count for that stream, never more than the
  whole-buffer count plus the bytes of every sequence a split falls inside (the byte after
  `ESC [` to that sequence's own final byte inclusive), and equal to the whole-buffer count on
  every split that falls on a sequence boundary (including right after `[`).
  `b"\x1b[31m"` split after the `3` is a required exact assertion: `bytes_stepped == 5` (the
  whole-buffer count of `2`, plus `31m`'s own 3 bytes). A test over every split position of a
  small multi-sequence stream (at least the three-colour-sequence example above) is required,
  asserting the bound at each position and the boundary-split equality.

The wall-clock judgement of whether this closes PR 198's own finding stays exactly where task
02's own throughput test already puts it, once task 02 resumes with this task's own skip wired
in - not repeated here, and not attempted here by having the kernel read its own clock.

## Amended 2026-12-21: the invariant under a split is the outcome, not the work

The builder of this task stopped, correctly, on a contradiction between part 5 and "Done when" as
originally written: both required the test-only step count to be "unchanged" when "either stream"
- the stream of sequences the watcher acts on, and the stream of skippable sequences - is fed
split at arbitrary boundaries. That is true for the first: every byte is stepped either way,
split or not. It is false for the second, and necessarily so given two rules this same task
already states: the look-ahead never partially commits (part 3, "the buffer ended before any byte
left the range... nothing has been consumed yet"), and a sequence that began in an earlier call
never takes the skip (part 3, "the case of a sequence that began in an earlier call, already
mid-scan"). A split that lands inside a skippable sequence's scanned range forces that call's own
remainder, and every later call carrying that same sequence, onto the unmodified per-byte machine
- costing more than the whole-buffer case, not the same.

The builder's own hand-traced example, checked here against `CsiState::resolve`
(`cursor_blink_request.rs:249-258`), `transition_csi` (`:538-613`) and `is_final_byte`
(`:626-627`) on `origin/main`: `b"\x1b[31m"` fed whole steps 2 (`ESC` and `[`); the lookahead then
scans `3` and `1` (both `0x20`-`0x3F`), stops at `m` (`0x6D`, outside that range and a final byte
`final_byte_may_dispatch` returns `false` for), and consumes `31m` in that one step, for 2 in all.
Split after the `3` (`b"\x1b[3"` then `b"1m"`): the first call steps `ESC` and `[` (state becomes
`Csi(CsiState::default())`), the lookahead scans `3` and finds the buffer ends inside the range -
exactly "the buffer ended before any byte left the range" (part 3) - so it consumes nothing and
falls through to the per-byte machine for the rest of this call's own bytes, stepping `3`; the
second call's carried state is a `CsiState` with a digit already accumulated (`param_acc == 3`,
`phase == CsiPhase::Param`), not `CsiState::default()`, so the lookahead does not run at all (part
3, "the case of a sequence that began in an earlier call") and the per-byte machine steps `1` and
`m`: 5 in all. The recorded fact (`Unrecognised`, since `m` is not `q`/`h`/`l`/`p`) and the final
state (`ScanState::Ground`) are identical in both - only the work differs.

What must be invariant under any split is therefore the outcome, not the work:

1. **The recorded fact and the watcher's state after any stream are identical however the stream
   is split.** This is the equivalence test part 4 already requires, and it is the correctness
   claim this task makes; nothing about it changes.
2. **The step count is exact for a stream fed whole.** The three hand-worked counts in part 5
   stand unchanged: `6` for the three-colour-sequence example, `4` for the cursor-addressing
   example, `5` for the DECSCUSR-steady example (none of these three is split).
3. **For a stream of skippable sequences fed split, the step count is bounded, not equal:** never
   less than the whole-buffer count for that stream, and never more than the whole-buffer count
   plus, for every sequence a split falls inside, the bytes from the byte after `ESC [` to that
   sequence's own final byte inclusive (its scanned body plus its final). A split that falls
   between sequences, or inside plain text, adds nothing - including a split placed exactly after
   `[`, before any byte of the body is seen: a `CsiState::default()` carried unchanged into the
   next call is still exactly the state the lookahead's own arming rule asks for, so the lookahead
   runs there too, and nothing is added. `b"\x1b[31m"` split after the `3`, worked above, is a
   required exact assertion: `bytes_stepped == 5` (the whole-buffer count of `2`, plus `31m`'s own
   3 bytes - the body from the byte after `ESC [` to the final inclusive). A test is required over
   every split position of a small multi-sequence stream (at least the three-colour-sequence
   example from part 5), asserting the bound at each position and asserting the count equals the
   whole-buffer count exactly whenever the split falls on a sequence boundary, including right
   after `[`.
4. **For a stream of sequences the watcher acts on, the step count is unchanged by any split** -
   as part 5 already states and as this amendment does not change: every byte is stepped either
   way, so there is nothing for a split to add.
5. **Why the bound is acceptable:** a split falls inside at most one sequence per write call - a
   single call's buffer has one end, and the state carried across that boundary is either still
   default (nothing added) or mid-sequence for exactly the one sequence the call boundary cut
   (part 3's "began in an earlier call" case). So the extra stepping any split can cause is
   bounded by one sequence's own length, once per call, however many calls a stream spans - it
   cannot bring back the per-byte cost on a whole redraw that this task exists to remove (the
   throughput regressions PR 198's review measured, "Why this is cut" above), because a redraw's
   own escape sequences are far shorter than a write call's own buffer and a call boundary cuts at
   most one of them.

The builder found this contradiction and reported it rather than building around it or guessing
which rule should give way. Parts 1 to 3 of this task - what the watcher acts on, which bytes
continue a CSI body, and the lookahead itself - are unaffected by this amendment: only the
measurement's own stated invariant (part 5) and "Done when" change, to match. This task's build
continues on draft pull request 208.

## Standing limits

- Run project commands only through `just`; never run Zig by hand, and never edit anything
  under `third_party/`.
- No `unsafe`; no new workspace dependency, including no `rand` crate for the equivalence test's
  random splits and offsets - write a small deterministic generator instead.
- No clock, anywhere in this task's own code or tests: the kernel never reads one itself
  (`.claude/rules/kernel.md`), and this task adds no exception to that - not a scoped
  `#[expect(clippy::disallowed_methods, ...)]`, and no change to `crates/kernel/clippy.toml`.
  Part 5's own measurement is a deterministic byte count, never a timing.
- Never paste raw environment output or raw failing test output into a commit, pull request or
  comment.
- The branch and the task document come only from `asdlc` (`asdlc task start the-cursor-
  animates-by-default/09-skipping-sequences-that-cannot-matter`, never a branch or file made by
  hand); frontmatter is never hand-edited.
- Every skill this task's own work touches is followed in full, with the orchestrator standing
  in for the requester wherever a skill would otherwise ask the requester something - in
  particular the `testing` skill before writing or changing any test, and before this task is
  called done.
- This task delivers no requirement (confirm with `asdlc requirement list`, not assumed).
- The tree is never edited while `just check` is running.
- Anything found beyond this task's own text, or beyond `the-cursor-animates-by-default`'s plan
  and spec, stops work and is reported rather than built around - the task document or the spec
  is amended first, by its own pull request.
- The pull request's push is verified before this task is called done (e.g. `gh pr view <n> -R
  bruk-io/steg --json headRefOid,changedFiles`).

## Done when

- `final_byte_may_dispatch` exists beside `CsiState::resolve`, naming exactly `q`, `h`, `l`, `p`,
  with a comment pointing at `resolve`'s own four arms (`:250`, `:253`, `:254`, `:255-257`) as
  what it must stay in step with.
- The lazy skip exists on `ScanState::Csi(CsiState::default())` with bytes remaining: it scans
  `0x20`-`0x3F` only, consumes the whole sequence in one step when the first byte outside that
  range is a final `final_byte_may_dispatch` returns `false` for, and otherwise consumes nothing
  and falls through to the unmodified per-byte machine - including when the buffer ends
  mid-scan, and including a `ScanState::Csi` carried in from a previous call with non-default
  fields, which never triggers the skip.
- Two-byte escapes (`ESC` followed by a byte that is not `[`) are stated, from `transition_
  escape`'s own exhaustive match (`:470-494`), to already resolve in one step with no further
  byte to shortcut - no lookahead built for them, and the task's own text says why.
- The equivalence test exists and passes: every CSI final byte `0x40`-`0x7E`, with zero, one and
  several parameters, with and without the private marker and intermediates, at every offset
  relative to the eight-byte word, split at every position (including right after `[` and
  mid-lookahead), and with each kind of interrupting byte at every position. Both negative
  controls (an acted-on final marked skippable; the skip disabled) were run, shown to fail, and
  reverted - posted on the pull request.
- Task 01's and task 08's own existing direct tests on `cursor_blink_request.rs` still pass
  unmodified.
- The step-count test exists and passes with the three hand-worked exact counts above
  (`bytes_stepped == 6` for the three-colour-sequence example; `== 4` for the cursor-addressing
  example; `== 5` for the DECSCUSR-steady example, each fed whole), plus the general shape:
  exactly 2 per skippable sequence fed whole; unchanged, full-length stepping for the four
  acted-on sequences under any split; and, for a stream of only skippable sequences fed split, the
  bound the "Amended 2026-12-21" section states - never less than the whole-buffer count, never
  more than the whole-buffer count plus the bytes of every sequence a split falls inside, and
  equal to the whole-buffer count on every split that falls on a sequence boundary (including
  right after `[`) - with the required exact assertion `bytes_stepped == 5` for `b"\x1b[31m"`
  split after the `3`, and a test over every split position of a small multi-sequence stream. No
  clock is read anywhere in this task's own code or tests, and `crates/kernel/clippy.toml` is
  unchanged.
- `just test -p steg-kernel` passes (or whatever `just show-affected` selects for the real diff).
  `just check` passes on this task's own branch, built on top of task 08.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, and both are
  posted on the pull request, along with the pull request's own verified push.
