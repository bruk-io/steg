---
kind: intent
author: Bruk Habtu
parent: the-cursor-animates-by-default
---
# Intent: Ask the engine what the cursor was asked

## Problem

`the-cursor-animates-by-default`'s R5 ("A program's explicit request for a steady cursor
(DECSCUSR 2, 4 or 6) is honoured, even though the default is now to animate") needs to know
what a program last asked of the cursor's blink. The vendored terminal engine already tracks
part of that fact itself - `cursor.is_default: bool` (`third_party/ghostty/src/terminal/
Terminal.zig:271`), set by `setCursorStyle` (`:459-463`) whenever a DECSCUSR sequence arrives -
but never surfaces it through `ghostty-vt-patched`'s public API: every getter that crate exposes
(`cursor_x`/`cursor_y`, `is_cursor_visible`, `cursor_visual_style`, `Snapshot::cursor()`) reports
only `visible`/`blinking`/`shape`, none of which tells a DECSCUSR 0 or absent from an explicit
2/4/6 apart (spec.md, "The program's own choice (R5's fact), decided").

An earlier draft of `the-cursor-animates-by-default`'s own spec named two candidates for this
fact: patching `ghostty-vt-patched` to expose `cursor.is_default` through a new FFI selector, or
a narrow kernel-side watch of the same bytes already flowing through `write()`. Bruk decided,
2026-12-20, relayed by the orchestrator: "have the kernel watch the escape sequences itself."
The FFI-patch candidate was declined, not merely left unbuilt, and `third_party/` has not been
touched by this intent's own work since (spec.md, same section).

That decision bought a second, hand-written parser against the vendored engine's own grammar
(`crates/kernel/src/cursor_blink_request.rs`), run alongside the real engine on every byte the
kernel writes. Of this intent's nine tasks, five exist only because of that one choice - the
watcher needs a correctness proof and a speed fix a direct read would not: 01 (the watcher
itself, done), 08 and 09 (its two fast paths, both done, built once wiring it in cost too much),
02 (the wiring and the differential proof against the real engine, built and about to merge),
and 07 (fixing the one disagreement task 01's third review round found, not yet built -
`asdlc task list the-cursor-animates-by-default` reports it `waiting`). The other four - 03 to
06, the fact on the wire, painting, and the `cursor-animation` setting - are not about the
watcher at all, and none of them is built yet either: the visible feature this intent exists
for, R1 ("A focused, visible block cursor dissolves whether or not the program has asked for
it"), has not been reached.

What building and proving the watcher cost so far:

- Task 01 (pull request 182) needed three review rounds on the watcher's correctness alone, each
  round finding a different input on which it disagreed with the real engine: a 23-parameter
  mode-12-set sequence and a single parameter padded with a hundred leading zeros (round 1,
  https://github.com/bruk-io/steg/pull/182#issuecomment-7896487551); a colon in a mode-12
  sequence after an explicit steady request (round 2,
  https://github.com/bruk-io/steg/pull/182#issuecomment-7897438195); a raw `0x9B` inside an SOS,
  PM or APC string, or inside a DCS still in its own header, followed by a mode-12 set (round 3,
  https://github.com/bruk-io/steg/pull/182#issuecomment-7898396132).
- The third round's own disagreement is still open today: split out to its own task, 07
  ("differential-run-and-string-state-high-bytes"), rather than fixed inside task 01, and that
  task has not been built yet - no `task/the-cursor-animates-by-default/07-...` branch exists.
  Until it is, the watcher still disagrees with the real engine on that known input: a raw `0x9B`
  mid-string or mid-DCS-header, which the real engine restarts a CSI on and dispatches a mode-12
  set from, and which the watcher currently swallows as string payload instead (task 07's own
  task.md, items 1-2).
- Wiring the watcher into the real write path (task 02, pull request 198) cost roughly double
  the write path's own time on two plain-text panes at first, fixed by one fast path (task 08);
  a second fast path (task 09) was needed once a pre-existing escape-heavy fixture and a
  synthetic colour-heavy one were each found still regressed, by roughly 65% to 105% across the
  four pairings measured. Even with both fast paths, that same escape-heavy fixture
  (`throughput_alternate_screen_redraw_with_no_resize`) still costs about 30% more wall-clock
  time than the write path without the watcher at all (+30.4%, median of five pairings, every
  one of the five between +23% and +33%; +0.230 ms/MiB) - a cost the owner has now accepted as
  known rather than asked to be closed further (pull request 216, amending task 02's own
  task.md, 2026-12-21).

Asked how to proceed on pull request 198's own stopped report, the owner answered, 2026-12-21:
"Lets merge and then add an intent to take on at a later date that looks at 3 as an option."
Option 3, as put to him: reconsider patching the engine - drop the hand-written watcher and ask
the vendored terminal engine directly what the program requested. No per-byte cost at all, but
it means carrying a patch to third-party code, which he chose against earlier, and it would
remove the three merged watcher tasks (01, 08, 09).

What removing them would actually mean, checked against what each one built, not only their
names: the watcher module itself and its direct tests (task 01); its two fast paths and their
own equivalence-proof tests (08, 09), which exist solely to make a per-byte scan cheap enough -
nothing a direct read needs, since it never scans a byte at all; the wiring that calls `observe`
at every `vt_write` site and the test-only accessor that reads it back, and the throughput
pairing built to judge the watcher's own per-byte cost (task 02's items 1-4 and 6), which would
have nothing left to measure once there is no second parser to cost anything; and task 07, not
yet built, whose entire reason - fixing a disagreement between the watcher and the engine -
disappears once there is only one reading of the bytes, not two. One part of task 02 would not
simply disappear: its differential test (item 5) proves two independent readings of the same
corpus agree; with only one reading left, that comparison cannot be kept as built, but the
corpus itself - real escape-sequence transcripts, pull request 182's three named disagreement
cases, DECSCUSR/mode-12/RIS/DECSTR variants - could still drive a direct test of the patched
accessor's own correctness against those same known inputs, in some other form. Whether to keep
it that way is for the spec that takes this up, not decided here.

## Proposed outcome

- This intent's own outcome is a decision, with its evidence - not a build. If the decision is
  to patch, the build itself is specified then, by this intent's own spec and plan, not here.
- A decision is reached on whether to patch the vendored `ghostty-vt` crate - through
  `third_party/ghostty-vt-patched/`, the same pattern already carrying one patch today
  (`TASK-1.79`'s OSC 133 semantic-prompt event) - to expose what a program asked of the cursor's
  blink directly, instead of maintaining the hand-written watcher.
- If patching is chosen: the watcher module (`crates/kernel/src/cursor_blink_request.rs`), its
  own tests, task 07 (not yet built), and anything else still unbuilt that exists only for the
  watcher, are removed - proved safe to remove by the same differential evidence the watcher
  itself was proved correct by (task 02's own differential test against the real engine), not
  removed first and proved after. `the-cursor-animates-by-default`'s own requirements, R5 among
  them, stand unchanged throughout; only how R5's fact is produced changes.
- If patching is not chosen, the watcher, its fast paths, and the accepted ~30% cost on
  escape-heavy output stand as they are.

## Affected users and systems

- Bruk, who will decide whether and how this is taken up.
- The watcher (`crates/kernel/src/cursor_blink_request.rs`), its direct tests (task 01), its
  differential tests and randomised run (tasks 02 and 07), and its two fast paths (tasks 08 and
  09).
- The vendored terminal engine, `third_party/ghostty` (where `cursor.is_default` and the
  cursor-blinking mode are tracked), and the Rust wrapper crate it is patched through today,
  `third_party/ghostty-vt-patched`.
- `the-cursor-animates-by-default`'s own requirements, R1-R7, in particular R5.

## Constraints

- `the-cursor-animates-by-default`'s own behaviour requirements (R1-R7) stand; nothing about
  what the cursor does changes as a result of deciding this.
- Nothing already built is removed until its replacement is proved by the same differential
  evidence the watcher itself was proved by.
- Nothing in the current chain of accepted and in-flight work waits on this intent; it is taken
  up at a later date, by the owner's own choice, 2026-12-21.

## Open questions

### Q1: What exactly would the engine have to expose, and is the fact this intent needs still there to expose once a sequence is applied?

Checked so far, read-only, as a starting point, not a full answer: `cursor.is_default` is set
only by `setCursorStyle` (`Terminal.zig:459-467`), which DECSCUSR alone calls. Mode 12's own
`CSI ? 12 h`/`l` (dispatched through `stream.zig:2167-2201`'s generic `set_mode`/`reset_mode`
path to `stream_terminal.zig:1995`'s `setMode`) sets the separate `cursor_blinking` mode bit
directly and never touches `cursor.is_default` at all - confirmed by reading `setMode`'s own
body in full. So a patch that exposes `cursor.is_default` alone would not, by itself, reproduce
the three-way fact (`NoRequest`/`Blinking`/`Steady`) the watcher's wire shape carries today,
which spec.md already treats mode 12 and DECSCUSR's `is_default` as two different things the
watcher must not conflate. What the engine would actually have to expose - `is_default` alone,
`cursor_blinking` alongside it, or something else - is not yet answered.

### Q2: Can the fact be had without a patch at all?

Not checked here: whether a future version of `ghostty-vt`, or an existing but unused part of
its current public interface, already carries an accessor or callback this intent has not
found. Start from the same two files spec.md already read once for a different purpose,
`ghostty-vt-patched/src/terminal.rs` and `render.rs` - every getter either exposes was checked
exhaustively then, and no accessor for `is_default` or the cursor-blinking mode was found.

### Q3: If a patch is needed, how large is it, and how is it carried across an upgrade of the vendored engine?

`third_party/README.md`'s own `ghostty-vt-patched/` section already carries one patch
(`TASK-1.79`'s `semantic-prompt.patch`, one file, re-verified there by diffing against a fresh
pristine copy and by re-applying the patch to reproduce the vendored file byte for byte) as a
precedent for the mechanics. What the repository's own rules say about editing `third_party/`:
each of this intent's own tasks (01, 02, 07, 09) repeats the same standing limit, "never edit
anything under `third_party/`"; `.claude/rules/kernel.md` separately says "Never run Zig by hand
inside `third_party/`: a direct build there writes into the vendored tree." Neither is a
blanket repository rule against ever patching vendored code - `ghostty-vt-patched/` is exactly
that, done once already - so this intent's own earlier choice to decline the FFI-patch candidate
(spec.md, "The program's own choice (R5's fact), decided") was a deliberate judgement for this
case, not a rule being followed. Not checked here: how large a patch answering Q1 would actually
be, or how it would be re-applied across a future bump of `ghostty-vt`'s own pinned version
(`third_party/README.md` already names one such bump, to 0.9.0, considered and declined for an
unrelated reason).

### Q4: Besides the watcher module and task 07, what else exists only for the watcher and would go with it?

The Problem and Proposed outcome above name the watcher module, its own tests, and task 07 by
name. Not checked here: whether anything else in the tree - a fixture, a scenario, a doc
reference - exists solely to support the watcher and would need removing alongside it, rather
than staying for some other reason.
