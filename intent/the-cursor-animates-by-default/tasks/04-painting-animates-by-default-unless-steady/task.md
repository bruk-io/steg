---
kind: task
step: 3
delivers: [R1, R5, R6, R7]
depends: [03-the-fact-on-the-wire]
size: 5
---
# Task: Painting animates by default, unless the fact says steady

## Why this is sized 5, and not split further

This is plan.md's Step 3, delivering R1, R5, R6 and R7 together, in the same pull request -
never R1 before R5. The plan's own "Order differs from the spec's own slices" note says why:
the owner was offered the interim state where the cursor animates regardless of an explicit
steady request, and declined it, 2026-12-20, relayed by the orchestrator ("im not looking to
get this sooner") - `main` must never carry that state even briefly between two merged pull
requests, so this task does not split the gate change from the fact that makes R5 hold.

The scenario and capture work (item 4-5 below) is not its own task either, for the same
shape of reason: the gate change and the scenario re-capture are the proof of each other. A
pull request that changed the gate without re-capturing the scenarios would leave `main` with
stills that no longer match the cursor's real behaviour, undetected; a pull request that
only re-captured stills with no gate change would have nothing new to capture. Read `asdlc
requirement show the-cursor-animates-by-default.R1` and `.R5` first - this task delivers
both, and neither holds independently of the other or of the scenario proof. This is "real
work in building and testing" across several files (the gate, its table test, the design
citation, nine scenario files), with no deep unknown left in any of them - the approach is
clear throughout, which is why it stays a 5 rather than an 8.

## What to build

**Not started until task 07 is `done`, added 2026-12-20.** `the-cursor-animates-by-default/
07-differential-run-and-string-state-high-bytes` (depending on task 02) carries pull request
182's third review's own finding - a raw C1 byte inside an SOS, PM or APC string, or inside a
DCS still in its own header, restarting a sequence in the engine and not in the watcher - and
whatever its own randomised differential run finds beyond it, each either fixed there or named
as a residual with its direction, per the orchestrator's own decision on that review. This task
is the first one where that fact reaches painting at all (through task 03's wire change), which
is the point any such disagreement - tolerable or not - first becomes something a program or a
person could actually see on screen, not only in a kernel test. This task must not start before
task 07 shows `done` (`asdlc task list the-cursor-animates-by-default`). `asdlc` has no means of
its own to add a dependency to an already-cut task's frontmatter (`asdlc task --help` lists only
`list`/`new`/`show`/`start`, confirmed directly, no edit or depend verb) - this is a body note
for whoever starts this task to read, not a frontmatter change, and the order it states is
enforced by that reading, not by `asdlc branch check` or any other tool.

**Also not started until `10-a-differential-run-that-can-fail` is `done`, added 2026-12-21.**
Pull request 219's own review (https://github.com/bruk-io/steg/pull/219#issuecomment-7920700530)
found task 07's own randomised differential run vacuous at both committed scales: it never once
exercised a pair its own comparison rule could fail, so task 07's own named cases are the only
confirmed check this watcher has had against the real engine beyond what task 01's own direct
tests cover by hand. `the-cursor-animates-by-default/10-a-differential-run-that-can-fail`
(depending on task 07) is the task that makes the randomised run actually able to fail, and
carries the rule for whatever it then finds, fixed or named as a residual with its direction, the
same way task 07's own text already described for its own run before the vacuousness was found.
Task 07 being `done` is no longer enough on its own: this task is the first one where the
watcher's own fact reaches painting at all, the point any disagreement first becomes something a
program or a person could see on screen, and task 10 is now the actual check on the watcher's own
correctness before that happens, not task 07's run as committed. This task must not start before
`10-a-differential-run-that-can-fail` also shows `done`. As above, `asdlc` has no means of its own
to add a dependency to an already-cut task's frontmatter - this is the same kind of body note for
the same reason, not a frontmatter change.

**Work in flight, check before starting, not only before opening the pull request.**
`drawing-defects-seen-on-first-use` task 04 (hollow-cursor colour, pull request 167) was
about to merge as this plan was written, and task 03 (padding) follows it; both touch
`crates/app/src/terminal_element.rs`'s `paint_cursor`/`terminal` functions (a new `cursor_
paint_colour` function and an `unfocused_outline_colour` parameter; an origin-computation
change) without touching `cursor_paint_plan`'s own signature or gate. Re-read the file as
`main` has it the moment this task starts, not by the line numbers below (read 2026-12-20,
before either merged), and say on the pull request which state was found.

1. `cursor_paint_plan` (`crates/app/src/terminal_element.rs:496-526` as read 2026-12-20)
   drops its `blink_requested: bool` parameter and gains `steady_requested: bool` in its
   place - the fact tasks 01-03 built, read by the caller (`paint_cursor`) as `matches!
   (cursor.blink_request, BlinkRequest::Steady)`. Its gate (`:515`) becomes:
   ```rust
   if focused && !steady_requested && !reduce_motion && !ended {
       return CursorPaint::Dissolve;
   }
   ```
   No `animation_enabled` term yet - the `cursor-animation` setting does not exist until
   task 06, which adds it as this gate's fourth input. This task animates by default,
   honours an explicit steady request, and nothing else - exactly R1 and R5 together, no
   more. The `!visible` check, the non-`Block` shape arms, and the `!focused` arm are
   untouched, read in the same order as today, above this one branch (R7).

2. `cursor_paint_plan_matches_the_engineers_own_table` (`:1726-` on) replaces `blink_
   requested` with `steady_requested` in `EVERY_COMBO_OF_THREE` (`:1714`, still three inputs
   for the focused-`Block` case) and asserts `Dissolve` whenever `!steady_requested &&
   !reduce_motion && !ended`, `Steady` otherwise; the unfocused and non-`Block` rows are
   unchanged, still asserting `Hollow`/`Underline`/`Bar` regardless (R7's own regression
   guard, carried forward unedited). Negative control: restore the old `blink_requested &&`
   form, dropping `steady_requested` entirely, confirm an explicit DECSCUSR 2 row now
   dissolves, then revert before committing. Post the before/after on the pull request.

3. **The design artifact** (read directly through the Artifact tool, never rendered or
   screenshotted, and never taken on the spec's or plan's report of it):
   `https://claude.ai/artifact/Ex9HHnDNY8C8fxV6BR4WVZ`, `project/Atoms.dc.html`, the Cursor
   atom's own "Rules" list. Quote its third sentence verbatim on the pull request. This
   task's own change is to that sentence's default only (spec.md's area of concern C1,
   decided 2026-12-20, "keep animate by default" - R1 stands exactly as written, with no
   further change arising from that concern). State plainly, as C1 also records: the
   artifact's own sentence is now wrong, and is owed a change by its owner (Bruk), never by
   this task - decision-10 means the artifact is changed only by him or on his explicit
   instruction; this task edits no artifact and files no decision record (decision-10 itself
   does not change either). The reviewer opens the same artifact through the Artifact tool,
   reads the Cursor atom's Rules list, and confirms this task's gate matches the first two
   sentences (the dissolve's own look, and its 1.4s cycle: whole ~600ms, out 250ms, empty
   300ms, back 250ms) left unchanged, before approving.

4. **Scenarios.** Confirm every file `crates/app/scenarios/` holds on `main` as this task
   starts with `git ls-tree -r --name-only HEAD -- crates/app/scenarios/`, rather than
   trusting plan.md's own eight-file table blindly, in case another task added or removed
   one since:

   | Scenario | Treatment | Why |
   |---|---|---|
   | `cursor-dissolve.toml` | Unchanged - re-captured and diffed | Already sends an explicit `printf '\e[1 q'` before any idle wait; confirm byte-identical. |
   | `focus-change-dissolve.toml` | Unchanged - re-captured and diffed | Same reason. |
   | `echoed-keys.toml` | Add an explicit steady request (`printf '\e[2 q'`) to `program`, before `exec cat`, the same place `cursor-dissolve.toml`'s own `printf` sits | About cursor position, not animation; keeps every still byte-identical under the new default. |
   | `scrollback.toml` | Same edit, same reason | About scrollback paging, not animation. |
   | `mouse-report.toml` | `program`'s existing `printf '\033[?1006h\033[?1002h'` gains a steady request as its own first bytes: `printf '\033[2 q\033[?1006h\033[?1002h'` | About mouse reports; `stty raw -echo` already precedes it, so this is output-only and unaffected by echo. |
   | `mouse-alt-screen-arrow-keys.toml` | `printf '\033[2 q\033[?1049h'` | Same reasoning. |
   | `mouse-alt-screen-arrow-keys-decckm.toml` | `printf '\033[2 q\033[?1049h\033[?1h'` | Same reasoning. |
   | `mouse-release-outside-grid.toml` | `printf '\033[2 q\033[?1006h\033[?1002h'` | Same reasoning (`stty raw -echo` precedes it, same as `mouse-report.toml`). |
   | `cursor-animates-by-default.toml` (new) | Built for this task | Proves (a) a fresh pane that sends no cursor request animates once idle and focused (R1), and (b) `cnorm`'s own bytes (`\E[?12l\E[?25h`), injected through `Step::PaneInput`, resolve to `NoRequest`, not `Steady` - the cursor animates again afterward (R5's own correction). |

   For the two unchanged and six edited scenarios, run each with `just capture-scenario
   <name>` before and after this task's own commit and diff the stills byte for byte before
   claiming "unchanged" or "byte-identical" - never computed and trusted blind, matching the
   repository's own stated norm (`focus-change-dissolve.toml`'s own comment: "confirmed
   directly... not computed and trusted blind"). For the new scenario: `program` is `sh -c
   "stty -echoctl; exec cat"` (the same `echoctl`-off technique `echoed-keys.toml` already
   uses - with `echoctl` on, a lone `ESC` echoes back as the two visible characters `^[`
   instead of the real byte). Check whether the scenario loader passes a `\u001B` byte
   through `Step::PaneInput` unmangled before relying on it; if it does not, fall back to the
   pane's own `program` sending the bytes itself through `printf`, the same technique
   `cursor-dissolve.toml` already uses.

5. Capture evidence for every scenario above - all nine named, plus any other scenario file
   found in step 4 that this table did not name - published on this task's own pull request's
   `evidence/pr-<n>` branch, embedded in the pull request body by raw URLs pinned to that
   commit. The app is never launched in a window for this: every image comes from `just
   capture-scenario <name>` (headless), and every still is looked at before it is published,
   to confirm it shows only the scenario's own text, nothing else.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard, other than through `just capture-scenario`.
- Run project commands only through `just`; never run Zig by hand, and never edit anything
  under `third_party/`.
- Never paste raw environment output or raw failing test output into a commit, pull request
  or comment.
- The design artifact (https://claude.ai/artifact/Ex9HHnDNY8C8fxV6BR4WVZ) is read only,
  through the Artifact tool - never rendered, screenshotted, or edited. Its own Cursor-atom
  sentence stays wrong until its owner changes it; this task does not touch it and files no
  decision record.
- Stills go on this task's own `evidence/pr-<n>` branch, embedded in the pull request by raw
  URLs pinned to that branch's commit, never edited in place afterward; every already-
  published `evidence/pr-<n>` branch on another task is left untouched.
- Both the builder and the reviewer need the Artifact tool to read
  `https://claude.ai/artifact/Ex9HHnDNY8C8fxV6BR4WVZ` - say so when staffing this task; an
  agent without it cannot do step 3 or confirm it on review.
- The branch and the task document come only from `asdlc` (`asdlc task start
  the-cursor-animates-by-default/04-painting-animates-by-default-unless-steady`, never a
  branch or file made by hand); frontmatter is never hand-edited.
- Every skill this task's own work touches is followed in full, with the orchestrator
  standing in for the requester wherever a skill would otherwise ask the requester something
  - in particular the `testing` skill before writing or changing any test, and before this
  task is called done.
- Read `asdlc requirement show the-cursor-animates-by-default.R1`,  `.R5`, `.R6` and `.R7`
  before starting - this task delivers all four.
- The tree is never edited while `just check` is running.
- Anything found beyond this task's own text, or beyond `the-cursor-animates-by-default`'s
  plan and spec, stops work and is reported rather than built around - the task document or
  the spec is amended first, by its own pull request.
- The pull request's push is verified before this task is called done (e.g. `gh pr view <n>
  -R bruk-io/steg --json headRefOid,changedFiles`).

## Done when

- `cursor_paint_plan` takes `steady_requested: bool` in place of `blink_requested: bool`,
  and its gate dissolves whenever focused, not steady-requested, not reduce-motion, and not
  ended - with no `animation_enabled` term yet.
- `cursor_paint_plan_matches_the_engineers_own_table` is rewritten for the new input and
  passes; its negative control (restoring `blink_requested`) was run, shown to fail on an
  explicit-DECSCUSR-2 row, and reverted - posted on the pull request.
- The pull request quotes the design artifact's Cursor-atom Rules list verbatim (read
  through the Artifact tool), states this task changes only the third sentence's default,
  and states that the sentence itself is now owed a change by its owner, not by this task.
  The reviewer confirms this against the artifact, through the Artifact tool, before
  approving.
- Every scenario file present on `main` when this task starts is accounted for in the table
  above (confirmed by `git ls-tree`, not assumed to be the same eight the plan named) - each
  either unchanged-and-reconfirmed or edited with its own one-line steady request, and the
  new `cursor-animates-by-default.toml` exists and proves both (a) and (b) above.
- Every scenario's stills are re-captured, looked at before publishing, and posted on this
  task's own `evidence/pr-<n>` branch with raw URLs pinned to that commit - the "unchanged"
  scenarios' stills shown byte-identical before/after, the edited ones' stills shown
  byte-identical before/after their own one-line `printf` addition, and the new scenario's
  stills shown as the proof of (a) and (b).
- For every one of the six edited scenarios, each still's before/after byte-identity is
  confirmed by a file hash (e.g. `shasum`), not by eye alone, and the pull request states the
  matching hash pair per scenario.
- The pull request names whichever state (`drawing-defects-seen-on-first-use` task 04
  merged or not, task 03 merged or not) `terminal_element.rs` was in when this task started.
- `just test -p steg-app` passes. `just check` passes on this task's own branch, built on
  top of task 03.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, and both are
  posted on the pull request, along with the pull request's own verified push.
