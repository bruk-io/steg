---
kind: task
step: 3
delivers: [R4]
depends: [02-sdk-scrollback-and-mode-shapes, 03-kernel-mode-facts]
size: 5
---
# Task: sdk/kernel/app: the live screen's top row and the pane's oldest kept row each get a RowId

## What to build

Found late, reviewing task 08's own pull request (131, open): R3's "the wheel or trackpad
scrolls a pane's view back through its kept output" has no row to start from. `pane.page`
(task 04) takes a `RowId` to start at; `Terminal::oldest_row` (`crates/kernel/src/
terminal.rs`) is "the way a caller bootstraps into absolute addressing without already
knowing a valid id" - but nothing a client receives carries one, and neither `Screen` nor
`ScreenUpdate` (`crates/sdk/src/screen.rs`) hold rows with any identity at all. Task 08's
own `scrollback.rs` can only *continue* a fetch once it already holds one row; it has no
way to mint the first one, and says so in its own module doc and `fetch_decision`, which
returns `None` with nothing held yet rather than guess.

**One `RowId` alone is not enough to close this - found while this task was first being
written, and decided by the orchestrator standing in for the requester.** The live
screen's own top row tells a client where to start asking backward from, but a client
that only has that cannot tell where scrollback actually ends: `Terminal::page` answers
*completely empty*, not a partial page clipped to the real floor, the moment a request's
own first row is older than the oldest row the pane still keeps (`first.offset <
self.rows_scrolled_off`, `crates/kernel/src/terminal.rs` lines 468-471). A client paging
backward by "top row minus however many it asks for" has no way to keep that subtraction
from landing earlier than the real floor as it nears the top of scrollback - and when it
does, the empty reply it gets back is indistinguishable from "nothing more exists",
exactly the ambiguity `Page`'s own doc warns a caller never to guess at. Rows between the
real floor and what the client already holds would be wrongly given up on, never fetched.
Living with that the way task 05's existing `fetch_decision` does today (clamping only to
absolute offset `0`, which it can see, not to the real floor, which it cannot) is not
acceptable for the view: this task now carries **both** identities instead of one, so a
client can always tell the two cases apart.

**The sdk** (`crates/sdk/src/screen.rs`): add two fields, `top_row: RowId` and
`oldest_row: RowId`, to `Screen` (the struct, lines 219-237) and the identical two fields
to `ScreenUpdate::Delta` (lines 327-348, alongside `cursor`/`mouse`/`bracketed_paste`/
`application_cursor_keys`/`alternate_screen` - the same reason those five are there: "a
mode can flip with no cell changing under it", and this task's own investigation, below,
is exactly that question asked of each of these two). Document each precisely:

- `top_row`: the absolute identity of the row drawn as `rows[0]` of this screen - the live
  screen's own top row. Not the same as `oldest_row` on the primary screen once anything
  has scrolled into history; on the alternate screen, which keeps no scrollback of its
  own, the two are the same row (`Terminal::page`'s own doc already says it "covers
  scrollback and the active area alike - both are addressed the same way", so this holds
  with no special case - confirmed below by this task's own formula). Across a
  column-count-changing resize, both fields land on the new epoch's own floor, equal to
  each other at that instant (nothing has scrolled into the new epoch's history yet).
  Across a row-count-only resize, this one moves (the active area's own height changed)
  while `oldest_row` does not (below).
- `oldest_row`: the absolute identity of the oldest row the pane still retains in the
  current epoch - the wire-facing twin of `Terminal::oldest_row`, which exists already
  but, exactly as task 08's own pull request finding quotes, is "never dispatched over the
  wire". On the alternate screen, equal to `top_row` for the same reason as above. Across
  a row-count-only resize, this one does **not** move - already proven by the existing
  kernel test `a_row_only_resize_never_retires_an_id`, which this task's own kernel
  accessor (below) reuses rather than duplicates. Across a column-count-changing resize,
  it lands on the new epoch's floor, the same instant `top_row` does.

Both are read fresh by the kernel on every report, the same as `cursor`. Extend
`screen.rs`'s own round-trip tests for both new fields, the same shape
`every_cell_style_combination_round_trips`'s siblings already use - at minimum one
non-default value for each (not `RowId { epoch: 0, offset: 0 }`) on both `Screen` and
`ScreenUpdate::Delta`, and the two fields given *different* values in that test, so a bug
that writes one field's value into the other's slot is caught.

Adding fields to `Screen`/`Delta` breaks every struct literal across the workspace that
builds one, the same consequence task 02's own task.md already walked through for its own
four fields. Set both to a placeholder (`RowId { epoch: 0, offset: 0 }` - an arbitrary but
valid value, the same convention task 02 used for `mouse: None` etc. where a fixture's own
test is not about either field) at every site that is not one of the two real kernel
computations below:

- `crates/sdk/src/screen.rs`'s own test module: `sample_screen()`'s `Screen { .. }` literal
  (lines 500-524) and `screen_update_delta_round_trips`'s `ScreenUpdate::Delta { .. }`
  literal (lines 555-565); `screen_update_delta_with_every_input_mode_fact_on_round_trips`
  (lines 693-706) too.
- `crates/sdk/src/description/methods/tests.rs`'s `Screen { .. }` literal (around line
  437).
- `crates/app/src/model.rs`'s `snapshot_with_size` (lines 288-302, which
  `snapshot`/`snapshot_with_modes_on` both build on, so updating this one literal is
  enough for all three) and the four `ScreenUpdate::Delta { .. }` test literals (lines
  353-361, 377-385, 467-475, 498-506 - each names every field explicitly, with no `..`,
  so each needs both new fields added by hand).
- `crates/app/src/window.rs`'s two `Screen { .. }` literals inside its own test modules
  (`model_with`, around line 866; `model_with_bracketed_paste`, around line 922).
- `crates/app/src/startup.rs`'s `sample_pane_attached`'s `Screen { .. }` literal (around
  line 878).

Grep the workspace for `Screen {` and `ScreenUpdate::Delta {` before finishing, the same
check task 02's own "done when" implies: this list is this task's own best reading of the
tree at the moment it was cut, not a guarantee nothing else constructs either literal.

**The kernel** (`crates/kernel/src/terminal.rs`): add `pub fn top_row(&self) ->
Result<RowId, Error>`, beside the already-existing `oldest_row` (lines 439-445, unchanged
- reused directly, not duplicated). Computed from fields and methods already in this file
- no change needed under `third_party/` for either field (stop and report if that turns
out false; this task's own reading of `page`'s addressing, below, says it is not):

```
let total = self.engine.total_rows().map_err(Error::Engine)?; // as page() already reads
let visible = usize::from(self.rows()?);                       // the active area's height
RowId { epoch: self.epoch, offset: self.rows_scrolled_off + (total.saturating_sub(visible)) as u64 }
```

This follows directly from how `page` already addresses rows (lines 468-492): position
`p` in `0..total` (today's `total = engine.total_rows()`) maps to absolute offset
`rows_scrolled_off + p`, and the live screen's own rows are exactly the last `visible`
positions of that range (confirmed by the existing test
`a_page_spanning_the_seam_between_scrollback_and_the_active_screen_reads_consecutive_
rows_in_order`, which already asserts `page.rows[2 + i] == screen.rows[i]` for the active
area's own rows) - so the top of the live screen sits at position `total - visible`, same
epoch, same floor. `oldest_row` is already exactly this terminal's own position `0`, the
existing method's own doc says so; nothing new to compute there, only to wire onto the
wire. Verify `top_row` with a test of your own in the same shape: scroll some known number
of lines off a known-height pane, read `top_row()`, and confirm `page()` starting there
matches `screen().rows[0]` and that the rows immediately before it are exactly the ones
that scrolled off (see "What it must make true", below, for the full shape of this test).

Wire `top_row()` and `oldest_row()` into `screen()` (lines 246-270) and into both arms of
`changes_since()` (lines 323-416) that build a `Screen` or a `Delta`, alongside the other
five facts.

**The investigation this task owns: can either field change with no cell change?**
`changes_since`'s own `ReportedFacts`/`last_reported` mechanism (lines 104-116, 352-382)
exists exactly because the engine's own dirty flag tracks cell content only, so the
cursor and R4's four mode facts each needed a tracked-and-compared field of their own to
force a `Delta` with empty `rows` when only one of them moved. Both `top_row` and
`oldest_row` move only when `rows_scrolled_off`, `total_rows()`, or `visible` (the active
row count) changes - and each of those only ever changes inside `write` (which only
shrinks `total_rows` when a prune accompanies genuinely new content, i.e. cells already
changed in the same call) or `resize` (which changes the viewport's own dimensions). This
task's own reading, not yet confirmed by a real test run: every resize already reaches
`Dirty::Full` on its next render, the same way `changes_since_carries_the_alternate_
screen_fact_when_it_flips`'s own comment (lines 2539-2545) already found for entering or
leaving the alternate screen ("redraws the whole viewport ... dirtied cells too - never
reaching the `Dirty::Clean` guard on its own") - if resize behaves the same way, and a
prune-causing write always dirties cells too (the same reasoning: new content had to
arrive to push anything out), both fields always ride along inside a `Delta`/`Full` that
is reported anyway, and nothing more is needed. This is one investigation covering both
fields together, since they share exactly these two trigger paths - not two separate
ones. Prove it, or disprove it, with a test: a row-count-only resize (`resize`'s own
existing test `a_row_only_resize_never_retires_an_id` is the fixture to extend or sit
beside) with no write before the next `changes_since` call.

- If the test shows `Dirty::Clean` never survives a resize that moved either field: say so
  in this task's own module doc and stop there - the existing mechanism already covers
  it, and this task adds no new tracked field.
- If the test finds a real case where either field moves and `changes_since` still reports
  `Unchanged`: fold **both** `top_row` and `oldest_row` into `ReportedFacts` and its
  comparison together, the same way the cursor and the four mode facts already are (one
  struct, one comparison, not a second, parallel mechanism, and not one field added now
  and the other later) - and keep the test that found it.

**The contract a client must follow to page backward without the hole found above - no
new method, but no longer "follow `fetch_decision`'s own existing precedent" either; that
precedent is exactly what this task found insufficient.** Checked by reading
`Terminal::page` (lines 468-492): a request whose own first row is older than the
currently reported `oldest_row` (or a foreign epoch) answers completely empty, never a
partial page clipped to the real floor. With only `top_row` to go on, a client computing
"however many rows before it" has no way to keep that computation from landing below the
real floor as it nears the top - this task's own finding, above. With `oldest_row` also
in hand, the contract is:

- A client asking for the page before what it already holds computes the next request's
  own first row as `RowId { epoch: oldest_row.epoch, offset: held_oldest.offset.
  saturating_sub(count).max(oldest_row.offset) }` - the *later* of "held-oldest minus
  count" and the most recently reported `oldest_row`, using the newest `oldest_row` the
  client has seen, never a stale one from an earlier report.
- A client knows it has reached the real top exactly when what it already holds begins at
  an id equal to the most recently reported `oldest_row` - a definite stopping condition,
  not an inference from an empty reply.
- **The race that remains, and how a client must treat it:** between the moment a screen
  report is read and the moment the next page request actually reaches the server, more
  lines can be pruned - `oldest_row` can have advanced past what the client computed
  `first` against. A page requested with the contract above can still come back empty, or
  shorter than asked for, purely because of this timing, with nothing wrong in the
  client's own math at the time it asked. A client must not treat an empty or short reply
  as "exhausted" on its own: it re-checks the request's own `first` against the *newest*
  `oldest_row` it has since seen (a later report may have already arrived with one) and,
  if `first` is now behind that newer `oldest_row`, asks again from the newer value rather
  than giving up. An empty reply means "truly exhausted" only once the request's own
  `first` was already at or after the `oldest_row` known at the moment the reply is
  judged, not merely the one known when the request was sent.

This is the contract the app side (`crates/app/src/scrollback.rs`) must follow once it
pages backward using these two fields - not this task's own job to build (below), but
stated here precisely because it is the reason one `RowId` was not enough.

**Whether `crates/app/src/scrollback.rs` needs a change on `main` for this, or whether it
belongs entirely to task 08's own branch - read `main`, not the task 08 branch, before
deciding.** This task's own reading of `main`'s current `crates/app/src/scrollback.rs`
(task 05, merged): it holds only `Scrollback`, `apply_page` and `PageOutcome` - no
`fetch_decision` and no `exhausted` field exist there at all; those, and the real
backward-paging decision the contract above is about, exist only on task 08's own
still-open branch (`08-app-scroll-view`). `main`'s own `apply_page` does treat every
empty reply as `PageOutcome::Exhausted` unconditionally, the same shape the contract above
says is wrong once a client is actually paging backward near the real floor - but `main`'s
own module doc says plainly "nothing outside this module's own `#[cfg(test)]` block calls
any of it yet", so nothing on `main` today actually drives a request that could hit this.
**Confirm this reading is still true when this task is built** (re-read `crates/app/src/
scrollback.rs` on `main` at that point, not this task's own wording) - if it still holds,
this task changes nothing in that file: the fix belongs entirely to task 08's own branch,
where `fetch_decision`'s real backward-paging logic and its `exhausted` field actually
live, and is a finding for whoever next updates pull request 131, not this task's own
file list. If a change has landed on `main` in the meantime that makes `apply_page`/
`fetch_decision` wrongly mark scrollback exhausted for a real caller, stop and report that
rather than silently taking on task 08's own work here.

**The app** (`crates/app/src/model.rs`): add `top_row: RowId` and `oldest_row: RowId` to
`Model` (the struct, lines 52-60), set from `screen.top_row`/`screen.oldest_row` in
`from_snapshot`, and from both arms of `apply` (the `Delta` match, lines 148-167, and the
`Full` match, lines 168-176) the same unconditional way the four mode facts already are.
Add two accessors, `alternate_screen`'s own shape (lines 127-139):

```
#[must_use]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "no caller until task 08's own follow-up wires \
                                 scrollback's bootstrap fetch to it")
)]
pub fn top_row(&self) -> RowId {
    self.top_row
}

#[must_use]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "no caller until task 08's own follow-up wires \
                                 scrollback's bootstrap fetch to it")
)]
pub fn oldest_row(&self) -> RowId {
    self.oldest_row
}
```

Extend `model.rs`'s own mode-fact tests (`from_snapshot_reads_the_four_mode_facts_...`,
`a_delta_with_no_rows_still_changes_the_mode_facts`, `a_full_update_replaces_the_mode_
facts_too`, and siblings) to also assert both fields, the same shape they already use for
the other four - renaming them is not required, only adding the assertions.

## What it must make true

- A kernel test: after `N` lines have scrolled off a pane of known height with nothing
  else going on, `Terminal::page` asked for the `N` rows immediately before
  `term.top_row()` returns exactly the `N` rows that scrolled off - contiguous with the
  live screen (the row right after the last one returned equals `screen().rows[0]`), no
  gap and no repeat.
- A kernel test with scrollback genuinely at its configured cap and real pruning having
  happened (not merely "more than zero rows scrolled off", the existing `every_row_id_
  grows_and_is_never_reused_for_different_content`'s own setup, but enough to confirm the
  *wire-facing* field, not only the pre-existing `Terminal::oldest_row` method in
  isolation): `screen().oldest_row` equals the real floor; `page()` started there returns
  rows; `page()` started one offset earlier returns empty.
- The same "page immediately before `top_row`" proof over a real socket with `pane.page`,
  a server functional test shaped like `crates/server/tests/pane_page.rs` - bounded,
  event-waited, no sleep.
- After a resize, both fields' own `epoch` match `Terminal::resize`'s own rule (a
  column-count change bumps both together; a row-count-only change bumps neither, and
  leaves `oldest_row`'s own offset exactly as it was, while `top_row`'s own offset moves),
  proven by test the same way `a_column_changing_resize_retires_every_id_from_before_it`
  and `a_row_only_resize_never_retires_an_id` already prove the equivalent for
  `oldest_row` alone.
- An idle tick (no write, no resize, a second `changes_since` call with the same `seen`)
  still reports `Unchanged`, not a spurious `Delta` merely from reading either field fresh
  every call - a regression test, since nothing about this task should make an unchanged
  terminal ever report anything.
- The investigation above, decided one way or the other by a real test run, not asserted
  from reading the code alone, and decided for both fields together.
- Whether `crates/app/src/scrollback.rs` needs any change on `main`, decided by reading
  `main` at build time, not by this task's own wording above.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or
  comment.

## Done when

- `Screen` and `ScreenUpdate::Delta` each carry `top_row: RowId` and `oldest_row: RowId`,
  round-tripped by test with distinct, non-default values for each.
- Every construction site found above compiles with both placeholder values, and each
  crate's existing tests still pass; a grep for `Screen {`/`ScreenUpdate::Delta {` across
  the workspace turns up nothing left unset.
- `Terminal::top_row` exists, computed with no change under `third_party/`, and matches
  `screen().rows[0]`'s own identity by test; `Terminal::oldest_row` is unchanged and now
  also reaches the wire.
- `screen()` and both arms of `changes_since()` report both real fields, replacing the
  placeholder at the two kernel sites.
- The "can either field change with no cell change" question is answered together, by a
  real test run, and `ReportedFacts` is extended for both fields only if that test shows
  it must be.
- The backward-paging contract (the later of "held-oldest minus count" and the newest
  known `oldest_row`; the race between a report and a request; when an empty reply really
  means exhausted) is written into this task's own module doc in `crates/sdk/src/
  screen.rs` or `crates/kernel/src/terminal.rs`, wherever the two fields are documented,
  precisely enough that task 08's own follow-up can build `fetch_decision`'s real logic
  from it with no further guessing.
- Whether `crates/app/src/scrollback.rs` needed a change on `main` was decided by reading
  it at build time, and the outcome - no change, with a note left for whoever next updates
  pull request 131, or a change made and reported as a departure from this task's own
  reading - is stated on this task's own pull request.
- The kernel tests, the server functional test, the resize-epoch test and the idle-tick
  regression test listed under "What it must make true" all exist and pass.
- `Model` stores both fields with accessors matching `alternate_screen`'s own shape,
  including the `dead_code` expectation naming task 08's own follow-up.
- This task's own pull request states, in its own words: what `Terminal::page` returns
  for a first row older than the oldest kept row, why `top_row` alone was not enough,
  whether either field was found able to change with no cell change, and whether
  `scrollback.rs` needed a change on `main` - R3's own gap (task 08, pull request 131)
  closed by `top_row` and `oldest_row` together, built to R4's own shape for carrying a
  new fact on `Screen`/`Delta`.
- `just check` passes on this task's own branch, built on top of tasks 02 and 03.
