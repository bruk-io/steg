---
kind: task
step: 1
delivers: []
size: 2
---
# Task: Measure reading and memory at 50,000 lines of history

## What to build

Step 1 of `intent/keep-more-scrollback/plan.md`: groundwork, before the maximum of 50,000 lines
is built. "History" is the lines that have scrolled off a pane's screen; a wrapped line counts
once for each row.

Add `crates/server/tests/kernel_scrollback_depth.rs`, beside `kernel_find_time.rs` and written
like it, with its tests marked `#[ignore]`. It makes a `steg_kernel::Terminal` with 50,000 lines,
fills it, and prints:

- the best and worst of nine of `page` for 100 rows, and of one `find` part, at the oldest and at
  the newest end, at 120 columns;
- the time of `text` for the whole history at 80 columns, against `CAPTURE_TIMEOUT` (5 s,
  `crates/server/src/pane.rs`);
- the growth in the process's resident memory (`ps -o rss=`) for one full pane at 120 columns, of
  plain text and of text with a colour on every word.

Add the recipe `test-scrollback-depth` to `justfile`, running that file with `--release`,
`--ignored` and `--nocapture` through `{{quiet}}` (after `zig-deps-seeded`, as `test-one` is).
Run it with `STEG_VERBOSE=1` and post the output on the pull request.

Stop and tell the owner if any of these holds: a page or a find part takes 100 ms or more
(spec R13); a full plain pane costs more than about 116 MB, twice decision-3's rate (spec C2);
or `text` takes 5 s or more (spec R12). The spec then changes (the maximum comes down or the read
path changes), and the other tasks of this intent are not started.

## Done when

- `just test-scrollback-depth` exists and runs the ignored tests in `kernel_scrollback_depth.rs` in release.
- The tests print the page and find times at both ends, the `text` time, and the memory growth for plain and for coloured text; they assert no time or memory bound.
- The output of a run is posted on the pull request.
- The pull request says for each of the three stop conditions whether it holds; if one does, the owner has been told.
