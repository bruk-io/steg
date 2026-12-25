---
kind: task
step: 5
delivers: [R5, R6, R20]
depends: [05-paste-and-submit]
size: 3
---
# Task: pane send takes several keys in one call

## What to build

Step 5 of `intent/send-a-prompt-or-interrupt-to-a-pane/plan.md` (R5, R6, R20 in `intent/send-a-prompt-or-interrupt-to-a-pane/spec.md`): `--key` may be given more than once.

**Do not start until the decision-1 change is on `main`.** A pull request that holds only a change to `docs/decisions/decision-1 - The-one-description-stegs-API-is-defined-in.md` must add `repeats` to the parameter table (false when absent; the parameter may then be one value or a list of them, and its CLI flag may be given more than once). This task does not write it.

It also needs `PaneCommand::Send` (task 03) and the R15 checks (task 05).

- `crates/sdk/src/description/shapes.rs`: `Param` gains `repeats: bool` with `#[serde(default)]`, set only on `pane.send`'s `key` in `methods/pane.rs`. `methods/shared.rs` and the `Param` literals in tests (`shapes.rs`, `request.rs`, `wire/connection.rs`) gain the field. The summary of `key` no longer says one key a call.
- `crates/sdk/src/description/request.rs`: `validate` takes, for a repeating parameter, one value or a non-empty list, and checks each, so one unknown name refuses the whole call. The refusal lists the names.
- `crates/steg/src/cli/tree.rs`: a repeating flag appends. `params.rs`: one value is sent as a string, as now, and several as a list.
- `crates/server/src/dispatch/pane.rs`: the `--text` with `--key` and R15 checks test that `key` is present, not that it is a string.
- `crates/server/src/runtime/input.rs` hands every name to `PaneCommand::Send` in order, and the pane's thread (`pane.rs`) joins their bytes into one piece.

## Done when

- `crates/server/tests/pane_send.rs` shows a list of keys arriving in order, and two `--key` flags work in `crates/steg/tests/cli_send_and_watch.rs` (R5).
- Two connections send lists at once to a raw reader and each list arrives unbroken; a unit test in `pane.rs` sees one write for a list (R6).
- A list with one unknown name is `BadRequest`, the message lists the names and nothing arrives (R4).
- A list of keys with `submit` or `paste` is `BadRequest` (R15), and `steg api call pane.send` with a list is covered in `cli_send_and_watch.rs` (R20).
- `crates/steg/tests/cli_drift.rs` passes.
- `just check` passes.
