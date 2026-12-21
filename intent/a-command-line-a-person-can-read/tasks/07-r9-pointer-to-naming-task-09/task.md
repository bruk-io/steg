---
kind: task
step: 7
delivers: [R9]
size: 1
---
# Task: R9: pointer to names-for-panes-nobody-named's task 09 (no code in this task)

## What to build

**Check this before starting, and stop and report to the orchestrator if it is not yet
true:** this task, like task `06-default-target-when-none-given`, lands after
`names-for-panes-nobody-named`'s task `02` (generated names) and tasks `05`, `06` and
`07` (the new `session:tab.pane` grammar) are themselves merged to `main` - the same
wait, for the same reason: an example target or candidate written in the `/` form, or
naming no generated name because none exist yet, would be wrong the moment it landed.

Read `a-command-line-a-person-can-read.R9` (`asdlc requirement show
a-command-line-a-person-can-read.R9 --root <worktree>`) before starting, the same as
every other task of this plan, even though this task builds no code of its own.

No code in this task. `a-command-line-a-person-can-read.R9` ("An unresolved target's
message ends with one concrete, typeable next step") is not built by any task of this
plan: `asdlc`'s own `--depends` is intent-local and this plan's `- intent: <child>`
hand-over is for a child intent, not a sibling, so there is no frontmatter mechanism to
record that a sibling intent's existing task delivers this requirement. Instead, R9 is
delivered by two tasks of `names-for-panes-nobody-named`, not one - **Amended
2026-12-21** below says why and names them - a precondition of this task, not performed
by this task or by this plan. Both amendments are out of scope for this job (a different
intent's tasks branch); the one originally asked for is still written out below, in full,
for the record, with the "Amended 2026-12-21" note saying where each piece actually
landed.

### Amended 2026-12-21 - the work this task points to is now two tasks, not one

`names-for-panes-nobody-named/09-cli-discoverability`'s own amendment (pull request 225,
merged to `main`) found that taking on every place `a-command-line-a-person-can-read.R9`
names would no longer fit that task's own size 2, and split it, on the owner's own "two
changes are two tasks" rule - the same pull request cut a second task, `names-for-panes-
nobody-named/12-target-errors-that-say-what-to-type` (step 9, depending on
`05-new-parser-beside-the-old`, size 3), and both are on `main` today:

- **`09-cli-discoverability`** keeps `connect.rs::run`'s `err.candidates` printing - the
  second of the three places this requirement's own spec text names ("`crates/steg/src/
  cli/connect.rs::run`'s error-printing arm ... prints only `err.message` today, never
  `err.candidates`. This requirement is exactly the gap that intent's own task
  `09-cli-discoverability` already closes"). Its `delivers` already carries
  `a-command-line-a-person-can-read.R9` alongside its own `R9`, confirmed:
  `asdlc requirement show a-command-line-a-person-can-read.R9` lists it.
- **`12-target-errors-that-say-what-to-type`** carries the first of the three places -
  `missing_context`'s and `incomplete_target`'s own live-tree "try" endings, the
  substantive "ends with one concrete, typeable next step" text this requirement is named
  for - plus five more kernel/CLI message fixes the previous parser task's reviews left,
  which this requirement's own spec text does not itself ask for but share this task's
  file list. Its `delivers` is `[a-command-line-a-person-can-read.R9]` alone.
- The third place (`R8`'s own by-hand candidate population on its new refusal) is neither
  task's to build - it is `a-command-line-a-person-can-read/06-default-target-when-none-
  given`'s own work, as it always was.

**This task's own precondition, restated**: it waits on `06-default-target-when-none-
given` (R8) being on `main`, not directly - that wait now belongs to
`12-target-errors-that-say-what-to-type`, which reads R8's own candidates for
`missing_context`'s live-tree ending. `09-cli-discoverability`'s own piece (candidate
printing) never depended on R8 at all - it reads whatever `ApiError.candidates` the wire
already carries, from any cause.

**This task's own merge now waits on both** `09-cli-discoverability`'s amendment and
`12-target-errors-that-say-what-to-type`'s own document being on `main` - both already
are, via pull request 225 - not on either's code being built yet, the same reading the
original "Done when" below already gave for one task, now for two.

The section below, "The exact amendment ... needs," records what was originally asked
for, before the split: its frontmatter instruction (widening `delivers`) is exactly what
`09-cli-discoverability` still carries. Its paragraph and "Done when" text (the
`missing_context`/`incomplete_target` live-tree endings) did **not** land on
`09-cli-discoverability` - they are built, in equivalent but not identical wording, as
`12-target-errors-that-say-what-to-type`'s own "What to build" and "Done when" instead.
Kept below for the record, not as today's instruction.

This task exists only so `asdlc document check` sees R9 delivered somewhere, the same
shape `a-terminal-to-use-every-day`'s task `13-cursor-fix-pr99` already uses for a
requirement built entirely outside that plan's own tasks.

Do not write a second copy of what `09-cli-discoverability`'s amendment, or
`12-target-errors-that-say-what-to-type`, already builds. Do not make either as part of
this task.

### The exact amendment `names-for-panes-nobody-named/tasks/09-cli-discoverability/task.md` needed, before the split above

Widen its frontmatter's `delivers:` line from:

```
delivers: [R9]
```

to:

```
delivers: [R9, a-command-line-a-person-can-read.R9]
```

Add this paragraph to its "What to build" section, after the existing paragraph on
`connect.rs::run`'s error-printing arm and before "**No spec edit in this task.**":

> This task also delivers `a-command-line-a-person-can-read.R9`. Two more places in
> `crates/server/src/dispatch/lookup.rs` gain a message ending in one concrete,
> typeable next step, built from the live tree - a session's label or generated pane
> name where one exists, its position otherwise - written in the `session:tab.pane`
> grammar this intent's own tasks 05-07 add, using the generated names task 02 adds:
>
> 1. `missing_context` (around `:70-74`): when `a-command-line-a-person-can-read`'s
>    task `06-default-target-when-none-given` (R8) also finds no default, the message
>    names one real example built from the live tree's own sessions - the same
>    `ApiError.candidates` that task populates, printed by this task's own
>    `err.candidates` line above, plus a concrete "try" sentence naming one of them.
> 2. `incomplete_target` (around `:86-90`): when a given-but-incomplete target's own
>    missing part has no default, the message names one real example the same way.
>
> This reaches every tab-targeted and pane-targeted command run with a one- or
> two-segment target missing a default session or tab (the same call sites
> `closing-an-idle-pane.R7`'s own `incomplete_target` already reaches).

Add these lines to its "Done when" section, after the existing candidate-printing
lines:

> - `missing_context` and `incomplete_target` each end their message in one concrete,
>   typeable next step, built from the live tree, in the `session:tab.pane` grammar,
>   naming a session's label or generated pane name where one exists and its position
>   otherwise; a test reaches each of the three call sites (`missing_context`'s own
>   refusal, and `incomplete_target`'s two call sites in `resolve_tab_str`/
>   `resolve_pane_str`) and asserts the ending text, not just that some message exists.
> - `a-command-line-a-person-can-read.R9` is read
>   (`asdlc requirement show a-command-line-a-person-can-read.R9`) before building,
>   alongside this intent's own R9.

This amendment itself depends on `a-command-line-a-person-can-read`'s own task
`06-default-target-when-none-given` being on `main` (it populates the candidates
`missing_context`'s new ending text reads) in addition to the grammar and
generated-name tasks already named above - state this as a precondition in the
amendment's own pull request. **This precondition did not end up on this amendment**
(see "Amended 2026-12-21" above): the paragraph it names moved to a new task,
`12-target-errors-that-say-what-to-type`, and the precondition sits there now, stated in
that task's own text.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or
  comment.
- Follow in full every skill you load for this task, use `asdlc` for this task's own
  branch and documents, never typing frontmatter by hand.

## Done when

- This task's own pull request is not merged until **both** `names-for-panes-nobody-
  named`'s task `09-cli-discoverability` has itself been amended (as written out above,
  before the split) **and** its sibling task `12-target-errors-that-say-what-to-type`
  (Amended 2026-12-21, above) exist on `main` - true today, via pull request 225:
  `asdlc requirement show a-command-line-a-person-can-read.R9` marks R9 `built` the
  moment this task's own document merges, with no check of whether the code either task
  points to exists yet - merging this task only once both are already on `main` is what
  keeps that state honest, the same way `a-terminal-to-use-every-day`'s task
  `13-cursor-fix-pr99` names pull request 99, not this task's own merge, as what actually
  builds its requirement.
- `a-command-line-a-person-can-read.R9` is recorded as delivered by
  `names-for-panes-nobody-named`'s tasks `09-cli-discoverability` **and**
  `12-target-errors-that-say-what-to-type` together, once both are on `main` - not
  rebuilt by this task.
- This task's own body states, plainly, that no code of this requirement is built here.
- No image is owed by this task: nothing drawn in the app changes.
- `just check` (document-only; no code in this task) and `asdlc document check` pass on
  this task's own branch, posted as evidence on the pull request.
- `asdlc branch check` passes on this task's own branch.
- The pull request's push is verified on GitHub (`gh pr view <n> -R bruk-io/steg --json
  headRefOid,changedFiles`) before reporting this task done.
