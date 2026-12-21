---
kind: task
step: 1
delivers: []
depends: [01-the-watcher-and-its-direct-tests]
size: 5
---
# Task: The watcher's own fast path over its ground state, proved equivalent and measured alone

## Why this is split out, and depends on task 01 alone

Cut from `02-the-watcher-wired-into-the-write-path`'s own second "Amended 2026-12-20" part by
the orchestrator's own decision, 2026-12-20, standing in for the owner - his own standing rule
that a task doing two real things is split in two, the same rule that already split task 07 out
of what was once task 02's own scope. Task 02's own draft pull request 198 built everything its
text asked for and found its own throughput budget missed by roughly 2.1x-2.6x (doc-9's own R19,
quoted in task 02's text) with the watcher wired into every `vt_write` call site, by a flat
per-byte toll from the watcher's own byte-at-a-time scan - confirmed by task 02's own
same-commit diagnostic (`observe` call sites commented out at the final commit, every number
returns to its pre-watcher range). This task builds the fix; task 02, once this task is `done`,
resumes with it already in place.

**Built first, and depending on task 01 alone, so `main` never carries the slower write path at
all**: this task changes `crates/kernel/src/cursor_blink_request.rs` - task 01's own module,
merged as pull request 182 - which still has no production caller on `main` (task 02's own
wiring, which gives it one, has not merged). Everything this task builds is provable from
`cursor_blink_request.rs`'s own direct tests, the same way task 01's own tests already are,
with no `Terminal`, no write path, and no behaviour change anywhere reachable from production
code. Depends on task 01 for the module and its `ScanState`/`transition_ground`/
`transition_string` this task's own fast path reads and extends; does not depend on task 02,
and task 02 is amended (its own, separate pull request) to wait on this task instead of
building the fast path itself.

**Sized 5**, the same tier as tasks 01, 02 and 07 - the other genuinely independent risks this
plan's Step 1 named when it set that step's own ceiling at 8 ("Sized 8, at this plan's own
ceiling," `plan.md:67`) - not a 3 and not an 8:

- The fast path itself is a real change to a hand-written parser's hot path, not a mechanical
  one: it must prove, not assume, that skipping bytes in `ScanState::Ground` (and, if built,
  the string states) never skips past a byte that would have changed the fact - the same shape
  of risk plan.md's own "Risks" section names for the watcher as a whole ("a second,
  hand-written parser against the vendored engine's own grammar... the riskiest step by a wide
  margin"), reopened here for the first time since task 01 built the module.
- The equivalence-proof test is new test infrastructure of its own kind, not reused from
  task 01 or task 02: a `#[cfg(test)]`-only byte-at-a-time reference, a deterministic generator
  covering escape sequences at every offset relative to the eight-byte word boundary and split
  across calls at every position, and a negative control that must be shown to fail before it
  is trusted - real work with a real chance of a surprising result, the same reason task 02's
  own differential test and task 07's own randomised run were each sized 5 rather than folded
  into plumbing.
- The measurement this task owes (part 6, below) has to prove the fast path is actually taken
  without breaking the kernel's own rule that it never reads a clock itself
  (`.claude/rules/kernel.md`) - a deterministic byte-stepped/byte-skipped counter, exact under
  test, in place of timing, is a real design decision of its own, not a mechanical one.

Not an 8: this is one bounded piece of the step's own original ceiling - the search, its proof,
and its own measurement - not the wiring, the differential test against the real engine, or the
write-path throughput test, which stay task 02's own job and are already built there.

## What to build

No behaviour change, no wire change, nothing reachable from production code: same standing as
tasks 01 and 02 before it. Everything below lives in and beside
`crates/kernel/src/cursor_blink_request.rs`, proved by that module's own `#[cfg(test)]` tests,
with no `Terminal` and no write path anywhere in this task's own proof.

1. **The fast path.** While `CursorBlinkRequest`'s own scan is in `ScanState::Ground`, it does
   not call `observe_byte` once per byte. It searches the remainder of the piece for the next
   `ESC` (`0x1B`) - part 2, below, is why that is the only byte that matters - using the same
   eight-bytes-at-a-time search `Terminal::find_byte` already has
   (`crates/kernel/src/terminal.rs:593-628`, the SWAR "haszero" trick cited there), skipping
   everything before it in one step. Only from `ESC` until the state machine leaves
   `ScanState::Escape` and whatever it leads to, and back to `ScanState::Ground` again, does the
   scan step one byte at a time, exactly as it already does today.

   `find_byte` is currently a private associated function on `Terminal`'s own `impl` block in
   `terminal.rs`; `cursor_blink_request.rs` is a different module with no access to it as
   written, and writing a second copy is not the answer (one eight-bytes-at-a-time byte search
   in this crate, not two). This task extracts it out of `terminal.rs` into a new, small
   sibling module - `crates/kernel/src/byte_scan.rs`, `pub(crate) fn find_byte(haystack: &[u8],
   needle: u8) -> Option<usize>` - moved, not duplicated, with `terminal.rs`'s own
   `might_leave_the_alternate_screen` updated to call it from there. Neither module depends on
   the other: both depend on the new leaf module, so there is no dependency cycle, and
   `terminal.rs`'s own behaviour and its own existing tests
   (`find_byte_agrees_with_a_plain_scan_at_every_boundary_that_matters`, `:1957`, moves with it)
   are unchanged by the move. This is the one change this task makes outside
   `cursor_blink_request.rs` itself, and it gives the module no caller it does not already
   have - `write_piece` and the rest of `terminal.rs`'s own production code are untouched.

   Draft pull request 198 (task 02) also edits `terminal.rs`, independently of this move - its
   own wiring of `observe` into `write_piece` and `feed_settling_an_owed_anchor_if_the_
   alternate_screen_is_left`. Task 02 does not merge `find_byte`'s own move; it meets it only
   once task 02 merges `origin/main` after this task lands, at which point task 02's own branch
   picks up `byte_scan.rs` and `might_leave_the_alternate_screen`'s own call site through the
   ordinary merge, with nothing further for this task to do about it.

2. **Which bytes can leave ground - established from the code, not assumed.**
   `CursorBlinkRequest::transition_ground` (`cursor_blink_request.rs:390-396`) is the whole
   answer on the watcher's own side:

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
   either: every byte other than `ESC` is a no-op by construction, not by omission. So, inside
   the watcher: `ESC` certainly leaves ground. `CAN` (`0x18`) and `SUB` (`0x1A`) do not, since
   `transition_ground` only branches on `0x1B`. Every other C0 control (`0x00`-`0x17`,
   `0x1C`-`0x1F`) does not, for the same reason. Every raw byte `0x80`-`0xFF` does not, for the
   same reason.

   That the watcher's ground state ignores all of those is correct against the real engine too,
   found by reading `stream.zig`, not assumed. `parse_table.zig`'s "anywhere" block (`:56-86`)
   does list transitions out of *every* state, ground included, for `CAN`/`SUB` (`:62-63`, to
   ground with `.execute` - a no-op from ground, already there) and for
   `0x9B`/`0x90`/`0x9D`/`0x98`/`0x9E`/`0x9F` (`:74-85`, to
   `csi_entry`/`dcs_entry`/`osc_string`/`sos_pm_apc_string` - these would leave ground if the
   table ran literally). But `stream.zig`'s own ground-state fast path (`:832-866`) never
   consults that table while grounded: it hands the bytes to
   `simd.vt.utf8DecodeUntilControlSeq`, decodes them as UTF-8, executes C0 controls
   (`:853-855`), and explicitly discards any C1 control a decoded codepoint resolves to
   (`:856-863`, `logUnsupportedOnce("ignoring UTF-8-decoded C1 controls, first: 0x{x}", ...)`)
   rather than dispatching it. `parse_table.zig`'s own comment on this, beside its
   DCS-passthrough block, states the same thing plainly: "Ghostty doesn't honor 8-bit C1
   controls in the ground state either (they go through UTF-8 decoding)"
   (`parse_table.zig:261-262`). A raw single byte in `0x80`-`0xFF` is not a valid lone UTF-8
   lead byte either, so it cannot even decode to one of those ignored C1 codepoints on its
   own - it is simply not a form the real engine's ground state reacts to, which is exactly what
   `transition_ground` already assumes.

   So: only `ESC` matters, and the search in part 1 is for one byte - exactly as
   `might_leave_the_alternate_screen`'s own search is for one byte (`?`) rather than several.

3. **The string states - named, not required.**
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

   Also no `&mut self`: nothing inside a string can change `self.fact` either, so a fast path
   here would only ever skip ahead to the next `ESC` (`0x1B`), `CAN` (`0x18`) or `SUB`
   (`0x1A`) - always - plus `BEL` (`0x07`), only while `kind == StringKind::Osc`. This is **not
   required by this task**: build it only if part 5's own measurement shows string-heavy input
   matters to the budget; if it does not, leave string payload per byte and say so on the pull
   request, rather than building it unmeasured. Either way: `07-differential-run-and-string-
   state-high-bytes` changes the string states' own treatment of high bytes, so a fast path
   built here, over these bytes, must be re-proved once that task lands (that task's own text
   gains a line saying so).

4. **Sharing the scan with `might_leave_the_alternate_screen`.** Not this task's concern: that
   scan runs inside `Terminal::write_piece`, which this task does not touch (part 1's own move
   of `find_byte` is the only change outside `cursor_blink_request.rs`, and it does not call
   either scan). Task 02's own text already finds, reading `write_piece` as pull request 198
   built it, that the two scans never run over the same whole buffer in the same call - left
   there, not repeated here.

5. **Proof of equivalence - required.** A test, inside `cursor_blink_request.rs`'s own
   `#[cfg(test)]` module, proving the fast path and a byte-at-a-time reference always land on
   the same fact. The reference is a second, `#[cfg(test)]`-only implementation that calls
   `observe_byte` once per byte with no fast path at all - never reachable from production
   code, the same way task 16's own byte-at-a-time reference for prune accounting is kept only
   as what the real mechanism is checked against
   (`intent/a-terminal-to-use-every-day/tasks/16-exact-prune-accounting/task.md`).

   The test feeds the same byte streams through both:

   - whole buffers, and the same buffers split at random boundaries;
   - long runs of plain text, UTF-8 text, and high bytes (`0x80`-`0xFF`, outside any escape
     sequence);
   - escape sequences placed at every offset relative to the eight-byte word boundary
     `find_byte` scans in (so the needle falls at the start, middle, and end of a word, and
     spanning two words) - the same shape of boundary
     `find_byte_agrees_with_a_plain_scan_at_every_boundary_that_matters` already proves for the
     alternate-screen scan, cited here as the precedent for why these offsets are required
     cases, not padding;
   - the same sequences split across separate `observe` calls at every position, including
     inside the escape introducer itself, so the fast path's own carried state (where in the
     buffer the next search should resume) is proven to resolve identically whether fed in one
     call or many.

   All of it is generated from a small, deterministic generator seeded from a fixed value - no
   `rand` dependency, the same standing limit task 02's own text holds to for its differential
   test's random splits - so the run is reproducible, not merely "ran clean once."

   Negative control, required: break the fast path's own resume position by exactly one byte
   (for example, resume the per-byte step one byte early or late after a skip) and confirm the
   equivalence test now fails on at least one stream, then revert before committing. Posted on
   the pull request.

6. **The measurement - proving the fast path is taken, with no clock.** The kernel's own rule
   is exactly this: "An operation that needs the outside world - spawning a program, reading
   the clock - takes a trait or a callback the server supplies; the kernel never calls the real
   thing itself" (`.claude/rules/kernel.md`). A scoped clippy exception on one test function
   would still be the kernel crate reading a clock for the first time, in passing, inside a
   task whose own job is the search, not a decision about the kernel's own rules - so this task
   does not carve that exception. It proves the fast path runs, and the per-byte path does not,
   without timing anything.

   Under `#[cfg(test)]`, `CursorBlinkRequest` (or its `ScanState`) gains a counter of how many
   bytes `observe` stepped through `observe_byte`'s own per-byte state machine, as opposed to
   how many the search in part 1 skipped in one step. The counter exists only in test
   builds - the same `#[cfg(test)]` boundary the equivalence test's own byte-at-a-time
   reference (part 5, above) already sits behind - and costs nothing in production: this is how
   "the fast path is taken" is proved, in place of timing it.

   Tests assert exact counts, not approximate ones:

   - zero, for a buffer of plain text and of UTF-8 text with no `ESC` anywhere in it - the
     whole buffer is skipped by the search in one step, never stepped byte by byte at all;
   - exactly the bytes of the sequences - from each `ESC` to the state machine's return to
     `ScanState::Ground` - for escape-heavy output, with the plain text around each sequence
     contributing nothing to the count;
   - the same totals, unchanged, when the identical buffer is fed split at arbitrary
     boundaries across separate `observe` calls.

   Negative control, required: disable the search (fall back to stepping one byte at a time
   unconditionally, as `observe` did before this task) and confirm the plain-text buffer's own
   count now equals the buffer's own length, then revert before committing. Posted on the pull
   request.

   The wall-clock judgement of whether this actually brings the write path inside doc-9 R19's
   own budget stays exactly where the repository's existing pattern already puts it: task 02's
   own throughput test over `Terminal::write`, timed from `crates/server`, outside the kernel
   crate entirely, once task 02 resumes with this task's own fast path already wired in - not
   repeated here, and not attempted here by having the kernel read its own clock.

## Standing limits

- Run project commands only through `just`; never run Zig by hand, and never edit anything
  under `third_party/`.
- No `unsafe`; no new workspace dependency, including no `rand` crate for the equivalence
  test's random splits and offsets - write a small deterministic generator instead.
- No clock, anywhere in this task's own code or tests: the kernel never reads one itself
  (`.claude/rules/kernel.md`), and this task adds no exception to that - not a scoped
  `#[expect(clippy::disallowed_methods, ...)]`, and no change to `crates/kernel/clippy.toml`.
  Part 6's own measurement is a deterministic byte count, never a timing.
- Never paste raw environment output or raw failing test output into a commit, pull request or
  comment.
- The branch and the task document come only from `asdlc` (`asdlc task start the-cursor-
  animates-by-default/08-the-watchers-own-fast-path`, never a branch or file made by hand);
  frontmatter is never hand-edited.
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

- `find_byte` lives in a new, shared module (`crates/kernel/src/byte_scan.rs` or wherever the
  builder places it, named on the pull request) that both `terminal.rs` and
  `cursor_blink_request.rs` call - moved, not duplicated - with `terminal.rs`'s own existing
  tests and behaviour unchanged by the move.
- The fast path exists in `CursorBlinkRequest`'s own `ScanState::Ground`, searching for `ESC`
  alone (part 2 above is why that is the only byte that matters), using the shared `find_byte`.
- If a string-state fast path was built (optional, part 3 above): it is named on the pull
  request together with the measurement that justified building it, and a note that `07-
  differential-run-and-string-state-high-bytes` must re-prove it against that task's own change
  to the string states' high-byte treatment.
- The equivalence-proof test exists and passes, against a deterministic, seeded corpus of whole
  buffers and random splits covering plain text, UTF-8 text, high bytes and escape sequences at
  every word-boundary offset and every split-call position, with the fast path and the
  byte-at-a-time reference agreeing on the recorded fact after every stream; its negative
  control (the fast path's own resume position broken by one byte) was run, shown to fail, and
  reverted - posted on the pull request.
- Task 01's own existing direct tests on `cursor_blink_request.rs` still pass unmodified - this
  task changes the module's internals, never the facts its existing named-input tests assert.
- The `#[cfg(test)]`-only step-count counter (part 6) exists and its tests pass with exact
  counts: zero for a plain-text/UTF-8 buffer with no `ESC`; exactly the escape sequences' own
  bytes for escape-heavy input; unchanged totals when the same buffer is split at arbitrary
  boundaries across calls. Its negative control (the search disabled) was run, shown to make
  the plain-text count equal the buffer's own length, and reverted - posted on the pull
  request. No clock is read anywhere in this task's own code or tests, and
  `crates/kernel/clippy.toml` is unchanged.
- `just test -p steg-kernel` passes (or whatever `just show-affected` selects for the real
  diff). `just check` passes on this task's own branch, built on top of task 01.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, and both are
  posted on the pull request, along with the pull request's own verified push.
