---
kind: task
step: 9
delivers: [R9, a-command-line-a-person-can-read.R9]
size: 2
---
# Task: cli: target help text and printed candidates on an unresolved target

## What to build

This is plan step 9. Independent of every other task in this intent - it may land before, after
or interleaved with the grammar tasks; it is placed last in the plan's own ordering only because
it is the smallest and least urgent piece, not because it waits on anything.

`crates/steg/src/cli/tree.rs::add_param` gains one branch: when `param.value ==
ValueKind::Target`, append one fixed sentence to the `Arg`'s own `.help(...)` naming the forms a
target can take (a full identifier, `@`-marked and shortened, a name, a position, or
`steg://local/...`) - written once, in this one function, reaching every `ValueKind::Target`
parameter the same way `add_param` already reaches every parameter (roughly thirty call sites
across the generated command tree, none touched by hand). `setting.show`/`setting.set
--value`/`api.show`/`api.call`'s own target-shaped parameter is already `ValueKind::Text`, not
`Target` (confirmed in `shared.rs`), so it is untouched automatically.

`crates/steg/src/cli/connect.rs::run` - the error-printing arm (`Ok(Response::Error(err)) =>
...`) gains `err.candidates`, printed one per line after the message when non-empty
(`ApiError.candidates: Vec<String>` is already populated server-side by `map_kernel_error` for
`NoSuchTarget`/`AmbiguousTarget` - this is the CLI finally reading a field the wire has already
carried since before this intent).

This task also delivers `a-command-line-a-person-can-read.R9`. Two more places in
`crates/server/src/dispatch/lookup.rs` gain a message ending in one concrete, typeable next
step, built from the live tree - a session's label or generated pane name where one exists, its
position otherwise - written in the `session:tab.pane` grammar this intent's own tasks 05-07
add, using the generated names task 02 adds:

1. `missing_context` (today at `:70-74`): when `a-command-line-a-person-can-read`'s task
   `06-default-target-when-none-given` (R8) also finds no default, the message names one real
   example built from the live tree's own sessions - the same `ApiError.candidates` that task
   populates, printed by this task's own `err.candidates` line above, plus a concrete "try"
   sentence naming one of them.
2. `incomplete_target` (today at `:86-90`): when a given-but-incomplete target's own missing
   part has no default, the message names one real example the same way.

This reaches every tab-targeted and pane-targeted command run with a one- or two-segment target
missing a default session or tab (the same call sites `closing-an-idle-pane.R7`'s own
`incomplete_target` already reaches). **Precondition, stated here as task
`a-command-line-a-person-can-read/07-r9-pointer-to-naming-task-09` itself asks**: this paragraph
needs `a-command-line-a-person-can-read`'s task `06-default-target-when-none-given` (R8) on
`main` first, since it reads the candidates that task populates - `asdlc task list` shows that
task `ready`, not `done`, as of this amendment; build this paragraph only once it has merged, and
say so on the pull request if it has not yet.

## Amended 2026-12-21 - what the previous grammar task's three review rounds left for this one

Decided by that task's own plan (decision 2, 2026-12-21: "the wording of this and every other
refusal is left to R9, the discoverability task; the orchestrator will see that task also covers
the kernel's own error text, not only the CLI's added sentence") and restated in that plan's own
"Error messages" section ("R9 ... is explicitly a later, independent task" that may find "the
kernel's own text itself needs to improve, not only the CLI's added sentence"): **the kernel's
own error text is in scope for this task, not only the one sentence this task adds to `--help`.**
Five messages the three review rounds found confusing or untrue, each confirmed directly against
`crates/kernel/src/target.rs`/`error.rs` and `crates/server/src/dispatch/lookup.rs` as they
stand on `main` today, not assumed from the reviews' own prose:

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
3. **The position/identifier/name three-way boundary has no explanation.** This is not the two-
   way split the second review round's own prose suggested - confirmed directly in code
   (`crates/kernel/src/target.rs`'s `eligible_for_r6_fallback` and `label::looks_like_a_full_
   identifier`): a part that is all ASCII digits and under eight characters (`"1234567"`) is read
   only as a position; one of eight or more hexadecimal digits (`"00000009"`, `"0000000d"`) is
   read only as a full identifier; **anything else - seven or fewer characters that are not all
   digits, such as `"abcdef1"` - is neither, and is read as a name**, reaching the whole-server
   search above and (truthfully, if nothing has that name) failing there. A help sentence or
   error that stated this as a simple "7 is a position, 8 is an identifier" boundary would be
   false - this task's own added sentence and any kernel-text change must state the real,
   three-way rule (digit-shaped-and-short is a position; hex-shaped-and-long is an identifier;
   anything else is tried as a name) or not attempt to state the boundary at all, rather than
   state it wrongly.
4. **A bare, unmarked full identifier with no tab in scope.** `Error::IncompleteTarget`'s message
   ("{part:?} needs a {needs}, and none was given") names what is missing but never suggests the
   one concrete alternative that already exists for exactly this part: the same identifier,
   marked with `@`, resolves from anywhere with no tab or session needed at all. The previous
   task's own plan says this plainly, quoted here as the review round that found it (decision 7,
   2026-12-21) asked: *"Carried forward as a follow-up for the discoverability task (R9), whose
   own added help sentence should point a person at the `@` form instead of silently widening
   what an unmarked part does."* The message for this case must tell a person to retype the same
   identifier with a leading `@` - not merely that a tab or session was missing.
5. **A bare position with no tab in scope.** Unlike the identifier case above, a position has no
   scope-free form at all - R6's whole-server fallback never applies to a position (R2/C1; a
   position is excluded from `eligible_for_r6_fallback` the same way an identifier-shaped part
   is), so there is no `@`-equivalent shortcut to point a person at. `Error::IncompleteTarget`'s
   message here states what is missing but, same as the identifier case, never says what to
   type instead - and here the honest answer is different: give an explicit `session:tab`
   prefix (or run the command from a connection that already has one), since a position can only
   ever be resolved within a tab.

For each of the five, this task states what the message must tell a person - not the exact
wording - per the `cli-design` skill's own rule: *"An error says what was wrong and what to do,
on one line where it can, naming the argument at fault."* **The wire's error codes and the CLI's
own process exit statuses do not change for any of the five** - `cli-design`'s own "Exit status
is part of the interface" is why: `TargetNotFound`/`IncompleteTarget` keep mapping to the same `ErrorCode`s
(`NoSuchTarget`/`BadRequest`) they do today (`kernel_error.rs::map_kernel_error`, unedited by
this list), and a script or agent that already tells these cases apart by status keeps working
unchanged - only the human-readable text changes. Because codes and statuses are unchanged, this
confirms (does not merely assume) the existing "**No spec edit in this task**" paragraph below
still holds: `docs/spec/doc-2 - Spec-CLI.md` documents status codes and the candidate-printing
behaviour, neither of which moves.

**A sixth item, recorded as an alternative, not built by this task or any other yet:** widening
an *unmarked* full identifier to resolve scope-free across the whole server, the same way the
*marked* `@` form already does, would remove the need for item 4's "point at `@`" message
entirely - but it is a real change beyond what R2 and R3 (this intent's own spec) state today,
not merely a message fix, and needs its own requirement if the owner wants it built. Decision 7
of the previous task's plan named this same alternative and set it aside for the same reason;
this task does not build it, and item 4's message points a person at the `@` form that already
exists instead of silently widening what an unmarked part does.

**Whether size 2 still holds, with all of the above added:** no - not honestly. The task as
originally cut (the `--help` sentence in `add_param`, and `connect.rs::run` printing
`err.candidates`) is still, on its own, a clean size 2: one function each in `crates/steg/src/
cli/`, each with its own small test and negative control. What this amendment adds - the two
new `a-command-line-a-person-can-read.R9` message endings (each needs to pick a real example off
the live tree, in `crates/server/src/dispatch/lookup.rs`) and the five kernel/server message
changes above (touching `crates/kernel/src/error.rs`'s `Display` impl and/or `target.rs`'s
candidate-building, and `lookup.rs`'s `missing_context`/`incomplete_target`, each with its own
test) - is a second, independent piece of work, crossing two more crates, with no shared
mechanism to the CLI-only pair above. The owner's own standing rule applies: this reads as two
changes, not one. **Proposed, not performed here** (this pull request amends text only, and the
frontmatter's `size` stays `2` as the brief for this amendment directs): split this task in two
along that same seam - keep today's task 09 at the CLI-only pair plus the `a-command-line-a-
person-can-read.R9` live-tree endings (since task `a-command-line-a-person-can-read/
07-r9-pointer-to-naming-task-09` already points that cross-intent requirement's `delivers` at
this exact task, by name, and re-pointing it is its own cost), and cut a new, separate task for
the five kernel/server message-wording items above, which no numbered requirement actually
mandates (the reviews call them worth carrying into R9, not findings against any R-number) and
which can land before, after or independently of this one. If the owner instead prefers
everything in one task, this amendment's own size finding is what he is accepting by leaving
`size: 2` as it is.

**No spec edit in this task.** The one-line grammar sentence this task adds to `--help` text is
documented in `docs/spec/doc-2 - Spec-CLI.md` section 4's wholesale reword, which belongs to the
migration task (the plan's own Design section places it there since it shares that section) -
this task does not edit that document itself. If this task lands before the migration task, the
printed help text will briefly describe forms section 4 does not yet document; that gap is
expected and temporary, closed once the migration task lands, and is not a defect to fix here.
The candidate-printing behaviour needs no spec edit either: `docs/spec/doc-2 - Spec-CLI.md` line
141 ("A target that matches nothing, or more than one thing, fails with status 3 and lists the
candidates on stderr") already documents it - this task makes the CLI's behaviour match
existing spec text, it is not introducing new documented behaviour.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- Every generated `--help` for a command whose main positional, or a flag, is
  `ValueKind::Target` carries the one added sentence naming the forms a target can take; a test
  extends the existing help-text assertions to check it appears for a target parameter and does
  not appear for `setting.show`'s own target (which is `ValueKind::Text`).
- `connect.rs::run`'s error-printing path prints `err.candidates`, one per line after the
  message, when non-empty; a test drives a real `NoSuchTarget`/`AmbiguousTarget` reply through
  `run` and asserts the candidates print on stderr.
- `missing_context` and `incomplete_target` each end their message in one concrete, typeable
  next step, built from the live tree, in the `session:tab.pane` grammar, naming a session's
  label or generated pane name where one exists and its position otherwise; a test reaches each
  of the three call sites (`missing_context`'s own refusal, and `incomplete_target`'s two call
  sites in `resolve_tab_str`/`resolve_pane_str`) and asserts the ending text, not just that some
  message exists.
- `a-command-line-a-person-can-read.R9` is read (`asdlc requirement show
  a-command-line-a-person-can-read.R9`) before building, alongside this intent's own R9.
- Each of the five messages in "Amended 2026-12-21" above tells a person what was wrong and what
  to type instead (not necessarily in this exact wording, but checked against the rule it cites):
  a malformed sigil says the identifier itself could not be read, not only that nothing matched;
  the whole-server name search's own failure does not claim a candidate count untrue to what was
  actually searched; nothing states the position/identifier/name boundary as a false two-way
  split; a bare unmarked full identifier with no tab in scope points at the `@` form; a bare
  position with no tab in scope says to give an explicit `session:tab` prefix. A test reaches
  each of the five and asserts on its ending text, not merely that an error occurred.
- The wire's error codes and exit statuses for every case above are unchanged from today - a
  test asserts the `ErrorCode`/exit status before and after for at least one of the five, not
  only the message text.
- Negative control, posted on the pull request, for the help sentence: with `add_param`'s new
  branch disabled by a scratch edit, the help-text test fails; restored to the final commit, it
  passes.
- Negative control, posted on the pull request, for candidate printing: with the new
  `err.candidates` line removed by a scratch edit, the candidate-printing test fails; restored
  to the final commit, it passes.
- Negative control, posted on the pull request, for each of the `a-command-line-a-person-can-
  read.R9` message endings and each of the five kernel/server message changes: a scratch edit
  reverting the change makes that one item's own test fail with the old text; restored to the
  final commit, it passes.
- No image owed: nothing drawn changes.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
