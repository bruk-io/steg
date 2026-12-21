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
     (`.claude/rules/rust.md`: "illegal states should not be representable"). This state also
     carries whether a colon separator has been seen anywhere among the parameters of the CSI
     sequence currently in progress, and, while scanning a CSI's entry/parameter/intermediate
     bytes, resolves a raw byte `0x80`-`0xFF` to one of the three outcomes "Amended
     2026-12-20" below requires, not a single uniform one.

   `pub(crate) fn observe(&mut self, bytes: &[u8])`, implementing exactly the four recognised
   sequences, the five skipped string states, the conservative fallback, and the `?12l`/`?12h`
   departure spec.md's Design section ("The program's own choice, decided") states in full -
   read that section before writing a byte of this, it is not repeated here, **except for its
   "Parameter splitting, decided once" passage (`spec.md:372`), which "Amended 2026-12-20"
   below supersedes for this watcher's behaviour**: DECSCUSR
   (`CSI Ps SP q`); mode 12 (`CSI ? Pm h`/`l`, scanning every parameter in the list, wherever
   mode 12 falls in it - see "Amended 2026-12-20" below for the colon case, which does not land
   on the same outcome either way); RIS (`ESC c`); DECSTR (`CSI ! p`).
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
   asserting `NoRequest`; plus every test "Amended 2026-12-20" below adds.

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
- Every test "Amended 2026-12-20" below adds exists and passes, each with its own negative
  control run, shown to fail, and reverted, posted on the pull request: a colon-separated
  mode-12 sequence following an explicit steady request leaves `Steady` unchanged, for both
  set and reset (`CSI 2 q` then `CSI ?12:25h` leaves `Steady`; `CSI 2 q` then `CSI ?12:25l`
  leaves `Steady`); a colon in a cursor-style sequence (`CSI 2:3 SP q`) dispatches nothing; a
  semicolon control showing the same bytes with `;` in place of `:` still dispatch; and a test
  on each side of every boundary in the `0x80`-`0xFF` partition mid-CSI (`0x7F`/`0x80`,
  `0x8F`/`0x90`, `0x90`/`0x91`, `0x97`/`0x98`, `0x98`/`0x99`, `0x9A`/`0x9B`, `0x9B`/`0x9C`,
  `0x9C`/`0x9D`, `0x9F`/`0xA0`), plus one input landing in each of the six redirected bytes'
  own successor state (`0x90`, `0x98`, `0x9B`, `0x9D`, `0x9E`, `0x9F`).
- `just test -p steg-sdk -p steg-kernel` passes. `just check` passes on this task's own
  branch.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, and both are
  posted on the pull request, along with the pull request's own verified push.

## Amended 2026-12-20

This amendment follows pull request 182's second review
(https://github.com/bruk-io/steg/pull/182#issuecomment-7897438195), which found that this
task's reading of spec.md's Design section, and the colon-splitting rule in particular, were
wrong in one case the task's own text did not anticipate. The owner's rule - a change to what a
task must build goes into its own `task.md` by its own pull request before the builder acts on
it - makes this that pull request. The orchestrator stands in for the owner in deciding what it
records, below.

### 1. The spec's "Parameter splitting, decided once" passage is wrong for mode 12

spec.md's Design section (`spec.md:372`, "Parameter splitting, decided once, used for both
DECSCUSR and mode 12") states that a DECSCUSR or mode-12 sequence sent with a colon in place of
a semicolon "lands on the same ... outcome either way." Checked directly against the vendored
engine and found false for mode 12:

- `third_party/ghostty/src/terminal/stream.zig:1528-1536`, `csiDispatchFinal`: `if (c != 'm' and
  p.params_sep.count() > 0) { ...; return; }` - refuses the entire CSI dispatch whenever any
  colon separator was used anywhere in the sequence and the final byte is not `m`. The
  identical check exists a second time, in `third_party/ghostty/src/terminal/Parser.zig:392-397`
  (the `csi_dispatch` branch of `Parser.next`), so both paths this engine exposes agree.
  `Parser.zig`'s own test `"csi: colon for non-m final"` (`:795-806`) feeds `ESC [38:2h` and
  asserts no action of any kind is produced - confirming a refused dispatch is not merely "no
  effect," it is "no call happens at all."
- Mode 12's own finals, `h`/`l`, are never `m`, so this refusal applies to it in full. DECSCUSR
  (`q`) and DECSTR (`p`) are likewise never `m`, but a colon cannot occur in either's own
  parameter list in the first place without the same refusal firing first - see below.
- This is a *different* mechanism from the one `csi_ignore` provides for a colon as the very
  first byte after CSI entry, before any parameter has started
  (`third_party/ghostty/src/terminal/parse_table.zig:338`, `csi_entry`'s own `0x3A =>
  csi_ignore` row; `:303`, `csi_ignore`'s own final-byte row dispatches with action `.none` -
  no call at all, not even the refusal check above). Once at least one parameter has started,
  `csi_param`'s own row for `0x3A` (`:277`) stays in `csi_param` with action `.param` - the
  module's own doc comment (`:1-9`, "`csi_param` accepts the colon character... since the SGR
  command accepts colon as a valid parameter value") - so the sequence is scanned to the end
  and refused at dispatch time instead. Both mechanisms end the same way for every input that
  matters here - no dispatch, the fact as it was - which is why the watcher can track "a colon
  was seen anywhere in this CSI's parameters" as one fact and refuse the whole dispatch
  uniformly on it, without needing to reproduce which of the two paths the engine took.
- Practical effect, confirmed against the engine's own behaviour above: `CSI 2 q` (explicit
  steady), followed by `CSI ?12:25h`, dispatches nothing in the engine - the prior `Steady`
  fact survives. The watcher as this task's text currently describes it ("both `;` and `:` as
  separators") sets `Blinking` instead, silently overwriting the program's own explicit steady
  request - exactly the guarantee R5 (`the-cursor-animates-by-default.R5`, "A program's
  explicit request for a steady cursor... is honoured", confirmed with `asdlc requirement show
  the-cursor-animates-by-default.R5`) exists to protect.
- The passage's reasoning does hold for DECSCUSR and DECSTR on its own terms: both already
  reject more than one total parameter for unrelated reasons, so a colon - which can only
  appear between two parameter slots - can never occur in either's own accepted form at all;
  the question only has a live answer for mode 12, which scans an arbitrary-length parameter
  list.
- No numbered requirement changes - R5 is what this correction serves, named above. `asdlc`
  gives no way to amend an accepted spec's own design text (`asdlc spec --help` lists only
  `new`; there is no edit or amend verb for a spec, checked directly). spec.md's "Parameter
  splitting, decided once" passage is accordingly a design note with a false premise for mode
  12; this section supersedes it for this watcher's behaviour, and the next spec document that
  touches this area should carry the correction into spec.md itself.

**What the task must build, corrected:** the watcher remembers whether a colon separated any
parameters of the CSI sequence currently in progress. On the final byte of each of the three
CSI-based finals this watcher acts on - DECSCUSR (`q`), mode 12 (`h`/`l`), DECSTR (`p`) - a
sequence that used a colon dispatches nothing and leaves the recorded fact exactly as it was;
a semicolon-only sequence with the same bytes still dispatches as before. RIS (`ESC c`) is
unaffected: it is parsed as an escape sequence with no parameter list at all, so no colon can
occur in it. Tests, each with its own negative control: the reviewer's own input, for both
mode 12's set and reset forms (`CSI 2 q` then `CSI ?12:25h` leaves `Steady`; `CSI 2 q` then
`CSI ?12:25l` leaves `Steady`); a colon in a cursor-style sequence (`CSI 2:3 SP q`) dispatching
nothing; and a semicolon control over the same bytes, showing it still dispatches.

### 2. The `0x80`-`0xFF` mid-CSI fix built in round two is over-broad, in both directions

Round one's own nit 2 named a stray `0x85` mid-CSI (one byte inside `0x80`-`0x8F`) resolving
the wrong way (https://github.com/bruk-io/steg/pull/182#issuecomment-7896487551). The fix built
in round two applied `0x80..=0xFF => return ScanState::Ground` to the whole range
(https://github.com/bruk-io/steg/pull/182#issuecomment-7896948226), and round two's review
found this over-broad (https://github.com/bruk-io/steg/pull/182#issuecomment-7897438195).
Confirmed first that a raw byte reaches this table at all while mid-CSI, rather than going
through UTF-8 decoding: `stream.zig`'s own `nextUntracked` (`:1286-1293`) only calls the
UTF-8-decoding path, `nextUtf8`, when the parser is in `ground`; every other state, `csi_entry`/
`csi_param`/`csi_intermediate` among them, goes to `nextNonUtf8` (`:1369-1436`) instead, whose
own `csi_param` fast path (`:1396-1434`) explicitly falls through to the general state machine
(`else => break :csi_param`, `:1433`, reaching `Parser.next` at `:1458`) for any byte it does
not list by name - which is every byte `0x80`-`0xFF`, confirming round one's own description of
this as "the raw-byte path used once inside a CSI, bypassing UTF-8 decoding."

Checked directly against `third_party/ghostty/src/terminal/parse_table.zig`: its "anywhere"
block (`:56-86`) is generated once per state via `inline for (stateInfo.@"enum".field_values)`
(`:58`), so it applies uniformly to every state including all four CSI states (`csi_entry`,
`csi_param`, `csi_intermediate`, `csi_ignore`); none of those four blocks (`:268-347`,
`:291-304`) defines its own override for any part of `0x80`-`0xFF`, unlike `dcs_ignore` (`:215`),
`dcs_passthrough` (`:265`) and `osc_string` (`:358`), which explicitly do. Mid any CSI state,
the table resolves a byte in `0x80`-`0xFF` to one of three outcomes, not one:

- **`0x80`-`0x8F`, `0x91`-`0x97`, `0x99`, `0x9A`, `0x9C` (26 values, `:64-68`)** end the
  in-progress CSI without it ever reaching dispatch, resolving to `ground`. (Most of these
  carry the `.execute` action: since the byte is `> 0x7F`, the engine's own `execute` function
  - `stream.zig`'s own comment, "this is strictly equivalent to `ESC` plus `c - 0x40`" -
  re-dispatches it as that two-byte escape instead; subtracting `0x40` from every byte in this
  group lands on final bytes `0x40`-`0x4F`, `0x51`-`0x57`, `0x59`, `0x5A` - none of which is
  `q`, `h`, `l`, `c` or `p`, so this re-dispatch never produces any of this watcher's four
  recognised sequences. `0x9C` carries `.none` instead and dispatches nothing at all.) Either
  way, none of this watcher's four facts can change from a byte in this group - the fact must
  be left exactly as it was, and the watcher's own partial state returns to "no partial
  sequence in progress."
- **`0x90`, `0x98`, `0x9B`, `0x9D`, `0x9E`, `0x9F` (6 values, `:74-85`)** also end the
  in-progress CSI without dispatch, but land in a different live state instead of `ground`:
  `0x9B` restarts a fresh CSI (`csi_entry`); `0x90` starts a DCS; `0x9D` starts an OSC string;
  `0x98`/`0x9E`/`0x9F` start an SOS/PM/APC string. The fact is left unchanged here too, but the
  watcher's own partial state must become "restarting a CSI" or the matching one of its five
  existing string-skip states, not "no partial sequence" - a byte immediately afterwards (for
  example, more OSC payload after `0x9D`) is consumed by that state, not rescanned as if ground
  had been reached.
- **`0xA0`-`0xFF` (96 of 128 values)** has no row in the "anywhere" block and no row in any of
  the four CSI-state blocks, so it falls to the table's own generated default - "stay in the
  same state, take no action" (`:366-372`, `final[i][j] = result[i][j] orelse
  transition(@fromBackingInt(j), .none)`). The in-progress CSI is not ended; scanning continues
  straight through the byte exactly as the real engine does.

The code built in round two collapses all three outcomes to the first (abort to no-partial-
state): correct for the 26 values in the first group, wrong by ending a CSI that the engine
does not end for the 96 values in the third group (confirmed already by round two's own
scratch test, `\x1b[2\xa0 q` dispatching DECSCUSR steady in the engine while this code
resolves `NoRequest`), and wrong in a second way for the 6 values in the second group - the
engine does end that CSI, but the watcher's own successor state matters for what comes right
after the byte, which "abort to no-partial-state" does not represent.

**What the task must build, corrected:** the watcher's handling of a raw byte `0x80`-`0xFF`
while scanning a CSI's entry, parameter or intermediate bytes mirrors the table exactly, as the
three-way partition above states it, not a single uniform outcome. Tests, each with its own
negative control: a test on each side of every boundary between the three groups mid-CSI,
including the boundary into the whole range (`0x7F`/`0x80` - `0x7F` is itself an `.ignore`,
stay-in-state byte in `csi_param`, `parse_table.zig:279`, distinct from what `0x80` does) and
the eight boundaries within it (`0x8F`/`0x90`, `0x90`/`0x91`, `0x97`/`0x98`, `0x98`/`0x99`,
`0x9A`/`0x9B`, `0x9B`/`0x9C`, `0x9C`/`0x9D`, `0x9F`/`0xA0`), confirming the fact is left
unchanged by any byte in the first two groups and that a complete, recognised sequence
afterwards still resolves correctly through the second group's own successor state (one input
landing in each of `0x90`, `0x98`, `0x9B`, `0x9D`, `0x9E`, `0x9F`), and that scanning is
unbroken through the third group (`0xA0`-`0xFF`).

### 3. The two changes made without an amendment, for the record

- **The 64-byte CSI buffer cap** (`MAX_CSI_BUFFER_LEN = 64`, abandoning an in-progress CSI past
  64 bytes) was added by the builder beyond this task's own text, which prescribed no buffer of
  any kind. Round one's review found it disagreed with the engine on input the engine fully
  defines and dispatches, and that it was a design decision built in without the task or spec
  amendment the task's own Standing limits call for
  (https://github.com/bruk-io/steg/pull/182#issuecomment-7896487551) - a departure that was not
  acceptable as built. It was withdrawn in round two, not amended in: the cap and the module it
  lived in were removed outright, replaced rather than corrected
  (https://github.com/bruk-io/steg/pull/182#issuecomment-7896948226).
- **The replacement of that buffer with fixed-size state** (`CsiState`/`CsiPhase`, tracking a
  marker, intermediates and running parameter facts in fixed fields instead of a `Vec<u8>`
  buffer) was decided by the orchestrator, standing in for the owner, as a fix within this
  task's own text - the task never asked for a buffer in the first place, so removing one and
  replacing it with allocation-free fixed-size state changes no requirement this task's text
  states, and needed no amendment of its own
  (https://github.com/bruk-io/steg/pull/182#issuecomment-7896948226, "Decision relayed by the
  orchestrator, standing in for the owner: remove the 64-byte CSI buffer cap entirely rather
  than amend it in - the task's own text never asked for a cap, so this is a fix within the
  task, not a scope change needing its own amendment").

### 4. A correction for the record, 2026-12-20, and where the third review's finding went

This section's own part 1, above, gave the colon-discrimination pair as `CSI 2:3 SP q` against
the same bytes with a semicolon in place of the colon. Pull request 182's third review
(https://github.com/bruk-io/steg/pull/182#issuecomment-7898396132) found that pair does not
actually discriminate the colon mechanism it was meant to test, for DECSCUSR specifically:
`stream.zig`'s own `'q'` arm (`:2402-2428`, confirmed read directly) refuses *any* input with two
or more parameters outright, regardless of which separator produced them -
`switch (input.params.len) { 0 => .default, 1 => switch (input.params[0]) {...}, else => { log
.warn(...); return; } }` - so `CSI 2;3 SP q` is refused by this pre-existing, unrelated
parameter-count check before the colon-refusal mechanism (`csiDispatchFinal`,
`stream.zig:1528-1536`) ever gets a chance to matter, and `CSI 2:3 SP q` is refused by both checks
at once, indistinguishably from the outside. The builder built the pair exactly as this section
asked (both true, both documented as such, per
https://github.com/bruk-io/steg/pull/182#issuecomment-7898087730) and, finding the asked-for pair
non-discriminating, added the pair that does: a single parameter with a trailing colon and
nothing after it (`CSI 2: SP q`, refused) against the same shape with a trailing semicolon
(`CSI 2; SP q`, dispatched) - `stream.zig`'s own `csiDispatchFinal` sets `params_sep` on a colon
regardless of whether anything follows it, so a trailing colon alone is enough to trigger the
refusal this section's own mechanism exists to prove, with no second parameter needed to also
trigger the unrelated count check. This section's own example above is kept as written, for the
pull request's own record of what was asked; a future reader building a similar test for DECSCUSR
or DECSTR should use the trailing-separator pair instead, not the two-or-more-parameters one.

The third review's own Important finding - a raw C1 byte such as `0x9B` arriving inside an SOS,
PM or APC string, or inside a DCS still in its own header, restarts a sequence in the engine and
not in the watcher - is not fixed here: it lies outside this task's text as amended above, which
scopes the high-byte partition to a CSI's own entry, parameter and intermediate bytes, not to any
of the five string-skip states. The orchestrator's decision on that review
(https://github.com/bruk-io/steg/pull/182#issuecomment-7898408946) routes it to task 02
("the-watcher-wired-into-the-write-path") instead, amended in its own pull request before it is
built, to require it as a named differential test against the real engine (the instrument the
decision names as the right one for this class of defect) alongside a randomised differential run
and the rule for any further disagreement that run finds.
