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

   **Corrected by "Amended 2026-12-21: the randomised run rebuilt to stop being vacuous" below.**
   Built to this paragraph's own text, the run never once exercises a constrained pair at either
   committed scale (pull request 219's review). The weighted, per-byte alphabet above stays - it is
   the run's own general-purpose, unanticipated-shape half, and nothing about it was wrong on its
   own terms - but it is no longer the whole of item 3. The amendment below adds a token generator
   (whole recognised and malformed sequences, not only single bytes), three starting-state prefixes,
   per-chunk comparison, and a measured coverage floor the test itself asserts, so this item cannot
   silently become vacuous again.

   **The assertion is task 02's own comparison rule, unchanged and with no exemption of either
   direction**: a `Blinking` fact whose `blinking` reads `false`, or a `Steady` fact whose `blinking`
   reads `true`, each fail the run outright - see task 02's own "Amended 2026-12-20" part 2 for why
   a blanket exemption for the second of those would make this run unable to prove its own fix (the
   same reasoning holds here as there: an exemption would make a reverted item-1 fix pass this run
   unchanged, exactly where its own negative control, below, needs it to fail). The amendment below
   does not loosen or tighten this rule - see its own item 5 for the full table of what it can and
   cannot see.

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

   **Corrected by the amendment below.** Run against the committed run, this control passed
   unchanged with item 1's fix reverted, at both 3,000 and 150,000 streams (pull request 219's
   review) - caught only by the named tests in item 2, never by the run itself. "Ideally on a
   generated stream too" is no longer hedged: the amendment below makes the run's own failure,
   on this control and on three further ones named there, a hard acceptance criterion of this
   task, not an optional bonus.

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
  recipe, following this repository's own existing precedent. Its own negative control (item 1's
  fix reverted) was run, shown to fail, and reverted - posted on the pull request.
  **Corrected, 2026-12-21** (the amendment below has the reason in full): every clause above was
  met exactly as written by pull request 219, including the negative control's own words - and
  the run still never evaluated a constrained pair at either committed scale, so meeting this
  bullet's literal text did not mean what it was meant to mean. This bullet now also requires
  everything the amendment below adds: the token generator (including pull request 182's own
  named malformed and boundary shapes), the three starting-state prefixes, per-chunk comparison,
  the measured coverage floor asserted by the test itself, and all four negative controls (not
  only item 1's fix) each shown to fail the run itself, posted on the pull request, then reverted
  - any one of the four that still cannot be made to fail the run, even after all of this, is
  named plainly as such, with why, rather than claimed.
- Any disagreement the randomised run found beyond the named cases was resolved per the rule in
  item 4: fixed in this task, or named as a residual in the module's own documentation with its
  direction and its own narrow exclusion and pinning test, never in the intolerable direction.
  This rule is unchanged and governs the rebuilt run exactly as it governed the one first built.
- **Added, 2026-12-21**: the strongest comparison the engine's existing wrapper allows (the table
  in the amendment below, item 5) was used, with no stronger oracle invented and the one checked
  for (`Terminal.Cursor.is_default` on the engine side) confirmed, by reading, not exposed through
  the C API at all - named as a ceiling, not worked around.
- **Added, 2026-12-21**: the amendment below records the reviewer's own confirmation, on pull
  request 219, that task 02's "Amended 2026-12-20" part 2 states a false premise about the
  engine's own default - corrected there, with task 02's own document left unedited, per this
  repository's convention for a merged document's premise found wrong after merge (task 01's own
  precedent).
- **Added, 2026-12-21**: the amendment below states plainly whether this task's own size of 5
  still holds, after the vacuousness finding, and the orchestrator's recommendation on splitting
  it - without touching this task's own frontmatter.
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

## Amended 2026-12-21: the randomised run rebuilt to stop being vacuous

Follows pull request 219's own review
(https://github.com/bruk-io/steg/pull/219#issuecomment-7920700530) of this task's own fix and
randomised run, built and pushed to that pull request, and the builder's own comments on it
(https://github.com/bruk-io/steg/pull/219#issuecomment-7919469041 through
.../issuecomment-7919737865). The review's own Important finding, confirmed directly against the
committed code (`crates/kernel/src/terminal.rs`'s own `weighted_alphabet`/`random_stream`/
`randomised_differential_run`): the run, at both committed scales (3,000 streams of 24 bytes;
150,000 streams of 32 bytes, `#[ignore]`d), never once leaves the watcher's own fact away from
`NoRequest` - 0 of 3,000 and 0 of 150,000, counted by the reviewer's own instrumented copy of the
generator, not estimated. Because the comparison rule leaves `NoRequest` entirely unconstrained,
by its own design (task 02's "Amended 2026-12-20" part 2, carried here with no exemption, item 3
above), the run never once evaluates a constrained pair at either scale - a vacuous check, not
merely an insensitive one. Reintroducing each of four real, previously-known defects by a scratch
edit (item 1's own fix fully reverted; pull request 182 round 2's colon-dispatch bug; pull
request 182 round 1's too-tight parameter cap; task 02's own fallback-guesses-`Steady` bug) and
reverting it afterwards, the reviewer found the run passes unchanged every time - caught only by
hand-written, named tests, never by the run itself. The fix is not in question (checked directly
against the engine's own table by the reviewer, and correct); what this amendment corrects is the
run's own power to prove that, or anything else, by itself - exactly the question the
orchestrator's decision on pull request 182's third review rested on when it named the
differential run "the right instrument for this class of defect"
(https://github.com/bruk-io/steg/pull/182#issuecomment-7898408946).

**The orchestrator's decision, standing in for the owner.** The string-state fix and its four
named differential tests (item 2, above) stand as built and reviewed correct - nothing about them
is reopened by this amendment. The randomised run (item 3, above) is rebuilt to this amendment's
own requirements, items 1-6 below, before this task is called done; the demonstration that the
rebuilt run actually catches what it exists to catch (item 6) is itself part of "done", not a
separate, optional nicety - the same status this task's own text already gives the fix's own
named tests.

### 1. The generator's own alphabet: whole tokens, cited by name, not only single bytes

`weighted_alphabet()`'s own per-byte draws stay, unchanged - they are the run's own
general-purpose, unanticipated-shape half, and the reviewer's own 0-of-3,000/0-of-150,000 count is
a property of drawing only single bytes from a roughly 84-byte alphabet, not of those bytes being
the wrong ones. Added alongside them, emitted as whole units interleaved with the existing
single-byte draws (at least as often as any one single byte is drawn, so a stream actually
assembles a dispatching or near-miss sequence often enough to matter, not only by chance over many
independent single-byte draws):

a. **Every sequence this watcher's own four CSI finals (`q`/`h`/`l`/`p`) can dispatch.** Each
   DECSCUSR style value, `\x1b[0 q` through `\x1b[6 q`, and one past the last recognised value,
   `\x1b[7 q` (`Unrecognised`); mode 12 set and reset alone, `\x1b[?12h`/`\x1b[?12l`; mode 12 set
   and reset combined with an unrelated mode, both orders, `\x1b[?25;12h`/`\x1b[?25;12l` and
   `\x1b[?12;25h`/`\x1b[?12;25l`; `\x1bc` (RIS); `\x1b[!p` (DECSTR).

b. **Complete sequences this watcher does not act on**, so the generator also exercises "nothing
   should happen here" often, not only "something should": `\x1b[5;10H` (cursor addressing),
   `\x1b[31m` (SGR colour), `\x1b[2K` (erase), and `\x1b[12h`/`\x1b[12l` (the bare, ANSI-mode SRM -
   `modes.zig`'s own distinct mode 12, never this watcher's DEC-private one, as task 01's own
   reading already confirmed).

c. **The malformed and boundary shapes pull request 182's own three reviews found, named from
   those reviews, not invented fresh here:**
   - Round 1 (https://github.com/bruk-io/steg/pull/182#issuecomment-7896487551 and its own
     "Addressed the review" comment, .../issuecomment-7896948226): a 23-parameter mode-12-set
     sequence (`CSI ?` followed by 23 parameters shaped `999;`, then `12h`); a single parameter
     padded with a hundred leading zeros (`CSI ?` + 100 zeros + `12h`); the exact 24-parameter
     boundary (dispatches) and the 25-parameter boundary one past it (does not); a parameter value
     that saturates (20 nines) rather than wrapping; a stray raw byte `0x85` mid-CSI (round 1's
     own nit 2, already fixed within task 01's own `0x80-0x8F` ground-abort rule).
   - Round 2 (https://github.com/bruk-io/steg/pull/182#issuecomment-7897438195): a colon
     separator in a mode-12 sequence, set and reset forms (`CSI ?12:25h`, `CSI ?12:25l`), both
     alone and preceded by an explicit steady request (`CSI 2 q` then `CSI ?12:25h`) - the shape
     the real engine refuses outright and this watcher must not clobber a prior `Steady` on; a raw
     byte `0xA0` mid-CSI (round 2's own nit - the over-broad fix round 1 produced, corrected in
     round 3 - the engine continues parsing straight through it and must never abort here); the
     trailing-colon DECSCUSR pair that actually discriminates the colon mechanism (`CSI 2: SP q`,
     refused; `CSI 2; SP q`, dispatched) and the pair that does not, kept as a token anyway since
     the generator should not only draw the shapes that discriminate (`CSI 2:3 SP q`/
     `CSI 2;3 SP q`, both refused for DECSCUSR's own, unrelated single-parameter rule).
   - Round 3 (https://github.com/bruk-io/steg/pull/182#issuecomment-7898396132 and its own
     "Addressed the second review" comment, .../issuecomment-7898087730): the raw `0x9B` cases
     this task's own item 2 already carries as named, exact tests (SOS, DCS header, plain and
     after an explicit steady) - included here too, as tokens, so the run can also reach them
     spliced into a longer, randomised context the named tests never try; the full six-byte
     "group 2" redirect set (`0x90`, `0x98`, `0x9B`, `0x9D`, `0x9E`, `0x9F`), each landing in a
     different live state rather than aborting to ground; the full 26-value "group 1" abort set
     (`0x80-0x8F`, `0x91-0x97`, `0x99`, `0x9A`, `0x9C`); a lone colon right at a DCS's own entry
     (`ESC P :`), closing the header the same way `csi_entry`'s own `0x3A => csi_ignore` row does -
     found and fixed within this task's own item 1, not by a review round, named here for the same
     reason the round-3 shapes are: a corner this task's own history already proved easy to miss
     once.

d. **String introducers with a real body and both terminator forms.** `ESC X`/`ESC ]`/`ESC ^`/
   `ESC _`/`ESC P`, each with a short run of ordinary payload bytes, terminated once by the 7-bit
   ST (`ESC \`) and - for OSC alone, the one string type the real engine also terminates this way
   (task 01's own reading, confirmed against `stream.zig`) - once by a bare `BEL`; and the raw C1
   form of each introducer (`0x98`/`0x9D`/`0x9E`/`0x9F`/`0x90`), landing directly in the matching
   string-skip state with no two-byte `ESC` form at all.

e. **Raw control and high bytes as their own tokens**, not only reachable inside a string or a CSI
   by chance: `CAN` (`0x18`), `SUB` (`0x1A`), `BEL` (`0x07`), `ESC` (`0x1B`) alone; the full
   `0x80-0x9F` range (unchanged from the committed alphabet - exactly the bytes item 1's own fix is
   about); a representative sample of `0xA0-0xFF`, kept a sample rather than the full 96 values,
   for the same reason the committed alphabet already gives (not diluting every other token's own
   weight to nothing).

f. **Plain text**, a short run of ordinary printable bytes, as its own token - kept, mixed with the
   existing single-byte noise, since "a large share of streams move the fact" is about the tokens
   above being common enough in a stream, not about removing the noise that gives the run its own
   general-purpose, unanticipated-shape power in the first place.

### 2. Every stream run from each of the three starting facts

Each generated stream (whichever of items 1's tokens and the existing single-byte draws it is
built from) is prefixed, before its own random tail runs, by a short, fixed sequence that puts
both the engine and the watcher into one of the three facts - cycled deterministically across
streams so all three are exercised in roughly equal measure, not left to chance: nothing (starts
at the engine's own default, confirmed `false`/`NoRequest` per item 8 below); `\x1b[2 q` for an
explicit `Steady`; `\x1b[?12h` for an explicit `Blinking`. Under the existing comparison rule,
unchanged (item 3's own text, above), this alone turns most of the run's own streams into ones
that can actually fail: a `Steady` or `Blinking` prefix means the random tail's own job is no
longer "assemble a dispatching sequence from nothing" (astronomically rare, as both the builder's
own comments and the reviewer's count already show) but "fail to disturb, or wrongly disturb, a
fact already in place" - a much lower bar, and the one every one of the four controls in item 6
actually needs cleared to be caught by the run rather than only by a named test.

### 3. Comparison after every chunk, not only at the end

Each stream is still fed the two ways this task's own committed code already has (whole, in one
`Terminal::write` call; split once at a seeded-random byte boundary across two calls) - and, newly,
a third way: split into a seeded-random number of chunks (at least three, where the stream's own
length allows it) at seeded-random boundaries, one `Terminal::write` call per chunk, with the
watcher's fact compared against the engine's own `blinking` after every chunk is fed, not only
once after the last one. A transient wrong assertion a later chunk's own bytes would otherwise
overwrite - invisible to a check that only ever looks at the final state - is now visible at the
moment it happens, per the reviewer's own remedy.

### 4. The measured coverage floor, asserted by the test itself

The run asserts, not merely reports, a minimum share of its own streams ending on each of the
three facts - so a future change to the alphabet, the prefixes, or the stream length cannot make
this run quietly vacuous again without the run itself failing to say so. Proposed floors, to be
measured when this amendment is built and adjusted upward (never removed or lowered without a
further amendment) once the real numbers are in: at least half of all streams (summed whole-run,
across the three cycled prefixes) end on a fact other than `NoRequest`; each of the three facts -
`NoRequest`, `Blinking`, `Steady` - is reached by at least one in roughly seven streams (a floor
comfortably below an even one-third split, so the assertion does not become its own source of
flakiness against the generator's own randomness, while still being far above "zero, always", the
figure this amendment exists to correct). The assertion lives beside the run itself
(`randomised_differential_run`'s own body, or its two callers), counts outcomes across the whole
run rather than per-stream, and fails the test outright if any floor is missed - the anti-vacuity
mechanism this amendment is actually for, not a side note.

### 5. The strongest comparison the engine allows, said exactly, as a table

Checked directly against the vendored engine and its Rust wrapper, before writing this section,
not assumed: `third_party/ghostty-vt-patched/src/render.rs`'s render-state `Cursor` (`:819-832`)
exposes `blinking: bool`, `visible: bool`, `password_input: bool`, `visual_style:
CursorVisualStyle` (`Bar`/`Block`/`Underline`/`BlockHollow` - DECSCUSR's shape component only, each
value folding that DECSCUSR pair's own blinking and steady style number into one shape, by the
wrapper's own doc comments, `:863-872`) and a viewport position - nothing else. Separately,
`ghostty_vt::terminal::Terminal::mode` (`third_party/ghostty-vt-patched/src/terminal.rs:419`,
already called elsewhere in `crates/kernel/src/terminal.rs` for mouse and bracketed-paste modes)
can read `Mode::CURSOR_BLINKING` (DEC private mode 12, `terminal.rs:1582`) directly - checked
against the engine's own source, not a second, independent oracle: `third_party/ghostty/src/
terminal/render.zig:1036`, `self.cursor.blinking = t.modes.get(.cursor_blinking)`, is the exact
line that fills the render state's own `blinking` field, so `Terminal::mode(Mode::
CURSOR_BLINKING)` and `render().cursor().blinking` read the identical bit, two ways, not two
facts. `visual_style` cannot discriminate `Blinking` from `Steady` at all (by construction, per the
wrapper's own doc comments above) and does not move on a mode-12 toggle either (mode 12 only ever
touches the `cursor_blinking` bit, never `cursor.style` - `Terminal.zig:459-473`'s own
`setCursorStyle`, the only writer of `cursor.style`, is reached by DECSCUSR alone), so it adds
nothing to this comparison. The one field that would add something - `Terminal.zig`'s own
terminal-level `Cursor.is_default: bool` (`:270`, distinguishing "the emulator's own untouched
default" from "something explicit was set"), named by the reviewer as the engine's own stronger
record - is confirmed, by reading, not exposed through the C API at all: grepped
`third_party/ghostty/src/terminal/c/` and `third_party/ghostty/include/ghostty/vt/` for
`is_default`, finding only `Style.is_default` (a cell's own style, an unrelated question) and
nothing for the terminal-level `Cursor`. This is the known ceiling, confirmed rather than assumed:
exposing it would mean extending the wrapper, a change under `third_party/` out of scope for this
amendment, as the reviewer already said.

So exactly one bit is comparable, and the table is the same shape task 02's own one-directional
rule already states, written out in full, one row per cell, with the reason for each:

| watcher's fact | engine's `blinking` | verdict | reason |
|---|---|---|---|
| `Blinking` | `true` | agrees | the program's explicit blinking request is in effect; consistent |
| `Blinking` | `false` | **contradiction** | the watcher records a blinking request the engine does not hold - a change the engine never made, or one it has since undone with nothing the watcher saw; this is the intolerable direction, item 4's own rule above |
| `Steady` | `false` | agrees | the program's explicit steady request is in effect; consistent |
| `Steady` | `true` | **contradiction** | the watcher holds a steady request the engine has overwritten, or invented one it never made; also the intolerable direction |
| `NoRequest` | `true` | unconstrained, always passes | the ordinary case (nothing requested, the engine's own default or an untracked mid-request excursion) and a silent, complete miss (a request the watcher never noticed at all) read identically here - "what the comparison cannot see", task 02's own words |
| `NoRequest` | `false` | unconstrained, always passes | the same as above, the other value - this is also why `?12l`'s own deliberate departure (spec.md) needs no by-name exclusion: it always resolves to `NoRequest`, which this rule never constrains either way |

No row is added, removed, or exempted by this amendment - the table is exactly what item 3's own
rule already computes; writing it out is what this amendment adds, so a reader (or a future
reviewer) does not have to re-derive it.

### 6. The four negative controls, as a hard, run-level acceptance criterion

Each of the four defects the reviewer reintroduced on pull request 219 is run again against the
rebuilt run (items 1-4 above), reverted after, and posted on the pull request before this task is
called done - not only against the named, hand-written tests, which already catch all four (the
reviewer's own finding): the run itself, `randomised_differential_run_against_the_real_engine` (or
its `_large` sibling), must fail on each.

- **Item 1's own fix fully reverted.** Reachable once item 2's prefixes exist: a stream prefixed
  into `Steady`, whose random tail happens to draw a string-introducer token (item 1.d) followed
  by a raw `0x9B` and a mode-12-set token (item 1.a) - exactly the named case's own shape, now
  assembled from whole tokens rather than needing five independent single-byte draws in the exact
  order, at the odds the builder's own comments already worked out (`(1/84)^5`) for the committed,
  byte-only alphabet.
- **Pull request 182 round 2's colon-dispatch bug** (`|| self.saw_colon_separator` dropped from
  `resolve`). Reachable once the round-2 colon token (item 1.c) exists and a stream is prefixed
  into `Steady`: the colon-separated mode-12 token, drawn after the prefix, must dispatch nothing
  in a correct watcher and must not disturb `Steady` - with the bug, it wrongly dispatches,
  clobbering `Steady` to `Blinking`, a `(Steady, blinking==true)`-shaped contradiction item 5's
  table above already fails outright.
- **Pull request 182 round 1's too-tight parameter cap** (a byte-length or parameter-count limit
  narrower than the engine's own 24). Reachable once the 23-parameter and hundred-leading-zero
  tokens (item 1.c) exist: either, drawn from a `NoRequest` or `Steady` start, dispatches mode 12
  in the engine and must do so in the watcher too; a too-tight cap abandons the sequence instead,
  producing a miss (`Blinking` expected, `NoRequest` or stale `Steady` produced) item 5's table
  catches from a `Steady` start; a pure miss from a `NoRequest` start may also show up as a
  depressed "ends on `Blinking`" share against the coverage floor (item 4), depending on where the
  measured floor actually lands once this is built - the `Steady`-start half above is sound and
  sufficient on its own regardless.
- **Task 02's own fallback-guesses-`Steady` bug** (`Unrecognised => Some(Steady)` in `into_fact`).
  Reachable once a stream is prefixed into `Blinking` and its random tail later reaches an
  `Unrecognised` CSI (any malformed shape among item 1's own tokens, or the existing single-byte
  draws, that does not match one of the four recognised dispatches): a correct watcher leaves
  `Blinking` alone; the bug overwrites it to `Steady`, a `(Steady, blinking==true)` contradiction
  (the engine's own `blinking` is still `true`, since nothing it recognises changed it) item 5's
  table fails outright - the same mechanism task 02's own corpus test already demonstrates this
  comparison rule catches (this task's own "Amended 2026-12-20" part 2's own re-run of that
  control, posted on pull request 219), now reachable by the randomised run too once a `Blinking`
  prefix exists.

If, once built and actually run, any one of the four still cannot be made to fail the rebuilt run
- even with items 1-4 above in place - this task says so plainly, for that one control alone, with
why (what the engine does not expose, or what the generator still cannot assemble reliably at a
bounded stream count), rather than claiming it is caught. The analysis above is this amendment's
own reasoning for why all four are expected to become reachable; it is not a substitute for
actually running the rebuilt controls and reporting what happens.

### 7. Determinism, bounds, and the larger run - unchanged; the bounded run's own time budget

The seeded, deterministic `Lcg`; the `#[ignore]`d larger run and its own `just` recipe
(`test-cursor-blink-differential-control`); the kernel's own standing rule against reading a clock
itself - all stay exactly as built, nothing here reopens them. The bounded run (`just test`/`just
check`'s own tier) is measured again once this amendment's own generator, prefixes, and per-chunk
comparison are in place, and the measured time is posted on the pull request, kept inside the same
order of magnitude already established for this tier (comfortably under a second or two, the
standing limit's own words, unchanged) - if the richer generator and the extra chunk comparisons
push it meaningfully higher, the bounded run's own stream count or length is the dial to turn to
stay inside that tier, not a reason to weaken the per-chunk comparison (item 3) or the coverage
floor (item 4) this amendment exists to add.

### 8. A correction to task 02's own merged document, recorded here, not there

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
task 02's own stated premise is wrong. Its conclusion still holds, for a firmer reason than the one
it states: re-running task 02's own fallback-revert control (`into_fact`'s `Unrecognised => None`
scratch-edited to `Unrecognised => Some(Steady)`) against task 02's own corpus test fails on
exactly the one corpus entry that explicitly establishes `Blinking` first - every other entry,
where nothing ever moves the fact away from the start, passes, because `(Steady, false)` agrees
with a default-steady engine. A stray `(Steady, true)` pair is the *rare* case (it needs `Blinking`
established first), the opposite of what task 02's text says - but an exemption for it would still
let a watcher with item 1's own fix reverted pass both of this task's own named
"steady-overwritten" cases (item 2, above), exactly the shape of disagreement those two tests exist
to catch. task 02's own rule (no exemption for `(Steady, true)`) stands; its stated reason for the
rule does not, and is corrected here, by this task's own pull request, rather than by editing
task 02's own document - task 01's own precedent (recording a merged document's premise as wrong
without reopening it) already covers exactly this case; `.claude/rules` and this repository's
`CLAUDE.md` ("a document's claim about what... the code says is checked at its source") are why
this correction is written down at all rather than left to a comment nobody re-reads.

### 9. This task's own size, re-assessed, and a recommendation on splitting it

`size: 5` is unchanged - the frontmatter is never hand-edited by this amendment, the same standing
rule every earlier amendment to this task already honours. Whether it still holds, honestly: no.
The fix and its four named tests (item 2) are built, reviewed, and accepted as correct - that half
of what justified `5` ("Why this is sized 5" above) is done and does not need redoing. What this
amendment adds back - a new token generator (item 1), three starting-state prefixes and a
rewritten per-chunk comparison (items 2-3), a measured, asserted coverage floor (item 4), a written
comparison table against a deliberately re-checked oracle ceiling (item 5), and four reworked
negative controls each demonstrated against the run itself rather than only against named tests
(item 6) - is, on its own, a second task's worth of "real work with a real chance of a surprising
result," the same standard this task's own "Why this is sized 5" section already uses to justify
splitting the third review's own fix out of task 02 in the first place. This intent has already
applied the owner's own "a task doing two real things is split in two" rule twice on this exact
lineage - `08-the-watchers-own-fast-path` and `09-skipping-sequences-that-cannot-matter`, both cut
out of task 02's own throughput stop-and-report - and the same shape of reason applies here: one
task (this one, as pull request 219 already built it) delivers a real fix with real proof; a
second, separate task delivers a differential-testing instrument that actually has the power it
claims, which is its own, independent piece of real work, not a mechanical extension of the first.

**Recommendation, plain**: split. Let pull request 219 merge as the fix and its four named tests,
unchanged - task 02's own corpus test and this task's own named differential cases already prove
the fix, independently of whether the randomised run has any power at all. Cut a new task (next in
this plan's own sequence, after 09 - a name such as `10-the-randomised-run-proves-it-catches-what-
it-exists-to-catch` is offered as a starting point, not a decision only `asdlc task new` can make)
depending on this task, carrying items 1-6 above in full. This is a recommendation, not a decision
this document makes for the owner - the orchestrator takes it to him the same way every other split
on this lineage was taken to him first.
