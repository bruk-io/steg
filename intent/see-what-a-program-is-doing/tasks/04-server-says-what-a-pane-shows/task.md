---
kind: task
step: 4
delivers: [R3, R5, R6, R17, R20]
depends: [01-answer-and-list-reports]
size: 5
---
# Task: The server decides what a pane shows, and the CLI and a watch say it

## What to build

Plan step 4 (R3, R5, R6, R17, R20). It is a 5 and the plan's riskiest step: one function now decides what every pane shows, over today's typed-command status. It is not split, since the function, the field that carries its answer and the event cannot be tried apart.

- `crates/kernel/src/records.rs` and `pane.rs`: one pure function from the records, steg's own status and (from task 10) the bell to `Shown`. Order within a pane: waiting, failed, bell, running, finished. `idle` shows nothing. steg's own running is left out while there is a waiting, running or idle record. Among records in the shown state the last updated gives kind and progress. A pane's tick for ranking moves when its state changes, not on each progress report.
- Restart drops every record; the program ending drops running, waiting and idle and keeps finished and failed. Nothing else in this task ends waiting.
- What an older client gets (R39): `PROTOCOL_VERSION` does not change, `Status` in `crates/sdk/src/status.rs` keeps its three values and `Failed` its required `exit_code`. Do not take the spec design's optional `exit_code`. Waiting, bell, progress and kind travel in a new defaulted field `shown: Option<Shown>` on `PaneRecord` and on `pane.status_changed`. `Shown` is `{ state: running|waiting|finished|failed|bell, kind: Option<permission|question|auth>, progress: Option<u8>, exit_code: Option<i32> }`. `status` is what `Status` can say of the same pane with the bell left out: null while waiting and for a reported failure.
- `crates/server/src/runtime/events.rs`: one helper reads what a pane shows before and after a change and emits `pane.status_changed` (with `status` and `shown`) only if it changed. Reports, marks, input and expiry all go through it. After `pane.exited`, a pane with records also gets `pane.status_changed`.
- `crates/server/src/dispatch/pane.rs` fills `shown` in `record_for` (so `pane show`, `pane list` and the first tree of `event watch`). `crates/sdk/src/description/methods/pane.rs` and `event.rs` describe the field and event. `StatusRecord.shown` is now true for the record being shown.
- `docs/spec/doc-14 - Spec-wire-protocol.md` (the `pane.status_changed` row, `shown`) and `doc-15 - Spec-domain.md` (status, several records in a pane).

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- `steg event watch --all` beside `printf '\e]7501;state=blocked:kind=question\a'` shows the pane waiting with its kind.
- Unit tests of the pure function cover each pair of states, running over finished, the last updated giving progress, idle showing nothing, and typed running hidden under a waiting record (R3).
- The existing status tests in the kernel, server, app and `crates/server/tests/zsh.rs` pass with their assertions unchanged; only record constructions gain `shown` (R5).
- Kernel tests show waiting surviving 24 hours, input, `acknowledge_pane` and focus changes, and ending on replace, clear, exit, restart and RIS (R6).
- A test decodes a waiting record and a reported-failed record with the old `status` enum (R39).
- A server test shows that after reports the program read nothing, the current pane and tab are unchanged and no client was asked to show a session (R20).
- doc-14 and doc-15 describe `shown`.
