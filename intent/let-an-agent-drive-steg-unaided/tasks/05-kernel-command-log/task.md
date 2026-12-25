---
kind: task
step: 5
delivers: [R7, R14]
depends: [04-marks-carry-a-token]
size: 5
---
# Task: The kernel counts typed commands from steg's own marks only

## What to build

The first of two parts of plan step 5: the kernel. `06-pane-record-says-commands` sends what this collects to the server and shows it. The step is split because the two parts together (the parser on the hot path, a new kernel module, events, the record and the CLI) are more than one 5. This part is a 5 because of the parser and its effect on every pane's output.

Also waits for `press-shift-return-and-other-exact-keys` plan step 2 (pull request 471's plan) to be on `main`. That step owns the one split of `Terminal::write` at the end of a sequence and the parser in `crates/kernel/src/cursor_blink_request.rs`, which follows the engine's grammar. Write no second matcher and no second splitter.

- That parser gains reports, each with the offset where its sequence ends, of steg's `133;C` and `133;D` marks with their `k=` value, and of nothing else new. Plan step 5 also lists reports of erases, line deletes and scroll-region sequences here. Only step 7 reads them, so they and their splits are left to the task cut for step 7, which is not yet cut: add none here.
- `Terminal::write` (`crates/kernel/src/terminal.rs`) splits there, so the engine's position at that byte can be read.
- New `crates/kernel/src/command_log.rs` (listed in `lib.rs`) consumes the reports and keeps only those carrying the terminal's token (from `04-marks-carry-a-token`): the count of commands started, whether one is running, and the latest ended one's number and exit code.
- `Terminal` queues what the log recorded apart from `take_command_marks`, which keeps moving statuses as now.
- `Terminal::start_again` clears the log.

## Done when

- `command_log.rs` tests: a `C` and `D` with the token are counted; with no token or a wrong token they are not; a stopped command ends with no code.
- A mark inside another string sequence, or split across two writes, is read as the engine reads it.
- `take_command_marks` returns what it did before, tokened or not.
- `start_again` clears the log.
- `crates/server/tests/kernel_write_throughput.rs` shows no regression, with the numbers on the pull request.
- `just check` passes.
