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

**Amended 2026-12-21 - this task also delivers `a-command-line-a-person-can-read.R9`, in part.**
That requirement's own spec text names three places; this task's `connect.rs::run` change above
is literally its second: *"`crates/steg/src/cli/connect.rs::run`'s error-printing arm ... prints
only `err.message` today, never `err.candidates`. This requirement is exactly the gap that
intent's own task `09-cli-discoverability` already closes."* The requirement's first place (the
live-tree "try" examples `missing_context`/`incomplete_target` end their own message with) is a
second, independent piece of work on the owner's own "two changes are two tasks" rule, and is
cut as its own task, `12-target-errors-that-say-what-to-type`, depending on this task's own
sibling `05-new-parser-beside-the-old` (not on this task - nothing here is a precondition for
that task's own work). This task's text and size are otherwise unchanged from how this task was
originally cut; the error-message and discoverability findings from `05-new-parser-beside-the-
old`'s own review rounds are that task's text to carry, not this one's.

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
- Negative control, posted on the pull request, for the help sentence: with `add_param`'s new
  branch disabled by a scratch edit, the help-text test fails; restored to the final commit, it
  passes.
- Negative control, posted on the pull request, for candidate printing: with the new
  `err.candidates` line removed by a scratch edit, the candidate-printing test fails; restored
  to the final commit, it passes.
- No image owed: nothing drawn changes.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
