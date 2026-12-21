---
kind: task
step: 8
delivers: []
depends: [08-sdk-name-field]
size: 2
---
# Task: PaneRecord::name tolerates a missing key when decoding

Cut from the review of task 08's own pull request (204, merged;
`https://github.com/bruk-io/steg/pull/204#issuecomment-7902408159`), carried into
`a-window-to-work-in`'s task 10 (`10-event-subscription-decoding`) as a dependency that task
cannot itself close (`crates/sdk/src/record.rs` is outside its files, and `plan.md` there lists
that file "Read, not changed"). This task closes it, against this intent instead, since this is
the intent that added the field.

## What to build

**`crates/sdk/src/record.rs`:** `PaneRecord::name` (`:134`) gains `#[serde(default)]`, kept as a
bare `String`, not wrapped in `Option<String>` - unlike this crate's three existing uses of
`#[serde(default)]` (`wire/handshake.rs:46-52`, `description/request.rs:23,46`,
`description/shapes.rs:150-155` - that last one's own doc comment states the identical reasoning
this task relies on: "so a newer client reading an older server's description... deserialises it
as `None`"), `name` stays `String` because it is conceptually never absent for a Rust caller to
handle as a third state - every pane has one from the moment it is minted (the field's own doc,
`:132-133`, unchanged by this task) - only unrecoverable across a version skew, which is a
narrower case than "a label-like field that can be truly unset." A missing key therefore
deserialises as `String::default()`, `""`.

Update `:132-133`'s own doc comment to say this plainly: "Unlike `label`, never missing when
client and server are the same build; `""` only when decoded from a server that predates this
field (`names-for-panes-nobody-named` task 08) - never produced by this build's own server."

**Forward-looking guidance, not a code fix here - checked, not assumed, that nothing needs one
today.** `crates/steg` (the CLI) never deserialises a typed `PaneRecord` anywhere - confirmed by
`grep`, zero hits - so it cannot be handed the empty string this task introduces at all. Its own
`pane show`/`pane list` already render a key genuinely absent from the server's raw JSON
reply correctly, with no change: `output.rs::field_value` (`:543-545`,
`object.get(name).cloned().unwrap_or(Value::Null)`) already substitutes `Value::Null` for a
missing key, and `table_cell_text`'s own `Value::Null` arm (`:316`) already prints `"-"` - the
`a-command-line-a-person-can-read` intent's own R3 states this rule by name ("a value that is
JSON `null`, or a missing field... prints `-`"). Checked separately, and worth naming because it
is the one place this task's own change could in principle surface: `table_cell_text`'s own
`Value::String(_)` arm (`:321-323`) falls through to `scalar_text`, which for a *present*,
empty string prints an actual empty cell, not `"-"` (confirmed by reading `scalar_text`,
`:557-567` - no special case for `""`) - so if some future Rust code ever deserialised a
`PaneRecord` with this task's own default and then fed its `name` into this same rendering path
as a JSON string rather than leaving the key out, it would show as a blank, not a dash,
inconsistent with R3's own rule for "no value known." Nothing in this repository does that
today. Name the rule for whoever adds the first consumer that does: a decoded `PaneRecord.name`
of `""` means "no name known," the same as a missing key, never a real, empty name - render it
accordingly (`"-"` in a table or `show`, omitted or substituted the same way `--json`'s own
"exactly what the server returned" contract already treats a key the server left out). The app
is the first candidate (`a-window-to-work-in` tasks 10-11 decode `TreeSnapshot`/`PaneRecord` for
the first time; whichever task first draws a pane's name from one inherits this rule, named here
so it is not assumed solved) - nothing is built against the app here, since it does not read
`name` yet.

**`docs/spec/doc-14 - Spec-wire-protocol.md`'s pane row:** add one sentence after the row
(task 08's own addition, unchanged in content) stating the forward-compatibility rule this task
establishes: a field added to an already-shipped record tolerates a missing key (optional or
defaulted), the same promise doc-2 section 6's "fields only ever added" already makes for the
wire's own JSON shape, now stated for a Rust consumer's own typed decode too.

**`.claude/rules/sdk.md`:** read directly (it already exists, scoped to `crates/sdk/**`, holding
judgement `boundaries.toml` and `architecture.md`'s lint can't make) - this is the right home: a
new bullet, alongside the existing ones on dependencies and the `local-socket` feature, stating
the rule for every future field added to an already-shipped record - optional (`Option<T>`) or
defaulted (`#[serde(default)]`), never a new bare required field, since an older server a newer
client's sdk talks to may predate it (cite this task and `names-for-panes-nobody-named` task 08
as the precedent this is drawn from, and decision-2 section 7/section 3's addendum for why the
hello handshake's own frozen `protocol` integer cannot be the thing that catches this instead -
confirmed directly, not assumed, by `a-window-to-work-in` task 10's own amendment, which read
both before reaching the same conclusion).

## Standing limits

- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `PaneRecord::name` carries `#[serde(default)]`; its own doc comment states the `""`-on-skew
  case plainly.
- A test (`crates/sdk/src/record.rs`'s own `tests` module, beside `pane_example()`/
  `pane_record_serde_round_trips`) decodes a `PaneRecord`'s own JSON with the `"name"` key
  removed and asserts it decodes successfully with `name == String::default()`, rather than
  failing - and a second test does the same through a full `TreeSnapshot` (beside
  `tree_snapshot_example()`), proving the default reaches a nested pane record too, not only a
  bare one.
- Negative control: with `#[serde(default)]` removed, both new tests fail with a "missing field
  `name`" decode error, confirming they exercise the fix and not something else.
- `output.rs::field_value`/`table_cell_text`'s own existing handling of a genuinely-missing
  `name` key is confirmed unchanged and correct by the reading above (R3's own rule already
  covers it) - stated on the pull request, not re-tested, since nothing there is being changed.
- The forward-looking rule (above) is stated on the pull request in the same terms, naming the
  app as the first future consumer it will concern.
- `docs/spec/doc-14 - Spec-wire-protocol.md`'s pane row gains the one sentence above.
- `.claude/rules/sdk.md` gains the one bullet above.
- `just test` passes (it selects the affected crates itself; this change must select
  `steg-sdk`), posted on the pull request.

## Why this delivers no requirement

This closes a compatibility gap task 08's own review found after this intent's spec was
written and accepted - not a new requirement, and not a correction to R10's own text, which
already states the forward direction (`doc-2 section 6`'s "fields only ever added") correctly;
this task adds the reverse direction R10 did not need to cover for its own acceptance criteria
to hold. Sized 2: one attribute, one doc-comment edit, two tests with a shared negative control,
one spec sentence, one rule bullet - no design uncertainty left, everything above checked
directly before being written down.
