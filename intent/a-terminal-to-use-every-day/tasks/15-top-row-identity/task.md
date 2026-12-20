---
kind: task
step: 3
delivers: [R4]
depends: [02-sdk-scrollback-and-mode-shapes, 03-kernel-mode-facts]
size: 5
---
# Task: sdk/kernel/app: the live screen's top row gets a RowId

## What to build

Found late, reviewing task 08's own pull request (131, open): R3's "the wheel or trackpad
scrolls a pane's view back through its kept output" has no row to start from. `pane.page`
(task 04) takes a `RowId` to start at; `Terminal::oldest_row` (`crates/kernel/src/
terminal.rs`) is "the way a caller bootstraps into absolute addressing without already
knowing a valid id" - but nothing a client receives carries one. `Screen` and
`ScreenUpdate` (`crates/sdk/src/screen.rs`) hold rows with no identity at all. Task 08's
own `scrollback.rs` can only *continue* a fetch once it already holds one row; it has no
way to mint the first one, and says so in its own module doc and `fetch_decision`, which
returns `None` with nothing held yet rather than guess. This task closes that gap the
plan missed, the orchestrator's own decision in place of the requester: the screen a
client receives says which row its first row is, so a client can ask `pane.page` for the
rows just before it. Nothing else is added - no server-side scroll position (C3's own
decided answer, untouched) and no new method.

**The sdk** (`crates/sdk/src/screen.rs`): add a field `top_row: RowId` to `Screen` (the
struct, lines 219-237) and the identical field to `ScreenUpdate::Delta` (lines 327-348,
alongside `cursor`/`mouse`/`bracketed_paste`/`application_cursor_keys`/
`alternate_screen` - the same reason those five are there: "a mode can flip with no cell
changing under it", and this task's own investigation, below, is exactly that question
asked of this new field). Document it precisely: the absolute identity of the row drawn
as `rows[0]` of this screen - the live screen's own top row - not the oldest row the pane
still retains overall (`Terminal::oldest_row`, kernel-only, never on the wire): on the
primary screen with scrollback behind it the two differ; on the alternate screen, which
keeps no scrollback of its own, they are the same row (`Terminal::page`'s own doc already
says it "covers scrollback and the active area alike - both are addressed the same way",
so this holds with no special case). Read fresh by the kernel on every report, the same
as `cursor`. Extend `screen.rs`'s own round-trip tests for the new field, the same shape
`every_cell_style_combination_round_trips`'s siblings already use - at minimum a
non-default value (not `RowId { epoch: 0, offset: 0 }`) on both `Screen` and
`ScreenUpdate::Delta`, so a value that only round-trips correctly at the zero default
would still fail here.

Adding a field to `Screen`/`Delta` breaks every struct literal across the workspace that
builds one, the same consequence task 02's own task.md already walked through for its own
four fields. Set it to a placeholder (`RowId { epoch: 0, offset: 0 }` - an arbitrary but
valid value, the same convention task 02 used for `mouse: None` etc. where a fixture's own
test is not about this field) at every site that is not one of the two real kernel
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
  so each needs `top_row` added by hand).
- `crates/app/src/window.rs`'s two `Screen { .. }` literals inside its own test modules
  (`model_with`, around line 866; `model_with_bracketed_paste`, around line 922).
- `crates/app/src/startup.rs`'s `sample_pane_attached`'s `Screen { .. }` literal (around
  line 878).

Grep the workspace for `Screen {` and `ScreenUpdate::Delta {` before finishing, the same
check task 02's own "done when" implies: this list is this task's own best reading of the
tree at the moment it was cut, not a guarantee nothing else constructs either literal.

**The kernel** (`crates/kernel/src/terminal.rs`): add `pub fn top_row(&self) ->
Result<RowId, Error>`, beside `oldest_row`. Computed from fields and methods already in
this file - no change needed under `third_party/` for this (stop and report if that turns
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
epoch, same floor. Verify this with a test of your own in the same shape: scroll some
known number of lines off a known-height pane, read `top_row()`, and confirm `page()`
starting there matches `screen().rows[0]` and that the rows immediately before it are
exactly the ones that scrolled off (see "What it must make true", below, for the full
shape of this test).

Wire `top_row()` into `screen()` (lines 246-270) and into both arms of `changes_since()`
(lines 323-416) that build a `Screen` or a `Delta`, alongside the other five facts.

**The investigation this task owns: can the top row change with no cell change?**
`changes_since`'s own `ReportedFacts`/`last_reported` mechanism (lines 104-116, 352-382)
exists exactly because the engine's own dirty flag tracks cell content only, so the
cursor and R4's four mode facts each needed a tracked-and-compared field of their own to
force a `Delta` with empty `rows` when only one of them moved. `top_row`'s own absolute
offset moves only when `rows_scrolled_off`, `total_rows()`, or `visible` (the active row
count) changes - and each of those only ever changes inside `write` (which only shrinks
`total_rows` when a prune accompanies genuinely new content, i.e. cells already changed
in the same call) or `resize` (which changes the viewport's own dimensions). This task's
own reading, not yet confirmed by a real test run: every resize already reaches
`Dirty::Full` on its next render, the same way `changes_since_carries_the_alternate_
screen_fact_when_it_flips`'s own comment (lines 2539-2545) already found for entering or
leaving the alternate screen ("redraws the whole viewport ... dirtied cells too - never
reaching the `Dirty::Clean` guard on its own") - if resize behaves the same way, `top_row`
always rides along inside a `Delta`/`Full` that is reported anyway, and nothing more is
needed. Prove this, or disprove it, with a test: a row-count-only resize (`resize`'s own
existing test `a_row_only_resize_never_retires_an_id` is the fixture to extend or sit
beside) with no write before the next `changes_since` call.

- If the test shows `Dirty::Clean` never survives a resize that moved `top_row`: say so in
  this task's own module doc and stop there - the existing mechanism already covers it,
  and this task adds no new tracked field.
- If the test finds a real case where `top_row` moves and `changes_since` still reports
  `Unchanged`: fold `top_row` into `ReportedFacts` and its comparison, the same way the
  cursor and the four mode facts already are (one struct, one comparison, not a second,
  parallel mechanism) - and keep the test that found it.

**`pane.page`'s own contract is enough for paging backward from `top_row` - no new
method.** Checked by reading `Terminal::page` (lines 468-492): `first.offset <
self.rows_scrolled_off` (or a foreign epoch) answers completely empty, never a partial
page clipped to the real floor - the same way `fetch_decision`'s own existing
continuation logic (`crates/app/src/scrollback.rs`, merged on `main` from task 05) already
has to live with: it clamps how many rows it asks for to never go below absolute offset
`0` (`max_rows = MAX_PAGE_ROWS.min(oldest.offset)`), not to the real, unknowable-to-it
floor, and accepts that a reply can come back empty even when some rows shorter than
asked for would still have existed, if the floor advanced further than expected in the
meantime. A client computing "the rows just before `top_row`" the same way - clamp the
count asked for to `top_row.offset`, never below `0` - has exactly the same property, not
a new one: `Page`'s own contract ("empty means gone; short-but-non-empty means ask
again") already tells a client what to do either way. Nothing here is ambiguous enough to
need a different request shape; if your own testing finds a real case where it is, stop
and report that rather than designing one.

**The app** (`crates/app/src/model.rs`): add `top_row: RowId` to `Model` (the struct,
lines 52-60), set from `screen.top_row` in `from_snapshot`, and from both arms of `apply`
(the `Delta` match, lines 148-167, and the `Full` match, lines 168-176) the same
unconditional way the four mode facts already are. Add an accessor, `alternate_screen`'s
own shape (lines 127-139):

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
```

Extend `model.rs`'s own mode-fact tests (`from_snapshot_reads_the_four_mode_facts_...`,
`a_delta_with_no_rows_still_changes_the_mode_facts`, `a_full_update_replaces_the_mode_
facts_too`, and siblings) to also assert `top_row`, the same shape they already use for
the other four - renaming them is not required, only adding the assertion.

## What it must make true

- A kernel test: after `N` lines have scrolled off a pane of known height with nothing
  else going on, `Terminal::page` asked for the `N` rows immediately before
  `term.top_row()` returns exactly the `N` rows that scrolled off - contiguous with the
  live screen (the row right after the last one returned equals `screen().rows[0]`), no
  gap and no repeat.
- The same thing over a real socket with `pane.page`, a server functional test shaped
  like `crates/server/tests/pane_page.rs` - bounded, event-waited, no sleep.
- After a resize, `top_row()`'s own `epoch` matches `Terminal::resize`'s own rule (a
  column-count change bumps it; a row-count-only change does not), proven by test the
  same way `a_column_changing_resize_retires_every_id_from_before_it` and `a_row_only_
  resize_never_retires_an_id` already prove it for `oldest_row`.
- An idle tick (no write, no resize, a second `changes_since` call with the same `seen`)
  still reports `Unchanged`, not a spurious `Delta` merely from reading `top_row` fresh
  every call - a regression test, since nothing about this task should make an unchanged
  terminal ever report anything.
- The investigation above, decided one way or the other by a real test run, not asserted
  from reading the code alone.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or
  comment.

## Done when

- `Screen` and `ScreenUpdate::Delta` each carry `top_row: RowId`, round-tripped by test
  with a non-default value for each.
- Every construction site found above compiles with a placeholder value, and each crate's
  existing tests still pass; a grep for `Screen {`/`ScreenUpdate::Delta {` across the
  workspace turns up nothing left unset.
- `Terminal::top_row` exists, computed with no change under `third_party/`, and matches
  `screen().rows[0]`'s own identity by test.
- `screen()` and both arms of `changes_since()` report the real `top_row`, replacing the
  placeholder at the two kernel sites.
- The "can the top row change with no cell change" question is answered by a real test
  run, and `ReportedFacts` is extended only if that test shows it must be.
- The kernel test, the server functional test, the resize-epoch test and the idle-tick
  regression test listed under "What it must make true" all exist and pass.
- `Model` stores `top_row` with an accessor matching `alternate_screen`'s own shape,
  including the `dead_code` expectation naming task 08's own follow-up.
- This task's own pull request states, in its own words: what `Terminal::page` returns
  for a first row older than the oldest kept row, and whether the top row was found able
  to change with no cell change - R3's own gap (task 08, pull request 131) closed by
  `top_row`, built to R4's own shape for carrying a new fact on `Screen`/`Delta`.
- `just check` passes on this task's own branch, built on top of tasks 02 and 03.
