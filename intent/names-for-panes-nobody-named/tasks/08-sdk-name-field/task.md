---
kind: task
step: 8
delivers: [R10]
depends: [02-generated-names]
size: 2
---
# Task: sdk: a pane's record and list gain a name field

## What to build

This is plan step 8. Depends only on the generated-names task (`Pane::name()` existing);
independent of the grammar tasks and the decision record - it may land any time after its one
dependency, chosen here to land right after it so the field is real as soon as possible.

`crates/sdk/src/description/methods/pane.rs::pane_fields` gains one field, `name`, appended
after `size` (the table's current last field) - `field("name", ValueKind::Text, "Its name: the
label if it has one, the generated name otherwise")`. No change to `crates/steg/src/cli/
output.rs`'s own rendering rules: `-q` still reduces a record to `fields[0]` (`id`), `--json`
still prints every declared field unchanged. `session`/`tab`/`client` records are unchanged
(generated names are panes only).

`docs/spec/doc-14 - Spec-wire-protocol.md`'s pane row gains `name` at its own end.

No kernel/server dispatch change in the ordinary case, but check while building this task
whether wherever a `PaneRecord` is actually built from a `Pane` (look for it near
`crates/server/src/dispatch/outcome.rs` or wherever the dispatch layer turns a `Pane` into its
wire record) lists fields by hand or reads them generically; if by hand, add `name:
pane.name().to_string()` there too.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `pane_fields` gains `name`, appended after `size`, with the exact text above; the existing
  field-count/shape test for `pane_fields` is extended to cover it.
- `docs/spec/doc-14 - Spec-wire-protocol.md`'s pane row gains `name` at its own end.
- A functional test in `crates/server/tests/dispatch/pane.rs` proves `pane.show`/`pane.list`'s
  own JSON reply carries `name`, matching a label when one is set and the generated name
  otherwise.
- `session`/`tab`/`client` records are unchanged - no test newly asserts a `name` field on any
  of them.
- Negative control, posted on the pull request: with the `name` field removed from
  `pane_fields` (or its population removed from the dispatch side, whichever a scratch edit
  reaches more directly) by a scratch edit, the functional `pane.show`/`pane.list` test fails;
  restored to the final commit, it passes.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
