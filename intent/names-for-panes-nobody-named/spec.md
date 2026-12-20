---
kind: spec
---
# Spec: Names for panes nobody named, and matching part of an id

## Requirements

### R1: A target's session, tab and pane parts are written tmux-style, and the `/` path form no longer exists

A target is `[session:][tab.]pane` for a pane, `[session:]tab` for a tab, and `session` alone
for a session - `:` separates a session from what follows it, `.` separates a tab from a
pane. `crates/kernel/src/target.rs`'s `split_path` (splitting on `/`) and
`Tree::resolve_tab_path`/`resolve_pane_path` (which call it) are replaced by a parser for this
grammar; `docs/spec/doc-2 - Spec-CLI.md` section 4's `[session/][tab/]pane` form is reworded to
it. Nothing accepts `/` as a target separator once this lands - not as a second grammar kept
for scripts, not inside `steg://` (R8). `crates/app/src/startup.rs`'s own `format!("{session_id}/
{tab_id}")` and `format!("{tab_target}/{pane_id}")` (its startup attach sequence, which builds
target strings by hand rather than through the kernel's parser) move to the same separators in
the same change, so the server never has code that accepts `/` after the app has stopped sending
it.

### R2: A part's kind is tried in order - marked id, name, position - with no kind that can be read two ways

For a part with no leading sigil (R3): first, a full identifier, exact string match, exactly as
`crates/kernel/src/target.rs::resolve`'s kind 1 does today; second, a name - a person's label or
a pane's generated name (R4), matched ignoring case, exactly as kind 2 matches a label today,
widened to the two sources of a name; third, a one-based position, **only when the whole part is
ASCII digits and fewer than eight characters long**. Kind 4 (today's "identifier suffix of four
or more characters") is removed outright, not narrowed.

The length bound on kind 3 is new and is what this requirement is really about. Every identifier
`crates/sdk/src/ids.rs::format_raw` prints is at least eight digits wide
(`write!(f, "{raw:08x}")`); `crates/kernel/src/ids.rs`'s `Ids` counter starts at 0 and is shared
across every kind, so a fresh server's first ten things minted print as `00000000` through
`00000009` - eight characters, all decimal digits, indistinguishable by shape from a position.
Reading the intent's own two rules literally - "a bare string of eight or more hex digits is
still read as a full id" and "an unmarked all-digit part is a position" - both apply to
`00000009` at once, which is a contradiction, not a corner case (area of concern C1 explains why
this had to be resolved here rather than left for the plan). This requirement resolves it the
only way that keeps both rules true where they can both be true: a part of eight or more
characters is tried **only** as a full identifier (kind 1) or a name (kind 2); if neither
matches, it fails as `NotFound`, never falling through to a position attempt the way
`target.rs::resolve`'s existing kind 3 would today (it calls `part.parse::<usize>()` with no
length check at all). A part under eight characters, all digits, is a position; nothing else
unmarked is a position.

This changes `target.rs::resolve`'s kind-3 guard and removes its kind 4; it does not change kind
1 or kind 2's own matching logic, and it does not change how a part is scoped (next requirement
and C2) - an unmarked identifier, name or position is still matched only among the candidates
the caller already narrowed to (a tab's own panes, a session's own tabs), exactly as today.

### R3: An identifier may be marked with a leading `@` and typed without its leading zeros, meaning exactly that identifier, anywhere on the server

A part beginning with `@` is parsed as hexadecimal (any width, `crates/sdk/src/ids.rs::parse_raw`
already accepts any width on the way in), by its raw numeric value, and resolved by searching
every session, tab or pane on the server for that value directly - not the caller-narrowed
candidate list kinds 1 through 3 use. It never falls through to a name or a position match: a
match finds exactly one thing or the part is `NotFound`, never `Ambiguous` (two things cannot
share a raw id). This is new, global, scope-independent resolution, not a fifth kind added to
`target.rs::resolve`'s existing per-level match - naming the recommended sigil and why is C3.

### R4: Every pane with no person-given label has a generated name

A generated name is two lowercase words, from curated lists, joined by a hyphen, minted once
when a pane is created (`Tree::new_session`'s first pane, `Tree::split_pane`'s new one) and
never reminted for that pane's life. It is unique, at the moment it is minted, among every
pane's current name (its label if it has one, its generated name otherwise - R7's one namespace)
on the whole server: the mint retries with a fresh pair of words until one is free. Word-list
sizing, the bans on a word, and the retry rule are C4.

### R5: A generated name is retired by a person's own label and restored when that label is cleared, and lives exactly as long as its pane

Setting a label on a pane does not delete its generated name; it is simply shadowed, the same
way `Pane::label` and a new `generated_name` field coexist (Design). Clearing the label makes the
pane's name the generated one again, with no new word chosen. A generated name is not
regenerated by anything short of the pane closing; nothing in `crates/kernel` or `crates/server`
writes tree state to disk today (checked: no `serde_json::to_writer`, no save/load path, no
sqlite anywhere in either crate), so a generated name, like every id and label, lives only as
long as the server process does and is gone, with the rest of the tree, on restart - this
requirement asks for nothing more than matching that existing behaviour.

### R6: A pane is addressable by its name alone, with no session or tab part

A single unmarked target part that is not all-digit and does not match a full identifier is
looked up as a pane name across every session and tab on the server (R4's uniqueness is what
makes this safe), not only within a context-supplied tab the way a label lookup is scoped today.
An explicit target that names a session or a tab still narrows the search to that scope first -
`work:2.quirky-hopper` looks for `quirky-hopper` inside tab 2 of session `work` and fails if it
is really elsewhere, even though the bare `quirky-hopper` would have found it. Only a target
with nothing before the name's own part searches the whole server. This is new kernel code, a
tree-wide search, not a loosening of the existing per-tab `resolve`'s kind 2 (C5).

### R7: A pane's label must not collide with any pane's current name, and the label's own character bans widen

A new label is refused, naming the pane that already holds that text as its name, if it equals
any pane's current name (generated or chosen) anywhere on the server - a real change: no
uniqueness check exists on a label today (`crates/kernel/src/label.rs::validate` checks only
shape; `target.rs::resolve`'s own tests prove two things can share a label today and are
reported `Ambiguous` at lookup, never refused at write time). `label::validate`'s bans widen from
"contains `/`, or is made only of digits" to also: contains `:` or `.` (R1's own separators),
begins with `@` (R3's sigil), or is eight or more characters of nothing but hexadecimal digits
(so a label can never itself be misread as a full identifier, the same hazard R2 guards an
unmarked part against). This last ban is this spec's own addition, not asked for in so many
words - C6 - and it is new, not the loosening of an existing one; every ban that exists today
(`/`, all-digit) still applies.

### R8: A target may be written `steg://local/<target>`, accepted and printed wherever a target is

`steg://local/` followed by the same tmux-style string (R1) this spec defines - a bare name,
`.2`, `2.1`, `1:2.1`, a sigil-marked id, all of it - is accepted wherever a target is read
(`crates/sdk/src/description/methods/shared.rs`'s `ValueKind::Target` parameters, unchanged in
kind), stripped of its `steg://local/` prefix before the ordinary parser (R1-R3) sees it. The
exact shape, why `local` and not an empty authority, and where it is printed, are C7.

### R9: Every target-shaped parameter's help names what a target can be, and an unresolved target's error lists its candidates

Every `Param` whose `value` is `ValueKind::Target` - the main positional on `session`/`tab`/
`pane`/`event watch`, and a target-shaped flag such as `pane swap --with`, `pane move --to`,
`tab move --to`, `session focus --client` - gets one added, fixed sentence in its generated
`--help` text, naming the forms a target can take (id, sigil-marked id, name, position,
`steg://`). This is scoped by value kind, not by role: `setting show`/`setting set --value`'s
target and `api show`/`api call`'s method selector share `Role::Target` (so they are still the
CLI's one positional) but are declared `ValueKind::Text` - a method name or a setting's own name
is never resolved by this grammar (`shared.rs`'s own module doc already says so), so they do not
get this sentence.

A target that resolves to nothing or to more than one thing already carries its candidates on
the wire (`steg_sdk`'s `ApiError.candidates: Vec<String>`, already populated by
`crates/server/src/dispatch/kernel_error.rs::map_kernel_error`) but `crates/steg/src/cli/
connect.rs`'s error path prints only `err.message` today - the candidates never reach a
terminal. This requirement is that gap closed: the CLI's error output lists them.

### R10: `--quiet` and `--json` print exactly the identifiers they print today; a pane's record and list gain a `name` field at the end

No change to `crates/steg/src/cli/output.rs`'s rendering rules themselves: `-q` still reduces a
record to `fields[0]` (always `id`), `--json` still prints every declared field unchanged.
`crates/sdk/src/description/methods/pane.rs::pane_fields` gains one new field, `name`, appended
after `size` (the table's last field today) - never inserted earlier, matching doc-2 section 6's
"fields only ever added" and decision-2's own forward-compatibility rule ("unknown keys are
ignored"; nothing here needs a protocol version bump, same as doc-14's precedent for the `Ended`
update). `session`/`tab`/`client` records are unchanged: generated names are panes only (Q6).

### R11: A client target uses the same ordered match as a session, tab or pane, with no generated name

`Tree::resolve_client` (decision-5: "a client is named like anything else") goes through the
same `resolve` this spec changes for everyone else - the suffix kind removed, the position guard
added (R2) - so a client target reads `@<hex>`, a label, or a position, never a suffix. A client
gets no generated name: nothing in the intent or in decision-5 asks for one, and Q6 keeps
generated names to panes for now.

## Design

### The sigil: `@`

Recommended over `%` (the only other candidate the intent leaves standing after excluding `#`,
`!`, `~`, `$`, `*`, `?`, `&`) for two independent reasons, either one enough on its own:

1. **It is the only one of the two that round-trips through `steg://` (R8).** RFC 3986's `pchar`
   production allows `@` unencoded in a path segment (it is one of the characters listed
   alongside `:`), so `steg://local/@1a2b` is already valid with nothing escaped. `%` is the
   percent-encoding escape character in that same grammar: `%1a` is a legal-looking escape of
   byte `0x1a`, so a sigil-marked id that happens to start with two hex digits (ids are always
   hex) would be silently misread as an escape sequence by any URI-aware consumer, not round-trip
   at all, and need `%25` written in its place inside a link. This is not a style preference; a
   `%`-sigilled id breaks the one constraint the intent itself sets for `steg://`.
2. **It is safe unquoted in every word position, checked, not recalled.** `@abcd1234`,
   `x@abcd`, `@tail`, `mid@dle`, `end@`, and the same five shapes with `%`, were each run as a
   literal shell argument in bash 5 and zsh (`macOS 27.0.0`, this machine) and came back
   unmodified in every case - neither character has a special meaning to either shell outside a
   context this sigil never puts it in (`@` only matters to bash/zsh after `$`, as in `$@`; `%`
   only matters to a job-control builtin such as `fg`/`kill`, never to an ordinary command's own
   argument). **Not checked**: fish is not installed on this machine, so this is read from
   documentation, not a transcript, for fish alone - and fish's own job-expansion for a bare
   `%<digits>` word is the one place I would expect `%` to misbehave if it does. This is named
   plainly as a gap, not papered over (C8).

It does not clash with `:` or `.` (R1's own separators), and doesn't fight tmux's own split of
`%` (pane) and `@` (window) the way adopting either whole would, since this sigil marks an
identifier, not a kind of thing.

### `steg://local/<target>`

Recommended: `steg://local/<target>`, where `local` is a reserved word naming this host and
`<target>` is the exact tmux-style string R1 through R3 define, over an empty-authority form
(`steg:///1:2.1`, three slashes, host omitted). Weighed against decision-13's own M3 shape (a
saved host has a label, `--host <label>` already exists in doc-2 section 5): `steg://
<host-label>/<target>` is the one shape M3 needs anyway, and `local` is simply the label this
host uses until a real one is saved - one grammar for both releases, not an empty-authority
special case a person or a parser has to carry as a second shape. It round-trips the typed
target (nothing in a tmux-style string needs escaping in a path segment - `:` and `.` are both
legal `pchar`/unreserved characters unencoded, confirmed against RFC 3986, and `@abcd1234`
inside it is covered by the sigil's own round-trip above), it is a valid URI as written, and it
is accepted anywhere a target is (R8).

**Where it is printed, kept small for this cut:** nowhere by default. No command gains a new
flag to print one. The one place worth naming is `pane show`'s plain-text output, which already
prints a record a person reads - this spec does not add a field for it (R10 is deliberately
`name`, not a `steg://` link), so printing one is left to a later cut once there is a real use
for it (an app window's "copy link" affordance is M1b's, not this intent's, since this intent
touches no window code). Accepting it as input, everywhere a target is read, is this intent's own
scope regardless.

### Resolution order and scope, end to end

For any single part, unmarked: (1) full identifier, exact match, among the caller's own
candidates; (2) name - label or generated name - ignoring case, among the same candidates; (3)
position, only if all-digit and under eight characters. For a part marked `@`: parsed as hex,
matched by raw value against every identifier of the right kind on the whole server, bypassing
the caller's candidates entirely (R3). A bare name with no session or tab part at all additionally
searches every pane on the server, not just the caller's candidates (R6) - the one place an
*unmarked* part is deliberately not scoped, because R4's uniqueness guarantee is what makes that
safe only for names, not for positions (which are never unique) or ids (which already have R3's
own scope-free path).

### The partial-target table (Q11)

A leading `:` or `.` on a single given part is always optional, and, when given, must match the
level it claims (a lone `.2` on a session command is bad usage, not read as anything). Giving
two or three parts always needs the separators between them; there is no form where a separator
is dropped while more than one part is given.

| Command's own kind | Example | Reads as |
|---|---|---|
| session | `work` | the session, full stop - no separator ever applies |
| tab | `logs` or `2` | the tab, in the current session (context) |
| tab | `:2` | same as `2` - the optional leading `:` |
| tab | `work:logs` | session `work`, tab `logs`, both explicit |
| pane | `quirky-hopper` | the pane named that, anywhere on the server (R6) |
| pane | `2` or `.2` | pane position 2, in the current tab (context) |
| pane | `2.1` | tab 2 (current session, context), pane 1 of it |
| pane | `1:2.1` | session 1, tab 2, pane 1, fully explicit |
| pane | `work:logs.quirky-hopper` | session `work`, tab `logs`, the pane named that *within* it |

The defaults a left-out part takes come from the connection's own context exactly as today
(`crates/server/src/dispatch::Context`'s `default_session`/`default_tab`/`default_pane`, filled
from `STEG_SESSION`/`STEG_TAB`/`STEG_PANE` at connect time) - this spec changes which characters
separate the parts and how a part is matched, not where a missing one comes from.

### Where the code changes

- **`crates/kernel/src/target.rs`**: the parser (`split_path` and the two `resolve_*_path`
  methods) rewritten for `:`/`.`; `resolve`'s kind 3 gains the length guard, kind 4 removed; a
  new scope-free lookup by raw numeric value (R3) and a new tree-wide pane-name search (R6), both
  new functions beside `resolve`, not inside it.
- **`crates/kernel/src/label.rs`**: `validate`'s bans widen (R7). A uniqueness check against
  every pane's current name needs the whole tree, which `label.rs` does not have access to today
  - it is a second check, called from wherever a pane's label is actually set
  (`crates/kernel/src/pane.rs::set_label`, reached through `Tree`/`Session`/`Tab`), not folded
  into `validate` itself.
- **`crates/kernel/src/pane.rs`**: `Pane` gains a `generated_name: String` field beside `label`,
  minted in `Pane::new` (R4), and a `name()` accessor returning the label if set, the generated
  name otherwise - this is what both the new tree-wide search (R6) and the wire's new `name`
  field (R10) read, never `label` directly for either purpose.
- **A new module for the word lists and the mint function** (C4), called from wherever a pane is
  actually created - `Tree::new_session`'s first pane and `Tree::split_pane` - the same two call
  sites `Ids::next_pane` already runs from.
- **Randomness, injected, not called.** Minting a name needs an entropy source, and
  `crates/kernel/CLAUDE.md`'s own rule ("an operation that needs the outside world... takes a
  trait or a callback the server supplies") already covers exactly this the way it covers the
  clock and spawning a program - picking two random words is not pure computation. This spec
  states the constraint; the exact trait or callback shape is the plan's to choose, not guessed
  here.
- **`crates/kernel/src/error.rs`**: a new variant for a label that collides with an existing
  name, carrying the pane that already holds it (rust.md: "one variant per thing a caller can
  tell apart") - not a reuse of `InvalidLabel`, which is about shape, not collision.
- **`crates/sdk/src/description/methods/pane.rs`**: `pane_fields` gains `name` (R10).
- **`crates/sdk/src/ids.rs`**: unchanged. `format_raw`/`parse_raw` are exactly what the sigil's
  own hex parsing and the unmarked "still read as a full id" path both already need.
- **`crates/server/src/dispatch/lookup.rs`**: `resolve_tab_str`/`resolve_pane_str`/
  `segments_exactly` rewritten for the new separators; `crates/server/src/dispatch/
  kernel_error.rs::map_kernel_error` gains the mapping for the new label-collision error.
  `crates/server/src/env.rs` is unchanged (R10's own "ids unchanged" extends to the environment:
  Q13).
- **`crates/steg/src/cli/tree.rs`**: `add_param` gains the one-line grammar sentence for every
  `ValueKind::Target` parameter (R9) - one change, not thirty, since every target-shaped
  parameter already flows through this one function.
- **`crates/steg/src/cli/connect.rs`**: the error-printing path gains `err.candidates` (R9).
- **`crates/app/src/startup.rs`**: its own hand-built `/`-joined target strings move to `:`/`.`
  in the same change that removes `/` from the kernel (R1) - the one place outside the shared
  machinery that assembles a target string itself, so it cannot be left on the old grammar by
  accident.

### Order the pieces land in

Label rules (R7) before generated names (R4-R6), since minting needs the uniqueness check to
retry against. Generated names before the grammar change (R1-R3), since R6's tree-wide name
search is easiest to build and test against today's `/`-grammar and then carried into the new
one, rather than building both at once. The grammar change (R1-R3) lands as one change across
the kernel, the server and `crates/app/src/startup.rs` together - `main` is never left able to
parse `/` in one package and not another, and the app is never left emitting a form the kernel
has already stopped accepting. `steg://` (R8) and discoverability (R9) are each independent of
the others and of each other, and can land before or after the grammar change; R10's wire field
can land any time after R4.

## Impact, package by package

Asked for by name in the intent's own history ("consider how that id change impacts the
different packages like the ui, sdk, server, cli and so on"). Each package's own entry says what
changes, what must not, and where it sits in Design's own landing order.

### `crates/kernel`

Changes: `target.rs`'s parser and `resolve`'s kind 3/4 (R1, R2); the new scope-free id lookup
(R3) and tree-wide name search (R6), both new functions; `label.rs`'s bans (R7) and the new
uniqueness check wherever a pane's label is actually set; `pane.rs`'s new `generated_name` field
and `name()` accessor (R4, R5); a new word-list module and mint function, fed randomness through
a trait or callback the server supplies (C7), never called directly; a new `Error` variant for a
label collision. Must not change: `Ids`'s own shared counter and its minting order (Q2); how a
part is scoped once it is not a bare name or a marked id (unmarked id/label/position stay
exactly as narrowly scoped as today). Lands first for label rules (R7), then generated names,
then the grammar change together with the server and the app (Design's own order).

### `crates/sdk`

Changes: `description/methods/pane.rs::pane_fields` gains `name`, appended last (R10).
`description/methods/shared.rs`'s `target()`/`target_of_kind()` themselves are unchanged - the
new help sentence (R9) is added once, in the CLI's own command-tree builder, not duplicated at
every one of the roughly thirty call sites across `session.rs`/`tab.rs`/`pane.rs`/`event.rs`.
Must not change: `ids.rs` (`format_raw`/`parse_raw` are exactly what both the unmarked "still a
full id" path and the sigil's own hex parsing need, unmodified); the wire's protocol version
number (decision-2 section 7; this is an added field, the same kind of change doc-14's `Ended`
addition already made with no version bump). Lands with R10, any time after generated names
exist to have a name to report.

### `crates/server`

Changes: `dispatch/lookup.rs`'s `resolve_tab_str`/`resolve_pane_str`/`segments_exactly` for the
new separators (R1); `dispatch/kernel_error.rs::map_kernel_error` gains the label-collision
mapping (R7). Must not change: `env.rs` (R10, Q13 - the five `STEG_*` variables keep carrying
bare ids exactly as `pane_environment` builds them today); `dispatch::Context`'s own
default-filling from the connection's hello, which this spec does not touch. Lands with the
grammar change (kernel, server and app together, Design's own order), except the label-collision
mapping, which lands with R7.

### `crates/steg` (the CLI)

Changes: `cli/tree.rs::add_param` gains the one-line grammar sentence for every
`ValueKind::Target` parameter, generated once rather than written per command (R9); `cli/
connect.rs`'s error path prints `err.candidates`, which the wire already carries and the CLI
drops today (R9) - a real, pre-existing gap this spec closes rather than something new
introduced by the grammar change. Must not change: `cli/values.rs::value_parser_for` and `cli/
params.rs::extract_params`, which already treat a target as an opaque string and pass it through
unread - `steg://` and the sigil both arrive at the server as plain text and are only ever
interpreted by the kernel's parser, never by the CLI. Shell completion needs no change at all:
`clap_complete` generates it from the same runtime command tree, which has no grammar knowledge
of its own to update (confirmed: zero hits for target-grammar logic anywhere under
`crates/steg/src/cli/tree.rs`'s completion wiring).

### `crates/app`

Changes: `src/startup.rs`'s own hand-built `format!("{session_id}/{tab_id}")` and
`format!("{tab_target}/{pane_id}")` (its startup attach sequence) move to `:`/`.` in the same
change that removes `/` from the kernel (R1) - this is the one place in `crates/app` that
assembles a target string itself rather than being handed one, and the one place outside the
shared kernel/sdk/server machinery that must move in lockstep with it. Nothing else in
`crates/app` reads or builds a target string today. What M1b (the parked window intent) will
want from this, noted for its own spec rather than built here: the `name` field this spec adds
to a pane's record (R10) is what a tab or status bar would read to show a pane's name once a
window exists; nothing here draws it.

### Wire protocol and API shapes

`pane_fields` gains `name` (R10) - an added field, never a changed or removed one, so an app or
a CLI built against an older server simply does not see it, and a server built against this
intent still serves an older client everything it already expects (decision-2 section 7's own
"unknown keys are ignored" and doc-14's `Ended`-addition precedent, not a new mechanism). No
other record gains a field; no method's parameter shape changes (a target is still a `String`,
`ValueKind::Target`, before and after this intent - the grammar inside that string changes, not
its wire type). No protocol version bump.

### Tools, `just` recipes, scenario files, tests

Nothing under `tools/`, the `justfile`, or `crates/app/scenarios` names a target or an id at all
(checked directly: no hits in any of the three) - none of them change. Tests that must change
because the behaviour they prove is being removed, not weakened (`.claude/rules/testing.md`):
`crates/kernel/src/target.rs`'s own suffix-kind tests
(`resolve_matches_an_identifier_suffix_of_four_or_more_characters`,
`resolve_reports_ambiguous_when_the_suffix_kind_matches_more_than_one`,
`resolve_never_tries_a_suffix_shorter_than_four_characters`) are retired along with kind 4
itself, not edited to pass. New tests are needed for: the eight-character position guard (C1);
the sigil's scope-free lookup; the tree-wide name search (R6) and its explicit-prefix narrowing
(C3); the label-collision refusal (R7) and the new character bans; generated-name mint, retire
and restore (R4, R5); `steg://` round-tripping; every row of the partial-target table (Q11); and
`client`'s own resolution (R11). `crates/steg/tests/cli_output_formats.rs` (which exercises the
`/` form directly) and `crates/server/tests/dispatch/*.rs`'s ambiguous-target tests need updating
to the new grammar, not retiring - the ambiguity behaviour they prove still exists, just reached
through a name collision rather than a suffix one. `crates/steg/tests/cli_terminal_context.rs`
(the `STEG_*` environment test) is unaffected (Q13).

### Product spec documents, decision records, skills and rules

`docs/spec/doc-2 - Spec-CLI.md` section 4 is reworded wholesale for the new grammar (R1-R3, Q11);
nothing else in doc-2 changes (no new flag, no new universal flag - R9's help sentence is prose
inside `--help`'s own existing content, not a new flag). `docs/spec/doc-15 - Spec-domain.md` R10
loses its suffix clause and gains the marked-id and name wording; a new requirement, numbered
when the task that writes it edits the document (not guessed at here, since a number assigned
now could already be stale by the time a task lands), states that a pane carries a generated name
when it has no label (R4-R6). `docs/spec/doc-14 - Spec-wire-protocol.md`'s pane row gains `name`.
Every product-spec edit happens inside this intent's own tasks, exactly as `CLAUDE.md` already
says it must - no decision record is edited as part of one. **A new decision record is
recommended**, not required by any check: retiring a target form that an already-accepted spec
section specifies, and introducing a URI scheme nothing in the repository has today, is the same
shape of question decision-4 already exists to record (steg's CLI grammar, and where it departs
from an existing specification) - a short record citing this spec and R1, R3 and R8 gives a
future reader the "why we moved off `/`" that doc-2's own reworded section 4 will not carry on
its own once the old text is gone. No skill or rule names the target grammar at all (checked:
`.claude/skills/cli-design` and every rule file are generic; doc-2 is the only place any of this
lives), so none of them change.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| Existing targets keep working: a full id and a label a person chose, exactly as `docs/spec/doc-2 - Spec-CLI.md` section 4 and doc-15 R10 describe them today. | R2 keeps full-id and label matching exactly as they are (case-sensitive id, case-insensitive name) for an unmarked part; nothing a script types today that resolves under the current kind 1 or kind 2 stops resolving. The one narrowing is R7's new uniqueness check, which can only refuse a *new* label, never a label already set (nothing persists across a restart, so no already-set label can be caught by it retroactively - R5). |

## Open questions from intent

### Q1: Does R10's suffix rule need a different order, a different id shape, or should the suffix form be dropped?
- answer: answered

Dropped outright (R2), not narrowed and not reordered. Typing part of an id is now R3's marked
form instead (Q3).

### Q2: Should steg's ids stay sequential and hexadecimal, or move to something else, such as random ids or UUIDs?
- answer: answered

Sequential and hexadecimal, unchanged. Decided by the orchestrator standing in for Bruk. Reason:
they are short, ordered, already on the wire, in the environment (`STEG_SESSION`/`STEG_TAB`/
`STEG_PANE`), and in every existing test; a person now addresses things by generated name or
position far more often than by id, which was the actual cost UUIDs were being weighed against.
Random ids or UUIDs would be a wire and storage format change bought for a readability problem
R4 already solves a different way. Nothing in this investigation argues against this - it is
confirmed, not merely reaffirmed: `crates/kernel/src/ids.rs`'s one shared counter across every
kind is exactly what makes R3's scope-free lookup by raw value simple (one search, one
comparison, no per-kind id-space to keep straight).

### Q3: Does "typing part of an id" mean a suffix (as R10 already has it), a prefix (as Docker does it), any substring, or something else, once ids no longer collide with positions?
- answer: answered

Neither a suffix, a prefix, nor a substring: a marked id (R3), typed in full or with its leading
zeros dropped, meaning exactly that id. Decided by the orchestrator standing in for Bruk. A
prefix match, which is what Docker's example actually does, was weighed and set aside for the
reason the intent itself already gives: steg's ids share one sequential counter, so most ids
minted close together share the same leading digits - a prefix would rarely pick out one thing,
which is the opposite of what Docker's effectively-random ids give it.

### Q4: Is a generated name stored as the thing's label, or kept apart from it, and does it survive a server restart?
- answer: answered

Kept apart (R4, R5): a separate `generated_name` field, not stored into `label`, so a person's
own label can replace it and clearing the label can bring it back with no second kind of
"empty" to track. It does not survive a restart - nothing in the kernel or the server persists
any tree state today (checked directly: no save/load path exists anywhere in either crate), so
this asks for no new behaviour, only that a generated name not be made an exception to what
already holds for every id and label.

### Q5: Is a generated name unique across the whole server, or only within its session or its tab?
- answer: answered

Across the whole server (R4), which is what makes R6's bare-name addressing (with no session or
tab needed) sound. Decided by the orchestrator standing in for Bruk, matching the intent's own
proposed outcome ("a pane can be addressed by its name alone with no session or tab").

### Q6: Does this apply to sessions and tabs, as well as panes? Bruk's own words named only panes.
- answer: carried

Carried, unchanged from the intent: panes only, for a later intent to take up for sessions and
tabs. R11 states the one place this matters that the intent's own text does not mention -
`client`, which this spec's grammar change also touches - gets no generated name either, for the
same reason.

### Q7: What happens when a person's own label equals a generated name, or looks like an id or a position?
- answer: answered

Equals a generated name, or any pane's current name: refused, naming the holder (R7) - this is
new; no such check exists today. Looks like an id (eight or more hex characters): refused by
R7's own new ban, proposed by this spec, not asked for in these words (C6). Looks like a
position (all-digit): already refused today, unchanged (`label::validate`'s existing ban).

### Q8: What do `--quiet` and `--json` print now that a target can be typed tmux-style and written as `steg://`?
- answer: answered

Exactly what they print today (R10): full, unabbreviated identifiers, unchanged by any of this.
`name` is a new field, added at the end of a pane's record and list, read by `--json` like any
other declared field and reduced away by `-q` exactly as every field but `fields[0]` already is.

### Q9: Does the `session/tab/pane` path form stay accepted alongside the new tmux-style and `steg://` forms, for how long, or is it removed?
- answer: answered

Removed outright, with no transition period (R1), per the intent's own stated reason: one user,
no released scripts, and two live grammars is exactly how a form gets left on by accident. Every
place inside the repository that builds a `/`-joined target by hand
(`crates/app/src/startup.rs`) moves to the new separators in the same change (Design: "order the
pieces land in").

### Q10: What is the exact shape of a `steg://` target?
- answer: answered

`steg://local/<target>` (Design), where `<target>` is the tmux-style string R1-R3 define and
`local` is a reserved host name reused as a real host's label once M3 exists.

### Q11: How is a partial target written tmux-style - a pane alone, a tab alone, `:2`, `.1`?
- answer: answered

The table under Design. A leading `:` or `.` on a single part is optional and must match the
level it names; two or three parts always need the separators between them.

### Q12: May a label contain `:` or `.`, now that those characters mark the tmux-style parts, and what happens to an existing label that does?
- answer: answered

No (R7): `:` and `.` join `/` on the list a label may not contain. Nothing persists across a
restart (Q4), so there is no existing label running on from before this change that could
already break the new rule - the question of "what happens to one" does not arise.

### Q13: Do the environment variables steg sets inside a pane keep carrying bare ids, or do they change too?
- answer: answered

Unchanged (R10's own scope: `crates/server/src/env.rs` is not touched). A `STEG_PANE_NAME`-style
variable is worth adding later - a shell prompt could show it with no round trip to the server -
but is not asked for by the intent and is carried as a future addition rather than guessed at
here (C9).

### Q14: Does the existing grammar (doc-2 section 4) stay as an accepted form for scripts that already depend on it, or does it get migrated deliberately?
- answer: answered

Migrated deliberately, in the same change that removes it (Q9, R1); `docs/spec/doc-2 -
Spec-CLI.md` section 4 is reworded by this intent's own tasks, not left as a second, deprecated
form.

## Areas of concern

### C1: The intent's own two id rules contradict each other on an eight-character, all-digit identifier
- owner: Bruk

The intent states both "a bare string of eight or more hex digits is still read as a full id,
so scripts and the environment variables keep working" and "an unmarked all-digit part is a
position." `crates/kernel/src/ids.rs`'s shared counter starts at 0, and
`crates/sdk/src/ids.rs::format_raw` pads to eight digits minimum, so the first ten things any
fresh server mints print as `00000000` through `00000009` - eight characters, every one a
decimal digit, which both rules claim at once. The intent's own problem statement already
observed this exact shape of bug in production (`0001/0002/0003` read as positions instead of
ids), so this is not a hypothetical edge case; it is the same hazard R10's suffix rule created,
recurring at the boundary of the new rule unless the boundary is stated precisely.

**Resolved (R2):** an unmarked part of eight or more characters is tried only as a full
identifier or a name, never as a position, regardless of whether it happens to be all digits;
a part under eight characters, all digits, is a position. This is the only reading that keeps
both of the intent's sentences true in the cases where they can both be true, and it is this
spec's own resolution of a contradiction the intent did not notice, not a restatement of
something already decided - Bruk's to overturn if a different split was meant.

### C2: Bare-name addressing (R6) is new, scope-free kernel code, not a narrower grammar change
- owner: Bruk

The intent's own wording for this reads like a grammar tweak ("a pane can be addressed by its
name alone"), but delivering it is a tree-wide search over every session and tab's panes, a kind
of lookup nothing in `crates/kernel/src/target.rs` does today - every existing resolution,
including today's label match, is scoped to the caller's own candidates (a tab's panes, a
session's tabs), never the whole tree. This spec treats it as the size it actually is (its own
requirement, R6, and its own line in "where the code changes"), not folded silently into R2's
kind-2 change, so the plan sizes it correctly.

### C3: An explicit prefix narrows a name search; only a bare name searches the whole server
- owner: Bruk

Read one way, R5's uniqueness guarantee ("unique across the whole server") could be taken to
mean a name always resolves globally, prefix or not - so `work:2.quirky-hopper` would succeed
even if `quirky-hopper` is really in a different tab, since the name alone already picks it out
uniquely. This spec reads it the other way (Design, R6): giving more of a target narrows the
search to exactly that explicit scope, and only a target with nothing before the name's own part
falls back to the whole server. The alternative is simpler to implement (one search, prefix
ignored) but makes an explicit, wrong prefix silently succeed anyway, which this spec judges
worse than the complexity C2 already names. Overturnable either way; nothing in the intent
settles it directly.

### C4: Word-list sizing, bans and the retry rule for a generated name
- owner: Bruk

Not decided by Bruk and not fully specified here - recommended, for the plan to carry forward
unless overturned. Two curated lists (adjectives, nouns), roughly 100 words each, giving on the
order of 10,000 pairs - comfortably more than one person's one machine will ever have open
panes for at once, so the mint's retry-on-collision (R4) is never expected to loop more than a
few times in practice. No numeral fallback: the intent's own form is exactly two words, and nothing
forces a third part. Bans, each checked at list-curation time, not at mint time: nothing rude
(a one-time human review of the finished lists, the only practical way to check this); no word
that is itself a CLI verb (`list`, `show`, `close`, and so on - doc-2 section 3's closed set),
so a generated name never contains a word that reads as a command if it is ever addressed by one
of its two parts alone in some future, single-word shorthand. Reading a position or an id was
in the intent's own list of bans to check for, but neither is actually reachable by a two-word,
hyphenated form: no valid position or identifier contains a hyphen or a lowercase letter
outside `a`-`f`, so this ban is satisfied by the form itself and needs no per-word filtering.

### C5: Pane-name uniqueness narrows what is legal today, even though nothing enforces it yet
- owner: Bruk

`crates/kernel/src/label.rs::validate` checks only a label's shape; no uniqueness check exists
anywhere today, and `target.rs::resolve`'s own tests prove two panes can share a label right now
and be reported `Ambiguous` at lookup, not refused at the point either label was set. R7 makes
setting a second pane's label to an already-used name (or generated name) a refusal instead.
This cannot break anything already running, since nothing persists across a restart (Q4) - the
new server starts enforcing the rule from its first label, with no legacy data that could
already violate it - but it is a genuine narrowing of what was legal a moment ago on the same
server, worth naming plainly rather than treating as free.

### C6: The label ban on eight-or-more hex characters is this spec's own addition
- owner: Bruk

Not asked for in the intent's own words. Proposed here because, without it, a label such as
`deadbeef` is syntactically indistinguishable from a full identifier and would be shadowed by
kind 1 (R2) the moment any real id on the server happens to equal that same hex value - rare at
the id ranges a single-machine daily driver reaches, but a real, silent failure mode once it
does happen (the label stops resolving by name with no error at the time it was set). The
alternative is to leave it unbanned and accept that a vanishingly small number of labels could
one day go silently unreachable; this spec recommends the ban as the cheaper and clearer of the
two, while flagging it plainly as new rather than folding it into R7 as though it were already
decided.

### C7: Minting a generated name needs randomness, which the kernel may not reach for itself
- owner: Bruk (the plan)

`crates/kernel/CLAUDE.md`'s own rule - "an operation that needs the outside world... takes a
trait or a callback the server supplies" - already covers the clock and spawning a program the
same way it will have to cover choosing two random words, since picking one is not pure
computation the way everything else in `crates/kernel` is required to be
(`clippy::disallowed_types`/`disallowed_methods`, `crates/kernel/clippy.toml`). This spec names
the constraint (Design) and leaves the exact trait or callback shape to the plan, the same way an
earlier spec in this repository left `ghostty-vt`'s own binding check to its plan rather than
guessing at it - not a gap, a deliberate deferral to where it is answered with code in hand.

### C8: The sigil's shell-safety case for fish rests on documentation, not a transcript
- owner: Bruk

`@` and `%` were each checked directly, as literal arguments, in bash and zsh on this machine,
in every word position the intent asks to check, and both came back unmodified - this much is a
transcript, not a claim. Fish is not installed on this machine, so the fish leg of the
recommendation (`@`, over `%`'s own documented job-expansion behaviour for a bare `%<digits>`
word) is read from fish's own documentation, which the skill's own guidance says is exactly the
kind of claim that should be a transcript line, not a recalled fact. The URI round-trip argument
(Design) does not depend on this at all and is sufficient by itself; this concern is only about
the second, corroborating leg of the case for `@`.

### C9: `STEG_PANE_NAME` is a reasonable next step, not built here
- owner: Bruk

A pane's generated or chosen name is visible to the server and to any client that asks, but not
to the shell running inside the pane itself without a round trip. A fifth context variable
carrying it would let a shell prompt show it for free, the same way `STEG_BIN_DIR` already lets
`PATH` resolve the right binary for free - worth doing, not asked for by the intent, and not
built here so this cut stays about the grammar and the names themselves, not about every place a
name could usefully show up.

### C10: Where this intent splits into independently mergeable slices
- owner: Bruk

In the order Design's "order the pieces land in" already gives, each one leaves `main` in a
working state on its own: (1) label rules and uniqueness (R7); (2) generated names (R4-R6), on
top of (1); (3) the tmux-style grammar and its migration, landed together across the kernel, the
server and `crates/app/src/startup.rs` (R1-R3, R11) so no two grammars are ever live at once;
(4) `steg://` (R8); (5) discoverability (R9). (4) and (5) can land before, after, or interleaved
with (3), since neither depends on the `/` form being gone. What belongs in a later intent
rather than this one: sessions' and tabs' own generated names (Q6, carried); `STEG_PANE_NAME`
(C9); showing a `steg://` link anywhere in the app's own window, which is M1b's concern once a
window exists, not this intent's.
