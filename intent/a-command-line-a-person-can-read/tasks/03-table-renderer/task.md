---
kind: task
step: 3
delivers: [R1, R2, R3, R5, R6]
depends: [01-split-mixed-output-tests, 02-reverse-decision-4-header-alignment]
size: 5
---
# Task: A readable, aligned table for every list, and doc-2's reworded output passages

## What to build

This is the plan's step 3, delivering R1, R2, R3, R5 and R6 together: read
`a-command-line-a-person-can-read.R1`, `.R2`, `.R3`, `.R5` and `.R6`
(`asdlc requirement show a-command-line-a-person-can-read.R<n> --root <worktree>`) and
the plan's own Step 3 before starting. Depends on task `01-split-mixed-output-tests`
(the two split functions already exist, ready to rewrite - this task does not re-split
them) and task `02-reverse-decision-4-header-alignment` (the decision this task's own
behaviour implements is recorded as reversed before the behaviour lands).

**Why one task for five requirements, at size 5, not split further:** R1, R3 and R5 are
one cohesive new renderer - `display_order`, `table_cell_text` and `render_table` share
data (fields, a record) and are tested together in one module; R2 and R6 are properties
this renderer satisfies by construction, proved by re-running two existing, untouched
tests, not by new code. Splitting the renderer's own three functions from each other
would leave an unmergeable partial table with no caller that compiles against it. The
doc-2 reword and the `cli_exit_statuses.rs` fix below are each a few lines that ride with
this same commit because they document and prove the exact behaviour this task builds,
not a second piece of work.

**`crates/steg/src/cli/output.rs` gains three new, pure functions** (no server, no clap -
the module's own existing design):
- `display_order(fields: &[Field]) -> Vec<&Field>` (R5): `fields[0]` stays first always.
  Of the rest: a field named `name` moves to second if the method declares one; else a
  field named `label` moves to second if it declares one; else nothing moves. Every
  other field keeps its declared relative order, except a field whose declared
  `ValueKind` is `ValueKind::Path` (today, only `pane_fields.cwd`), which moves to the
  very end.
- `table_cell_text(value: &Value) -> String` (R3): `Value::Null`, or an absent field
  (`output.rs::field_value`, already substitutes `Value::Null`) → `"-"`. `Value::Bool` →
  `"yes"`/`"no"`. A JSON object with exactly the two integer keys `columns` and `rows`
  (the shape `pane_fields.size` actually carries) → `"{columns}x{rows}"`. Everything else
  falls back to `scalar_text`'s own existing sanitisation (around `:288-295`) for a
  literal tab/newline/carriage-return. Keep this function separate from `scalar_text`
  itself - `-q`'s own call site (R6) must never call it.
- `render_table(fields: &[Field], objects: &[&Map<String, Value>]) -> Vec<u8>` (R1): one
  upper-case header line (`display_order`'s own field names, upper-cased), then one row
  per object, each cell `table_cell_text`'s own text - every column two-space-padded to
  its own widest value, header included, counted in `char`s, not display cells (R3's own
  named limit). A zero-record list prints nothing at all, not even the header, exactly as
  today's `render_records` with no elements already prints nothing.

`render_records`'s own plain-text branch (around `output.rs:173-175`) calls
`render_table` instead of `lines(objects.iter().map(|object| record_row(fields,
object)))`. Do **not** delete `record_row` (around `:250-256`) in this task:
`render_record`'s own plain-text branch still calls it until task
`04-show-as-labelled-lines` moves that call site too.

**`docs/spec/doc-2 - Spec-CLI.md` gains three reworded passages**, each describing the
table this task builds, still "the same piped or not" (R2):
- Section 6 (around `:220`): the sentence "A list is one record per line, tab-separated,
  in a fixed column order, with full identifiers. No header line and no alignment,
  ever: its bytes are the same piped or not." is reworded to describe the aligned,
  headered table instead, keeping "the same piped or not."
- Section 9 (around `:320`, the 2026-11-15 bullet "Lists are tab-separated, with full
  identifiers, no header and no alignment, the same piped or not"): add a 2026-12-20
  bullet beside it recording the reversal, quoting Bruk the same way task
  `02-reverse-decision-4-header-alignment` quotes him in `decision-4`.
- Section 10 (around `:356`, the "Lists" row: "Tab-separated, full identifiers, no
  header | The same bytes piped or not"): reworded to the new behaviour, still "the same
  bytes piped or not."

Section 4's "Outside a steg terminal there is no context" sentence (around `:166`) and
section 2's `steg`/`steg <noun>` sentence (around `:55`) are **not** touched by this
task - they belong to task `06-default-target-when-none-given` (R8) and task
`05-noun-and-verb-descriptions` (R7) respectively.

**Rewrite the one test the plan's own grep found outside `cli_output_formats.rs`:**
`crates/steg/tests/cli_exit_statuses.rs::without_json_a_successful_command_prints_
nothing_on_stdout` (around `:248-318`) builds an `expected_row` by hand (around
`:312-316`, tab-joined) and asserts the old tab-separated row for a non-empty
`session list` with no `--json`/`-q` at all. Rewrite lines 307-317 to build and assert
the new table row instead - build the expected table independently of `output.rs` (the
same way `expected_plain_row`/`expected_table` is built in `cli_output_formats.rs`),
never by calling the renderer under test.

**Re-run the plan's own repository-wide grep for any other consumer of the plain form**
before calling this task done: `grep -rn '"list"\|"show"' crates/*/tests/*.rs`, reading
every match for a `run_steg`/equivalent call with neither `--json` nor `-q`, and
`grep -rn "steg "` across `justfile`, `tools/`, `design/`, `docs/` (excluding
`docs/spec`, `docs/decisions`, `docs/history`) and `crates/app/scenarios/*.toml`. The
plan's own run of this grep found nothing beyond the one test above and the two tests
`cli_output_formats.rs` already covers (task `01-split-mixed-output-tests`'s concern);
confirm this is still true at the time you build, and name on the pull request anything
the grep turns up that this task's own text does not already cover.

**A known limit, named rather than fixed - state it on the pull request and in doc-2:**
`api list`'s own real reply is the raw `Method` array, never the `{"method": ...,
"summary": ...}` shape `api_method_fields()` declares (`crates/sdk/src/description/
methods/api.rs`'s own module doc). Under R3's own `-` rule, `api list`'s plain form will
print a visible `-` in every row's METHOD column, because the real object carries no
`method` key matching the declared field. This is a pre-existing gap the new table makes
visible, not a regression this task introduces. Do **not** special-case `api.list` in
the renderer (against `.claude/rules/binary.md`: nothing here is written by hand) and do
**not** change what `api.list` itself returns - both are out of scope for this intent, by
the orchestrator's own decision. Instead: name the limit plainly in this task's own pull
request description, and add one sentence to `docs/spec/doc-2 - Spec-CLI.md` where
`api list` is described (the "Every method, one per line" row in section 8's command
table, around `:298`, or the "steg api list prints every method, one per line" prose in
section 2, around `:67` - pick whichever reads more naturally once written) naming that
its plain-text METHOD column prints `-` for this reason. Carry it as an open item for
Bruk; do not resolve it further here.

**Golden-output note, named so it is not a surprise:**
`names-for-panes-nobody-named`'s own task `08-sdk-name-field` appends a `name` field to
`pane_fields` independently of this task, and can land before, during or after it.
`display_order` needs no code change when that happens (it already reads past an
appended field correctly), but every `pane list`/`pane show` table example this task's
own tests build - and the ones `04-show-as-labelled-lines` builds - gain a NAME column,
promoted to second position, the moment that field exists. Whichever of (this task) and
(naming's task 08) lands second is the one that updates the other's golden test output.
State this on this task's own pull request if task 08 has already landed by the time you
build, and check again immediately before merging.

Tests: `output.rs`'s own `#[cfg(test)]` module gains unit tests for `display_order`
(the `cwd`-to-end reorder; the `name`-then-`label`-then-nothing promotion; every other
field's relative order preserved), `table_cell_text` (`-`, `yes`/`no`, `WxH`, and the
tab/newline/carriage-return fallback), and `render_table` (header case, column widths,
zero records prints nothing). The split-off plain half of
`records_render_plain_json_and_quiet_through_a_real_server` (task
`01-split-mixed-output-tests`) is rewritten here for the new table shape. The
`cli_exit_statuses.rs` test is rewritten as described above.
`a_non_empty_list_is_byte_identical_through_a_pty_and_a_pipe`
(`cli_output_formats.rs:730-764`) is untouched by this task and re-run as this task's own
proof of R2 for the new form - its existing negative control (the pty-side `stty raw
-echo` removed) is re-run too and posted on the pull request.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or
  comment.
- Follow in full every skill you load for this task (including `testing`), use `asdlc`
  for this task's own branch and documents, never typing frontmatter by hand.

## Done when

- `display_order`, `table_cell_text` and `render_table` exist in `output.rs`, each with
  the rules stated above, each covered by its own unit tests.
- `render_records`'s plain-text branch calls `render_table`; `record_row` still exists
  and is still called by `render_record` (unchanged by this task).
- doc-2 sections 6, 9 and 10 are reworded as described, each "the same piped or not."
- `cli_exit_statuses.rs::without_json_a_successful_command_prints_nothing_on_stdout`
  asserts the new table row, built independently of `output.rs`.
- The plan's repository-wide grep for another plain-form consumer is re-run at build
  time and its result (nothing new, or what it found) is posted on the pull request.
- The `api list` plain-text gap is named on the pull request and in doc-2 where
  `api list` is described, not fixed in the renderer and not fixed by changing what
  `api.list` returns.
- If `names-for-panes-nobody-named`'s task 08 has landed before this task merges, this
  task's own golden test output is updated for the new NAME column; this is stated on
  the pull request either way.
- `a_non_empty_list_is_byte_identical_through_a_pty_and_a_pipe` passes untouched, with
  its negative control re-run and posted as evidence on the pull request.
- No image is owed by this task: nothing drawn in the app changes.
- `just check` passes on this task's own branch, posted as evidence on the pull request
  at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, both
  posted on the pull request.
- The pull request's push is verified on GitHub (`gh pr view <n> -R bruk-io/steg --json
  headRefOid,changedFiles`) before reporting this task done.
