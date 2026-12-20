---
kind: spec
---
# Spec: A command line a person can read

## Requirements

### R1: Every list prints, by default, as a readable aligned table, not a bare tab-separated line

`crates/steg/src/cli/output.rs::render_records` (`:144-176`) stops calling `record_row`
(`:250-256`, the tab-joined row every `Returns::Records` method prints today with no header -
`session list`, `tab list`, `pane list`, `client list`, `setting list`, `api list`) and instead
builds an aligned table: one upper-case header line (each field's own `name`, exactly as
`steg api show` already reports it, upper-cased - no new text invented) followed by one row per
record, every column padded with spaces to the width of its own widest value (header included),
two spaces between columns. This is the plain-text form in every case, not only when stdout is a
terminal - checked directly: `crates/steg/tests/cli_output_formats.rs::
a_non_empty_list_is_byte_identical_through_a_pty_and_a_pipe` (`:730-764`) already proves the pty
and the pipe produce identical bytes for today's tab-separated form, and nothing in this
requirement's design depends on a terminal being present (R2 restates this as its own
requirement, since it is Bruk's own settled decision, not a design choice). A list with zero
records prints nothing at all - not even the header - exactly as today's `Returns::Records`
with no elements already prints nothing (`render_records`'s own `expected_plain`-equivalent is
simply absent for the plain form; `--json` is unaffected by this requirement, R5).

### R2: The readable table prints the same bytes whether or not stdout is a terminal

Bruk's own settled decision, quoted in the intent: "I lean towards the same output everywhere
plus `--json` for scripts" / "agreed and we can reverse that earlier decision." This reverses
`docs/decisions/decision-4`'s points A2 and B10 (A2: "never print [a header]... doc-2 section 1
defines predictable as 'no behaviour that depends on whether a person is watching'"; B10: "no
alignment, ever... the only terminal-dependent behaviour left in the CLI is colour") on their own
stated reasoning turned the other way: it is colour, not the table, that is now the one thing
that depends on whether a person is watching (doc-2 section 6, unchanged by this spec) - the
table's own bytes are identical piped or not, so section 1's "predictable" principle is still
met, just by printing the readable form unconditionally rather than by refusing to print it at
all. R1's own design (fixed-width padding computed from the data, not from a terminal query)
already makes this true; this requirement states it as its own checkable fact, separately from
R1, because it is what a worker could get wrong by reaching for `is_terminal()` the way the
pre-this-intent doc-2 text, now reworded, once asked for.

### R3: A table's cells read predictably: an empty value, a boolean, a size, and a wide value

Within R1's table (and R4's `show` lines): a value that is JSON `null`, or a missing field
(`output.rs::field_value`, `:262-264`, already substitutes `Value::Null` for an absent key)
prints `-`, not an empty run of spaces that today's tab-separated form already produces and
Bruk's own pasted output showed as hard to read. A JSON boolean prints `yes`/`no`, not `true`/
`false` (`scalar_text`'s own `Value::Bool(flag) => flag.to_string()`, `:279`, is `--json`'s and
`-q`'s shared code path and is untouched - see R5 - this is a new, table-only rendering rule). A
value that is a JSON object with exactly the two integer keys `columns` and `rows` - the shape
`pane_fields`'s own `size` field actually carries (`crates/sdk/src/description/methods/
pane.rs::pane_fields`, `:38-41`; the field is declared `ValueKind::Text` as a placeholder, same
as `tab_fields`'s `layout`/`shown_status` - the renderer already matches the real `Value`, never
the declared `ValueKind`, `output.rs`'s own module doc on `scalar_text`, `:266-275`) - prints
`{columns}x{rows}` (`115x30` for Bruk's own pasted example), matching the shape, not the field's
name, so the same rule reaches any future field of the same shape with no second case to add.
Nothing is truncated and nothing is dropped for a narrow terminal: a row wider than the terminal
wraps, which is a known, stated limit (doc-2's own reworded text, Design), not a defect this
spec fixes - steg does not reach for a pager (doc-2 section 6: "never pages") or drop a column.
Column width is counted in `char`s, not display cells: a wide (CJK, emoji) value can still throw
off alignment by eye even though every byte is accounted for - named here as a known limit, not
fixed by this spec, since no field any described method returns today is expected to carry one
routinely (labels and generated names are plain ASCII, R7 of `names-for-panes-nobody-named`;
free text such as `pane_fields.title`/`.program` is the one path this could reach, and widening
the fix to Unicode display width is left for whoever hits it).

### R4: `show` prints one record as aligned `field: value` lines, with a nested value indented underneath

`render_record`'s own plain-text branch (`output.rs::render_record`, `:113-135`, specifically
the `Ok(line(&record_row(fields, object)))` fallthrough at `:134`) stops producing a single
tab-separated line and instead prints one `field: value` line per declared field, in R5's own
order, with every value's own starting column aligned to the widest field name (so every `:`
lines up). A value that is a JSON array or object - `tab_fields.layout`'s own layout tree is the
one field any described method returns today that is genuinely structured this way - prints
indented underneath its own `field:` line instead of inline as compact JSON, recursively for any
further nesting: this is the one place this spec changes what a reader is actually shown, not
only how it is laid out, because a layout tree inlined as compact JSON on one line (today's
behaviour, and R1's own list rendering, which keeps the single-line form since a list row must
stay one line per record) is exactly the kind of output Bruk's own problem report named as hard
to read. A scalar value inside `show` follows R3's own rules (`-`, `yes`/`no`, `WxH`) exactly as
a list's cells do. A record with no declared fields prints nothing, unchanged from today
(`render_record`'s own existing `if fields.is_empty()` guard, `:119-121`, untouched).

### R5: Column and field order: the identifier first, then the record's own name or label, then the rest, with a path-shaped field last

A generic rule, computed once from a method's declared `fields` (`steg_sdk::Field`), not
hand-written per command (`.claude/rules/binary.md`: nothing here is written by hand): `fields[0]`
(always the record's own identifying column today - `output.rs`'s own existing comment on
`-q`'s reduction, `:107-109`, "`id` is already `fields[0]` everywhere a record has one... this is
a generalisation of 'the full identifier'", already true of `setting_fields`'s `name` and
`server_fields`'s `version` too) stays first, always - this is also what keeps `-q`'s own
reduction (R6, below) reading the same column it already reads, with no reordering risk. Of
the remaining fields: one named `name` is moved to the second
column if the method declares one; otherwise one named `label` is moved there if the method
declares one; otherwise nothing is moved for this step. Every other field keeps its declared
relative order, except a field whose declared `ValueKind` is `ValueKind::Path` (today, only
`pane_fields.cwd`), which moves to the very end, after everything else - Bruk's own reasoning
("working directory last since it is longest"), generalised to the one `ValueKind` that marks a
field this way rather than hand-naming `cwd`. This is a pure function over `&[Field]`,
`crates/steg/src/cli/output.rs::display_order(&[Field]) -> Vec<&Field>` (new), called once by
both R1's list rendering and R4's `show` rendering, so the two never drift from each other. It
is deliberately **not** a change to the `fields` order the sdk declares (`pane_fields`,
`session_fields`, and so on): those stay exactly as declared, append-only, because they are also
what `api show`'s `--json` reply, `-q`'s `fields[0]` and every other reader of the description
depends on, and because the accepted sibling intent `names-for-panes-nobody-named`'s task
`08-sdk-name-field` appends `pane_fields`'s own new `name` field "after `size`... never inserted
earlier" for exactly this reason. `display_order` reading past that append is what lets this
spec's own column design reach `name` correctly the moment that field exists, with no change to
this spec's own code needed when it lands (Design, "Order against the naming intent").

### R6: `--json` and `-q` output does not change

For every method this spec touches, `--json` prints `value` - the server's real reply - entirely
unchanged: `render_record`'s and `render_records`'s own `--json` branches already return
`json_line(value)` (`:131-133`, `:170-172`), never reconstructed from `fields` or from
`display_order` (R5) - R1 through R5 only ever change the plain-text branch below that `if json`
check, so the `--json` code path is untouched by construction, not merely by intent. `-q` is
likewise untouched: `render_record`'s and `render_records`'s own quiet branches (`:122-129`,
`:159-169`) already read `fields[0]`'s value alone, unaffected by `display_order`, and this spec
adds no new reduction rule - `scalar_text` (`:276-286`), which `-q`'s plain form calls, is not
touched by R3's new table-only `-`/`yes`-`no`/`WxH` rules, which live in a new, separate
function this spec adds for R1/R4's own cells, not in `scalar_text` itself (Design). This is
also one of the intent's own constraints, carried forward as its own requirement because it is
exactly the fact a worker reaching into `render_record`/`render_records` could get wrong by
sharing one formatting function across both forms.

### R7: `steg` alone and `steg <noun>` alone print each word next to a one-line description

`crates/steg/src/main.rs`'s two bare-listing branches (`:47-52`, nouns; `:70-74`, a noun's
verbs) stop printing `println!("{noun}")`/`println!("{}", method.name.verb)` alone and instead
print two aligned columns, the word and its one-line description, padded the same way R1's
table columns are (widest first column, two spaces, no header - this is a command listing, not
a data table, so it does not get R1's upper-case header row; Design says why the two are kept
visibly different). A verb's description is `Method.summary` (`crates/sdk/src/description/
shapes.rs::Method`, `:98-118`, "One line. It becomes clap's `about`..." - already written, for
every method, never invented here). A noun's description is new: nothing in `steg_sdk::
Description` carries one today (`Description::nouns()`, `shapes.rs:43-51`, returns bare `&str`s
derived from method names, with no description attached to a noun anywhere) - a new, small,
explicit table of noun to one-line text, sourced verbatim from `docs/spec/doc-2 - Spec-CLI.md`
section 3's own "What it is" column (trimmed only where that column's own prose is too long for
a one-line listing - `setting`'s own row is the one case, Design), checked against every noun
`Description::nouns()` actually returns so a new noun added without a matching entry fails a
test, the same drift-prevention shape R32 already gives method coverage. Status 0, unchanged
(doc-2 section 2, already in force; this requirement does not touch it).

### R8: Outside a pane, a target-left-out request gets a default worked out from the live tree before refusing

- lands after `names-for-panes-nobody-named`'s grammar tasks (Design, "Order against the naming
  intent")

The intent's own first proposed outcome. `crates/server/src/dispatch/lookup.rs::target_session`/
`target_tab`/`target_pane` (`:94-131`), on a request with no `target` string at all and a
connection whose `Context` has no default of that kind (`Context::none()` - every client but a
pane's own program, `dispatch/mod.rs::Context::from_hello`, `:84-107`), refuse today via
`missing_context` (`:70-74`) with no attempt to work one out. This requirement adds exactly one
new attempt, run only when the connection's own context is absent, before that refusal: (1) if
`tree.sessions().len() == 1`, that session; else (2) if exactly one connected client is
`ClientKind::App` and `tree.sessions_viewed(that client)` (`crates/kernel/src/tree.rs::
sessions_viewed`, `:1490-1499`) answers exactly one session, that session - sound in M1
specifically because doc-15 R87's own last sentence already states it: "In M1 there is one
server, and the app views exactly the session each window shows" (decision-5 point 3 restates
the same fact in prose). Once a session is found either way, its tab and pane are never
ambiguous: `Session::current_tab()` and `Tab::current()` (`crates/kernel/src/tab.rs:142`) are
infallible, tree-held focus that always names one tab and one pane (doc-15 R85: "each session
has a current tab, and each tab has a current pane"; decision-5 point 1 restates it) - so,
unlike the session level, there is no separate "exactly one tab/pane" case to try first; the
session's own current tab and that tab's own current pane *are* the default, every time a
default session was found at all. Inside a pane, nothing changes - a pane's own
`STEG_SESSION`/`STEG_TAB`/`STEG_PANE` context (`Context::from_hello`) is read first and this new
attempt never runs.

This reaches only the single-connected-app-client case of the intent's own Q4. See Q4 below and
area of concern C1 for why the several-app-client case ("the one most recently focused") is not
built by this requirement. This requirement relies on doc-15 R85, R86 and R87 exactly as they
stand and ends none of them: nothing here changes what focus is, what a client may view, or
what a window shows - it only reads those existing facts, through `Tree`'s own existing public
accessors, to pick a default when none was otherwise given. It does not replace
`names-for-panes-nobody-named.R1`-`R3` either (how a target is written); it only waits on them
landing first (Design, "Order against the naming intent") so its own refusal's candidate text
(R9) is written in the grammar they define.

### R9: An unresolved target's message ends with one concrete, typeable next step

- lands after `names-for-panes-nobody-named`'s grammar and generated-name tasks
- recommended to be built as one task with that intent's own `09-cli-discoverability`
  (area of concern C4)

Three places, all producing the ending the intent's second proposed outcome asks for:

1. `missing_context` (`lookup.rs:70-74`) and `incomplete_target` (`:86-90`): when R8 also finds
   no default, or when a given-but-incomplete target's own missing part has no default (R8 does
   not change `incomplete_target`'s own case - a target *was* given, so R8's "nothing given at
   all" attempt never applies there), the message names one real example built from the live
   tree - a session's label or generated pane name where one exists, its position otherwise -
   using the new `session:tab.pane` grammar and generated names `names-for-panes-nobody-named`'s
   own tasks land first (this is exactly why this requirement waits on them: an example written
   in the `/`-form, or with no name to show because none exist yet, would be wrong the moment it
   landed).
2. `NoSuchTarget`/`AmbiguousTarget`: the wire already carries every candidate for these
   (`steg_sdk::ApiError.candidates`, populated by `crates/server/src/dispatch/
   kernel_error.rs::map_kernel_error`, cited by `names-for-panes-nobody-named`'s own spec, R9) -
   `crates/steg/src/cli/connect.rs::run`'s error-printing arm (`:89-92`) prints only `err.
   message` today, never `err.candidates`. This requirement is exactly the gap that intent's own
   task `09-cli-discoverability` already closes; building both in one task (C4) avoids two
   changes landing on the same few lines of `connect.rs::run` for no benefit.
3. R8's own new refusal (above): when no default is found at all, the candidates are the
   server's own sessions (id, label if any, and position), populated onto `ApiError.candidates`
   by hand at the point of refusal (this error never reaches `map_kernel_error`, since nothing
   was looked up in the kernel to fail) - the one place this requirement adds a candidate list
   that does not already exist on the wire.

## Design

### The renderer, end to end (R1-R6)

`crates/steg/src/cli/output.rs` gains three things, all pure, all unit-testable with no server
and no clap (the module's own existing design, module doc `:1-14`, unchanged):

- `display_order(fields: &[Field]) -> Vec<&Field>` (R5's rule, above).
- `table_cell_text(value: &Value) -> String` (R3's rules: `-`, `yes`/`no`, `WxH`, falling back to
  `scalar_text`'s own sanitisation, `:288-295`, for a tab/newline/carriage-return inside a plain
  string - the one piece of existing behaviour this new function reuses rather than
  reimplements, so a label containing a literal tab still cannot desynchronise a row). Kept
  separate from `scalar_text` itself (R6) so `-q`'s own call site is never touched.
- `render_table(fields: &[Field], objects: &[&Map<String, Value>]) -> Vec<u8>` (R1): header line
  (`display_order`'s own field names, upper-cased, two-space-padded to each column's widest
  value including the header itself), then one row per object, each cell `table_cell_text`'s
  own text, same padding. Called from `render_records`'s plain-text branch in place of today's
  `lines(objects.iter().map(|object| record_row(fields, object)))` (`output.rs:173-175`).
- `render_fields(fields: &[Field], object: &Map<String, Value>) -> Vec<u8>` (R4): one `field:
  value` line per `display_order` entry, field names padded to the widest, a `Value::Array`/
  `Value::Object` value pretty-printed indented beneath its own line (recursively) rather than
  inlined, everything else through `table_cell_text`. Called from `render_record`'s plain-text
  branch in place of today's `line(&record_row(fields, object))` (`:134`).

`record_row` itself (`:250-256`) is deleted once both call sites move - nothing else calls it.

### `steg`/`steg <noun>` alone (R7)

`crates/steg/src/main.rs`'s two listing branches call a new, small, shared helper -
`steg::cli::describe::align_two_columns(rows: &[(&str, &str)]) -> String` (new module,
`crates/steg/src/cli/describe.rs`) - the same left-pad-to-widest-plus-two-spaces logic R1's
table header uses, factored out so the two call sites (a data table's header and a command
listing) share one padding function without sharing a header row, since a command listing gets
none (R7's own text says why: it is not a record list, so R1's "always a header" rule does not
apply to it - the two are visually similar by design, not identical, and this spec does not blur
that line).

The noun-description table: `crates/sdk/src/description/methods/mod.rs` (or a new `nouns.rs`
beside it - the plan's choice) gains `pub fn noun_summary(noun: &str) -> Option<&'static str>`,
a `match` over the eight nouns `Description::nouns()` can return today (`session`, `tab`,
`pane`, `server`, `event`, `api`, `client`, `setting` - `M2`'s `config`/`plugin`/`action`/
`status` and `M3`'s `host` are not yet real nouns, since no method exists for them, confirmed by
reading every `*_methods()` function this crate has), text copied from doc-2 section 3's "What
it is" column, trimmed only for `setting` (doc-2's own text, "A value the server remembers,
overriding its default until changed again or until the server stops (decision-9). Not the
configuration file", shortened to its first clause for a one-line listing - the plan's own exact
wording, not guessed here). A test iterates `description().nouns()` and asserts `noun_summary`
answers `Some` for every one of them, so a ninth noun added without a matching entry fails the
build the same way an undescribed method would (R32's own drift-prevention shape, extended here
by this spec's own choice, not by `.claude/rules/binary.md` itself, which is about commands,
flags and exit statuses, not nouns - named plainly as this spec's own extension of that rule's
spirit).

### Every list and show command, before and after (Q2)

| Command | Returns | Fields, declared order | Columns/fields after `display_order` |
|---|---|---|---|
| `session list`/`show` | Records/Record | id, label, position, colour, current_tab | ID, LABEL, POSITION, COLOUR, CURRENT_TAB (unchanged order - already identifier-then-label) |
| `tab list`/`show` | Records/Record | id, label, title, position, current_pane, layout, shown_status | ID, LABEL, TITLE, POSITION, CURRENT_PANE, LAYOUT, SHOWN_STATUS (unchanged order; `layout` renders as one compact-JSON cell in a list row, and as an indented tree under `show`, R4) |
| `pane list`/`show` | Records/Record | id, label, title, kind, cwd, program, exit_code, program_status, status, size | ID, LABEL, TITLE, KIND, PROGRAM, EXIT_CODE, PROGRAM_STATUS, STATUS, SIZE, CWD (`cwd` moves to the end - the one real reorder this spec makes; `size` renders `WxH`) |
| `client list`/`show` | Records/Record | id, kind, label, sessions, last_active | ID, LABEL, KIND, SESSIONS, LAST_ACTIVE (`label` moves ahead of `kind`) |
| `setting list`/`show` | Records/Record | name, value, default | NAME, VALUE, DEFAULT (unchanged - `name` is already `fields[0]`) |
| `server show` | Record | version, uptime, sessions, clients | VERSION, UPTIME, SESSIONS, CLIENTS (unchanged - no second identifying field to promote) |
| `api list`/`show` | Records/Record | method, summary | METHOD, SUMMARY (unchanged). `api show`'s `--json` reply is the whole `Method` (params, `returns`, `errors`, `since`), not this two-field projection - already true today (`crates/sdk/src/description/methods/api.rs`'s own doc comment on `api_method_fields`, `:7-13`) and untouched by this spec |

Not touched by R1-R5, named so a reader does not have to infer it: `pane capture`
(`Returns::Text` - a captured screen's own exact bytes, unaltered, `render_text`); `pane attach`/
`event watch` (`Returns::Nested` - JSON unconditionally, `render_nested`, never gated on
`--json` at all, decision 1 in `output.rs`'s own doc comments - there is no plain-text table to
build for a stream's own one-shot reply, and buffering "the widest value" the way R1's padding
needs is meaningless for something that is not a bounded set of records in the first place).

Example, `session list` with two sessions, today versus after this spec (plain text; `--json`
and `-q` identical before and after, R6):

```
# today
00000001	first
00000002	second

# after this spec
ID         LABEL
00000001   first
00000002   second
```

`pane show`, today versus after (plain text):

```
# today
00000003	logs	htop		/bin/bash	htop				{"columns":115,"rows":30}

# after this spec
ID:              00000003
LABEL:           logs
TITLE:           htop
KIND:            terminal
PROGRAM:         /bin/bash
EXIT_CODE:       -
PROGRAM_STATUS:  running
STATUS:          -
SIZE:            115x30
CWD:             /home/bruk/steg
```

(Field-name casing in `show`'s own output: upper-cased to match R1's header convention and to
read as a label, not as a wire key - the plan's own exact choice of case is not re-litigated
here beyond "not lower-case `id: ...`", which this spec judges reads worse beside a table whose
header is upper-case; overturnable.)

### `--quiet`/`--json` regression proof, named exactly (R6)

`crates/steg/tests/cli_output_formats.rs` pins today's tab-separated form in several test
*functions* that each assert the plain form, the `-q` form and the `--json` form together
(`records_render_plain_json_and_quiet_through_a_real_server`, `:246-297`; `record_renders_
plain_json_and_quiet_through_a_real_server`, `:303-330`; `quiet_with_no_id_field_prints_the_
first_declared_field`, `:589-619`). Each of these is edited, not left alone - the plain-text
assertion inside it changes to the new table/field-line form - so none of them is "the existing
test, untouched" in the literal sense the task's own instruction asks for (Proof, below, is
precise about this). Two tests do survive completely untouched and are this spec's own named
evidence that the `--json`/`-q` *bytes* genuinely do not change:

- `a_non_empty_list_is_byte_identical_through_a_pty_and_a_pipe` (`:730-764`) - proves R2 for the
  new form the same way it already proves it for today's.
- `a_label_containing_a_tab_newline_and_carriage_return_is_sanitised_in_plain_text_only`
  (`:342-399`) - proves `scalar_text`'s own sanitisation (R6: untouched) is still what keeps a
  label's own embedded control characters from desynchronising a row, now a table row instead of
  a tab-separated one.

The plan's own task should split each of the three mixed functions above into a plain-rendering
test (rewritten for the new form) and a separate `--json`/`-q` test (identical to today's own
assertion, moved verbatim) - named here as this spec's own instruction, not left for the task to
discover, because a mixed test that still passes after an edit proves nothing about which half
changed and which did not (area of concern C3).

### Order against the naming intent (Q3)

Two independent slices, in the order the task's own instruction asks for:

**Slice 1 - lands now, independently of `names-for-panes-nobody-named`.** R1 through R7. None of
it touches `crates/kernel/src/target.rs`, `crates/server/src/dispatch/lookup.rs`'s target
grammar, or any `_fields()` function's own declared order (R5 is explicit that `display_order`
is a presentation-only function over the existing `fields`, never a change to them) - so it
shares no file, and no line within a shared file, with that intent's own grammar tasks
(`05-new-parser-beside-the-old`, `06-migrate-every-in-repo-target`, `07-remove-the-slash-form`)
or its sdk task (`08-sdk-name-field`, which only appends to `pane_fields` - R5's own
`display_order` already reads past that append correctly with no further change needed the
moment it lands, Design above). It can merge before, after, or interleaved with any of that
intent's tasks.

**Slice 2 - lands after that intent's grammar tasks (05-07) and its generated-names task (02),
and recommended as one task with its own `09-cli-discoverability`.** R8 and R9. Both need the
new `session:tab.pane` grammar and real generated names to write correct examples into an error
message - landing either one first would mean either rewording it again once the grammar lands,
or shipping an example in a grammar the kernel is about to stop accepting. R9's own text already
says why it should be the same task as `09-cli-discoverability`, not a second one (area of
concern C4).

### Requirements in force this spec relies on, narrows, or replaces

Checked against `asdlc requirement list --all` and against the product spec's own numbered
requirements, by number, as asked:

- **Ends none.** No requirement of this spec carries a `- replaces:` line, because none of them
  makes an existing, in-force requirement false. Every relationship below is reliance or
  extension, not replacement.
- **`names-for-panes-nobody-named.R1`-`R3` (how a target is written), `R6` (bare-name lookup),
  `R10` (`--quiet`/`--json` unchanged; `pane_fields` gains `name` at the end), `R11` (a client
  resolves the same way)** - relied on, not replaced. R5's `display_order` is written to read
  `name` correctly the moment `R10`'s own task appends it, with no change of its own needed
  (Design, "Column and field order"). R8 and R9 (Slice 2) wait for R1-R3's grammar to land
  before writing an example in it, but neither rewords nor narrows what R1-R3, R6 or R11
  themselves state. R6 (this spec's own `--json`/`-q` requirement) and `names-for-panes-nobody-
  named.R10` both guard the same user-visible invariant - `--json`/`-q` bytes unchanged - but
  over two different, unrelated changes (table rendering here; the grammar and the new `name`
  field there); neither replaces the other, and both continue to hold side by side.
- **`names-for-panes-nobody-named.R9`** (help text names a target's forms; an unresolved
  target's error lists its candidates) - not replaced. That requirement's own candidate-listing
  half is about `NoSuchTarget`/`AmbiguousTarget` specifically; this spec's R9 covers a different
  pair of cases (`missing_context`/`incomplete_target`, and its own new no-default refusal, R8)
  and only *references* the same `connect.rs::run` fix for completeness (Design item 2, above) -
  recommending the two be built as one task (C4) is not the same as one replacing the other; the
  task would deliver both requirements, each unchanged in what it claims.
- **`closing-an-idle-pane.R7`** (an incomplete target's message names what is missing) - not
  replaced, extended. R7's own claim - the message names the part given and the part missing -
  stays true word for word; R9 only appends a concrete next step after it. A worker building R9
  does not edit R7's own already-`built` naming logic, only `incomplete_target`'s message text
  that sits downstream of it.
- **`docs/spec/doc-2 - Spec-CLI.md` R34** ("Output is readable by a person by default and
  available as JSON. The exit status tells a script apart...") - not replaced, met differently.
  Corrected citation: the intent's own Problem section attributes this to "doc-1's requirement
  R34"; doc-1 has no R34 at all (checked directly - `grep -n "R34" "docs/spec/doc-1"*.md` finds
  nothing), and R34 is doc-2's own (quoted above, section headed "## Requirements"). R1-R4
  change what "readable" renders as; R34's own claim (readable by default, `--json` available,
  exit status distinguishes outcomes) remains true throughout, so nothing here ends it.
- **`docs/spec/doc-2` section 4's own unnumbered sentence**, "Outside a steg terminal there is
  no context, so a command that needs a target and is given none fails with status 2 and says
  so" - narrowed by R8 (Slice 2), which adds the one attempt described above before that failure.
  This sentence carries no requirement number of its own (unlike R32-R35, which doc-2's
  Requirements block states explicitly) - the same way `closing-an-idle-pane`'s own spec found
  doc-2 section 8/9's command table and decision text to be unnumbered prose, not a requirement
  in force, when it checked the same question for its own change.
- **`docs/spec/doc-15 - Spec-domain.md` R85, R86, R87, R90** - relied on, not replaced or
  narrowed. R8's own design (above) and Q4/C1/C2's own answers cite them by number precisely
  because R8 is built entirely from what they already state (tree-held focus, R85; what a
  client may view, R86; what a window shows, and that there is one server and one session per
  window in M1, R87; that a server does not track visibility, R90) - this spec adds no new fact
  to any of them, it only reads them through `Tree`'s existing public accessors.
- **`docs/spec/doc-15` R91** (a terminal's size follows its session's "latest" client) - read,
  not relied on and not replaced: `Tree::latest_client` is the one adjacent mechanism this spec
  considered and set aside for R8/Q4 (C1's own text says why - R91 answers a different question,
  "who is latest in *this* session," never "which session a client's window shows").
- **`works-from-the-command-line`** has no spec yet (only `intent/works-from-the-command-line/
  intent.md` exists on `main`), so `asdlc requirement list` carries nothing for it to check
  against; its own stated constraint that its *own*, not-yet-written spec "cites [the accepted
  spec documents] and rewrites none" binds that intent's own future spec, not this one, which
  this intent's own accepted text already directs to reword doc-2 (Constraints, intent.md,
  quoted in the table below).

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| `--json` output does not change. | R6: every `--json` branch in `output.rs` already prints `value` unchanged, untouched by R1-R5's own new functions by construction, not only by intent. |
| `-q` output does not change. | R6: `-q`'s own branches read `fields[0]` exactly as today; `display_order`/`table_cell_text` are new functions `-q`'s own call sites never call. |
| Exit statuses do not change. | No requirement in this spec changes an `ErrorCode` or an exit status. R8's new refusal still answers `ErrorCode::BadRequest` (status 2), exactly as `missing_context` does today - only the attempt made before reaching it, and the text once it is reached, change. R9 only changes message text and which fields of an existing `ApiError` the CLI prints, never a code. |
| The wire protocol does not change. | R1-R7 are entirely CLI-side rendering of a reply the server already sends unchanged (confirmed in R6's own design: the renderer's `--json` path proves this, since it is the same `Value` for both forms). R8/R9 add no new wire shape: `ApiError.candidates` already exists (`names-for-panes-nobody-named`'s own spec, R9, citing `kernel_error.rs::map_kernel_error`); R8's own hand-populated candidate list uses that same existing field, not a new one. No protocol version bump anywhere in this spec. |
| Doc-2's written decision on output ("No header line and no alignment, ever... its bytes are the same piped or not", stated in sections 6, 9 and 10, decided by Bruk on 2026-11-15) is reversed on Bruk's own word, quoted under Problem above, not silently contradicted: the spec that follows this intent rewords all three passages in doc-2, and `docs/decisions/decision-4 - The-CLI-keeps-stegs-grammar-and-follows-Rex-where-undecided.md`, whose points A2 and B10 record the same decision, is changed to match by a pull request containing nothing else, as the repository's rule for a decision record requires. | R2 is the reversal itself. The rewording is named here, not performed in this document (a spec does not edit `docs/spec/`): doc-2 section 6's three sentences naming "no header line and no alignment, ever" are reworded for the task that builds R1/R2; section 9's 2026-11-15 bullet gains a 2026-12-20 entry recording the reversal and Bruk's own quote; section 10's "Lists" row is reworded to the new behaviour; section 4's "Outside a steg terminal there is no context" sentence is reworded for R8's own task (Slice 2); section 2 gains one sentence for R7 ("`steg`/`steg <noun>` alone... each with a one-line description"). `decision-4`'s own A2/B10 row and its "Recommended"/"Answer" text (`decision-4`, `:94-108`, `:335-344`, `:68`) are edited in place by a dedicated pull request containing nothing else, dated 2026-12-20, quoting Bruk's own reversal - not superseded by a new decision record, since this changes exactly those two existing points rather than recording a new topic. |

## Open questions from intent

### Q1: Is a `--no-headers` flag or an output-format flag added, and how does it sit with the CLI design rules (noun-verb grammar, universal flags, data-only stdout)?
- answer: answered

No (the owner's own delegated decision, given to this spec's author directly): no `--no-headers`,
no `--format`. `--json` (already a universal flag, cli-design skill: "machine-readable output, in
the documented shape") and `-q` are the two script forms this spec keeps; R6 is what makes that
true - a script already reading `--json` or `-q` output sees no change at all. A third form is
added only when someone needs it, not pre-built here.

### Q2: What are the columns, and their order, for each list, and which columns does a narrow terminal drop?
- answer: answered

R5's `display_order` rule, and the full per-command table under Design, "Every list and show
command, before and after." A narrow terminal drops nothing (R3): a row wraps instead, named
plainly as a known limit.

### Q3: How does this intent's work meet the other accepted intent `names-for-panes-nobody-named`?
- answer: answered

Design, "Order against the naming intent": two independently mergeable slices, Slice 1 (R1-R7,
now, no shared file or line with that intent's own tasks) and Slice 2 (R8-R9, after that
intent's tasks 05-07 and 02, recommended as one task with its own task 09).

### Q4: What does "the app's window is showing" mean when several app windows or clients are connected, or when none is?
- answer: answered

With exactly one connected `ClientKind::App` client whose `tree.sessions_viewed` answers exactly
one session: that session, its current tab, that tab's current pane (R8) - this is as far as
"what the app's window is showing" can be answered today, because it is built entirely from
state the tree already holds (doc-15 R85's tree-held focus, and `Client::viewing`'s own
attachment-derived `sessions_viewed`, R86), not from anything new. With no app client connected,
or with the one connected app client viewing zero or more-than-one sessions: no default from
this path (R8's own attempt (2) simply does not match, falling through to R8's attempt (1) or to
the refusal). With **several** app clients connected, this spec does **not** build "the one most
recently focused": nothing on the server records this today - `ClientRecord.last_active` is
`None` unconditionally for M1 (`crates/server/src/dispatch/client.rs::record_for`, `:33`, "always
`None` for M1... settled in that task's plan"), `session.focus` is itself unbuilt
(`crates/server/src/dispatch/session.rs:39-43`, waiting on the old board's TASK-1.109), and
doc-15 R90 states directly that "a server does not track what is visible" - which session a
window shows is "the app's judgement from R85 and R87" alone. This departs from the intent's own
proposed wording ("the one most recently focused if the server knows it") by stating, plainly,
that the server does not know it and nothing this spec builds makes it start knowing it -
carried to area of concern C1, owner Bruk, rather than guessed at with data that does not exist.

## Areas of concern

### C1: "The one most recently focused" app client is not buildable from anything that exists today
- owner: Bruk

Q4's own answer already states the gap: no mechanism anywhere in the server records which app
client was last asked to show a session, or even that any client's window is currently showing
anything in particular - `last_active` is wired to `None` unconditionally, `session.focus` is
not implemented, and doc-15 R90 forbids a window's own shown session from living on the server
at all, by design, not by omission ("a server does not track what is visible... that is the
app's judgement"). The kernel does track one adjacent, but different, fact: `Tree::
latest_client(session) -> Result<Option<ClientId>, Error>` (`crates/kernel/src/tree.rs:1542`)
answers who last sent input to, or declared a size for, a given session - doc-15 R91's own
"latest" client, built for terminal sizing, not for focus. It is deliberately not reused here:
it answers "who was last active in *this* session," never "which session, across all of them,
a client's window is showing" or "which app client was focused most recently overall" - using
it for either would quietly fold R91's sizing concept into R87/R90's separate view concept,
which the product spec keeps apart on purpose. With two or more app clients connected, R8 has no
second-level default and falls straight to the refusal, naming every connected app client's own
`sessions_viewed` result among the candidates (R9) so the refusal is still concrete, just not a
guess. Building the richer answer the intent's own prose reached for would need either a new,
explicit "which client did this last" record (which R90 would need revisiting to allow) or a
real `session.focus` (TASK-1.109) that at least gives a moment to record against - neither is in
scope here. Overturnable the day either exists.

### C2: The single-app-client default (R8) is sound only because a window shows one session at a time, today
- owner: Bruk

`tree.sessions_viewed(client)` can, in principle, answer more than one session for a single
client - nothing in the kernel stops a client from being attached to panes in two different
sessions at once; doc-15 R86 says a client "views zero or more sessions... the protocol sets no
limit." R8 reads "exactly one" as the signal that this client's window is showing that one
session, which holds today only because doc-15 R87 (a window shows one session at a time) and
R89 (two windows on one session share current tab/pane) are both true of the one app that
exists. If a client is ever attached outside that pattern - a future plugin,
or a window that previews a second session without fully showing it - `sessions_viewed` answering
more than one silently falls through to "no default" rather than guessing which of the two is
meant, the same conservative direction `closing-an-idle-pane`'s own C2 already takes for an
unreadable foreground process group: the cost of being wrong here is a refusal where a default
might have been possible, never an action taken against the wrong session.

### C3: A mixed test that still passes after an edit does not prove which half changed
- owner: whoever reviews the task that builds R1-R6 (`.claude/rules/testing.md`)

`cli_output_formats.rs`'s three mixed test functions named under Design ("`--quiet`/`--json`
regression proof, named exactly") each assert the plain form and the `--json`/`-q` forms inside
one function. Editing only the plain-text assertion and leaving the rest in the same function
still "passes," but the task's own evidence that "`--json` and `-q` are byte-for-byte unchanged"
is weaker read this way than if the surviving assertions lived in their own, visibly untouched
test. The plan should split each of the three into a rewritten plain-rendering test and an
unedited `--json`/`-q` test, so the pull request's own diff shows, by the files and tests it
does not touch, exactly what this spec's constraints table already claims in words.

### C4: `names-for-panes-nobody-named`'s task 09 and this spec's R9 edit the same few lines twice for no reason
- owner: Bruk

Task `09-cli-discoverability` already plans to add `err.candidates` printing to `crates/steg/
src/cli/connect.rs::run`'s error-printing arm. R9 (above) plans to add the "one concrete next
step" text to the same arm's own message, for `missing_context`/`incomplete_target`'s cases
specifically. Built as two separate tasks landing around the same time, whichever lands second
either conflicts with the first's own diff or has to rebase past it for a change that touches
three or four lines either way. Recommended: one task, scoped to both, landing as Slice 2's own
piece of work once the grammar and generated-name tasks are in. Named here, as the task's own
instruction asked, rather than left for whoever picks either task up to discover by colliding.
