---
kind: task
step: 4
delivers: [R4]
depends: [03-table-renderer]
size: 3
---
# Task: show as aligned field: value lines, with a nested value indented underneath

## What to build

This is the plan's step 4, delivering R4. Read `a-command-line-a-person-can-read.R4`
(`asdlc requirement show a-command-line-a-person-can-read.R4 --root <worktree>`) and the
plan's own Step 4 before starting. Depends on task `03-table-renderer`: `display_order`
and `table_cell_text` already exist; this task calls both and defines neither again.

`crates/steg/src/cli/output.rs` gains `render_fields(fields: &[Field], object:
&Map<String, Value>) -> Vec<u8>`: one `field: value` line per `display_order` entry,
upper-case field names (matching R1's header convention) padded to the widest, with
every value's own starting column aligned so every `:` lines up. A `Value::Array`/
`Value::Object` value (today, only `tab_fields.layout`) is pretty-printed, indented
beneath its own `field:` line instead of inline, recursively for further nesting -
this is the one place this task changes what a reader is actually shown, not only how
it is laid out, since a layout tree inlined as compact JSON is exactly what Bruk's own
problem report named as hard to read. Every scalar value goes through
`table_cell_text` (R3's rules - `-`, `yes`/`no`, `WxH` - apply here exactly as in the
table). A record with no declared fields prints nothing, unchanged
(`render_record`'s own existing `if fields.is_empty()` guard, around `:119-121`,
untouched).

`render_record`'s own plain-text branch (around `output.rs:134`, the
`Ok(line(&record_row(fields, object)))` fallthrough) calls `render_fields` in place of
`line(&record_row(fields, object))`. This is the second, and last, call site of
`record_row` (task `03-table-renderer`'s own call site, inside `render_records`, already
moved) - delete `record_row` (around `:250-256`) in this task, along with its now-orphaned
helper status.

**Golden-output note, same caveat as task `03-table-renderer`'s:**
`names-for-panes-nobody-named`'s own task `08-sdk-name-field` appends a `name` field to
`pane_fields` independently of this task. `render_fields` needs no code change when that
happens, but every `pane show` labelled-line example this task's own tests build gains a
NAME line, promoted to second position, the moment that field exists. State on this
task's own pull request whether task 08 has already landed, and update this task's
golden test output if so.

Tests: `output.rs`'s own `#[cfg(test)]` module gains tests for `render_fields`
(field-name alignment to the widest; a `Value::Object` value - a hand-built
`layout`-shaped field - indented beneath its own line, recursively nested one level
deeper; a scalar through each of R3's rules). The split-off plain half of
`record_renders_plain_json_and_quiet_through_a_real_server` (task
`01-split-mixed-output-tests`) is rewritten here for the new labelled-line shape, built
against a real `session show --json` reply the same way the original test already was.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or
  comment.
- Follow in full every skill you load for this task (including `testing`), use `asdlc`
  for this task's own branch and documents, never typing frontmatter by hand.

## Done when

- `render_fields` exists in `output.rs`, with the rules stated above, covered by its own
  unit tests, including a nested `Value::Object`/`Array` indented recursively.
- `render_record`'s plain-text branch calls `render_fields`; `record_row` no longer
  exists anywhere in `output.rs`.
- A record with no declared fields still prints nothing.
- The split-off plain half of `record_renders_plain_json_and_quiet_through_a_real_server`
  is rewritten for the new labelled-line shape.
- If `names-for-panes-nobody-named`'s task 08 has landed before this task merges, this
  task's own golden test output is updated for the new NAME line; this is stated on the
  pull request either way.
- No image is owed by this task: nothing drawn in the app changes.
- `just check` passes on this task's own branch, posted as evidence on the pull request
  at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, both
  posted on the pull request.
- The pull request's push is verified on GitHub (`gh pr view <n> -R bruk-io/steg --json
  headRefOid,changedFiles`) before reporting this task done.
