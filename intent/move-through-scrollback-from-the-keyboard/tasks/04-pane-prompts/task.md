---
kind: task
step: 4
delivers: [R4, R14, R15]
depends: [03-doc-2-pane-prompts]
size: 5
---
# Task: steg pane prompts answers where the prompts are

## What to build

Step 4 of `../../plan.md`: R4, R14 and R15 of `../../spec.md`. `steg pane prompts <target>` and
the `pane.prompts` method answer where a pane's shell prompts are. Follow `pane.find` from end to
end. It is a 5 because it has moving parts in the SDK, the kernel and the server, and a promise
about holding nothing up.

- New `crates/sdk/src/prompts.rs`: `Prompts::Found { rows: Vec<RowId>, next: Option<RowId> }`,
  `Gone` and `AlternateScreen`, with `MAX_PROMPTS` (1000). `next` is exclusive: what starts before
  it has not been read. Export it from `lib.rs`.
- New `crates/kernel/src/prompts.rs`: from just before a row, or from the newest, read towards
  older rows. A row is a prompt when `semantic_prompt()` is `Prompt`, not `PromptContinuation`,
  read through `RowRef` as `find.rs` does. One part reads at most `PART_ROWS` (4096) rows.
  `Terminal::prompts` in `terminal.rs` answers the alternate screen and an old epoch first. The
  engine marks rows for every sender, which gives R4. steg adds no integration to another shell.
- `crates/sdk/src/description/methods/pane.rs` gets `pane.prompts`;
  `description/methods/tests.rs` gets the pair and the method count, one more than `main` has
  when this is built (49 to 50 when the plan was written). The CLI is generated from the
  description, and its output follows `pane find`.
- Server: `PaneCommand::Prompts` and a sender beside `FindSender` in `crates/server/src/pane.rs`;
  the arm, the list and the parameter check in `dispatch/pane.rs`; `("pane.prompts", true)` in
  `dispatch/lookup.rs`; `prompts_and_dispatch` in `runtime/input.rs`, which releases the lock
  before it waits; the route in `runtime/mod.rs`.
- Add the time of one part, on a full history with no prompt, to
  `crates/server/tests/kernel_find_time.rs`, at the largest history `main` allows then.

Tests go in a new `crates/server/tests/pane_prompts.rs`, with marks printed by `printf` in a `sh`
pane.

## Done when

- `steg pane prompts <target>` prints the rows prompts start at, newest first, with where to go
  on from, and `pane page` can read from each.
- `pane_prompts.rs` shows the order, going on with `next`, `Gone`, `AlternateScreen` as distinct
  from a pane with no prompts, and the CLI command's output.
- It shows that continuation and `k=c` rows are not answered.
- It shows that after a width change the same prompts' first rows are named.
- The method is in the API description, and the description tests pass with the new count.
- `kernel_find_time.rs` times one part on a full history with no prompt, and the pull request
  states the figure.
- The server releases its lock before it waits for the pane's worker.
- `just check` passes.
