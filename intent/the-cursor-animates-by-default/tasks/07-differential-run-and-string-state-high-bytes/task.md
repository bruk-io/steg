---
kind: task
step: 1
delivers: []
depends: [02-the-watcher-wired-into-the-write-path]
size: 5
---
# Task: The randomised differential run, and the string-skip states' own high-byte fix

## Why this is sized 5

Split out of what was originally the second half of plan.md's Step 1
("02-the-watcher-wired-into-the-write-path"), by the orchestrator's own decision, 2026-12-20,
standing in for the owner - his own rule that a task doing two real things is split in two,
applied here to a task already cut, once pull request 182's third review showed the differential
proof needed more than a corpus of hand-written cases (the instrument the orchestrator's own
decision on that review names: "the next task's differential test... is the right instrument for
this class of defect"). Depends on task 02: needs the write-path wiring, the test-only accessor,
and the differential harness's own comparison rule (`Terminal::screen()`, spec.md's one-directional
rule applied with no exemption) to already exist - this task extends that harness, it does not
build a second one.

Four pieces of real, independent risk, not merely plumbing on top of task 02's own harness:

- **The fix is a real change to `cursor_blink_request.rs`'s own state machine**, not a mechanical
  one: `StringKind::Dcs` gains a header/body distinction (a new state the module does not have
  today), and `StringKind::Sos`/`Pm`/`Apc` each change how they treat a raw byte `0x80`-`0xFF` for
  their entire life. plan.md's own "Risks" section names the watcher as a whole "a second,
  hand-written parser against the vendored engine's own grammar... the riskiest step by a wide
  margin" - this task reopens exactly that parser, for a corner pull request 182's own review
  history already proved easy to get wrong twice over (round 1 found a stray high byte mid-CSI
  resolving the wrong way; the fix built in round 2 was itself over-broad, caught by round 2's own
  review; round 3 found the identical rule unapplied one state away). A third pass at the same
  mechanism, in a part of the module neither task 01 nor task 02 touched, carries that same
  history's own risk, not a lesser one.
- **The randomised run is new test infrastructure of its own kind**: a deterministic generator, a
  byte alphabet weighted toward this watcher's own grammar, feeding every stream whole and split at
  a random boundary, and the ignored-test-plus-its-own-`just`-recipe machinery for a larger run -
  real work with a real chance of a surprising result (finding a disagreement this task did not
  anticipate, the way each of pull request 182's three rounds found one the last round's own
  reading did not), not plumbing reused from task 02.
- **The fix-or-residual rule has to be exercised, not only stated**: whatever the randomised run
  finds, this task is where it is judged and written down, fixed or named, with its direction
  checked against the tolerable/intolerable split below.
- **A second throughput measurement**, compared against task 02's own four numbers.

`5`, not `3`: the state-machine change alone (a new header/body distinction, not a single match
arm) is close in kind to what made tasks 01 and 02 each a 5 of their own, even though it is
narrower in scope than either. Not `8`: this is one further corner of the proof plan.md's Step 1
already called "sized 8, at this plan's own ceiling" for the watcher, its wiring and its proof
*together* - task 01 and task 02 have already closed everything else that ceiling covered; this
task is what pull request 182's third review found left over, not a second instance of the whole
step's own risk.

## What to build

No behaviour change, no wire change - same as tasks 01 and 02, nothing here reads the watcher's
fact from anywhere `Cursor`/`read_cursor` can see (task 03's own job).

1. **The fix**: `cursor_blink_request.rs`'s five string-skip states (`transition_string`) all give
   a raw byte `0x80`-`0xFF` the same "payload, not scanned" treatment today. The real engine's own
   table, `third_party/ghostty/src/terminal/parse_table.zig`, does not treat the five alike, read
   directly, state by state:

   - **`osc_string`** (`:349-364`) overrides the full range on its own:
     `range(&result, 0x20, 0xFF, source, source, .osc_put)` covers `0x80`-`0xFF` as ordinary
     payload. The watcher's current treatment of `StringKind::Osc` already matches this exactly -
     no change.
   - **`dcs_passthrough`** (`:241-266`) and **`dcs_ignore`** (`:201-216`) each override the full
     range the same way, as payload (`dcs_passthrough`, `.put`) or as ignored payload
     (`dcs_ignore`, `.ignore`) - both states the engine only reaches *after* a DCS's own header has
     closed (a final byte `0x40`-`0x7E` from `dcs_entry`/`dcs_param`/`dcs_intermediate` reaches
     `dcs_passthrough`; a malformed header byte, `:`/`0x3C`-`0x3F` from `dcs_param`, or `0x30`-`0x3F`
     from `dcs_intermediate`, reaches `dcs_ignore` instead). The watcher's current, single `Dcs`
     state already matches this "swallow everything" treatment, but only correctly so *once the
     header has closed* - which the watcher does not currently distinguish from the header still
     being open.
   - **`dcs_entry`** (`:158-181`), **`dcs_intermediate`** (`:183-199`) and **`dcs_param`**
     (`:218-239`) - the DCS header's three states, reached from `ESC P` or the raw `0x90`, before a
     final byte closes it; `dcs_ignore` sits between the second and third of these in the file but
     is not part of the header, as above - override nothing for `0x80`-`0xFF`: none of the three
     calls `range`/`single` for any part of that range, confirmed by reading all three blocks in
     full. The "anywhere" rows (`:56-86`) therefore apply to the DCS header exactly as they apply to
     a CSI: the same three-way partition `transition_csi` already has (26 values abort to `ground`;
     6 values abort into a different live state, `0x9B` restarting a CSI among them; `0xA0`-`0xFF`
     is not matched at all and the scan continues through it unchanged). The watcher's current
     `StringKind::Dcs` does not distinguish "header still open" from "header closed, swallowing
     payload" at all, so a raw `0x9B` arriving while still in the header is swallowed as if it were
     ordinary DCS payload - wrong, confirmed by the named case below.
   - **`sos_pm_apc_string`** (`:111-120`) overrides nothing for `0x80`-`0xFF` either - its own block
     maps only `0x00`-`0x17`, `0x19`, `0x1C`-`0x1F`, `0x20`-`0x7F` to `.apc_put`, confirmed by
     reading it in full; there is no second, later state for SOS/PM/APC the way DCS has
     `dcs_passthrough` - this is the *only* state the engine ever holds for any of these three
     string types, for their entire life. The "anywhere" rows therefore apply to SOS, PM and APC
     alike, for as long as the string lasts, never overridden at any point.

   **What this task builds, corrected**: `transition_string`'s `StringKind::Sos`/`Pm`/`Apc` arms
   each apply the same three-way `0x80`-`0xFF` partition `transition_csi` already has, for the
   whole life of the string (no header/body split needed - there is only ever one state).
   `StringKind::Dcs` gains the header/body distinction: while the header is still open (no final
   byte `0x40`-`0x7E`, and no malformed header byte, seen yet since `ESC P`/the raw `0x90`), the
   same three-way partition applies, with its own group-2 redirect targets reached exactly as they
   are from a CSI (landing in a fresh CSI, or in the matching string-skip state) and its own group-1
   targets ending the DCS with no payload collected; once the header closes (by either route),
   `StringKind::Dcs` swallows `0x80`-`0xFF` as payload exactly as it already does today, unchanged.
   `StringKind::Osc` is unchanged.

   Tests: a DCS already past its own header (fed a final byte first) still swallows a raw `0x9B` as
   payload, unchanged from today's behaviour - the negative case confirming the header/body split
   actually matters and is not a no-op, alongside the named differential cases in item 2.

2. **The named differential cases, from pull request 182's third review**
   (https://github.com/bruk-io/steg/pull/182#issuecomment-7898396132): a raw `0x9B` inside an SOS,
   PM or APC string, and inside a DCS still in its own header (before its own final byte), each
   followed by a mode-12 set (`ESC X \x9b ?12h`; `ESC P \x9b ?12h`) - the real engine restarts a CSI
   at the raw byte and dispatches mode 12 set. Two forms of each, fed through `Terminal::write`
   (task 02's own differential harness, extended here, not rebuilt): one from a fresh watcher (a
   miss - `NoRequest` where the engine's `blinking` reads `true`) and one where an explicit steady
   request precedes it (`CSI 2 q` then `ESC X \x9b ?12h`; `CSI 2 q` then `ESC P \x9b ?12h` - the
   sharper shape the third review's own evidence used, since a miss alone understates it: the engine
   overwrites the explicit steady request with blinking, and a watcher that still swallows the raw
   byte as string payload keeps a stale `Steady` the engine itself superseded). All four pass once
   item 1's fix lands - these are not left as a tolerated gap by default, they are the task's own
   proof that the fix works.

3. **The randomised differential run.** A deterministic generator, seeded from a fixed constant (so
   a failure reproduces exactly), produces many thousands of byte streams. Each byte is drawn from a
   weighted alphabet rather than uniformly over `0`-`255`, so the run actually exercises this
   watcher's grammar instead of mostly producing printed text: `ESC` (`0x1B`), `[`, `?`, the ten
   digits, `;`, `:`, space, `q`, `h`, `l`, `p`, `!`, `c`, `CAN` (`0x18`), `SUB` (`0x1A`), `BEL`
   (`0x07`), `\` (the 7-bit ST's second byte), the four string introducers `X`/`]`/`^`/`_`
   (SOS/OSC/PM/APC) and `P` (DCS), and the raw bytes `0x80`-`0x9F` (the C1 range the "anywhere" rows
   and item 1's fix both turn on) plus a few bytes above `0x9F` (`0xA0`-`0xFF`, confirming group
   3's "no special case" by construction, not only by the named boundary tests task 01 already has).
   Each generated stream is fed to the engine and the watcher two ways: whole, in one
   `Terminal::write` call, and split at a random byte boundary across two calls - the same "resolves
   identically either way" property task 02's own item 3 already states, now checked over generated
   input rather than only the hand-written corpus.

   **Corrected, 2026-12-21** (see "Amended 2026-12-21" below): built to this paragraph's own text,
   this run never once exercises a constrained pair at either committed scale (pull request 219's
   review) - a vacuous check, not merely an insensitive one. It is kept exactly as built, in the
   tree, for the short time until `10-a-differential-run-that-can-fail` (depending on this task)
   replaces it: it is not evidence of anything, and nobody is to cite it, or its passing, as proof
   that item 1's fix works or that any defect would be caught - that is the one finding pull
   request 219's review actually established, and the reason this task's own "Done when" is
   corrected below rather than left to claim otherwise.

   **The assertion is task 02's own comparison rule, unchanged and with no exemption of either
   direction**: a `Blinking` fact whose `blinking` reads `false`, or a `Steady` fact whose `blinking`
   reads `true`, each fail the run outright - see task 02's own "Amended 2026-12-20" part 2 for why
   a blanket exemption for the second of those would make this run unable to prove its own fix.
   This rule is not loosened or tightened by this correction.

   Bounded in wall time so it stays inside `just test`/`just check`'s own tier: state the chosen
   count and its measured running time on the pull request, and keep it comfortably under a second
   or two, the same order of magnitude `kernel_write_throughput.rs`'s own measurements already run
   at. A larger count (orders of magnitude more streams, for occasional, deliberate use rather than
   every `just check`) goes behind a separate, `#[ignore]`d test with its own `just` recipe -
   `crates/server/tests/openpty_race.rs`'s own module doc and `justfile:155`'s
   `test-openpty-race-control` are this repository's own precedent for exactly this shape of thing
   (a test whose own thoroughness trades against every ordinary run's speed, kept as code and run on
   demand, its result recorded as a pull request comment rather than trusted to gate every run) -
   checked directly for an environment-variable knob instead (grepped every test and `src` file for
   `env::var` gating a test's own size or count; the only `STEG_*` variables found govern `just`'s
   own recipes and the tools in `tools/`, never a test's own iteration count), so none is invented
   here.

   Negative control: revert item 1's own fix (the DCS header/body split and the SOS/PM/APC change),
   confirm the run now fails - on the named cases in item 2 directly, and ideally on a generated
   stream too - then restore the fix before committing. Post the before/after on the pull request.
   This is the run's own proof that it can catch what it exists to catch, exactly the shape of
   control task 02's own differential test already has for its fallback.

   **Corrected, 2026-12-21.** Run against the committed run, this control passed unchanged with
   item 1's fix reverted, at both 3,000 and 150,000 streams (pull request 219's review) - caught
   only by the named tests in item 2, never by the run itself. This half of the control did not
   hold; the named-test half ("confirm... on the named cases in item 2 directly") did and still
   does. Making the run's own failure on this control, and on three further ones, a hard
   acceptance criterion is `10-a-differential-run-that-can-fail`'s own job (see "Amended
   2026-12-21" below), not this task's.

4. **The rule for a disagreement the run finds.** Any failure the randomised run reports (beyond the
   named cases in item 2, which this task's own fix already resolves) is examined: fixed in this
   task when the fix is inside the watcher's own state machine and small; otherwise named as a
   residual, in `cursor_blink_request.rs`'s own module documentation, with its direction, and
   acceptable only if that direction is tolerable - the watcher misses a blink request, or keeps a
   steady request the engine replaced with blinking. A residual in the other direction (the watcher
   records a change the engine never made, or loses an explicit steady request the engine still
   holds) is not acceptable and must be fixed before this task is called done, even if the fix turns
   out to be larger than this task anticipated - say so plainly on the pull request and report the
   size question to the orchestrator rather than naming an intolerable residual to avoid it.

   A residual, if one is named, is never a silent exemption inside the run's own assertion (item 3's
   own rule carries none, by design): it is a specific, named input or stream, excluded from the
   general run by name, with its own dedicated test that pins the known, accepted behaviour - so a
   future accidental fix, or a future regression past it, is still visible, the same way `?12l` is
   already excluded from task 02's own differential test by name, with its own direct test, rather
   than by a rule the general assertion carries silently.

5. **The second throughput measurement**, extending `kernel_write_throughput.rs` the same way task
   02's own item 6 did, with a before/after pairing on a pane below the scrollback cap and one
   at/over it - four more numbers, compared against task 02's own four, against doc-9's own R19's
   10% threshold applied to *this* task's own before/after pairing (this task's own "before" is
   task 02's own "after", not task 01's or `main`'s pre-watcher numbers) - stop and report rather
   than merging the cost in if either "after" number misses it. No scratch-edit negative control for
   this one, the same exemption task 02's own throughput test already took.

## Standing limits

- Run project commands only through `just`; never run Zig by hand, and never edit anything under
  `third_party/`.
- No `unsafe`; no new workspace dependency, including no `rand` crate for the randomised run's own
  generator - write a small deterministic generator instead.
- Never paste raw environment output or raw failing test output into a commit, pull request or
  comment.
- If the throughput budget is missed on either pane, stop and report on the pull request with the
  measured numbers, rather than improvising a fix or merging the regression in.
- The branch and the task document come only from `asdlc` (`asdlc task start the-cursor-animates-
  by-default/07-differential-run-and-string-state-high-bytes`, never a branch or file made by
  hand); frontmatter is never hand-edited.
- Every skill this task's own work touches is followed in full, with the orchestrator standing in
  for the requester wherever a skill would otherwise ask the requester something - in particular
  the `testing` skill before writing or changing any test, and before this task is called done.
- This task delivers no requirement (confirm with `asdlc requirement list`, not assumed).
- The tree is never edited while `just check` is running.
- Anything found beyond this task's own text, or beyond `the-cursor-animates-by-default`'s plan
  and spec, stops work and is reported rather than built around - the task document or the spec is
  amended first, by its own pull request.
- The pull request's push is verified before this task is called done (e.g. `gh pr view <n> -R
  bruk-io/steg --json headRefOid,changedFiles`).

## Done when

- `cursor_blink_request.rs`'s string-skip states give a raw byte `0x80`-`0xFF` the same treatment
  the engine's own table gives the matching state: `StringKind::Osc` unchanged; `StringKind::Dcs`
  distinguishes its own header (still open) from its own body (closed), applying the three-way
  partition only to the former; `StringKind::Sos`/`Pm`/`Apc` apply the three-way partition for
  their whole life.
- The named differential cases (the third review's own `0x9B`-inside-a-string and
  `0x9B`-inside-a-DCS-header forms, plain and preceded by an explicit steady request) pass through
  `Terminal::write`, via task 02's own harness.
- The randomised differential run exists, is seeded and deterministic, is weighted toward the
  alphabet named above, also feeds each stream split at a random byte boundary, asserts task 02's
  own comparison rule with no exemption of either direction, runs in bounded time inside the
  ordinary test tier, and has a larger count behind an `#[ignore]`d test with its own `just`
  recipe, following this repository's own existing precedent - met, as built, by pull request 219.
  **Corrected, 2026-12-21** (see "Amended 2026-12-21" below): this run, as built, was shown by
  pull request 219's own review to be vacuous at both committed scales - it is kept in the tree
  exactly as built, for the short time until `10-a-differential-run-that-can-fail` (depending on
  this task) replaces it, but it is not itself evidence of anything, and nobody is to cite it as
  proof that item 1's fix works or that any defect would be caught. The demonstration that a
  randomised run actually catches defects - a measured coverage floor, three starting-fact
  prefixes, per-chunk comparison, a written comparison table, and four controls that fail the run
  itself rather than only a named test - is no longer part of this task's own "Done when"; it is
  `10-a-differential-run-that-can-fail`'s own job.
- Any disagreement the randomised run found beyond the named cases was resolved per the rule in
  item 4: fixed in this task, or named as a residual in the module's own documentation with its
  direction and its own narrow exclusion and pinning test, never in the intolerable direction -
  met: pull request 219's own run found no disagreement beyond the named cases, at every scale
  tried. (The run's own power to have found one, had it existed, is exactly what "Amended
  2026-12-21" below corrects - this bullet is about what was found, not a claim that nothing could
  have been missed.)
- **Added, 2026-12-21**: the amendment below records the reviewer's own confirmation, on pull
  request 219, that task 02's "Amended 2026-12-20" part 2 states a false premise about the
  engine's own default - corrected there, with task 02's own document left unedited, per this
  repository's convention for a merged document's premise found wrong after merge (task 01's own
  precedent).
- The second throughput measurement exists, compared against task 02's own numbers, posted on the
  pull request against doc-9's R19, with the 10% threshold honoured, or a stop-and-report if it
  was missed.
- `just test -p steg-sdk -p steg-kernel -p steg-server` passes (or whatever `just show-affected`
  selects for the real diff). `just check` passes on this task's own branch, built on top of task
  02.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, and both are
  posted on the pull request, along with the pull request's own verified push.

## Amended 2026-12-20: builds on `08-the-watchers-own-fast-path`

`08-the-watchers-own-fast-path`, cut from task 02's own throughput stop-and-report (pull
request 198) and built and merged before task 02 resumes, gives `cursor_blink_request.rs`'s
`ScanState::Ground` - and, optionally, its string states - a fast path proved equivalent to
stepping one byte at a time, by that task's own equivalence-proof test against a byte-at-a-time
reference. This task's own item 1 changes exactly the string states that fast path may also
have touched (`StringKind::Dcs`'s own header/body split; `StringKind::Sos`/`Pm`/`Apc`'s own
three-way partition of `0x80`-`0xFF`) - a real change to the same bytes a string-state fast
path, if task 08 built one, would have been searching for. This task's own builder re-runs
task 08's own equivalence-proof test, unmodified in what it asserts, against this task's own
changes before calling this task done: a fast path proved equivalent against the string
states' *old* treatment of high bytes is not proved equivalent against their new one, and this
task does not get to assume it still is. If task 08 did not build a string-state fast path (its
own text leaves that optional, gated on measurement), this note does not apply, and this task's
own item 1 proceeds exactly as already written above, unaffected.

## Amended 2026-12-21: builds on `09-skipping-sequences-that-cannot-matter` too

This task now also builds on `09-skipping-sequences-that-cannot-matter` (cut from pull request
198's own review of task 02, a lazy lookahead fast path over `ScanState::Csi`, proved equivalent
to stepping one byte at a time over every CSI final byte the watcher could act on); this task's
own builder re-runs that task's own equivalence-proof test, unmodified in what it asserts,
against this task's own item 1 before calling this task done - the same obligation, and the
same reasoning, as the note above already states for `08-the-watchers-own-fast-path`'s own
ground-state and optional string-state fast paths.

## Amended 2026-12-21: the randomised run stays as built; proving it catches anything is `10-a-differential-run-that-can-fail`'s own job

Pull request 219's own review
(https://github.com/bruk-io/steg/pull/219#issuecomment-7920700530) found the randomised
differential run, as built to item 3 above, vacuous at both committed scales: drawing only
single bytes from its own weighted alphabet, it never once left the watcher's own fact away from
`NoRequest` - 0 of 3,000 and 0 of 150,000 streams, counted directly by the reviewer's own
instrumented copy of the generator, not estimated - so the comparison rule's own unconstrained
`NoRequest` cell (task 02's "Amended 2026-12-20" part 2, carried here with no exemption) was the
only cell the run ever actually reached. Reintroducing each of four real, previously-known
defects by a scratch edit (item 1's own fix fully reverted; pull request 182 round 2's
colon-dispatch bug; pull request 182 round 1's too-tight parameter cap; task 02's own
fallback-guesses-`Steady` bug) and reverting it afterwards, the reviewer found the run passes
unchanged every time - caught only by the named, hand-written tests in item 2, never by the run
itself. The fix is not in question: checked directly against the engine's own table by the
reviewer, and correct.

**The orchestrator's decision, standing in for the owner, 2026-12-21.** The string-state fix and
its four named differential tests (item 2 above) stand as built and reviewed correct, and with
this, this task's own "Done when" (below) is met by pull request 219 exactly as it stands -
corrected there to say so plainly. The randomised run (item 3 above) **stays in the tree exactly
as built, unchanged, for the short time until `10-a-differential-run-that-can-fail` (depending on
this task) replaces it** - it is not removed, because it is not wrong, only powerless as a proof
instrument; rewriting it is that task's own job, not a second attempt squeezed into this one.
**It is not evidence of anything, and nobody is to cite it, or its passing, as proof that the fix
works, that any defect would be caught, or that any input not named in item 2 has actually been
checked against the engine** - the one thing pull request 219's review actually established, and
the reason this correction exists. `10-a-differential-run-that-can-fail` carries the token
generator, the three starting-state prefixes, the per-chunk comparison, the measured coverage
floor, the written comparison table against the engine's own exposed fields (including the
orchestrator's own acceptance, standing in for the owner, that `Terminal::mode(Mode::
CURSOR_BLINKING)` reads the identical bit `render().cursor().blinking` already does - one oracle,
not two, confirmed at `third_party/ghostty/src/terminal/render.zig:1036`), and all four negative
controls run against the run itself rather than only against named tests - all of it, worked out
in full before this decision, built there rather than repeated or summarised here.

### A correction to task 02's own merged document, recorded here, not there

Confirmed directly from pull request 219's own comments
(https://github.com/bruk-io/steg/pull/219#issuecomment-7919737865), checked again against the
engine's source before repeating it here: task 02's "Amended 2026-12-20" part 2 refuses a
`(Steady, true)` exemption on the reasoning that the engine's own ordinary default is to animate
(`blinking == true`) "whenever nothing else has set the fact away from" it, calling that "the
common case, not a rare one." That premise is false, confirmed at
`third_party/ghostty/src/terminal/Terminal.zig:278`: `Cursor.default_blink: ?bool = false` is a
concrete `Some(false)`, not `None` (the only case `setCursorStyle`'s own `orelse true` would ever
apply to), and the kernel never calls `set_default_cursor_blink` anywhere in `terminal.rs`
(confirmed by reading). A fresh `Terminal`'s own `cursor.blinking` is `false`, not `true` -
task 02's own stated premise is wrong. Its conclusion still holds, for a firmer reason than the
one it states: re-running task 02's own fallback-revert control (`into_fact`'s `Unrecognised =>
None` scratch-edited to `Unrecognised => Some(Steady)`) against task 02's own corpus test fails on
exactly the one corpus entry that explicitly establishes `Blinking` first - every other entry,
where nothing ever moves the fact away from the start, passes, because `(Steady, false)` agrees
with a default-steady engine. A stray `(Steady, true)` pair is the *rare* case (it needs
`Blinking` established first), the opposite of what task 02's text says - but an exemption for it
would still let a watcher with item 1's own fix reverted pass both of this task's own named
"steady-overwritten" cases (item 2, above), exactly the shape of disagreement those two tests
exist to catch. task 02's own rule (no exemption for `(Steady, true)`) stands; its stated reason
for the rule does not, and is corrected here, by this task's own pull request, rather than by
editing task 02's own document - task 01's own precedent (recording a merged document's premise
as wrong without reopening it) already covers exactly this case; `.claude/rules` and this
repository's `CLAUDE.md` ("a document's claim about what... the code says is checked at its
source") are why this correction is written down at all rather than left to a comment nobody
re-reads.

### This task's own size, and the split actually taken

`size: 5` is unchanged - the frontmatter is never hand-edited by this amendment, the same
standing rule every earlier amendment to this task already honours. What justified it - the fix
(a real change to the watcher's own state machine) and the randomised run's own
corpus-and-random-split machinery, each "real work with a real chance of a surprising result" -
is exactly what pull request 219 built, and is exactly what this task is now held to: the fix,
proven by the named tests, which do prove it, the run's own general-purpose byte-level breadth
kept in place but understood as unproven. The further work of making the run itself able to prove
anything is sized and justified on its own terms, in `10-a-differential-run-that-can-fail`'s own
"Why this is sized 5" - cut as its own task, depending on this one, rather than reopening this
task's own frontmatter or redoing work pull request 219 already did correctly.
