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

No exact count of rows pruned, or rows ever written, is exposed anywhere:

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
- `Terminal::track_grid_ref`/`TrackedGridRef` (`third_party/ghostty-vt-patched/src/screen.rs`)
  comes closest: a tracked reference follows a cell across "scrolling, scrollback pruning,
  resize/reflow", and `has_value()` turns `false` exactly when the cell it was anchored to was
  pruned past. That is a real signal, but only a yes/no one for a single anchored row, not a
  count - it would tell this task's own floor-tracking anchor "you are gone now" with no way to
  learn how much further the real floor had moved, and using it to bisect toward the exact new
  floor would mean extra engine calls on this same hot path for no exactness this task's chosen
  approach (below) doesn't already get more cheaply. Not adopted for that reason, named here so
  it isn't rediscovered and tried again.

No exact signal exists. This task's approach is the bound, below.

### The bound that makes the inference exact

Change `Terminal::write` to feed `self.engine.vt_write` one byte at a time (not the whole
buffer in one call, as today), reading `self.engine.total_rows()` after every single byte and
folding `before.saturating_sub(after)` into `rows_scrolled_off` after each one - the same
accumulation `write` already does once per call, done once per byte instead. Keep the
alternate-screen short-circuit (pull request 133's own fix) exactly as it is, checked once
before the byte loop, not per byte - entering or leaving the alternate screen mid-buffer still
has to be handled, but that is pull request 133's own mechanism and this task does not change
it, only the granularity of the loop around it.

**Why this is exact for ordinary output, precisely:** a single byte fed to `vt_write` can
complete at most one VT operation, and for ordinary input (a printable character, a UTF-8
continuation byte, a C0 control, one byte of an escape or CSI sequence with no large numeric
parameter) the most that one completed operation ever appends is one new row - regardless of
how narrow the pane's columns are, since even a one-column pane wraps at most one new row per
character. Eviction, by contrast, always removes a whole page at once (page granularity, cited
above) - however small a page's own row count might be for very short lines, it is a bulk
removal that happens far less than once per byte, so no single byte-sized step can ever supply
enough newly-added rows to hide a same-step eviction behind them. Reading `total_rows()` after
every byte therefore sees every eviction in its own step, separated from whatever growth
happens in a later step, which is exactly what the current once-per-call comparison fails to
do.

**A cheaper bound that is very likely also exact, named so it is not rediscovered the hard
way, but not mandated here:** feeding in chunks bounded below one page's own row count,
instead of one byte, follows from the identical argument - a chunk of `N` bytes of ordinary
text adds at most `N` rows, so a chunk size kept safely under the smallest number of rows any
one page eviction could ever remove would still make the comparison exact, at a fraction of
byte-by-byte's own FFI-call count. This task does not mandate it because that "smallest number
of rows per page" is not a value `ghostty_vt`'s own Rust bindings state anywhere this task
found (the "~400 KiB" figure is a byte estimate, not a row count, and the per-row storage size
behind it is an internal detail of `third_party/ghostty`'s own Zig implementation this task
does not read to pin down) - using it without that number confirmed would be guessing at
exactness, not proving it. If the measured cost of byte-by-byte (below) turns out to matter,
this is the first thing to come back and justify properly, not a free upgrade to take now.

**The residual gap, named rather than chased:** a VT operation whose own numeric parameter is
large (for example Insert Lines or Scroll Up with a large repeat count,
`third_party/ghostty/src/terminal/Terminal.zig`'s `insertLines`/`scrollUp`) can still, in
principle, complete atomically on the single byte that ends its escape sequence, adding more
rows in that one step than one evicted page holds, and the engine gives no way to observe state
midway through that one atomic step from outside it. Whether libghostty's own parser clamps such
a parameter to a value too small for this to happen is a question about `third_party/ghostty`'s
Zig source this task does not chase - editing or patching `third_party/` is not allowed (see
Standing limits), and a definitive answer would mean reading deep into the Zig parser, which
this intent's own plan has already declined to do elsewhere (C4's own risk note, plan.md). Name
this gap in `write`'s own doc comment, as a known, out-of-scope limit, not a silent one - do not
spend this task trying to close it.

**Cost, measured, not guessed:** per-byte `vt_write` plus a `total_rows()` read per byte turns
one pair of engine calls per `write()` into up to 65,536 pairs for one full 64 KiB pty read.
`crates/kernel/clippy.toml` disallows `std::time::Instant::now` inside this crate (doc-16 R110:
no clock access in the kernel), so measure this from `crates/server`'s own tests, which already
construct a bare `Terminal` directly (`crates/server/src/pane.rs`'s own test module, e.g.
`terminal.write(b"hi")`) and already depend on the clock elsewhere - time a single `write` call
with a large (tens of KiB), realistic buffer (plain numbered lines, not degenerate all-newline
input) before and after this change, and report both numbers on this task's own pull request,
the same way `Terminal::page`'s own doc already states a measured cost ("a few hundred
microseconds for a 100-row, 80-column page against ~10,000 scrollback rows") rather than an
assumed one. If the measured slowdown looks like it would visibly cost R19's 12 ms render
budget (doc-9) under ordinary output, say so plainly on the pull request rather than deciding
for Bruk whether it is acceptable - this task does not have the standing to make that call
silently.

**Stop and report, rather than improvise, if:** the chosen bound turns out not to be exact
after all (a property test below finds a real, reproducible case where even byte-by-byte
feeding still miscounts) - do not invent a second heuristic or patch `third_party/` to close it;
report the finding and the options (the residual gap above, most likely) instead.

## What it must make true

- The property this task exists to make hold, for any sequence of writes of any size: a
  `RowId` never names two different rows' content, and every row the pane still retains has
  the identity it was first given. `oldest_row()`, `top_row()` (task 15) and `Terminal::page`
  agree with that at every point this task's tests check.
- A regression test built from the reviewer's own reproducer: a probe terminal finds a real
  eviction boundary (the same technique the reviewer used, not guessed at), then one combined
  `write()` call spanning prune-and-regrowth is shown, before this task's fix, to reuse an id's
  content, and, after it, not to - kept as a permanent test, not a throwaway scratch check.
- A property-style test, seeded and deterministic (the workspace has no `rand` dependency -
  confirmed by grep across every `Cargo.toml`; write a small, self-contained deterministic
  generator rather than adding one, since a new dependency needs its own licence and
  `boundaries.toml` review this task does not ask for): writes a bounded, large number of
  numbered lines (so each row's expected content is known in advance) through a pane sitting at
  its scrollback cap, in randomly sized chunks (mixing many small chunks with occasional large
  ones so both the byte-by-byte path and realistic 64 KiB-sized pty reads are exercised), and
  after every single write, pages every row the terminal currently reports as kept (`oldest_
  row()` through `top_row()`) and asserts its content is exactly the line that id was first
  given - bounded in total size/iterations, not by wall-clock sleeping (`testing-rust.md`).
- The same property test, with row-count-only and column-count-changing resizes mixed in at
  random points: a row-only resize must leave every surviving id's content exactly as it was;
  a column-count change ends the epoch (`Terminal::resize`'s own existing rule) and the
  property is then checked fresh within the new epoch, not across it.
- The same property test again, with alternate-screen excursions (entering and leaving mid
  stream, at random points, including entering and leaving inside the same chunk) mixed in
  too: the primary screen's ids must survive every excursion exactly as pull request 133's own
  tests already prove in isolation, now also under random chunking and concurrent pruning.
- The hot path's cost, measured before and after this change with a timed write of a large
  buffer from `crates/server`'s own tests, with both numbers reported on this task's own pull
  request.
- `Terminal::write`'s own doc comment states, in its own words: the bound this task chose, why
  it is exact for ordinary output, and the residual gap named above - so the next reader does
  not have to re-derive any of this from the diff.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand, and never edit or patch
  anything under `third_party/` - if only a change there could make the inference exact, stop
  and report that finding and the options instead of making it.
- Never paste environment output or raw failing output into a commit, pull request or comment.
- Do not add a new workspace dependency (such as a `rand` crate) for the property tests' own
  randomness; write a small deterministic generator instead.

## Done when

- `Terminal::write` feeds the engine at the bound this task chose (byte-by-byte, or the cheaper
  chunked bound above if its own row-count-per-page figure was confirmed and the reasoning
  written down with the same rigour), reading `total_rows()` and folding every drop into
  `rows_scrolled_off` at that granularity, with the alternate-screen short-circuit (pull request
  133) kept exactly as it is.
- The regression test built from the reviewer's own reproducer exists, fails before the fix and
  passes after it.
- The three property tests above (plain chunking at the cap; with resizes mixed in; with
  alternate-screen excursions mixed in) exist, are seeded and deterministic, use no new
  workspace dependency, are bounded in size rather than wall-clock time, and pass.
- The hot path's cost is measured before and after, from `crates/server`'s own tests (never
  from inside `crates/kernel`, which may not read the clock), and both numbers are reported on
  this task's own pull request, with a plain statement of whether the slowdown looks like it
  could visibly cost R19's render budget.
- `Terminal::write`'s own doc comment states the bound, why it is exact for ordinary output, and
  the residual gap this task did not chase.
- If the chosen bound was found, by a property test, not to be exact after all, this task stops
  and reports that finding and the options instead of inventing a second heuristic or touching
  `third_party/` - and this pull request says so plainly if it happened.
- `just check` passes on this task's own branch, built on top of task 15.
