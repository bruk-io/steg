---
kind: task
step: 3
delivers: [R4, R5, R6, R9]
depends: [02-setting-and-new-panes]
size: 5
---
# Task: Raising the limit reaches panes already there, and a client can read each pane's limit

## What to build

Step 3 of `intent/keep-more-scrollback/plan.md` (spec R4, R5, R6, and the CLI half of R9). After
it a running pane, or an ended one, keeps more as soon as the value rises, and `pane show` says
what it keeps. It is a 5 because it moves through the sdk, kernel and server together, and raising
the limit of a live engine is used nowhere yet: it must hold on an ended pane and while the
alternate screen is active, and row ids must stay good.

A lower value drops no history (the spec's C1 takes the safer behaviour): a pane that already
exists keeps the limit it had, including when run again, and only new panes follow the lower one.

- `crates/kernel/src/tree.rs`: `apply_scrollback_limit(lines)` sets the value for new panes, raises
  every pane whose limit is lower, and returns the panes raised. No pane's limit is ever lowered.
- `crates/kernel/src/terminal.rs`: `raise_scrollback_limit(lines)` gives the engine's
  `set_scrollback_max_lines` (`third_party/ghostty-vt-patched/src/terminal.rs`) the limit plus a
  page of rows, as `Terminal::new` does (`engine_line_limit`, `page_rows`), and again after a
  later resize; a raise from 0 also lifts the byte limit (`set_scrollback_max_bytes(None)`). It
  does nothing when `lines` is not above what it has.
- `crates/server/src/pane.rs`: `PaneHandle::raise_scrollback_limit` sends a new `PaneCommand` on
  the worker's queue, so it applies to output queued after it.
- `crates/server/src/runtime/mod.rs`: `apply_scrollback_limit_locked` calls the tree's function and
  tells each returned pane's handle. It replaces the line that sets the tree's value after a
  request, beside `emit_setting_changed_event`, so it covers `set` and `unset`, directly or through
  `api.call`. A config reload and a start-up load are to call this same function; if
  `config reload` (intent `keep-settings-in-a-python-config`) is on `main`, call it there too and
  test R4 and R5 for it.
- The record: add `scrollback_limit: Option<u32>` to `PaneRecord` (`crates/sdk/src/record.rs`, left
  off the wire when `None`, as `blocks_close` is), the field to `pane_fields`
  (`crates/sdk/src/description/methods/pane.rs`), and fill it in `record_for`
  (`crates/server/src/dispatch/pane.rs`). Add the field to the `PaneRecord`s built in the app's
  `palette.rs`, `closing.rs`, `caption.rs`, `tabs.rs`, `status_motion.rs`, `startup.rs` and
  `window/attachment_tests/palette/closing.rs`, and to `pane_record_example` in
  `crates/server/src/dispatch/outcome.rs`. It is the highest value the setting has had while the
  pane has existed, starting from the value when it was made.
- Help: in `crates/sdk/src/description/methods/setting.rs`, add to the details of `setting set` and
  `setting unset` that a lower `scrollback-lines` applies to new panes only and that panes already
  there keep their history. The CLI prints it as long help (`crates/steg/src/cli/tree.rs`).
  Neither command asks anything.

A limit of 0 makes `split_bound` half the screen's height, and at caps below one engine page the
row id anchor can be lost and the epoch ends (ids are retired, not wrong). Test 0.

## Done when

- Tests in `crates/server/tests/runtime.rs` raise by `set` and by `unset` (after a pane made at 1,000): a running pane, an ended one then run again, and one in the alternate screen keep output printed afterwards up to the new limit, and nothing dropped comes back; a raise from 0 is among them.
- The pull request shows the raise test failing with the command to the worker removed.
- A kernel test in `terminal.rs`: row ids taken before a raise still read.
- Tests in `runtime.rs` lower by `set` and by `unset`: an existing pane still holds its oldest line after more output and after being run again; a new pane follows the lower value.
- A server test: `pane show` and `pane list` give `scrollback_limit`, the value at creation, the higher one after a raise, unchanged after a lowering.
- An sdk test: a pane record without `scrollback_limit` decodes.
- `steg setting set --help` and `steg setting unset --help` print the sentence about a lower value.
