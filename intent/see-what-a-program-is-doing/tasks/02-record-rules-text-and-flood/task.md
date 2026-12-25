---
kind: task
step: 2
delivers: [R2, R16, R19]
depends: [01-answer-and-list-reports]
size: 3
---
# Task: Records follow the published rules, carry their text clean, and a flood is bounded

## What to build

Plan step 2 (R2, R16, R19). The protocol is as published at https://www.superlogical.com/rex/docs/build/program-status.

- `crates/kernel/src/records.rs`, with time passed in: whole-record replacement; `clear` of an `id` and everything beneath it; `app` taken from the nearest ancestor; 256 records, a new one beyond that dropping the one unchanged longest.
- `title`, `msg` and `app` are now kept. On the way in, strip from `id`, `app`, `title` and `msg` every control, direction and invisible formatting character (a table in this file, no new dependency). The record types' `Debug` leaves the text out. The text is kept in memory only and written to no file or log.
- Add `compact(pending)`: a later report for an `id` replaces an earlier pending one and moves to the end, a `clear` removes what it covers, and pending ids are capped at 256.
- `crates/server/src/pane.rs`: reports go as one batch: at once if none went in the last 100ms, else compacted and held until the 100ms end, with a deadline in `worker_loop` only while one is held. The batch is sent before `PaneEvent::Exited` and dropped on a restart.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- Unit tests in `records.rs` cover replacement, `id` subtrees, `app` from an ancestor and the 257th record; tests in `crates/kernel/src/terminal.rs` show that an unknown state, a value over each size limit and a bad `id` queue nothing, that RIS queues a clear of all, and that DECSTR and the alternate screen queue none.
- A test shows that a marked string with U+202E, U+200B and control characters in `title`, `msg` and `app` comes out of `status list` clean and does not appear in `Debug` output, an event, or a pane or tab record (R19).
- A report with a `title` and a `msg` shows them in `steg status list`.
- The pull request records one measurement: a flood of reports beside a `cat` pane, with the echo and Ctrl-C times, using the helper `hear-that-a-program-rang` step 1 adds to `crates/steg/tests/cli_send_and_watch.rs` (add the helper here if that has not landed).
