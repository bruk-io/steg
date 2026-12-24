---
kind: task
step: 30
delivers: [R40]
size: 2
---
# Task: A pane's record says whether closing it would be refused

## What to build

`pane.list` and `pane.show` say, for each pane, whether a plain close would be refused. Task 50 needs it to say exactly what is running.

Plan Step 30, all of it: read it first, with R40 in the spec. In short:

- `PaneRecord` (`crates/sdk/src/record.rs`) gains `blocks_close: Option<bool>`, absent when `None`, and `pane_fields` (`crates/sdk/src/description/methods/pane.rs`) describes it.
- `Runtime::handle` (`crates/server/src/runtime/mod.rs`) fills it for those two methods from `pane_blocks_close` (`crates/server/src/runtime/close.rs`), under the lock it already takes. `event.watch`'s tree leaves it out.

The new field also has to be added where a whole `PaneRecord` is written out in tests: `crates/app/src/caption.rs`, `crates/app/src/startup.rs` and `crates/server/src/dispatch/outcome.rs`. `crates/app/src/status_motion.rs` builds on `caption.rs`'s and needs no change.

## Standing limits

- Run project commands only through `just`.

## Done when

- A test in `crates/server/tests/runtime.rs` compares the field with what a plain close then does, for an idle shell, a shell with a foreground job and no marks, one with only a background job, a running command and an ended one.
- The same field is there through `api.call`.
- A test that a record without the field decodes as `None`, and that `None` is not written.
- The pull request shows `steg pane list` with the new column.
- `just check` passes at the final commit.
