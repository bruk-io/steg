---
kind: task
step: 1
delivers: []
depends: [07-differential-run-and-string-state-high-bytes]
size: 5
---
# Task: A randomised differential run that can actually fail

## Why this is sized 5

Cut from `07-differential-run-and-string-state-high-bytes`'s own amendment, 2026-12-21, by the
orchestrator's decision standing in for the owner, once pull request 219's review
(https://github.com/bruk-io/steg/pull/219#issuecomment-7920700530) found that task's own
randomised differential run vacuous at both committed scales: drawing only single bytes from its
own weighted alphabet, it never once left the watcher's own fact away from `NoRequest` - 0 of
3,000 and 0 of 150,000 streams, counted directly, not estimated - so the comparison rule's own
unconstrained `NoRequest` cell was the only cell the run ever reached. Reintroducing any of four
real, previously-known defects by a scratch edit left the run passing unchanged every time,
caught only by hand-written, named tests. Task 07's own fix and those named tests are correct and
are not reopened here; this task is the run's own second attempt to be what the orchestrator's
decision on pull request 182's third review named it as: "the right instrument for this class of
defect" (https://github.com/bruk-io/steg/pull/182#issuecomment-7898408946).

This is real, independent work, not a mechanical extension of task 07: a token generator that
actually assembles dispatching and near-miss sequences often enough to matter (the single-byte
alphabet's own failure mode); three starting-state prefixes and a rewritten, multi-chunk
comparison; a coverage floor the test itself measures and asserts, so the run cannot silently
become vacuous again without failing to say so; a deliberately re-checked ceiling on what the
engine's existing wrapper exposes, written out as a table; and all four known defects run again
as a hard, run-level acceptance criterion - each with a real chance of a surprising result (a
floor that turns out trivially met, a control that still cannot be caught, a chunk boundary that
needs more care than expected to seed correctly), the same standard task 07's own "Why this is
sized 5" already used to justify its own split from task 02. `5`, not `3`: the risk is not in any
one piece being hard on its own, but in the whole thing needing to add up to an instrument that
is actually sensitive - the same kind of risk a measurement task carries when the measurement
itself, not only the code it measures, can be wrong. Not `8`: every piece is fully specified by
this task's own text below, with no open design question left for the builder to resolve - unlike
the genuinely open-ended risk task 07's own "Why this is sized 5" named for reopening the
watcher's own hand-written parser.

`04-painting-animates-by-default-unless-steady` gained a dated note, 2026-12-21, that it must not
start before this task is `done` as well as task 07: this task is now the actual check on the
watcher's own correctness before anything visible depends on it, not task 07's run as committed.
Nothing here is sized or built differently because of that gate - it is recorded in task 04's own
text, not repeated as a criterion of this one.

## What to build

No behaviour change, no wire change, and no further change to `cursor_blink_request.rs`'s own
state machine - task 07's own fix stands. This task rewrites `crates/kernel/src/terminal.rs`'s
existing `weighted_alphabet`, `random_stream`, `randomised_differential_run`, and the two tests
that call it (`randomised_differential_run_against_the_real_engine`,
`randomised_differential_run_against_the_real_engine_large`) in place - it does not add a second
generator or a second pair of tests alongside the existing ones.

1. **The generator's own alphabet: whole tokens, cited by name, not only single bytes.**
   `weighted_alphabet()`'s own per-byte draws stay - they are the run's own general-purpose,
   unanticipated-shape half, and nothing about the bytes themselves was wrong, only drawing
   exclusively from them one at a time. Added alongside them, emitted as whole units interleaved
   with the existing single-byte draws (at least as often as any one single byte is drawn, so a
   stream actually assembles a dispatching or near-miss sequence often enough to matter, not only
   by chance over many independent single-byte draws):

   a. Every sequence this watcher's own four CSI finals (`q`/`h`/`l`/`p`) can dispatch: each
      DECSCUSR style value, `\x1b[0 q` through `\x1b[6 q`, and one past the last recognised value,
      `\x1b[7 q` (`Unrecognised`); mode 12 set and reset alone, `\x1b[?12h`/`\x1b[?12l`; mode 12
      set and reset combined with an unrelated mode, both orders, `\x1b[?25;12h`/`\x1b[?25;12l`
      and `\x1b[?12;25h`/`\x1b[?12;25l`; `\x1bc` (RIS); `\x1b[!p` (DECSTR).

   b. Complete sequences this watcher does not act on, so the generator also exercises "nothing
      should happen here" often, not only "something should": `\x1b[5;10H` (cursor addressing),
      `\x1b[31m` (SGR colour), `\x1b[2K` (erase), and `\x1b[12h`/`\x1b[12l` (the bare, ANSI-mode
      SRM - `modes.zig`'s own distinct mode 12, never this watcher's DEC-private one, as task 01's
      own reading already confirmed).

   c. The malformed and boundary shapes pull request 182's own three reviews found, named from
      those reviews, not invented fresh here:
      - Round 1 (https://github.com/bruk-io/steg/pull/182#issuecomment-7896487551 and its own
        "Addressed the review" comment, .../issuecomment-7896948226): a 23-parameter mode-12-set
        sequence (`CSI ?` followed by 23 parameters shaped `999;`, then `12h`); a single parameter
        padded with a hundred leading zeros (`CSI ?` + 100 zeros + `12h`); the exact 24-parameter
        boundary (dispatches) and the 25-parameter boundary one past it (does not); a parameter
        value that saturates (20 nines) rather than wrapping; a stray raw byte `0x85` mid-CSI
        (round 1's own nit 2, already fixed within task 01's own `0x80-0x8F` ground-abort rule).
      - Round 2 (https://github.com/bruk-io/steg/pull/182#issuecomment-7897438195): a colon
        separator in a mode-12 sequence, set and reset forms (`CSI ?12:25h`, `CSI ?12:25l`), both
        alone and preceded by an explicit steady request (`CSI 2 q` then `CSI ?12:25h`) - the
        shape the real engine refuses outright and this watcher must not clobber a prior `Steady`
        on; a raw byte `0xA0` mid-CSI (round 2's own nit - the over-broad fix round 1 produced,
        corrected in round 3 - the engine continues parsing straight through it and must never
        abort here); the trailing-colon DECSCUSR pair that actually discriminates the colon
        mechanism (`CSI 2: SP q`, refused; `CSI 2; SP q`, dispatched) and the pair that does not,
        kept as a token anyway since the generator should not only draw the shapes that
        discriminate (`CSI 2:3 SP q`/`CSI 2;3 SP q`, both refused for DECSCUSR's own, unrelated
        single-parameter rule).
      - Round 3 (https://github.com/bruk-io/steg/pull/182#issuecomment-7898396132 and its own
        "Addressed the second review" comment, .../issuecomment-7898087730): the raw `0x9B` cases
        task 07's own item 2 already carries as named, exact tests (SOS, DCS header, plain and
        after an explicit steady) - included here too, as tokens, so the run can also reach them
        spliced into a longer, randomised context the named tests never try; the full six-byte
        "group 2" redirect set (`0x90`, `0x98`, `0x9B`, `0x9D`, `0x9E`, `0x9F`), each landing in a
        different live state rather than aborting to ground; the full 26-value "group 1" abort
        set (`0x80-0x8F`, `0x91-0x97`, `0x99`, `0x9A`, `0x9C`); a lone colon right at a DCS's own
        entry (`ESC P :`), closing the header the same way `csi_entry`'s own `0x3A => csi_ignore`
        row does - found and fixed within task 07's own item 1, not by a review round, named here
        for the same reason the round-3 shapes are: a corner this intent's own history already
        proved easy to miss once.

   d. String introducers with a real body and both terminator forms: `ESC X`/`ESC ]`/`ESC ^`/
      `ESC _`/`ESC P`, each with a short run of ordinary payload bytes, terminated once by the
      7-bit ST (`ESC \`) and - for OSC alone, the one string type the real engine also terminates
      this way (task 01's own reading, confirmed against `stream.zig`) - once by a bare `BEL`;
      and the raw C1 form of each introducer (`0x98`/`0x9D`/`0x9E`/`0x9F`/`0x90`), landing
      directly in the matching string-skip state with no two-byte `ESC` form at all.

   e. Raw control and high bytes as their own tokens, not only reachable inside a string or a CSI
      by chance: `CAN` (`0x18`), `SUB` (`0x1A`), `BEL` (`0x07`), `ESC` (`0x1B`) alone; the full
      `0x80-0x9F` range (unchanged from the committed alphabet - exactly the bytes task 07's own
      fix is about); a representative sample of `0xA0-0xFF`, kept a sample rather than the full
      96 values, for the same reason the committed alphabet already gives (not diluting every
      other token's own weight to nothing).

   f. Plain text, a short run of ordinary printable bytes, as its own token - kept, mixed with the
      existing single-byte noise, since "a large share of streams move the fact" (item 4, below)
      is about the tokens above being common enough in a stream, not about removing the noise
      that gives the run its own general-purpose, unanticipated-shape power in the first place.

2. **Every stream run from each of the three starting facts.** Each generated stream (whichever
   of item 1's tokens and the existing single-byte draws it is built from) is prefixed, before
   its own random tail runs, by a short, fixed sequence that puts both the engine and the watcher
   into one of the three facts - cycled deterministically across streams so all three are
   exercised in roughly equal measure, not left to chance: nothing (starts at the engine's own
   default, confirmed `false`/`NoRequest` - task 07's own "Amended 2026-12-21" correction to
   task 02); `\x1b[2 q` for an explicit `Steady`; `\x1b[?12h` for an explicit `Blinking`. Under
   the existing comparison rule, unchanged (item 5 below), this alone turns most of the run's own
   streams into ones that can actually fail: a `Steady` or `Blinking` prefix means the random
   tail's own job is no longer "assemble a dispatching sequence from nothing" (astronomically
   rare, as both task 07's own builder's comments and the reviewer's count already show) but
   "fail to disturb, or wrongly disturb, a fact already in place" - a much lower bar, and the one
   every one of the four controls in item 6 actually needs cleared to be caught by the run rather
   than only by a named test.

3. **Comparison after every chunk, not only at the end.** Each stream is still fed the two ways
   task 07's own committed code already has (whole, in one `Terminal::write` call; split once at
   a seeded-random byte boundary across two calls) - and, newly, a third way: split into a
   seeded-random number of chunks (at least three, where the stream's own length allows it) at
   seeded-random boundaries, one `Terminal::write` call per chunk, with the watcher's fact
   compared against the engine's own `blinking` after every chunk is fed, not only once after the
   last one. A transient wrong assertion a later chunk's own bytes would otherwise overwrite -
   invisible to a check that only ever looks at the final state - is now visible at the moment it
   happens, per the reviewer's own remedy.

4. **The measured coverage floor, asserted by the test itself.** The run asserts, not merely
   reports, a minimum share of its own streams ending on each of the three facts - so a future
   change to the alphabet, the prefixes, or the stream length cannot make this run quietly
   vacuous again without the run itself failing to say so. Proposed floors, to be measured when
   this task is built and adjusted upward (never removed or lowered without a further task
   amendment) once the real numbers are in: at least half of all streams (summed whole-run, across
   the three cycled prefixes) end on a fact other than `NoRequest`; each of the three facts -
   `NoRequest`, `Blinking`, `Steady` - is reached by at least one in roughly seven streams (a
   floor comfortably below an even one-third split, so the assertion does not become its own
   source of flakiness against the generator's own randomness, while still being far above "zero,
   always", the figure this task exists to correct). The assertion lives beside the run itself
   (`randomised_differential_run`'s own body, or its two callers), counts outcomes across the
   whole run rather than per-stream, and fails the test outright if any floor is missed - the
   anti-vacuity mechanism this task is actually for, not a side note.

5. **The strongest comparison the engine allows, said exactly, as a table.** Checked directly
   against the vendored engine and its Rust wrapper before this task's own text was written, not
   assumed: `third_party/ghostty-vt-patched/src/render.rs`'s render-state `Cursor` (`:819-832`)
   exposes `blinking: bool`, `visible: bool`, `password_input: bool`, `visual_style:
   CursorVisualStyle` (`Bar`/`Block`/`Underline`/`BlockHollow` - DECSCUSR's shape component only,
   each value folding that DECSCUSR pair's own blinking and steady style number into one shape, by
   the wrapper's own doc comments, `:863-872`) and a viewport position - nothing else. Separately,
   `ghostty_vt::terminal::Terminal::mode` (`third_party/ghostty-vt-patched/src/terminal.rs:419`,
   already called elsewhere in `crates/kernel/src/terminal.rs` for mouse and bracketed-paste
   modes) can read `Mode::CURSOR_BLINKING` (DEC private mode 12, `terminal.rs:1582`) directly -
   checked against the engine's own source, not a second, independent oracle:
   `third_party/ghostty/src/terminal/render.zig:1036`, `self.cursor.blinking =
   t.modes.get(.cursor_blinking)`, is the exact line that fills the render state's own `blinking`
   field, so `Terminal::mode(Mode::CURSOR_BLINKING)` and `render().cursor().blinking` read the
   identical bit, two ways, not two facts - **accepted by the orchestrator, standing in for the
   owner, as the answer to exactly this question: one oracle, not two.** `visual_style` cannot
   discriminate `Blinking` from `Steady` at all (by construction, per the wrapper's own doc
   comments above) and does not move on a mode-12 toggle either (mode 12 only ever touches the
   `cursor_blinking` bit, never `cursor.style` - `Terminal.zig:459-473`'s own `setCursorStyle`,
   the only writer of `cursor.style`, is reached by DECSCUSR alone), so it adds nothing to this
   comparison. The one field that would add something - `Terminal.zig`'s own terminal-level
   `Cursor.is_default: bool` (`:270`, distinguishing "the emulator's own untouched default" from
   "something explicit was set"), named by pull request 219's own review as the engine's own
   stronger record - is confirmed, by reading, not exposed through the C API at all: grepped
   `third_party/ghostty/src/terminal/c/` and `third_party/ghostty/include/ghostty/vt/` for
   `is_default`, finding only `Style.is_default` (a cell's own style, an unrelated question) and
   nothing for the terminal-level `Cursor`. This is the known ceiling, confirmed rather than
   assumed: exposing it would mean extending the wrapper, a change under `third_party/` out of
   scope for this task, as the reviewer already said.

   So exactly one bit is comparable, and the table is the same shape task 02's own
   one-directional rule already states, written out in full, one row per cell, with the reason
   for each - the rule itself is unchanged by this task, carried exactly as task 02 and task 07
   already state it, with no new exemption:

   | watcher's fact | engine's `blinking` | verdict | reason |
   |---|---|---|---|
   | `Blinking` | `true` | agrees | the program's explicit blinking request is in effect; consistent |
   | `Blinking` | `false` | **contradiction** | the watcher records a blinking request the engine does not hold - a change the engine never made, or one it has since undone with nothing the watcher saw; the intolerable direction, item 7's own rule below |
   | `Steady` | `false` | agrees | the program's explicit steady request is in effect; consistent |
   | `Steady` | `true` | **contradiction** | the watcher holds a steady request the engine has overwritten, or invented one it never made; also the intolerable direction |
   | `NoRequest` | `true` | unconstrained, always passes | the ordinary case (nothing requested, the engine's own default or an untracked mid-request excursion) and a silent, complete miss (a request the watcher never noticed at all) read identically here - "what the comparison cannot see", task 02's own words |
   | `NoRequest` | `false` | unconstrained, always passes | the same as above, the other value - this is also why `?12l`'s own deliberate departure (spec.md) needs no by-name exclusion: it always resolves to `NoRequest`, which this rule never constrains either way |

   No row is added, removed, or exempted by this task - the table is exactly what the existing
   rule already computes; writing it out is what this task adds, so a reader (or a future
   reviewer) does not have to re-derive it.

6. **The four negative controls, as a hard, run-level acceptance criterion.** Each of the four
   defects pull request 219's review reintroduced is run again against the rebuilt run (items
   1-4 above), reverted after, and posted on the pull request before this task is called done -
   not only against the named, hand-written tests, which already catch all four (that review's
   own finding): the run itself, `randomised_differential_run_against_the_real_engine` (or its
   `_large` sibling), must fail on each.

   - **Task 07's own fix fully reverted.** Reachable once item 2's prefixes exist: a stream
     prefixed into `Steady`, whose random tail happens to draw a string-introducer token
     (item 1.d) followed by a raw `0x9B` and a mode-12-set token (item 1.a) - exactly the named
     case's own shape, now assembled from whole tokens rather than needing five independent
     single-byte draws in the exact order, at the odds task 07's own builder worked out
     (`(1/84)^5`) for the single-byte-only alphabet.
   - **Pull request 182 round 2's colon-dispatch bug** (`|| self.saw_colon_separator` dropped
     from `resolve`). Reachable once the round-2 colon token (item 1.c) exists and a stream is
     prefixed into `Steady`: the colon-separated mode-12 token, drawn after the prefix, must
     dispatch nothing in a correct watcher and must not disturb `Steady` - with the bug, it
     wrongly dispatches, clobbering `Steady` to `Blinking`, a `(Steady, blinking==true)`-shaped
     contradiction item 5's table above already fails outright.
   - **Pull request 182 round 1's too-tight parameter cap** (a byte-length or parameter-count
     limit narrower than the engine's own 24). Reachable once the 23-parameter and
     hundred-leading-zero tokens (item 1.c) exist: either, drawn from a `NoRequest` or `Steady`
     start, dispatches mode 12 in the engine and must do so in the watcher too; a too-tight cap
     abandons the sequence instead, producing a miss (`Blinking` expected, `NoRequest` or stale
     `Steady` produced) item 5's table catches from a `Steady` start; a pure miss from a
     `NoRequest` start may also show up as a depressed "ends on `Blinking`" share against the
     coverage floor (item 4), depending on where the measured floor actually lands once this is
     built - the `Steady`-start half above is sound and sufficient on its own regardless.
   - **Task 02's own fallback-guesses-`Steady` bug** (`Unrecognised => Some(Steady)` in
     `into_fact`). Reachable once a stream is prefixed into `Blinking` and its random tail later
     reaches an `Unrecognised` CSI (any malformed shape among item 1's own tokens, or the
     existing single-byte draws, that does not match one of the four recognised dispatches): a
     correct watcher leaves `Blinking` alone; the bug overwrites it to `Steady`, a
     `(Steady, blinking==true)` contradiction (the engine's own `blinking` is still `true`, since
     nothing it recognises changed it) item 5's table fails outright - the same mechanism task
     02's own corpus test already demonstrates this comparison rule catches (task 07's own
     "Amended 2026-12-21" re-run of that control, posted on pull request 219), now reachable by
     the randomised run too once a `Blinking` prefix exists.

   If, once built and actually run, any one of the four still cannot be made to fail the rebuilt
   run - even with items 1-4 above in place - this task says so plainly, for that one control
   alone, with why (what the engine does not expose, or what the generator still cannot assemble
   reliably at a bounded stream count), rather than claiming it is caught. "Why this is sized 5"
   above's own reasoning is why all four are expected to become reachable; it is not a substitute
   for actually running the rebuilt controls and reporting what happens.

7. **The rule for whatever the strengthened run then finds**, unchanged from task 07's own rule,
   carried forward rather than restated differently: any disagreement this run finds beyond what
   it is already built to name (the four controls above, and task 07's own four named differential
   cases) is minimised by hand and kept as a named test. Fixed in this task if the fix is inside
   the watcher's own state machine and small; otherwise named as a residual, in
   `cursor_blink_request.rs`'s own module documentation, with its direction, and acceptable only
   if that direction is tolerable - the watcher misses a blink request, or keeps a steady request
   the engine replaced with blinking. A residual in the other direction - the watcher records a
   change the engine never made, or loses an explicit steady request the engine still holds - is
   not acceptable and must be fixed before this task is called done, even if the fix turns out to
   be larger than this task anticipated: say so plainly on the pull request and report the size
   question to the orchestrator rather than naming an intolerable residual to avoid it. If what the
   run finds outgrows what a fix or a named residual can responsibly absorb inside this task, the
   builder stops and reports, the same standing rule every task in this intent already carries.

   A residual, if one is named, is never a silent exemption inside the run's own assertion (its
   own comparison rule, item 5, carries none, by design): it is a specific, named input or stream,
   excluded from the general run by name, with its own dedicated test that pins the known,
   accepted behaviour - so a future accidental fix, or a future regression past it, is still
   visible, the same way `?12l` is already excluded from task 02's own differential test by name,
   with its own direct test, rather than by a rule the general assertion carries silently.

8. **Determinism, bounds, and the larger run - unchanged; the bounded run's own time budget.** The
   seeded, deterministic `Lcg`; the `#[ignore]`d larger run and its own `just` recipe
   (`test-cursor-blink-differential-control`); the kernel's own standing rule against reading a
   clock itself - all stay exactly as built by task 07, nothing here reopens them. The bounded run
   (`just test`/`just check`'s own tier) is measured again once this task's own generator,
   prefixes, and per-chunk comparison are in place, and the measured time is posted on the pull
   request, kept inside the same order of magnitude already established for this tier
   (comfortably under a second or two, task 07's own standing limit, unchanged) - if the richer
   generator and the extra chunk comparisons push it meaningfully higher, the bounded run's own
   stream count or length is the dial to turn to stay inside that tier, not a reason to weaken the
   per-chunk comparison (item 3) or the coverage floor (item 4) this task exists to add.

## Standing limits

- Run project commands only through `just`; never run Zig by hand, and never edit anything under
  `third_party/`.
- No `unsafe`; no new workspace dependency, including no `rand` crate for the generator - extend
  the existing deterministic `Lcg` instead.
- This task rewrites `weighted_alphabet`, `random_stream`, `randomised_differential_run`, and the
  two tests that call it, in place - it does not add a second generator or a second pair of tests
  alongside the ones task 07 already built.
- No further change to `cursor_blink_request.rs`'s own state machine is anticipated by this task's
  own text - if item 6 or item 7 finds a disagreement that needs one, item 7's own rule governs it,
  not a licence to redesign the watcher.
- Never paste raw environment output or raw failing test output into a commit, pull request or
  comment.
- The branch and the task document come only from `asdlc` (`asdlc task start the-cursor-animates-
  by-default/10-a-differential-run-that-can-fail`, never a branch or file made by hand);
  frontmatter is never hand-edited.
- Every skill this task's own work touches is followed in full, with the orchestrator standing in
  for the requester wherever a skill would otherwise ask the requester something - in particular
  the `testing` skill before writing or changing any test, and before this task is called done.
- This task delivers no requirement (confirm with `asdlc requirement list`, not assumed).
- The tree is never edited while `just check` is running.
- Anything found beyond this task's own text, or beyond `the-cursor-animates-by-default`'s plan
  and spec, stops work and is reported rather than built around - the task document or the spec
  is amended first, by its own pull request.
- The pull request's push is verified before this task is called done (e.g. `gh pr view <n> -R
  bruk-io/steg --json headRefOid,changedFiles`).

## Done when

- The generator emits whole tokens (item 1's own enumeration, including pull request 182's own
  named malformed and boundary shapes, cited by review round) interleaved with the existing
  single-byte draws, at least as often as any one single byte is drawn.
- Every generated stream is prefixed into each of the three starting facts (`NoRequest`,
  `Steady`, `Blinking`) in turn, cycled deterministically across streams.
- Each stream is compared after every chunk it is split into (a seeded-random number of chunks at
  seeded-random boundaries, at least three where the stream's own length allows it), not only
  once at the end, in addition to the whole-stream and single-random-split comparisons task 07's
  own code already has.
- The run asserts a minimum, measured coverage: at least half of all streams end on a fact other
  than `NoRequest`, and each of the three facts is reached by at least the floor item 4 states (or
  a higher one, measured and substituted once real numbers are in) - asserted by the test itself,
  not merely reported. **Corrected, 2026-12-21** (see "Amended 2026-12-21" below): met by a
  different statistic than the one stated above, found wrong by the first review round - the
  floor now asserts that at least one in four streams end on a fact different from their own
  starting prefix's (`moved`), and that each of the three facts is arrived at, from a different
  starting fact, by at least one in twenty-five streams (`arrived_at`), with the required
  demonstration (the generator reduced to single bytes, prefixes kept, fails the floor) posted on
  the pull request.
- The strongest comparison the engine's existing wrapper allows is used, written out as the table
  in item 5, with no stronger oracle invented and the one checked for
  (`Terminal.Cursor.is_default`) confirmed, by reading, not exposed through the C API at all -
  named as a ceiling, not worked around.
- All four named negative controls (task 07's own fix reverted; pull request 182 round 2's
  colon-dispatch bug; pull request 182 round 1's too-tight parameter cap; task 02's own
  fallback-guesses-`Steady` bug) each make the rebuilt run itself fail, not only a hand-written
  test, posted on the pull request, then reverted - any one of the four that still cannot be made
  to fail the run is named plainly as such, with why, rather than claimed.
- Any disagreement this run finds beyond the above is resolved per item 7's rule: fixed in this
  task, or named as a residual in the module's own documentation with its direction and its own
  narrow exclusion and pinning test, never in the intolerable direction; findings that outgrow
  this task are stopped and reported rather than absorbed.
- The bounded run's own measured wall time is posted on the pull request and stays inside the same
  order of magnitude already established for this tier; the `#[ignore]`d larger run and its own
  `just` recipe are kept, unchanged in shape, re-measured if their own time changed materially.
  **Corrected, 2026-12-21** (see "Amended 2026-12-21" below): the bounded run's own stream count
  and length changed (3,000/24 to 1,500/10), per item 8's own licence to turn that dial - met as
  stated. The large run's own stream count and length also changed (150,000/32 to 100,000/14) -
  a real departure from "kept, unchanged in shape", not covered by item 8's licence as stated;
  accepted by the orchestrator below for the measured reason given.
- `just test -p steg-sdk -p steg-kernel -p steg-server` passes (or whatever `just show-affected`
  selects for the real diff). `just check` passes on this task's own branch, built on top of
  task 07.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, and both are
  posted on the pull request, along with the pull request's own verified push.

## Amended 2026-12-21: what pull request 229 actually built, where it departs from the text above

Built as pull request 229 (head `7686dbac63eb1ed0c43e0fed3c428d75ab590149`), reviewed clean in
two rounds
(https://github.com/bruk-io/steg/pull/229#issuecomment-7923610414 and
https://github.com/bruk-io/steg/pull/229#issuecomment-7924678193). Four departures, recorded here
so this document matches what is accepted.

**1. The coverage floor (item 4) is a different statistic than the one proposed above.** This
task's own text asked for a floor stated as absolute end-fact shares: "at least half of all
streams (summed whole-run, across the three cycled prefixes) end on a fact other than
`NoRequest`; each of the three facts ... is reached by at least one in roughly seven streams."
The first review round showed that statistic is satisfied by the three fixed starting-fact
prefixes alone, before the random tail does anything: the reviewer's own instrumented run, with
the generator's whole-token loop disabled (single random bytes only) but the prefixes kept
exactly as committed, counted 506 streams ending on `NoRequest`, 498 on `Blinking`, 496 on
`Steady`, of 1,500 - each close to an even third, comfortably clearing both the proposed "at
least half end on non-`NoRequest`" and "one in roughly seven per fact" floors, with the random
tail essentially uninvolved. Found by review, not by the builder.

What is accepted instead (`Coverage::assert_floor`, `crates/kernel/src/terminal.rs`): the floor
measures the random tail's own effect relative to each stream's own starting fact, not an
absolute share. `moved` counts how many streams end on a fact different from their own prefix's;
`arrived_at[fact]` counts, of those, how many arrive at each of the three facts specifically from
a different starting fact. The code asserts `moved` is at least one in four streams of the whole
run, and each `arrived_at[fact]` is at least one in twenty-five streams of the whole run. Measured
at the final commit, both runs consistent with each other: the bounded run (1,500 streams) has
967 streams (64.5%) move, arriving at `NoRequest` 229 times (15.3%), `Blinking` 450 times (30.0%),
`Steady` 288 times (19.2%); the large run (100,000 streams) has 66,544 streams (66.5%) move,
arriving at `NoRequest` 16,700 times (16.7%), `Blinking` 30,363 times (30.4%), `Steady` 19,481
times (19.5%). The required demonstration, posted on the pull request and reproduced by the
second review round: with the generator reduced to single bytes (the whole-token loop disabled)
but the three prefixes kept exactly as committed, only 6 of 1,500 streams (0.4%) ever move off
their own prefix's fact, and the floor fails; restored, it passes.

**2. The run sizes.** This task's own "Why this is sized 5" cites task 07's committed figures,
confirmed at task 07's own merged commit (`7428e48d`,
`crates/kernel/src/terminal.rs`): the bounded run at 3,000 streams of length 24, the large run at
150,000 streams of length 32. The accepted build, confirmed at this task's own final commit,
reads 1,500 streams of length 10 (bounded) and 100,000 streams of length 14 (large). The bounded
change is sanctioned directly by item 8's own licence to turn the stream-count-or-length dial to
stay inside the same time budget: the builder measured 0.79-0.98s across several isolated runs,
inside the existing "comfortably under a second or two" tier. The large run's change is not
covered by item 8's own text, which says that run is "kept, unchanged in shape" - a real
departure, made because the richer per-stream work (whole tokens, three comparison ways) would
have pushed the committed 150,000/32 well past a minute; the builder measured the accepted
100,000/14 at 56.8-58.0s (two measurements, before and after the `transition_escape` fix below),
in the same order of magnitude as pull request 219's own measured 62.8s for the old generator's
150,000/32.

**3. The watcher fix.** The run found a real disagreement in the intolerable direction (item 5's
own table): a byte in `0xA0..=0xFF` arriving immediately after a lone `ESC` fell back to
`Ground` instead of leaving the scan waiting in `Escape`, so a RIS (or any other recognised
escape) arriving right after it was never seen at all - minimised to `\x1b[1 q\x1b\xA0c`. Fixed in
`transition_escape` (`crates/kernel/src/cursor_blink_request.rs`), under item 7's own provision
for the intolerable direction: small, inside the watcher's own state machine, reusing the
`anywhere_high_byte` partition `transition_csi` and `transition_string` already share. Pinned by
the unit test `cursor_blink_request::tests::a_byte_in_the_group_3_high_range_right_after_a_lone_escape_leaves_a_pending_ris_recognised`,
and by two differential tests in `terminal.rs`:
`a_group_2_high_byte_right_after_a_lone_escape_restarts_a_csi_and_dispatches_mode_12_set` and
`a_group_3_high_byte_right_after_a_lone_escape_leaves_a_pending_ris_recognised`.

**4. The recorded ceiling.** This comparison cannot see a mode-12 reset wrongly recorded as
`Steady`: mode 12 only ever touches the engine's own `cursor_blinking` bit, never `cursor.style`,
so a mode-12 reset always leaves the engine's own `blinking` reading `false` regardless - and
`(Steady, blinking == false)` is the table's own agreement row, identical to what a correctly
resolved `NoRequest` produces against the same, unconstrained value. Guarded instead by two
hand-written tests, named by `cursor_blink_request.rs`'s own module documentation:
`mode_12_reset_alone_is_no_request` and `cnorms_own_bytes_resolve_to_no_request` (both pre-dating
this task; this task added only the module-doc paragraph naming them against this ceiling).
Closing this ceiling - asking the vendored engine directly what a program last requested, instead
of watching for it - belongs to the parked intent `ask-the-engine-what-the-cursor-was-asked`, not
reopened or waited on here.

**The orchestrator's decision, standing in for the owner, 2026-12-21.** All four departures are
accepted as built: the rewritten `Coverage` floor's own intent (a floor that fails outright if
the run goes vacuous again) is unchanged by the fact it now measures a different statistic, and
the rewrite strictly dominates the one proposed above for that purpose; the large run's own
shape change is not covered by item 8's own licence, which names that dial for the bounded run
only - accepted here as an uncovered departure, for the measured reason given above, not as
something item 8 already licensed; the `transition_escape` fix is exactly what item 7's own
provision for the intolerable direction anticipates; and the mode-12-reset ceiling is a
confirmed limit of what the engine's wrapper exposes, not a gap in this task's own work. Pull
request 229 stands as built and reviewed; nothing here reopens it.
