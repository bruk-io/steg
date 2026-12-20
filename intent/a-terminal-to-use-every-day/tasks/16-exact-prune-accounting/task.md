---
kind: task
step: 3
delivers: [R4]
depends: [15-top-row-identity]
size: 5
---
# Task: kernel: Terminal::write infers exactly how many rows a prune retired, even when the same call also regrows past it

## What to build

This task is sized 5, not split: the write-path change (one function,
`Terminal::write`) and the tests that prove it are one indivisible fix, the same reasoning
tasks 03 and 15 already used for not splitting a one-function kernel change - splitting the
property tests out from the change they prove would mean landing half a fix.

Found reviewing pull request 133 ("a-terminal-to-use-every-day/15-top-row-identity"), by the
reviewer's own stress-testing, not by this task's own first draft: `Terminal::write`
(`crates/kernel/src/terminal.rs`) infers how many rows a write pruned from the difference
between `total_rows()` read once before the call and once after. A single `write` that both
prunes scrollback and writes enough further content to regrow `total_rows` back past that same
eviction, before the comparison ever happens, leaves the inferred count smaller than the real
one (or, if growth outpaces it, zero) - `rows_scrolled_off` then falls behind the real floor,
and an id `RowId` already handed out to a client can resolve to different content later, the
exact thing every row id's own invariant ("never reused for different content",
`every_row_id_grows_and_is_never_reused_for_different_content`,
`crates/kernel/src/terminal.rs`) says never happens. No alternate screen is involved - this is
unrelated to and predates pull request 133's own fix (confirmed there: `write` is byte-for-byte
unchanged between `origin/main` and that task's first commit). Read the reviewer's own decisive
reproducer on the pull request (`gh pr view 133 -R bruk-io/steg --comments`, the review's "For
the requester" section): a scratch probe terminal found the real eviction boundary, then one
combined `write()` call spanning it resolved an id to `"line004055"` before the call and
`"line004356"` after - the id stayed live, naming different content, with the kernel never
reporting an error.

**This is not a contrived case, and the error does not self-correct.** The relay thread that
feeds `Terminal::write` reads the pty in up to 64 KiB chunks and forwards each chunk as one
`write` call unchanged (`spawn_relay`, `crates/server/src/pane.rs`, the `buf = vec![0u8; 64 *
1024]` read loop feeding `PaneCommand::PtyBytes`, consumed as `terminal.write(&bytes)`). The
engine prunes a full page at a time, documented as "about 400 KiB"
(`third_party/ghostty-vt-patched/src/terminal.rs`, `set_scrollback_max_bytes`'s own doc) even
when only a line count is configured (`set_scrollback_max_lines`'s own doc: "libghostty prunes
at page granularity, so the actual retained could exceed max by up to one page"). Page bytes
over chunk bytes is roughly 400 KiB / 64 KiB - about one write in six, for a pane at its cap
under continuous output, lands on a call that crosses an eviction boundary - and in a
continuous stream, *every* write also adds rows, by definition. So it is not merely that the
bug fires "sometimes": essentially every eviction-crossing write under continuous output at the
cap mis-counts, each time by however many rows that call's own chunk added before the
eviction's net effect was observed. Because `rows_scrolled_off` is accumulated, not
recomputed from scratch, each mis-count compounds onto the last - the kernel's own floor falls
further and further behind the engine's real one the longer output continues, never catching
back up on its own. That accumulation, not an occasional glitch, is what turns this into the
`RowId` invariant being gone rather than merely bent, and is why this task exists. The existing
kernel test that prunes scrollback
(`every_row_id_grows_and_is_never_reused_for_different_content`) never actually exercises this:
it calls `write` once per short line, so no single call in it ever spans a prune and a regrowth
together - the existing coverage would not have caught this.

### What the engine exposes (read `ghostty_vt`'s own bindings and docs, `third_party/`, not
built or patched)

No cumulative count of rows pruned, or rows ever written, is exposed anywhere:

- The `Event` enum (`third_party/ghostty-vt-patched/src/terminal.rs`, `Terminal::events`) has
  nine variants - `PtyWrite`, `Bell`, `TitleChanged`, `PwdChanged`, `ClipboardWrite`,
  `DesktopNotification`, `ProgressReport`, `RenderHold`, `SemanticPrompt` - none a prune or
  eviction signal.
- Every value `Terminal::get` can read (`GHOSTTY_TERMINAL_DATA_*`,
  `third_party/ghostty/include/ghostty/vt/terminal.h`, 43 tags from `COLS` through
  `MEMORY_USAGE`) includes `TOTAL_ROWS` and `SCROLLBACK_ROWS` - both point-in-time snapshots,
  and `scrollback_rows()` is `total_rows() - rows()` by its own doc, so it carries no
  information `total_rows()` doesn't already give. No tag is a monotonic serial, a generation
  counter, or a cumulative "rows ever written/pruned" total.
- `Terminal::track_grid_ref`/`TrackedGridRef`
  (`third_party/ghostty-vt-patched/src/terminal.rs:366-387`,
  `third_party/ghostty-vt-patched/src/screen.rs:132-268`) is the one piece that turns out to be
  enough, used directly (not as a fallback): `track_grid_ref`'s own doc says the returned
  handle "follows the referenced cell as the terminal's page list is modified: scrolling,
  pruning, resize/reflow" - this task's chosen mechanism, below, not an inference once removed
  from it.

An earlier draft of this task proposed feeding the engine one byte at a time and re-reading
`total_rows()` after each byte, to bound the inference exactly. **That approach is rejected,
not built:** it puts two foreign calls on the output hot path per byte - a 64 KiB pty read
(`spawn_relay`, above) becomes roughly 130,000 calls, on the same path `cat` of a large file
runs through. The approach below replaces it.

### The chosen approach: measure the prune, don't infer it

Anchor a tracked reference on a row the kernel already knows the identity of before feeding a
piece of output, and read where that same reference ends up afterward - since pruning only ever
removes rows from the oldest end, the drop in the anchor's own position, counted from the
oldest kept row, is exactly how many rows were pruned by that piece, whatever else was added
below or above it in the same piece. One anchor and two reads per piece, not per byte:

1. Before the piece: read `self.engine.total_rows()` (the one read this task's write path
   already keeps a copy of today, via `primary_total_rows`) to learn the current bottom
   position, then `self.engine.track_grid_ref(Point::Screen(PointCoordinate { x: 0, y:
   (total - 1) as u32 }))` - the row the kernel already knows the identity of, since it is
   exactly the row `Terminal::top_row`'s own formula (task 15,
   `crates/kernel/src/terminal.rs`) already names as the live screen's own bottom-most content
   at this instant, at absolute identity `rows_scrolled_off + (total - 1)`.
2. Feed the piece through `self.engine.vt_write`, then `drain_events` as today.
3. After the piece: call the tracked reference's own `.point(PointSpace::Screen)`
   (`screen.rs:219-245`). `Ok(None)` means the anchored row no longer has a meaningful value -
   go to the fallback, below. `Ok(Some(coord))` means it survived, at `coord.y` - which, by the
   same addressing `Terminal::page`/`Terminal::top_row` already rely on (position `p` in
   `0..total` names absolute offset `rows_scrolled_off + p`, confirmed by the existing test
   `a_page_spanning_the_seam_between_scrollback_and_the_active_screen_reads_consecutive_rows_
   in_order`), means exactly `(total - 1) - coord.y` rows were pruned beneath it during this
   piece, regardless of whatever was written above it in the same piece. Fold that count into
   `rows_scrolled_off` the same way `write` already accumulates it.

**Confirm this by test, not only by reading the doc comment:** that `PointSpace::Screen`'s own
`y` really is the same zero-is-oldest-kept-row counting `Terminal::page`'s existing formula
uses (feed known content, prune some of it, read the tracked reference back, compare against
`page()`'s own answer for the same row); that a tracked reference really does follow its row
across a page eviction and a reflow (resize), not merely across ordinary scrolling (feed
content past a real eviction boundary with the reference anchored on a row that survives it,
and separately across a row-count-only resize); and what creating, holding and reading one
costs, as part of the throughput budget below - `TrackedGridRef`'s own doc (`screen.rs:161-163`)
says to "use them sparingly for long-lived anchors", which this task's one-per-piece, short-
lived use is not quite either way this task found stated outright, so measure rather than
assume the caution does or doesn't apply. Prefer reusing one `TrackedGridRef` across pieces via
its own `.set()` (`screen.rs:247-267`) over creating and dropping a fresh one every piece, if
the measurement favours it; state which was chosen and why.

### The split bound: keeping the anchor itself safe to rely on

A single piece that writes more new rows than the pane currently keeps can prune the anchor
itself away before the piece finishes - pruning removes the oldest rows first, so if enough new
content arrives in one piece, the engine's post-eviction steady state can end up built entirely
from rows newer than the anchor, which sat at the bottom of the *pre-piece* content. A 64 KiB
pty read can be tens of thousands of newlines, so this is not a remote case.

This kernel's own `Terminal::new` (`crates/kernel/src/terminal.rs:203-222`) configures only a
row cap, not a byte one: `set_scrollback_max_lines(Some(scrollback_lines))` (doc-9 R15, 10,000
by default), with `set_scrollback_max_bytes(None)` explicitly disabling the byte limit, by its
own comment, precisely so "the line limit [is] the only one in force." So the pane's own kept-
row capacity is a row count this task can bound against directly, with no byte-to-row
conversion to guess at: split an incoming buffer into pieces no larger than a conservative
estimate of that capacity, since a piece can add at most one new row per byte of ordinary input
(the same reasoning the rejected byte-by-byte draft already established, kept here for the
upper bound on growth, not for the granularity of reading). State the exact formula chosen,
with its own citations - built from `scrollback_lines` (the pane's own configured R15 limit),
the active viewport's own height (`rows()`), and the "up to one page" of slop
`set_scrollback_max_lines`'s own doc admits (`third_party/ghostty-vt-patched/src/
terminal.rs:772-777`) - and confirm it by test: a piece sized exactly at the chosen bound, and
one byte over it, against a pane actually configured at its cap, checking the anchor survives
the first and is allowed to be lost on the second.

### When the anchor is gone anyway: end the epoch, never guess

If `.point()` reports the anchor gone after a piece - whether the split bound above was
exceeded, or for any other reason - the kernel does not try to recover an exact count by any
other means. It ends the current epoch exactly the way a column-count-changing resize already
does (`Terminal::resize`'s own existing rule, `crates/kernel/src/terminal.rs`): bump `epoch`,
and set `rows_scrolled_off` to a fresh, directly-read `total_rows()` as the new epoch's own
floor - no inference needed, since nothing is carried across an epoch boundary. Every `RowId`
issued before this point becomes unresolvable under `Terminal::page`'s own existing foreign-
epoch rule, never silently reused. This drops the client's held scrollback rows rather than
risking a wrong one - state this plainly as the safe floor this task relies on, not a last
resort to avoid, and require a test that forces it (a piece deliberately larger than the split
bound, or a pane configured with a deliberately tiny cap) and checks the epoch did bump and no
pre-existing id now resolves to anything.

**This closes the residual gap the rejected byte-by-byte draft could only name, not close:** a
single VT operation whose own numeric parameter is enormous (Insert Lines or Scroll Up with a
huge repeat count, `third_party/ghostty/src/terminal/Terminal.zig`'s `insertLines`/`scrollUp`)
completing atomically and evicting more than one page at once no longer needs to be chased into
the Zig parser to rule out, because this mechanism never depends on observing state *during*
one atomic engine operation - only on whether the anchor is still there *after* it, with the
epoch-ending fallback above as the answer either way. Say this explicitly, in `write`'s own doc
comment and on this task's own pull request: the gap is closed, not merely narrowed.

### The byte-by-byte feed: test-only, never shipped

Keep a byte-by-byte reference implementation (feed `vt_write` one byte at a time, re-reading
`total_rows()` after each) only as a differential test oracle, not as production code: run the
same input through both it and the real, anchor-based `write`, and assert they produce
identical resulting identities and content at every checkpoint. This is the simplest
implementation to trust completely (one byte can add at most one row, as established above),
which is exactly why it is worth keeping as the thing the real mechanism is checked against -
never call it from anywhere `write` itself is reachable in production code.

### Throughput budget

Measure, from `crates/server`'s own tests (the kernel may not read the clock itself,
`crates/kernel/clippy.toml`'s `disallowed-methods`, doc-16 R110), writing a large buffer (for
example 50 MB of numbered lines) through `Terminal::write`, before this change and after it, on
two panes: one with scrollback well under its configured cap, and one sitting at or over it -
four numbers in total. If either "after" number is more than 10% slower than its own "before"
pairing, stop and report rather than merging the cost in - do not average the two cases or
report only the better one.

The product spec names no separate throughput number in bytes or rows per second (checked:
`docs/spec/` has no performance document; grepped every spec file for "throughput"/"MB/s"/
"per second", found none) - the number this task is held to is doc-9's own R19: typed input is
drawn into the next frame within 12 ms at the 95th percentile, and "printing a 100 MB file does
not freeze the app or delay input to other panes" precisely because the app caps what it feeds
the emulator in one frame and carries the rest over. A slower `write` directly shrinks how much
the app can feed per 12 ms frame while still holding that cap, which is the product-level reason
the 10% budget above matters, not a number this task invents independently of R19 - cite R19 by
name when reporting the four measurements.

**Stop and report, rather than improvise, if:** the throughput budget above is missed on either
pane; a property test finds the mechanism miscounting in a case the epoch-ending fallback did
not catch (which would mean the addressing assumption confirmed above was wrong, not that the
mechanism itself needs a second heuristic bolted on); or only a change under `third_party/`
could close some other gap this task's own tests turn up.

## What it must make true

- The property this task exists to make hold, for any sequence of writes of any size: a
  `RowId` never names two different rows' content, and every row the pane still retains has
  the identity it was first given. `oldest_row()`, `top_row()` (task 15) and `Terminal::page`
  agree with that at every point this task's tests check.
- A regression test built from the reviewer's own reproducer: a probe terminal finds a real
  eviction boundary (the same technique the reviewer used, not guessed at), then one combined
  `write()` call spanning prune-and-regrowth is shown, before this task's fix, to reuse an id's
  content, and, after it, not to - kept as a permanent test, not a throwaway scratch check.
- A differential test: the same input, fed through both the real anchor-based `write` and the
  test-only byte-by-byte reference implementation, produces identical resulting identities and
  content at every checkpoint.
- A test for the split bound itself: a piece sized exactly at the chosen bound leaves the
  anchor intact against a pane actually configured at its cap; one byte over it is allowed to
  lose it (and is covered by the epoch-ending fallback test below, not left unchecked).
- A test for the epoch-ending fallback: a piece deliberately larger than the split bound (or a
  pane configured with a deliberately tiny cap) bumps the epoch exactly as a column-count resize
  already does, and no id issued before that point resolves to anything afterward.
- A property-style test, seeded and deterministic (the workspace has no `rand` dependency -
  confirmed by grep across every `Cargo.toml`; write a small, self-contained deterministic
  generator rather than adding one, since a new dependency needs its own licence and
  `boundaries.toml` review this task does not ask for): writes a bounded, large number of
  numbered lines (so each row's expected content is known in advance) through a pane sitting at
  its scrollback cap, in randomly sized chunks (mixing many small chunks with occasional large
  ones so the split bound's own boundary and realistic 64 KiB-sized pty reads are both
  exercised), and after every single write, pages every row the terminal currently reports as
  kept (`oldest_row()` through `top_row()`) and asserts its content is exactly the line that id
  was first given - bounded in total size/iterations, not by wall-clock sleeping
  (`testing-rust.md`).
- The same property test, with row-count-only and column-count-changing resizes mixed in at
  random points: a row-only resize must leave every surviving id's content exactly as it was;
  a column-count change ends the epoch (`Terminal::resize`'s own existing rule) and the
  property is then checked fresh within the new epoch, not across it.
- The same property test again, with alternate-screen excursions (entering and leaving mid
  stream, at random points, including entering and leaving inside the same chunk) mixed in
  too: the primary screen's ids must survive every excursion exactly as pull request 133's own
  tests already prove in isolation, now also under random chunking and concurrent pruning.
- The throughput budget above: four measured numbers (before/after, below-cap/at-cap) from
  `crates/server`'s own tests, reported on this task's own pull request against doc-9's R19,
  with the 10% stop-and-report threshold honoured, not relaxed.
- `Terminal::write`'s own doc comment states, in its own words: the anchor-based mechanism, the
  split bound and its formula, the epoch-ending fallback, and that it closes the residual gap
  named in the rejected byte-by-byte draft - so the next reader does not have to re-derive any
  of this from the diff.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand, and never edit or patch
  anything under `third_party/` - if only a change there could make the inference exact, stop
  and report that finding and the options instead of making it.
- Never paste environment output or raw failing output into a commit, pull request or comment.
- Do not add a new workspace dependency (such as a `rand` crate) for the property tests' own
  randomness; write a small deterministic generator instead.
- The byte-by-byte feed is allowed only inside a test, as the differential oracle above; it is
  never called from `write` or anywhere else reachable in production code.

## Done when

- `Terminal::write` measures each piece's own prune with a tracked reference anchored on a row
  the kernel already knows the identity of, reads its position back after the piece, and folds
  the exact drop into `rows_scrolled_off` - with the split bound keeping the anchor itself
  reliable, and the epoch-ending fallback in place for when it is lost anyway. The
  alternate-screen short-circuit (pull request 133) is kept exactly as it is.
- `PointSpace::Screen`'s own addressing was confirmed, by test, to match `Terminal::page`'s
  existing zero-is-oldest-kept-row formula; that a tracked reference follows its row across a
  real page eviction and across a resize was confirmed, by test, not only by reading the doc
  comment.
- The split bound's own formula is stated with its citations (`scrollback_lines`, the active
  viewport's height, the "up to one page" slop), and confirmed by test at its own boundary.
- The regression test built from the reviewer's own reproducer exists, fails before the fix and
  passes after it.
- The differential test, the split-bound test and the epoch-ending fallback test above all
  exist and pass.
- The three property tests above (plain chunking at the cap; with resizes mixed in; with
  alternate-screen excursions mixed in) exist, are seeded and deterministic, use no new
  workspace dependency, are bounded in size rather than wall-clock time, and pass.
- The throughput budget is measured (four numbers, below-cap and at-cap, before and after) from
  `crates/server`'s own tests (never from inside `crates/kernel`, which may not read the
  clock), reported on this task's own pull request against doc-9's R19, and the 10%
  stop-and-report threshold was honoured - if either number missed it, this task stopped and
  reported instead of merging the cost in, and says so plainly.
- `Terminal::write`'s own doc comment states the mechanism, the split bound, the epoch-ending
  fallback, and that the residual gap named in the rejected byte-by-byte draft is closed, not
  merely narrowed.
- If anything above forced a stop-and-report instead (the throughput budget, a property test
  finding a real miscount, or a gap only `third_party/` could close), this task's own pull
  request says so plainly, with the options, rather than inventing a second heuristic.
- `just check` passes on this task's own branch, built on top of task 15.
