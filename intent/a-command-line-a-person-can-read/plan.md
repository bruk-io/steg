---
kind: plan
---
# Plan: A command line a person can read

## Decisions on the spec's own areas of concern

Made by the orchestrator standing in for Bruk (he delegated deciding these: "Please leverage
fable in my place for okaying merge requests and other decisions"), recorded here rather than
left for a worker to guess:

- **C1 (several app clients): accepted as the spec has it.** With more than one app client
  there is no default (no step below builds "the one most recently focused"); the refusal
  lists each connected app client's own `sessions_viewed` result among the candidates, so it is
  still concrete, not a guess.
- **C2: accepted.** `sessions_viewed` answering more than one session for a single client falls
  through to "no default," never a guess at which one is meant.
- **C3: accepted, with the split done as the spec's own Design section asks.** Checked directly
  against `crates/steg/tests/cli_output_formats.rs`: of the three functions the spec names,
  two genuinely mix a plain-text assertion with `--json`/`-q` assertions in one function
  (`records_render_plain_json_and_quiet_through_a_real_server`, `record_renders_plain_json_and_
  quiet_through_a_real_server`) and are split by Step 1, below, as its own first commit,
  behaviour unchanged. The third the spec names,
  `quiet_with_no_id_field_prints_the_first_declared_field` (`:588-620`), has no plain-text
  assertion at all today - only a `--json` fetch (used to compute the expected quiet output, not
  asserted as a contract of its own) and a `-q` assertion - so it already is "the existing test,
  untouched" and needs no split; this plan does not touch it, and names the discrepancy with the
  spec's own text as a departure, not a silent correction. A fourth test the spec's own Design
  section does not name at all, found by this plan's own grep (Step 3's proof): `crates/steg/
  tests/cli_exit_statuses.rs::without_json_a_successful_command_prints_nothing_on_stdout`
  (`:248-318`) asserts, at its own lines 300-317, the exact old tab-separated row for a
  non-empty `session list` - it is not a `--json`/`-q` regression proof at all (its own `--json`
  call only supplies field values to build the expected row), so it is not split; its plain-text
  assertion is rewritten directly in Step 3, the same way the plain half of the two split
  functions is.
- **C4 (naming intent's task 09 and this spec's R9): resolved, not left open.** Checked against
  `asdlc task new --help` and the asdlc source (`src/asdlc/domain/documents.py::qualify`,
  `src/asdlc/domain/lint.py`, `src/asdlc/domain/requirements.py`, read directly in this
  repository's own `$DEV_ROOT/asdlc` checkout): a task's `delivers:` frontmatter line is checked
  with `qualify(task.slug, ref)`, and `qualify` leaves a ref alone when it already contains a
  `.` - so a task of one intent **can** be recorded as delivering another intent's requirement,
  by writing the other requirement's dotted id straight into `delivers:`, and `asdlc requirement
  list` tracks it (`requirements()` keys its per-task list by the qualified id, whichever task
  supplied it). There is no equivalent at the plan-step level usable across two unrelated,
  already-accepted sibling intents: `--depends` is intent-local (`asdlc task new --help`: "Another
  task of this intent"; lint refuses a `depends` naming anything else), and the `- intent:
  <child>` hand-over is for a child intent that names this plan's slug as its own `parent`,
  which `names-for-panes-nobody-named` does not and should not (it is a sibling, not a child of
  this one). So: this spec's R9 is **not** built by a task of this plan. It is delivered by
  `names-for-panes-nobody-named`'s existing task `09-cli-discoverability`
  (`intent/names-for-panes-nobody-named/tasks/09-cli-discoverability/task.md`, currently
  `delivers: [R9]`, status `ready`, no code built yet), amended by its own small pull request
  containing nothing else - a precondition of Step 7, below, not performed by this plan or by
  Step 7 itself - to:
  - widen its frontmatter to `delivers: [R9, a-command-line-a-person-can-read.R9]`, so this
    spec's R9 reads `built` in `asdlc requirement list` exactly when that task's own pull
    request merges, the same moment `names-for-panes-nobody-named.R9` does (they are delivered
    by the same code, landing together, which is the whole point of C4);
  - add this spec's own R9 text (the "one concrete, typeable next step" for `missing_context`/
    `incomplete_target`, and `connect.rs::run`'s candidate-printing fix already planned there)
    to its "What to build" and "Done when" sections, so the task document itself states both
    requirements it now delivers, not only its frontmatter.

  Step 7 below still carries `- delivers: R9` (this plan's own, bare, qualifying to this
  intent - the rule the task itself states: "no step claims a requirement of another intent").
  When tasks are eventually cut from this plan, Step 7's own task (if one is cut at all) is a
  zero-code pointer, the same shape `a-terminal-to-use-every-day/13-cursor-fix-pr99` already
  uses for a requirement built entirely outside that plan's own tasks ("No code in this task...
  This task exists only so `asdlc document check` sees R8 delivered somewhere") - needed only
  because `asdlc`'s own coverage check requires a task cut from every step of a plan that has
  cut any tasks at all, with no escape hatch for "a sibling intent's task already delivers
  this." Named here as a precondition for whoever cuts this plan's tasks, not decided further by
  this plan, which only writes the requirements and their order of work.

## Files that change

- crates/steg/src/cli/output.rs
- crates/steg/src/cli/mod.rs
- crates/steg/src/cli/describe.rs (new)
- crates/steg/src/main.rs
- crates/sdk/src/description/methods/mod.rs
- crates/sdk/src/description/methods/nouns.rs (new)
- crates/sdk/src/description/mod.rs
- crates/sdk/src/lib.rs
- crates/steg/tests/cli_output_formats.rs
- crates/steg/tests/cli_exit_statuses.rs
- docs/spec/doc-2 - Spec-CLI.md
- docs/decisions/decision-4 - The-CLI-keeps-stegs-grammar-and-follows-Rex-where-undecided.md
- crates/server/src/dispatch/lookup.rs
- crates/server/src/dispatch/kernel_error.rs (read; no change expected - see Step 6)
- crates/server/src/dispatch/mod.rs (read; no change - `Context`, used unchanged)
- crates/kernel/src/tree.rs (read; no change - `sessions()`, `clients()`, `sessions_viewed`,
  `session(id).current_tab()`, `Tab::current()` are all existing public accessors)
- crates/kernel/src/tab.rs (read; no change)

Not listed because this plan's own steps do not change them, only cite or wait on them:
`intent/names-for-panes-nobody-named/tasks/09-cli-discoverability/task.md` (amended by its own,
separate pull request, per C4 above) and every file `names-for-panes-nobody-named`'s own plan
touches to deliver its R1-R3 (grammar) and R4-R5 (generated names).

## Order of work

### Step 1: test - split the two genuinely mixed plain/`--json`/`-q` functions (C3)

Groundwork, no `- delivers:` line. Lands first, its own commit, behaviour unchanged - proof is
that `just test -p steg` passes identically before and after, since nothing here edits an
assertion yet.

In `crates/steg/tests/cli_output_formats.rs`:
- `records_render_plain_json_and_quiet_through_a_real_server` (`:245-298`) splits into two
  functions: one keeping the plain-text assertion alone (`stdout_of(&plain)` against
  `expected_plain_row`-built rows, `:281-283`) - the function Step 3 below rewrites for the new
  table form - and one keeping the `-q` and `-q --json` assertions (`:285-297`) verbatim, moved,
  not re-derived, so its own text is unchanged except for its new name and the removal of the
  `plain`/`expected_plain` lines it no longer needs.
- `record_renders_plain_json_and_quiet_through_a_real_server` (`:302-331`) splits the same way:
  the plain-text assertion (`:322-324`) into its own function (Step 4 rewrites it for `show`'s
  labelled-line form), the `-q` assertion (`:328-330`) into another, moved verbatim.

`quiet_with_no_id_field_prints_the_first_declared_field` (`:588-620`) is **not** touched: it has
no plain-text assertion to split out (checked directly - only a `--json` call, used to compute
`expected`, and a `-q` call), so it is already "the existing test, untouched" this plan's own
later steps must leave alone. Named in the Decisions section above as a departure from the
spec's literal text ("each of these is edited... none of them is 'the existing test, untouched'
in the literal sense"), not acted on further here.

Proof: `just test -p steg` (or whatever `just show-affected` selects for this diff) passes, with
a diff limited to moving and renaming test functions - no assertion's own expected value
changes. Negative control not needed: nothing behavioural changes in this step.

### Step 2: decision record - reverse decision-4's A2 and B10

Groundwork, no `- delivers:` line. Lands second, in its own pull request containing nothing else
(CLAUDE.md: "A decision record changes only by a pull request that contains nothing else"),
strictly before Step 3, per this spec's own instruction.

`docs/decisions/decision-4 - The-CLI-keeps-stegs-grammar-and-follows-Rex-where-undecided.md`:
the "Answered by Bruk on 2026-11-15" table's own A2-and-B10 row ("Not as Rex: a list is
tab-separated, with full identifiers, no header and no alignment, the same piped or not")
is edited in place to record the reversal, dated 2026-12-20, quoting Bruk's own words from the
intent's Problem section ("I lean towards the same output everywhere plus `--json` for scripts" /
"agreed and we can reverse that earlier decision."): the list is now a readable, aligned table
with a header, the same piped or not, and `--json` is the form a script uses instead. The A2
section's own "Recommended"/"Alternative"/"Cost of the wrong choice" prose (`:94-108`) and B10's
own equivalent (`:335-344`) are each edited to say the table is now printed, reversing their own
"never print one"/"no alignment, ever" text, with the same 2026-12-20 date and quote - not
superseded by a new decision record, since this changes exactly these two existing points
(CLAUDE.md's own rule: a decision record changes only by a pull request that contains nothing
else, which this step's own pull request is).

No code, no spec edit, in this step's own pull request.

Proof: `asdlc branch check` on this step's own branch, printing nothing, is what proves the pull
request touches only this one document (the same proof `names-for-panes-nobody-named`'s own
Step 4 names for its decision record).

### Step 3: the table renderer, and doc-2's three reworded output passages (R1, R2, R3, R5, R6)
- delivers: R1, R2, R3, R5, R6

Depends on Step 1 (the two split functions already exist to be rewritten, not re-split here) and
Step 2 (the decision this step's own behaviour implements is already recorded as reversed before
the behaviour itself lands).

`crates/steg/src/cli/output.rs` gains, all pure, all unit-testable with no server and no clap
(the module's own existing design):
- `display_order(fields: &[Field]) -> Vec<&Field>` (R5): `fields[0]` stays first; of the rest, a
  field named `name` moves to second if the method declares one, else a field named `label` if
  it declares one, else nothing moves; every other field keeps its declared relative order,
  except a field whose declared `ValueKind` is `ValueKind::Path` (today, only `pane_fields.cwd`),
  which moves to the very end.
- `table_cell_text(value: &Value) -> String` (R3): `Value::Null` or an absent field → `"-"`;
  `Value::Bool` → `"yes"`/`"no"`; a JSON object with exactly the two integer keys `columns` and
  `rows` (the shape `pane_fields.size` actually carries) → `"{columns}x{rows}"`; everything else
  falls back to `scalar_text`'s own existing sanitisation (`:288-295`) for a literal tab/newline/
  carriage-return - `table_cell_text` is a new function, kept separate from `scalar_text` itself,
  so `-q`'s own call site (R6) is never touched.
- `render_table(fields: &[Field], objects: &[&Map<String, Value>]) -> Vec<u8>` (R1): one
  upper-case header line (`display_order`'s own field names, upper-cased, two-space-padded to
  each column's widest value including the header itself - counted in `char`s, not display
  cells, R3's own named limit), then one row per object, each cell `table_cell_text`'s own text,
  same padding. A zero-record list prints nothing at all, not even the header, exactly as
  today's `render_records` with no elements already prints nothing.

`render_records`'s own plain-text branch (`output.rs:173-175`) calls `render_table` instead of
`lines(objects.iter().map(|object| record_row(fields, object)))`. `record_row` itself
(`:250-256`) is **not** deleted in this step: `render_record`'s own plain-text branch still
calls it until Step 4 moves that call site too (the spec's own Design: "deleted once both call
sites move").

`docs/spec/doc-2 - Spec-CLI.md`: section 6's three sentences naming "no header line and no
alignment, ever... its bytes are the same piped or not" are reworded to describe the aligned,
headered table this step builds, still "the same piped or not" (R2); section 9 gains a
2026-12-20 bullet recording the reversal, quoting Bruk, beside the existing 2026-11-15 one;
section 10's "Lists" row is reworded from "Tab-separated, full identifiers, no header" to the
new behaviour. Section 4's "Outside a steg terminal there is no context" sentence and section
2's `steg`/`steg <noun>` sentence are **not** touched here - they are Step 6 (R8, Slice 2) and
Step 5 (R7) respectively, each in its own step's own commit.

**The grep this spec's own instruction and the task's own brief both ask for**, run directly
against this repository before writing this step: `grep -rn '"list"\|"show"' crates/*/tests/
*.rs`, followed by reading every match for a `run_steg`/equivalent call with neither `--json` nor
`-q`, and a separate `grep -rn "steg "` across `justfile`, `tools/`, `design/`, `docs/` (excluding
`docs/spec`, `docs/decisions`, `docs/history`) and `crates/app/scenarios/*.toml`. Found: no
`justfile` recipe, `tools/` script, scenario file or doc outside `docs/spec`/`docs/decisions`
calls `steg <noun> list`/`show` and parses plain output at all - confirming `names-for-panes-
nobody-named`'s own plan found the same thing for the target grammar ("No skill, rule or
scenario file names the target grammar at all"). Inside `crates/steg/tests/`, every plain-form
call but one is either already in `cli_output_formats.rs` (Step 1's concern) or asserts only an
exit status or a stderr message, never stdout's shape (`cli_terminal_context.rs:258,291`;
`server_show_stop.rs:171`). The one exception, found by this grep and **not named by the
spec's own Design section**: `crates/steg/tests/cli_exit_statuses.rs::without_json_a_successful_
command_prints_nothing_on_stdout` (`:248-318`) builds an `expected_row` by hand (`:312-316`,
tab-joined) and asserts `stdout_of(&listed_plain) == format!("{expected_row}\n")` (`:317`) for a
non-empty `session list` with no `--json`/`-q` at all - this is exactly the old tab-separated
form, asserted directly, and this step rewrites lines 307-317 to build and assert the new table
row instead (one call to `render_table`'s own expected shape, built independently of
`output.rs` the same way `expected_plain_row` already is in `cli_output_formats.rs`, never by
calling the renderer under test). This is a gap in the spec's own "regression proof, named
exactly" section, not a defect in the code - recorded here and in this plan's Risks, and again
in this task's own report, rather than silently patched with no mention.

**A known limit, named rather than fixed:** `api list`'s own real reply is the raw `Method`
array (`name: {noun, verb}`, ...), never the `{"method": ..., "summary": ...}` shape
`api_method_fields()` declares (`crates/sdk/src/description/methods/api.rs`'s own module doc:
"the one place... a served method's actual JSON has more keys than its declared `fields`...
exempted from the `fields`-versus-type cross-check for exactly that reason"). Today this means
`api list`'s plain form already silently prints an empty first column (no `method` key in the
real object); under R3's own `-` rule, that same absence becomes a visible `-` in every row's
METHOD column. This is a pre-existing gap the new table makes visible rather than a regression
this step introduces, and the spec's own per-command table (Design, "Every list and show command,
before and after") does not address it for the plain form (only for `api show`'s `--json`
reply). Not fixed here: fixing it would mean either hand-naming `api.list` in the generic
renderer (against `.claude/rules/binary.md`: nothing here is written by hand) or changing what
`api.list` actually returns (a bigger, unrelated change). Named as a risk below and reported to
the orchestrator as a finding against the spec, for Bruk's own call.

Tests: `output.rs`'s own `#[cfg(test)]` module gains unit tests for `display_order` (per-field
reordering rule, including the `cwd`-to-end case and the no-`name`-no-`label` case),
`table_cell_text` (`-`, `yes`/`no`, `WxH`, and the tab/newline/carriage-return fallback), and
`render_table` (header case, column widths, zero records prints nothing). The split-off plain
half of `records_render_plain_json_and_quiet_through_a_real_server` (Step 1) is rewritten here
for the new table shape (an `expected_table` helper built independently of `output.rs`, the same
way `expected_plain_row` already is). `cli_exit_statuses.rs`'s own test is rewritten as named
above. `a_non_empty_list_is_byte_identical_through_a_pty_and_a_pipe` (`cli_output_formats.rs:
730-764`) is untouched by this step and re-run as this step's own proof of R2 for the new form
(the test's own body makes no assumption about what the bytes *are*, only that pty and pipe
agree) - its existing negative control (pty-side `stty raw -echo` removed) is re-run too, since
this is a test "edited after its control was recorded" only in the sense that what it now proves
is new output, not an edit to the test itself.

### Step 4: `show` as labelled, aligned `field: value` lines (R4)
- delivers: R4

Depends on Step 3 (`display_order`, `table_cell_text` already exist; this step calls both, never
redefining either).

`crates/steg/src/cli/output.rs` gains `render_fields(fields: &[Field], object: &Map<String,
Value>) -> Vec<u8>`: one `field: value` line per `display_order` entry, upper-cased field names
(matching R1's header convention) padded to the widest, a `Value::Array`/`Value::Object` value
(today, only `tab_fields.layout`) pretty-printed indented beneath its own `field:` line instead
of inline, recursively for further nesting; every scalar through `table_cell_text` (R3's rules
apply here exactly as in the table). A record with no declared fields prints nothing, unchanged
(`render_record`'s own existing `if fields.is_empty()` guard, `:119-121`, untouched).

`render_record`'s own plain-text branch (`output.rs:134`) calls `render_fields` in place of
`line(&record_row(fields, object))`. This is the second, and last, call site of `record_row`
(Step 3's own call site, inside `render_records`, already moved) - `record_row` (`:250-256`) is
deleted in this step, along with its own now-orphaned helper status.

Tests: `output.rs`'s own `#[cfg(test)]` module gains tests for `render_fields` (field-name
alignment to the widest; a `Value::Object` value - a hand-built `layout`-shaped field - indented
beneath its own line, recursively nested one level deeper; a scalar through each of R3's rules).
The split-off plain half of `record_renders_plain_json_and_quiet_through_a_real_server` (Step 1)
is rewritten here for the new labelled-line shape, built against a real `session show --json`
reply the same way the original test already was.

### Step 5: `steg`/`steg <noun>` alone, with a one-line description each (R7)
- delivers: R7

Independent of Steps 3-4 (touches none of the same files); may land before, after, or
interleaved with them.

New `crates/sdk/src/description/methods/nouns.rs`: `pub(super) fn noun_summary(noun: &str) ->
Option<&'static str>`, a `match` over the eight nouns `Description::nouns()` can return today
(`session`, `tab`, `pane`, `server`, `event`, `api`, `client`, `setting` - confirmed directly:
`crates/sdk/src/description/methods/mod.rs`'s own `description()` extends exactly these eight
`*_methods()` functions, nothing else), text copied verbatim from `docs/spec/doc-2 - Spec-CLI.md`
section 3's "What it is" column, trimmed only for `setting` (its own text shortened to its first
clause, per the spec's own instruction) to read as one line. A test iterates
`description().nouns()` and asserts `noun_summary` answers `Some` for every one, so a ninth noun
added with no matching entry fails the build (R32's own drift-prevention shape, named by the
spec as this spec's own extension of it).

Wiring this one function out through the crate's existing re-export chain, each hop a `pub use`
line only (`.claude/rules/rust.md`: "`lib.rs` and `mod.rs` hold `mod` and `pub use` lines only"):
`crates/sdk/src/description/methods/mod.rs` gains `mod nouns;` and `pub use nouns::
noun_summary;`; `crates/sdk/src/description/mod.rs` gains `noun_summary` to its own `pub use
methods::{...}` line; `crates/sdk/src/lib.rs` gains it to its own `pub use description::{...}`
line - the same three-hop shape `description` (the function) itself already takes from `methods`
out to the crate root.

New `crates/steg/src/cli/describe.rs`: `pub fn align_two_columns(rows: &[(&str, &str)]) ->
String` - left-pad-to-widest-plus-two-spaces, no header (R7's own text: a command listing is not
a data table, so it does not get R1's header row). `crates/steg/src/cli/mod.rs` gains `mod
describe;` (and `pub use describe::align_two_columns;` if `main.rs` needs it at that path, or
`pub(crate)` if a re-export is unneeded - confirmed at implementation time by where `main.rs`'s
own two call sites actually import from).

`crates/steg/src/main.rs`'s two bare-listing branches change:
- `:47-52` (no subcommand): `for noun in api.nouns() { println!("{noun}"); }` becomes a call to
  `align_two_columns`, pairing each noun with `steg_sdk::noun_summary(noun).unwrap_or_default()`
  (never panicking on a noun with no entry - the test above is what actually enforces every noun
  has one; the CLI itself degrades to a blank description rather than crashing if that ever
  regresses).
- `:69-75` (`steg <noun>` alone): `for method in api.verbs_of(noun) { println!("{}", method.
  name.verb); }` becomes the same call, pairing each verb with `method.summary` (`Method.
  summary`, already written for every method, never invented here).

`docs/spec/doc-2 - Spec-CLI.md` section 2 gains one sentence: `steg`/`steg <noun>` alone list
with each word's own one-line description (R7), beside the existing "both succeed, with status
0" sentence - status 0 itself is unchanged, this step touches no exit code.

Tests: `nouns.rs`'s own coverage test (above). A CLI-level test (new, in `crates/steg/tests/`,
or extended in an existing drift-adjacent file - the plan leaves the exact file to whichever
reads more naturally once written) running the real binary with no arguments and with one noun,
asserting the two-column, no-header shape and that every line contains the noun/verb and a
non-empty description.

### Step 6: server - a worked-out default when no target is given at all (R8)
- delivers: R8

- lands after `names-for-panes-nobody-named`'s tasks `02` (generated names) and `05`, `06`, `07`
  (the new `session:tab.pane` grammar, added, migrated, then the `/` form removed) are on `main`
  - named in prose here and in Risks, since `asdlc`'s own `--depends` cannot express a
  cross-intent wait (C4's own finding, above, applies here too: this step's wait is real but
  unencodable in frontmatter).

Independent of Steps 1-5 (touches none of the same files: this is server-side target resolution,
not CLI-side rendering).

`crates/server/src/dispatch/lookup.rs` gains a new private function, `fn default_session(tree:
&Tree) -> Option<SessionId>`: (1) if `tree.sessions().len() == 1`, that session; else (2) if
exactly one connected client is `ClientKind::App` (`tree.clients()`, filtered) and `tree.
sessions_viewed(that client)` (`crates/kernel/src/tree.rs::sessions_viewed`, `:1490-1501`)
answers exactly one session, that session; else `None`. `target_session` (`:94-104`) calls this
before `missing_context("session")` when `context.default_session` is itself `None`.
`target_tab` (`:109-118`) and `target_pane` (`:122-131`), on the same no-context, no-explicit-
target path, call `default_session` too (not `context.default_tab`/`default_pane` directly in
that branch): once a default session is found either way, its tab and pane are never ambiguous
(`Session::current_tab()`, `Tab::current()`, `crates/kernel/src/tab.rs:142` - both infallible,
per doc-15 R85) - so `target_tab`/`target_pane`'s own new fallback reads `tree.session(found).
current_tab()`/that tab's `current()` pane, never a second "exactly one" attempt. Inside a pane,
nothing changes: `context.default_session`/`default_tab`/`default_pane` are read first, as
today, and this new attempt never runs when any of them is already `Some`.

When `default_session` (and therefore every fallback built on it) answers `None`, `missing_
context`'s own refusal (`:70-74`) is reached exactly as today, except that it now carries
candidates: a new helper builds `ApiError.candidates: Vec<String>` from `tree.sessions()`
(each entry's id, label if any, and position - R9's own item 3, built here since it is this
step's own refusal that needs populating, even though R9's requirement text is the one that
states the rule) by hand, since nothing was looked up in the kernel to fail and so `map_kernel_
error` is never involved. The exact string each candidate renders as is left to the task that
builds this step (R9's own task, naming's `09-cli-discoverability`, amended per C4, is what
actually prints `err.candidates` on the CLI side - this step only populates the field on the
wire side).

No change to exit statuses or to the wire protocol (R8's own constraint, already true by
construction: `missing_context` still answers `ErrorCode::BadRequest`, status 2, only the
attempt made before reaching it changes).

Tests: unit tests in `lookup.rs`'s own `#[cfg(test)]` module (already present, extended):
`default_session` answers the one session when the tree holds exactly one; answers `None` with
two sessions and no connected app client; answers the one session an app client's own `sessions_
viewed` names when exactly one app client is connected and it views exactly one session; answers
`None` when that client views two sessions, or zero, or when two app clients are connected (C1,
C2 - each its own test, not inferred from the "exactly one" cases alone). `target_session`/
`target_tab`/`target_pane`, called through a `Context::none()` connection with a tree built to
hit each case, read the default correctly end to end (not only through the lower-level helper).
A functional test in `crates/server/tests/dispatch/` (or wherever the sibling intent's own
Step 4 extended `lookup.rs`'s coverage) drives the exact scenario the intent's own Problem
section reports (`steg pane list`/`steg pane show`, no target, outside any pane) against a real
server with one session, proving the command now succeeds where it refused before.

### Step 7: CLI - one concrete, typeable next step on an unresolved target (R9)
- delivers: R9

- lands after `names-for-panes-nobody-named`'s tasks `02`, `05`, `06`, `07` are on `main` (the
  same wait as Step 6, for the same reason: an example target or candidate written in the `/`
  form, or naming no generated name because none exist yet, would be wrong the moment it landed)
- **precondition, not performed by this plan:** `names-for-panes-nobody-named/tasks/
  09-cli-discoverability/task.md` is amended, by its own small pull request containing nothing
  else, to widen its `delivers:` frontmatter to `[R9, a-command-line-a-person-can-read.R9]` and
  to add this spec's own R9 text to its body (C4, above). This step's own work is built **as
  that task**, not as a second task of this plan - there is no file this plan's own steps change
  for R9; this step exists in this plan only so the requirement has a step that delivers it
  (`asdlc`'s own coverage rule) and so a reader of this plan knows exactly where R9's code lands.

What that task already builds, for completeness (not re-specified here, since it is not this
plan's own task to write): `crates/steg/src/cli/tree.rs::add_param` gains the target-forms help
sentence, and `crates/steg/src/cli/connect.rs::run`'s error-printing arm prints `err.candidates`.
What this spec's own R9 adds to that same task, per C4's amendment: `missing_context` (`lookup.
rs:70-74`) and `incomplete_target` (`:86-90`) each gain a message ending in one concrete,
typeable next step, built from the live tree - a session's label or generated pane name where
one exists, its position otherwise - written in the `session:tab.pane` grammar and using
generated names, both real only once naming's tasks 02 and 05-07 have landed.

Tests: named in C4's amendment to that task's own `task.md`, not here - this plan's own Proof
section below cites them by the task that will actually carry them.

## Risks

- **This plan's own split of slice 2 across two sibling intents (C4) is new ground for `asdlc`
  as used in this repository so far.** Verified directly against the tool's own source rather
  than guessed: a task's `delivers:` accepts a dotted, cross-intent id, and `asdlc requirement
  list` tracks it correctly. What is not provided is a plan-step-level escape from the "a task
  was cut from every step" coverage rule across two unrelated intents - this plan's Step 7 will
  need a zero-code pointer task, the same shape `a-terminal-to-use-every-day/13-cursor-fix-pr99`
  already uses, once tasks are cut from this plan at all. Named here so whoever runs `asdlc:
  generating-tasks` on this plan is not surprised by it.
- **Ordering risk, stated by the spec and repeated here:** Steps 6 and 7 (R8, R9) cannot be
  built, reviewed, or merged correctly until `names-for-panes-nobody-named`'s tasks `02` and
  `05`-`07` are themselves on `main`. Nothing in `asdlc`'s own frontmatter enforces this across
  intents (C4's own finding) - it is prose only, here and on whichever task eventually builds
  each step, and whoever starts either step early risks writing an example or a candidate in a
  grammar the kernel is about to stop accepting.
- **`names-for-panes-nobody-named`'s own task `08` (sdk: a pane's record and list gain a `name`
  field) lands independently of this plan's Slice 1 and can land before, during, or after it.**
  The spec says `display_order` needs no code change when `name` is appended - true of the code
  (R5's own design already reads past an appended field correctly), **false of this plan's own
  golden output**: once `name` exists, every `pane list`/`pane show` table/field-line gains a
  NAME column, promoted to the second position (ahead of `title`, `kind`, and so on, by R5's own
  "a field named `name` moves to second" rule) - the exact examples this plan's Step 3/4 tests
  build will need updating, and whichever of (this plan's Step 3/4) and (naming's task 08) lands
  second is the one that updates the other's golden output, named here so it is not discovered
  as a surprise test failure.
- **The pre-existing `api list` plain-text gap (Step 3's own "known limit") is this plan's
  biggest single judgement call inside Slice 1.** It is not a regression this plan introduces,
  but R3's own `-` rule is what makes it visible for the first time; flagged to the orchestrator
  as a finding against the spec (Design's per-command table only addresses `api show --json`,
  not `api list`'s plain form), left unfixed here, and named again in this task's own report.
- **The decision record step (Step 2) must land, and must be reviewed, as a document-only
  change.** A reviewer who lets code or a spec edit ride along in that same pull request breaks
  the repository's own rule for a decision record and this plan's own proof for it
  (`asdlc branch check`).
- **Two minor citation errors inherited from the spec, not corrected here because they affect
  nothing this plan builds** (the spec names them itself): "decision-5: 'a client is named like
  anything else'" is doc-2 section 4's own text, not decision-5's; doc-1 has no R34 (R34 is
  doc-2's own, correctly cited throughout this spec).

## Proof

- R1: Step 3's `render_table` unit tests (header, column widths, zero-record case); the
  rewritten plain half of `records_render_plain_json_and_quiet_through_a_real_server`
  (split by Step 1).
- R2: `a_non_empty_list_is_byte_identical_through_a_pty_and_a_pipe` (`cli_output_formats.rs:
  730-764`), untouched by Step 3, re-run as its own proof for the new form, with its existing
  negative control re-run alongside it.
- R3: Step 3's `table_cell_text` unit tests (`-`, `yes`/`no`, `WxH`, the sanitisation fallback).
- R4: Step 4's `render_fields` unit tests (alignment, nested `Value::Object`/`Array`
  indentation, every R3 rule reused); the rewritten plain half of `record_renders_plain_json_
  and_quiet_through_a_real_server` (split by Step 1).
- R5: Step 3's `display_order` unit tests (the `cwd`-to-end reorder; the `name`-then-`label`-
  then-nothing promotion rule; every other field's relative order preserved).
- R6: `a_label_containing_a_tab_newline_and_carriage_return_is_sanitised_in_plain_text_only`
  (`cli_output_formats.rs:342-389`), untouched by Steps 3-4 (proves `scalar_text`'s own
  sanitisation, `-q`'s call site, is still what it was); the `-q`/`--json` halves split out by
  Step 1 from the two mixed functions, moved verbatim, re-run unedited.
- R7: `nouns.rs`'s own coverage test (every noun answered); the new CLI-level test asserting the
  two-column, no-header listing for `steg` alone and `steg <noun>` alone (Step 5).
- R8: `lookup.rs`'s own extended unit tests (one session; two sessions and no app client; one
  app client viewing exactly one session; C1/C2's own negative cases); the functional test
  reproducing the intent's own reported commands against a real server (Step 6).
- R9: named on `names-for-panes-nobody-named/09-cli-discoverability`'s own amended `task.md`
  (C4), not on a task of this plan.
- All requirements together: `just check` passes on each step's own branch; `asdlc document
  check` and `asdlc branch check` print nothing on this plan's own branch.
