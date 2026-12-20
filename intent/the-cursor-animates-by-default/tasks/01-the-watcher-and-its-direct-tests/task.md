---
kind: task
step: 1
delivers: []
size: 5
---
# Task: The kernel-side watcher struct, its four recognised sequences and the direct kernel test suite

## Why this is sized 5, and not split further

This is the first half of plan.md's Step 1 (itself sized 8, "at this plan's own ceiling"),
split exactly the way the plan suggests trying: "the watcher and its direct tests... with no
caller at all yet", leaving `main` green with no behaviour change. plan.md's own "Risks"
section names the reason this half is still a 5, not smaller: the watcher is "a second,
hand-written parser against the vendored engine's own grammar... the riskiest step by a wide
margin" - a future engine upgrade can drift from it unnoticed, and its own simplified grammar
check can diverge from the real engine's `csi_ignore` fallback on a malformed sequence this
task's own reading did not anticipate. The four recognised sequences, five skipped string
states, the conservative fallback and the `?12l`/`?12h` departure are each individually
simple, but the combination, and the test suite proving each in isolation and in combination,
is real work with a real chance of a subtle disagreement - not an unknown about *what* to
build (spec.md's Design section already states it in full), but about getting the grammar
exactly right. It is not split smaller than this because the struct, its scan and its own
direct tests are one indivisible unit of proof: splitting the tests from the code they prove
would mean landing an unproven watcher.

## What to build

Nothing here changes behaviour or the wire. Task 02 wires this module into `Terminal::write_
piece` and adds the differential and throughput tests that need that wiring to exist.

1. `crates/sdk/src/screen.rs` gains `BlinkRequest`, a new, plain enum declared beside
   `CursorShape` (`:120-129`), exactly as spec.md's Design section "The program's own choice,
   decided" states it, verbatim, including its doc comments:
   ```rust
   pub enum BlinkRequest {
       /// The program has made no request the watcher has seen; nothing
       /// overrides the engine's own default.
       NoRequest,
       /// The program's most recent request was for a blinking cursor.
       Blinking,
       /// The program's most recent request was for a steady cursor.
       Steady,
   }
   ```
   with the same derives `CursorShape` has (`Debug, Clone, Copy, PartialEq, Eq, Hash,
   Serialize, Deserialize`). `Cursor` (`:133-144`) is untouched - no field is added yet, that
   is task 03's own job; adding an unused `pub enum` to this crate changes nothing already
   serialised. Add `BlinkRequest` to `crates/sdk/src/lib.rs`'s own `pub use screen::{...}`
   list (`:51-54`), beside `Cursor`/`CursorShape` - without this, nothing outside `crates/sdk`
   can name `steg_sdk::BlinkRequest`, which task 02's kernel code needs. As a `pub` item
   reachable from the crate root, it needs no `#[expect(dead_code, ...)]` - rustc's dead-code
   check already exempts public API surface. Add a round-trip test beside `every_cursor_
   shape_round_trips` (`:719-735`): one per `BlinkRequest` variant, round-tripped on its own
   value (not embedded in `Cursor`, since nothing carries it on the wire yet) - `round_trips`
   (`:600`) already takes any `Serialize + Deserialize + PartialEq + Debug` value, so this is
   mechanical.

2. A new file, `crates/kernel/src/cursor_blink_request.rs`, declared `mod
   cursor_blink_request;` in `crates/kernel/src/lib.rs` - private, since only `Terminal` uses
   it (task 02). A struct holding:
   - the current fact, `steg_sdk::BlinkRequest` (the kernel already depends on `steg_sdk` for
     every other wire-facing shape it builds, `crates/kernel/CLAUDE.md`, so this invents no
     second type and needs no later conversion), starting at `NoRequest` - the same baseline
     the existing kernel test `changes_since_reports_a_cursor_only_delta_when_only_the_shape_
     changed` already establishes for the engine's own `blinking`;
   - whatever partial-sequence state a scan leaves mid-piece: inside a partial `CSI` or
     parameter list, a lone trailing `ESC`, or "inside one of the five string types" (OSC,
     DCS, SOS, PM, APC). Model this as a closed enum, not a loose set of booleans
     (`.claude/rules/rust.md`: "illegal states should not be representable").

   `pub(crate) fn observe(&mut self, bytes: &[u8])`, implementing exactly the four recognised
   sequences, the five skipped string states, the conservative fallback, and the `?12l`/`?12h`
   departure spec.md's Design section ("The program's own choice, decided") states in full -
   read that section before writing a byte of this, it is not repeated here: DECSCUSR
   (`CSI Ps SP q`); mode 12 (`CSI ? Pm h`/`l`, scanning every parameter in the list, both `;`
   and `:` as separators, wherever mode 12 falls in it); RIS (`ESC c`); DECSTR (`CSI ! p`).
   Also a reader of the current fact, e.g. `pub(crate) fn current(&self) -> steg_sdk::
   BlinkRequest`, for this task's own tests to call - `Terminal` is wired in task 02, not
   here.

   **`just check` runs `cargo clippy --workspace --all-targets --all-features -- -D
   warnings` (`justfile:175`), so a `pub(crate)` item called from nowhere but this module's
   own `#[cfg(test)]` block is dead code in the plain, non-test build and fails the lint as
   an error, not a warning.** Since this task's own module has no production caller yet (that
   is task 02's job), put `#![expect(dead_code, reason = "wired into Terminal::write_piece by
   the-cursor-animates-by-default/02-the-watcher-wired-into-the-write-path")]` at the top of
   `cursor_blink_request.rs`, per `.claude/rules/rust.md` ("silence a lint with
   `#[expect(..., reason = "...")]`, never `#[allow]`"). Task 02 removes this attribute once
   it adds the real caller - `allow_attributes_without_reason`/an `#[expect]` that never
   fires is itself a build error, so if task 02 forgets to remove it, the build catches that
   for you.

3. No change to `crates/kernel/src/terminal.rs` in this task. `Terminal` gains the watcher
   field and its two `observe` call sites in task 02. This task's own tests exercise
   `cursor_blink_request`'s struct directly, with no `Terminal` involved at all.

4. The direct kernel test suite, in `cursor_blink_request.rs`'s own `#[cfg(test)]` module,
   one named input at a time (spec.md's "Checked" section, first bullet; plan.md's Step 1):
   no bytes sent (baseline `NoRequest`); DECSCUSR 0 through 6, each with no params and with an
   explicit `0`; mode 12 set then reset, alone and combined with an unrelated mode
   (`?25;12h`/`?12;25h`); RIS; DECSTR; a reset to default after an explicit steady choice; a
   sequence split at every byte boundary (the `for (0..case.input.len + 1) |split|` idiom
   `third_party/ghostty/src/stream.zig`'s own tests use, and this crate's `find_byte` tests
   already follow - split the input, feed each half to a fresh watcher's `observe` as two
   separate calls, assert the same final fact as feeding it whole in one call); each
   recognised sequence appearing, unrecognised, inside each of the five string types and as
   ordinary printed text; `cnorm`'s own bytes (`\E[?12l\E[?25h`) get their own named test
   asserting `NoRequest`.

5. Negative control for the `cnorm` test: temporarily change the `?12l` arm to report
   `Steady` instead of `NoRequest`, confirm that test (and only that test) fails, then revert
   before committing. Post the before/after on the pull request.

## Standing limits

- Run project commands only through `just`; never run Zig by hand, and never edit anything
  under `third_party/`.
- No `unsafe` anywhere in this crate (`#![forbid(unsafe_code)]`, top of
  `crates/kernel/src/lib.rs`) and no I/O: `observe` and everything it calls is a pure function
  over bytes and the watcher's own state (`.claude/rules/kernel.md`).
- Add no new workspace dependency.
- Never paste raw environment output or raw failing test output into a commit, pull request
  or comment.
- `cursor_blink_request` stays a private `mod` of the kernel crate; nothing outside
  `crates/kernel` references it directly.
- The branch and the task document come only from `asdlc` (`asdlc task start
  the-cursor-animates-by-default/01-the-watcher-and-its-direct-tests`, never a branch or file
  made by hand); frontmatter is never hand-edited.
- Every skill this task's own work touches is followed in full, with the orchestrator
  standing in for the requester wherever a skill would otherwise ask the requester something
  - in particular the `testing` skill before writing or changing any test, and before this
  task is called done.
- Read `the-cursor-animates-by-default`'s requirement list first (`asdlc requirement show
  the-cursor-animates-by-default.R<n>` for each this task's `delivers` names) - this task
  delivers none, so there is no requirement text to read against, but confirm that with
  `asdlc requirement list` rather than assuming it.
- The tree is never edited while `just check` is running.
- Anything found beyond this task's own text, or beyond `the-cursor-animates-by-default`'s
  plan and spec, stops work and is reported rather than built around - the task document or
  the spec is amended first, by its own pull request.
- The pull request's push is verified before this task is called done (e.g. `gh pr view <n>
  -R bruk-io/steg --json headRefOid,changedFiles`).

## Done when

- `crates/sdk/src/screen.rs` has `BlinkRequest` (`NoRequest`/`Blinking`/`Steady`), with the
  same derives as `CursorShape`, re-exported from `crates/sdk/src/lib.rs`'s own `pub use
  screen::{...}` list, and a passing round-trip test for each variant.
- `crates/kernel/src/cursor_blink_request.rs` exists, holds the watcher's running state and
  `pub(crate) fn observe(&mut self, bytes: &[u8])`, is declared as a private `mod
  cursor_blink_request;` in `crates/kernel/src/lib.rs`, and is called from nowhere else in the
  crate yet - no behaviour change anywhere. Its own `#![expect(dead_code, reason = "...")]`
  names task 02 as the task that removes it.
- Every direct kernel test listed above exists and passes: no-input baseline; DECSCUSR 0
  through 6 with no params and with an explicit `0`; mode 12 alone and combined with an
  unrelated mode; RIS; DECSTR; a reset to default after an explicit steady choice; every
  byte-boundary split; each sequence unrecognised inside each of the five string types and as
  plain printed text; `cnorm`'s own bytes resolving to `NoRequest`.
- The `cnorm` test's own negative control (`?12l` changed to report `Steady`) was run, shown
  to fail, and reverted - posted on the pull request.
- `just test -p steg-sdk -p steg-kernel` passes. `just check` passes on this task's own
  branch.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, and both are
  posted on the pull request, along with the pull request's own verified push.
