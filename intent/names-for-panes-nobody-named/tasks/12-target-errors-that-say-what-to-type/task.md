---
kind: task
step: 9
delivers: [a-command-line-a-person-can-read.R9]
depends: [05-new-parser-beside-the-old]
size: 3
---
# Task: target errors that say what to type

## What to build

Cut by the orchestrator, splitting what `09-cli-discoverability` originally covered, once that
task's own CLI-only pair (the `--help` sentence, the `err.candidates` printing) was confirmed a
clean size 2 on its own and this task's own error-message content - left over from the previous
parser task's (`05-new-parser-beside-the-old`) three review rounds - a second, independent
piece of work under the owner's own "two changes are two tasks" rule. Depends on
`05-new-parser-beside-the-old` (the grammar and the error variants this task rewords must exist
first), not on `09-cli-discoverability` - the two are independent: this task touches the
kernel's own `error.rs`/`target.rs` and the server's `dispatch/lookup.rs`; task 09 touches only
`crates/steg/src/cli/`. Neither waits on the other to land.

### `a-command-line-a-person-can-read.R9`: the live-tree "try" examples

Two places in `crates/server/src/dispatch/lookup.rs` gain a message ending in one concrete,
typeable next step, built from the live tree - a session's label or generated pane name where
one exists, its position otherwise - written in the `session:tab.pane` grammar this intent's
own tasks 05-07 add, using the generated names task 02 adds:

1. `missing_context` (today at `:70-74`): when `a-command-line-a-person-can-read`'s task
   `06-default-target-when-none-given` (R8) also finds no default, the message names one real
   example built from the live tree's own sessions - the same `ApiError.candidates` that task
   populates, printed by `09-cli-discoverability`'s own `err.candidates` line, plus a concrete
   "try" sentence naming one of them.
2. `incomplete_target` (today at `:86-90`): when a given-but-incomplete target's own missing
   part has no default, the message names one real example the same way.

This reaches every tab-targeted and pane-targeted command run with a one- or two-segment target
missing a default session or tab (the same call sites `closing-an-idle-pane.R7`'s own
`incomplete_target` already reaches). **Precondition**: this needs `a-command-line-a-person-
can-read`'s task `06-default-target-when-none-given` (R8) on `main` first, since it reads the
candidates that task populates onto `missing_context`'s own refusal - confirm with `asdlc task
list` before building; if R8 is not yet `done`, this task waits rather than guessing at R8's own
shape.

### Five messages the previous parser task's three review rounds found confusing or untrue

Each confirmed directly against `crates/kernel/src/target.rs`/`error.rs` and `crates/server/src/
dispatch/lookup.rs` as they stand on `main`, not assumed from the reviews' own prose. None of
these five is required by any numbered requirement on its own - the reviews call them worth
carrying into this task, not findings against an R-number - but they share this task's own file
list and its "say what to type" theme, so they land together with the `R9` work above:

1. **A malformed sigil.** `@zz` (not valid hex) and a bare `@` (nothing after the sigil) both
   fail through `sigil_not_found`, which always carries an empty candidate list, giving the exact
   same `"{part:?} matches nothing among 0 candidate(s)"` a real, failed *name* search gives
   (`Error::TargetNotFound`'s one `Display` arm, `error.rs`). Read on its own, this says "nothing
   matched," which is true but misses the more useful fact: parsing the hex itself failed, before
   any search ran at all. The message must say that the identifier after `@` could not be read as
   one, not merely that nothing matched it.
2. **The whole-server name search's own failure.** `Tree::resolve_pane_by_name_anywhere`'s
   `NotFound` arm hardcodes `candidates: Vec::new()` regardless of how many panes actually exist
   on the server (confirmed: the function builds `matches` by scanning `self.all_panes()`, but
   only ever reports `Vec::new()` on the empty-match arm, never `matches`' own, always-empty-by-
   definition length against the server's real pane count). `"{part:?} matches nothing among 0
   candidate(s)"` reads as "there was nothing to match," when the truth is usually "many panes
   exist, none had this name." The message must not claim a candidate count of zero when the
   search really ran across every pane on the server; if a count is kept at all, it should be
   accurate to what was searched.
3. **The position/identifier/name three-way boundary has no explanation.** This is not a two-way
   split - confirmed directly in code (`crates/kernel/src/target.rs`'s `eligible_for_r6_fallback`
   and `label::looks_like_a_full_identifier`): a part that is all ASCII digits and under eight
   characters (`"1234567"`) is read only as a position; one of eight or more hexadecimal digits
   (`"00000009"`, `"0000000d"`) is read only as a full identifier; **anything else - seven or
   fewer characters that are not all digits, such as `"abcdef1"` - is neither, and is read as a
   name**, reaching the whole-server search above and (truthfully, if nothing has that name)
   failing there. Any message or help text this task writes that touches this boundary must
   state the real, three-way rule (digit-shaped-and-short is a position; hex-shaped-and-long is
   an identifier; anything else is tried as a name) or not attempt to state the boundary at all,
   rather than state it wrongly.
4. **A bare, unmarked full identifier with no tab in scope.** `Error::IncompleteTarget`'s message
   (`"{part:?} needs a {needs}, and none was given"`) names what is missing but never suggests the
   one concrete alternative that already exists for exactly this part: the same identifier,
   marked with `@`, resolves from anywhere with no tab or session needed at all. The previous
   parser task's own plan says this plainly (decision 7, 2026-12-21): *"Carried forward as a
   follow-up for the discoverability task (R9), whose own added help sentence should point a
   person at the `@` form instead of silently widening what an unmarked part does."* The message
   for this case must tell a person to retype the same identifier with a leading `@` - not merely
   that a tab or session was missing.
5. **A bare position with no tab in scope.** Unlike the identifier case above, a position has no
   scope-free form at all - R6's whole-server fallback never applies to a position (R2/C1; a
   position is excluded from `eligible_for_r6_fallback` the same way an identifier-shaped part
   is), so there is no `@`-equivalent shortcut to point a person at. `Error::IncompleteTarget`'s
   message here states what is missing but, same as the identifier case, never says what to type
   instead - and here the honest answer is different: give an explicit `session:tab` prefix (or
   run the command from a connection that already has one), since a position can only ever be
   resolved within a tab.

For each of the five, this task writes the message so it says what was wrong and what to type
instead, per the `cli-design` skill's own rule: *"An error says what was wrong and what to do,
on one line where it can, naming the argument at fault."* **The wire's error codes and the CLI's
own process exit statuses do not change for any of the five** - `cli-design`'s own "Exit status
is part of the interface" is why: `TargetNotFound`/`IncompleteTarget` keep mapping to the same
`ErrorCode`s (`NoSuchTarget`/`BadRequest`) they do today (`kernel_error.rs::map_kernel_error`,
unedited by this task), and a script or agent that already tells these cases apart by status
keeps working unchanged - only the human-readable text changes.

### A sixth item, recorded as an alternative, not built here

Widening an *unmarked* full identifier to resolve scope-free across the whole server, the same
way the *marked* `@` form already does, would remove the need for item 4's "point at `@`"
message entirely - but it is a real change beyond what R2 and R3 (this intent's own spec) state
today, not merely a message fix, and needs its own requirement if the owner wants it built.
Decision 7 of the previous parser task's plan named this same alternative and set it aside for
the same reason; this task does not build it, and item 4's message points a person at the `@`
form that already exists instead of silently widening what an unmarked part does.

### Size: 3

Larger than a `--help`-sentence-and-a-print-statement pair (`09-cli-discoverability`'s own 2),
smaller than a new mechanism or a cross-crate architecture change (5 or 8): this task edits
message text and, for the two `R9` endings, adds a small live-tree lookup, in three files it
already names (`error.rs`, `target.rs`, `dispatch/lookup.rs`), with no new error variant, no new
wire field and no new CLI code (task 09's own `err.candidates`/`--help` plumbing already prints
whatever this task writes). The real cost is breadth, not depth: seven distinct messages, each
with its own CLI-level test and its own negative control, plus the live-tree example logic for
two of them - more individual proof obligations than a 2, but no unknowns or design risk a 5
would signal.

### No spec edit in this task

`docs/spec/doc-2 - Spec-CLI.md` documents status codes and the candidate-printing behaviour,
neither of which this task changes - only the human-readable message text, which the spec does
not pin down verbatim. If the migration task (`06-migrate-every-in-repo-target`) reworks section
4 wholesale before this task lands, nothing here conflicts with that reword; if this task lands
first, nothing here needs that reword to be correct.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `missing_context` and `incomplete_target` each end their message in one concrete, typeable
  next step, built from the live tree, in the `session:tab.pane` grammar, naming a session's
  label or generated pane name where one exists and its position otherwise.
- Each of the five messages above tells a person what was wrong and what to type instead (not
  necessarily in the exact wording given here, but checked against the `cli-design` rule this
  task cites): a malformed sigil says the identifier itself could not be read, not only that
  nothing matched; the whole-server name search's own failure does not claim a candidate count
  untrue to what was actually searched; nothing states the position/identifier/name boundary as
  a false two-way split; a bare unmarked full identifier with no tab in scope points at the `@`
  form; a bare position with no tab in scope says to give an explicit `session:tab` prefix.
- Every one of the seven messages above (the two `R9` endings and the five message fixes) is
  asserted through the real `steg` binary against a server of the test's own - not only a
  kernel- or dispatch-level unit test - so the proof is what a person actually sees, not only
  what the kernel or server constructs internally.
- The wire's error codes and exit statuses for every case above are unchanged from today - a
  test asserts the `ErrorCode`/exit status before and after for at least one of the seven, not
  only the message text.
- A negative control per message, seven in total, posted on the pull request: a scratch edit
  reverting that one message's own change makes its own CLI-level test fail with the old text;
  restored to the final commit, it passes.
- No image owed: nothing drawn changes.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
