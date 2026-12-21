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

5. **Fixing PR 182's third review finding, before the differential test below is built**
   (https://github.com/bruk-io/steg/pull/182#issuecomment-7898396132, decided by the
   orchestrator at https://github.com/bruk-io/steg/pull/182#issuecomment-7898408946):
   `cursor_blink_request.rs`'s five string-skip states (`transition_string`) all give a raw
   byte `0x80`-`0xFF` the same "payload, not scanned" treatment, but the real engine's own
   table does not treat the five alike for that byte range. "Amended 2026-12-20" below states,
   with its own citations, exactly which of the five the engine's own table overrides for
   `0x80`-`0xFF` (unchanged by this item) and which it does not (brought in line with the
   same three-way partition `transition_csi` already has for a CSI). Built here, in this task,
   not in task 01: the instrument that proves it is this task's own differential test, which
   does not exist until this task wires the watcher to a real caller - the same reasoning the
   orchestrator's decision gives for routing it here rather than reopening task 01's own pull
   request. If the amended comparison rule's own randomised run (item 6, below) shows this fix
   is larger than "Amended 2026-12-20" states it, name the excess as a residual instead of
   building around it - per the rule item 6 states for any disagreement the run finds.

6. **The differential test** (unit - logic, no doubles: the vendored engine is a compiled-in
   dependency this crate's own Rust API already treats as pure computation,
   `crates/kernel/CLAUDE.md`, not an outside-world boundary to fake; following `find_byte_
   agrees_with_a_plain_scan_at_every_boundary_that_matters`'s and task 16's own
   differential-test precedent, `intent/a-terminal-to-use-every-day/tasks/16-exact-prune-
   accounting/task.md`): build a small, self-contained corpus of real escape-sequence
   transcripts (printed text, cursor addressing, DECSCUSR variants, mode 12 toggling, RIS,
   DECSTR, mixed with ordinary output - no new dependency, no capture from a real program
   needed), **plus the named cases "Amended 2026-12-20" below adds from all three of PR 182's
   review rounds**, and seeded random splits of each (a small deterministic generator, the
   same way task 16's own property tests avoid a `rand` dependency - none exists in the
   workspace, confirmed by grep across every `Cargo.toml`). Feed each input, and each of its
   random splits, through a real `Terminal::write` call (so it goes through this task's own
   new wiring) and compare the watcher's own fact (via this task's test-only accessor) against
   the engine's own raw `blinking` for the same pane, read through `Terminal::screen()` (not
   `changes_since`, and not through `Cursor::blink_request`, which does not exist on the wire
   until task 03) - "Amended 2026-12-20" below states exactly which reader and why, and the
   comparison's own agreement rule in full, which is not simply "`Blinking` implies
   `blinking == true`; `Steady` implies `blinking == false`" applied uniformly: one direction
   of that rule is a tolerable miss, named by the orchestrator's own decision, not a test
   failure. No by-name exclusion of `?12l` is needed, in the corpus or the randomised run below
   - "Amended 2026-12-20" confirms why, rather than carrying the old exclusion forward
   unexamined.

   **Plus a randomised differential run**, also built to "Amended 2026-12-20" below: many
   thousands of generated byte streams, weighted toward the alphabet that actually exercises
   this watcher's grammar, each also fed split at a random byte boundary, deterministic from a
   fixed seed, bounded in wall time so it stays in the ordinary `just test`/`just check` tier,
   with a larger count behind an `#[ignore]`d test and its own `just` recipe following
   `crates/server/tests/openpty_race.rs`'s and `justfile:155`'s own precedent (`test-openpty-
   race-control`) for exactly this shape of thing - checked for an environment-variable knob
   instead and found none anywhere in this repository gates a test's own size, so none is
   invented here either.

   Negative control: change the fallback to report `Steady` on an unresolved input instead of
   leaving the fact unchanged, confirm the differential test now disagrees with the engine on
   at least one corpus input or random split, then revert before committing. Post the
   before/after on the pull request.

7. **The throughput test**, extending `crates/server/tests/kernel_write_throughput.rs`'s own
   existing `measure_one_write`/`measure_five_times` pattern (`:47-80`) with a before/after
   pairing across this task's own write-path change, on a pane below the scrollback cap and
   one at/over it - the same four-number shape `throughput_below_cap`/`throughput_at_cap`
   already measure (`:81-107`). Measured last, against this task's own final commit - after
   item 5's string-states fix and the differential test above, not against an intermediate
   state. If either "after" number is more than 10% slower than its own "before" pairing, stop
   and report per doc-9's own R19 (cited the same way task 16 cites it), rather than merging
   the cost in - do not average the two cases or report only the better one. No scratch-edit
   negative control for this one: run once before this task's own commit, once after, both
   posted (the same exemption task 16's own throughput test already took).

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
- `cursor_blink_request.rs`'s string-skip states give a raw byte `0x80`-`0xFF` the same
  treatment the engine's own table gives the matching state - "Amended 2026-12-20" below
  states exactly which states that leaves unchanged and which it does not - unless the
  randomised run (below) shows the fix is larger than stated, in which case it is named as a
  residual, with its direction, instead.
- The differential test exists and passes against the corpus, the named cases "Amended
  2026-12-20" below adds from all three of PR 182's review rounds, and their random splits,
  under the amended comparison rule (below) - no case is excluded by name. Its negative
  control (fallback changed to guess `Steady`) was run, shown to fail, and reverted - posted
  on the pull request.
- The randomised differential run exists, is seeded and deterministic, is weighted toward the
  alphabet "Amended 2026-12-20" names, also feeds each stream split at a random byte boundary,
  passes under the amended comparison rule, runs in bounded time inside the ordinary test
  tier, and has a larger count behind an `#[ignore]`d test with its own `just` recipe,
  following the repository's own existing precedent for this shape of test. Any disagreement
  it found was resolved per the rule "Amended 2026-12-20" states - fixed in this task, or
  named as a residual in the module's own documentation, with its direction, and never in the
  intolerable direction.
- The throughput test extends `kernel_write_throughput.rs` with a before/after pairing on a
  below-cap and an at-cap pane - four numbers, measured against this task's own final commit
  (after the string-states fix and the differential tests above), posted on the pull request
  against doc-9's R19, with the 10% threshold honoured, or a stop-and-report if it was missed.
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
- **The third review's case**
  (https://github.com/bruk-io/steg/pull/182#issuecomment-7898396132 - the one this task's item 5
  fixes, below): a raw `0x9B` inside an SOS, PM or APC string, and inside a DCS still in its own
  header (before its own final byte), each followed by a mode-12 set (`ESC X \x9b ?12h`; `ESC P
  \x9b ?12h`) - the real engine restarts a CSI at the raw byte and dispatches mode 12 set; two
  forms of each, one from a fresh watcher (a miss: `NoRequest` where the engine says `Blinking`)
  and one where an explicit steady request precedes it (`CSI 2 q` then `ESC X \x9b ?12h`; `CSI 2
  q` then `ESC P \x9b ?12h` - the sharper shape the third review's own evidence used, since a
  miss alone understates it: the engine overwrites the explicit steady request with `Blinking`,
  and a watcher that still swallows the raw byte as string payload keeps a stale `Steady` the
  engine itself superseded).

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
output at all, depending on the pane's own configured default blink). Applied to the three facts
the watcher can hold, only two of the four `(watcher, blinking)` combinations the rule actually
constrains can ever be *violations* of it at all:

- `(Blinking, false)` - the watcher asserts a blink request the engine's own current state does
  not back up. **Intolerable** - this is "the watcher records a change the engine never made"
  (the orchestrator's decision), or, read the other way, "loses an explicit steady request the
  engine still holds" when the watcher's own prior fact was `Steady` and this is what replaced
  it incorrectly. The run below fails the test on this combination, every time, with no
  carve-out.
- `(Steady, true)` - the watcher holds (or still holds) a steady request the engine's own current
  state has moved past. **Tolerable**, named explicitly by the orchestrator's decision ("the
  watcher keeps a steady request the engine replaced with blinking") - this is also exactly "the
  watcher misses a blink request" in the case where the watcher's prior fact was already
  `Steady`. The run below records this combination when it occurs (so a real occurrence is
  visible on the pull request, not silently swallowed) but does not fail the test on it alone.
- `(Blinking, true)` and `(Steady, false)` agree with the rule outright; `NoRequest` paired with
  either value of `blinking` is unconstrained and always passes - this is "what the comparison
  cannot see": it can never confirm that a `NoRequest` fact is correct in the sense of "the
  program truly made no request" (an engine default of `blinking == true` with nothing ever sent
  looks identical, under this rule, to an engine mid-way through a request this watcher failed to
  notice entirely with no `Blinking`/`Steady` excursion at all) - it can only ever catch a
  *confident* wrong assertion, never a silent, complete miss that never moves the watcher off
  `NoRequest` in the first place. This is also why no by-name exclusion of `?12l` is needed:
  `?12l` always resolves the watcher to `NoRequest` (`CsiOutcome::Mode12Reset`'s own `into_fact`,
  `cursor_blink_request.rs`), which this rule leaves unconstrained regardless of what `blinking`
  reads afterward - the deliberate departure spec.md names for `?12l` is invisible to this
  comparison by construction, not by a special case this task must carry.
- **After a reset** (RIS, DECSTR, or DECSCUSR default): the watcher's own fact becomes
  `NoRequest` (its own `into_fact` mapping), which is unconstrained either way by the rule above
  - the same reasoning as `?12l`, not a separate case. The comparison has nothing to assert here
  beyond what the rule already states; it is named here because the task's own original "Checked"
  text asked for coverage "after a reset to default after an explicit steady choice", confirming
  what that coverage can and cannot show.

### 3. The randomised differential run

A deterministic generator, seeded from a fixed constant (so a failure reproduces exactly),
produces many thousands of byte streams. Each byte is drawn from a weighted alphabet rather than
uniformly over `0`-`255`, so the run actually exercises this watcher's grammar instead of mostly
producing printed text: `ESC` (`0x1B`), `[`, `?`, the ten digits, `;`, `:`, space, `q`, `h`, `l`,
`p`, `!`, `c`, `CAN` (`0x18`), `SUB` (`0x1A`), `BEL` (`0x07`), `\` (the 7-bit ST's second byte),
the four string introducers `X`/`]`/`^`/`_` (SOS/OSC/PM/APC) and `P` (DCS), and the raw bytes
`0x80`-`0x9F` (the C1 range the "anywhere" rows and this task's item 5 both turn on) plus a few
bytes above `0x9F` (`0xA0`-`0xFF`, confirming group 3's "no special case" by construction, not
only by the named boundary tests task 01 already has). Each generated stream is fed to the engine
and the watcher two ways: whole, in one `Terminal::write` call, and split at a random byte
boundary across two calls - the same "resolves identically either way" property item 3 of "What
to build" already states, now checked over generated input rather than only the hand-written
corpus. After each stream (and each of its splits), the engine's `blinking` and the watcher's own
fact are compared under the rule in part 2 above; an `(Blinking, false)` combination fails the
run outright, an `(Steady, true)` combination is recorded (count and a reproducing seed/stream
printed) but does not fail it on its own.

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
own recipes and the tools in `tools/`, confirmed above, never a test's own iteration count), so
none is invented here.

### 4. The rule for a disagreement the run finds, and what it means for item 5

Any `(Blinking, false)` the randomised run finds is fixed in this task when the fix is inside the
watcher's own state machine and small; otherwise it is named as a residual in
`cursor_blink_request.rs`'s own module documentation, with its direction, and it is acceptable
only if that direction is the tolerable one named in part 2 above - the watcher misses a blink
request, or keeps a steady request the engine replaced with blinking. A residual in the other
direction (the watcher records a change the engine never made, or loses an explicit steady
request the engine still holds) is not acceptable and must be fixed before this task is called
done, even if the fix turns out to be larger than this amendment anticipated - in that case, say
so plainly on the pull request and reconsider this task's own size (below), rather than naming an
intolerable residual to avoid doing so.

The third review's own finding (part 1, above) is a disagreement in the tolerable direction - a
miss, and in its sharper form a stale `Steady` the engine itself replaced with `Blinking`, never
the other way around - and this task fixes it, inside the watcher's own state machine, by giving
its string-skip states the engine's own treatment of a raw byte `0x80`-`0xFF`, unless the
randomised run above shows the fix is larger than stated here, in which case name the excess as a
residual instead, per the rule above, rather than building around it unexamined.

**What `parse_table.zig` actually says, read directly, state by state** (confirming which of the
five string-skip states the engine's own table overrides for `0x80`-`0xFF`, and which it leaves
to the "anywhere" rows every other state gets):

- **`osc_string`** (`parse_table.zig:349-364`) overrides the full range on its own:
  `range(&result, 0x20, 0xFF, source, source, .osc_put)` covers `0x80`-`0xFF` as ordinary payload.
  The watcher's current treatment of `StringKind::Osc` already matches this exactly - no change.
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
  final byte closes it; `dcs_ignore` (`:201-216`, above) sits between the second and third of
  these in the file but is not part of the header - it is where a malformed header byte sends the
  sequence, already handled above - override nothing for `0x80`-`0xFF` - none of the three calls
  `range`/`single` for any part of that range, confirmed by reading all three blocks in full. The
  "anywhere" rows (`:56-86`) therefore apply to the DCS header exactly as they apply
  to a CSI: the same three-way partition `transition_csi` already has (26 values abort to
  `ground`; 6 values abort into a different live state, `0x9B` restarting a CSI among them;
  `0xA0`-`0xFF` is not matched at all and the scan continues through it unchanged). The watcher's
  current `StringKind::Dcs` does not distinguish "header still open" from "header closed,
  swallowing payload" at all, so a raw `0x9B` arriving while still in the header is swallowed as
  if it were ordinary DCS payload - wrong, confirmed by the named case in part 1.
- **`sos_pm_apc_string`** (`:111-120`) overrides nothing for `0x80`-`0xFF` either - its own block
  maps only `0x00`-`0x17`, `0x19`, `0x1C`-`0x1F`, `0x20`-`0x7F` to `.apc_put`, confirmed by
  reading it in full; there is no second, later state for SOS/PM/APC the way DCS has
  `dcs_passthrough` - this is the *only* state the engine ever holds for any of these three
  string types, for their entire life. The "anywhere" rows therefore apply to SOS, PM and APC
  alike, for as long as the string lasts, never overridden at any point - unlike DCS, which needs
  the header/body distinction above, SOS/PM/APC needs the same three-way partition applied
  uniformly, with no second state to reach.

**What this task builds, corrected:** `transition_string`'s `StringKind::Sos`/`Pm`/`Apc` arms
each apply the same three-way `0x80`-`0xFF` partition `transition_csi` already has, for the whole
life of the string (no header/body split needed - there is only ever one state). `StringKind::Dcs`
gains the header/body distinction: while the header is still open (no final byte `0x40`-`0x7E`,
and no malformed header byte, seen yet since `ESC P`/the raw `0x90`), the same three-way partition
applies, with its own group-2 redirect targets reached exactly as they are from a CSI (landing in
a fresh CSI, or in the matching string-skip state) and its own group-1 targets ending the DCS with
no payload collected; once the header closes (by either route), `StringKind::Dcs` swallows
`0x80`-`0xFF` as payload exactly as it already does today, unchanged. `StringKind::Osc` is
unchanged. Tests: the three named differential cases in part 1 pass (SOS, and DCS still in its
own header); a DCS already past its own header (fed a final byte first) still swallows a raw
`0x9B` as payload, unchanged from today's behaviour - the negative case confirming the header/body
split actually matters and is not a no-op.

### 5. This task's own size

`size: 5` is not changed here - the frontmatter is never hand-edited by this amendment, per the
owner's own rule. Whether it still holds is for the owner to judge, not this document: item 5's
own fix is a second state (DCS header vs. body) added to `cursor_blink_request.rs`, not a single
match arm inside the existing state machine, and the randomised run's own generator and
reproducibility machinery is real work of its own kind, on top of the named-case corpus this task
already owed and the throughput measurement it already owed. Said plainly on this amendment's own
pull request, for the owner to decide.
