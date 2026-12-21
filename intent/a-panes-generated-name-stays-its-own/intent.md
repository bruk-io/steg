---
kind: intent
author: Bruk Habtu
parent: names-for-panes-nobody-named
---
# Intent: A pane's generated name stays its own for its whole life

## Problem

`names-for-panes-nobody-named`'s task 02 (pull request 195, kernel: mint a generated name for
every pane with no label) is in review. The review's verdict
(https://github.com/bruk-io/steg/pull/195#issuecomment-7899326447) proved that three of that
intent's requirements cannot all hold together as worded:

- R5: "A generated name is retired by a person's own label and restored when that label is
  cleared, and lives exactly as long as its pane" - its body says "Clearing the label makes the
  pane's name the generated one again, with no new word chosen."
- R6: "A pane is addressable by its name alone, with no session or tab part" - its body says this
  is "new kernel code, a tree-wide search," safe only because "R4's uniqueness is what makes this
  safe."
- R4: "Every pane with no person-given label has a generated name" - its body says a generated
  name "is unique, at the moment it is minted, among every pane's current name (its label if it
  has one, its generated name otherwise - R7's one namespace) on the whole server."
- R7: "A pane's label must not collide with any pane's current name, and the label's own
  character bans widen" - its body says "a new label is refused ... if it equals any pane's
  current name (generated or chosen) anywhere on the server."

R4 and R7 both scope uniqueness to every pane's *current* name - a pane's label if it has one,
its generated name otherwise (`Pane::name()`, doc-15 R128, added by pull request 195, not yet
merged). The review's finding, quoted directly: "A pane's reserved generated name is not
protected while shadowed, so clearing a label can leave two panes sharing one name... With pane
A's generated name shadowed by a label, `Tree::split_pane` minted pane B's name as the *exact
same pair* A's shadowed name holds - no retry at all, since A's current name is now its label,
not that pair. [...] `Tree::set_pane_label(B, Some(a's_shadowed_name))` **succeeded** - B can be
labelled with A's own reserved name outright. Clearing A's label afterwards gives it that name
back (R5, "no new word chosen") - at which point A and B both resolve to the identical current
name." The review confirmed this reachable today through ordinary `pane set --label`,
`pane split --label` and `pane unset --label` - not gated behind a later task - and read it "as a
gap in the task's and R128's own wording, faithfully carried into the code - not an execution
error against the task's text - so the fix belongs in a task/spec amendment... not necessarily a
silent code change."

What is wanted and the alternative rejected below were stated on 2026-12-20 by the orchestrator,
standing in for the owner, who may overturn them.

What I want: a pane's generated name is its own for the pane's whole life, whether or not a
label is covering it. So the pool that a new generated name and a new label are checked against
is every pane's label and every pane's generated name, shown or not, compared without regard to
case as today (`crates/kernel/src/label.rs::eq_ignoring_case`). A pane may be given its own
generated name as a label - harmless; the spec decides and says whether it is allowed, and what
clearing it then does.

What must not break: "the same name back" on clearing a label (R5); the kernel staying pure (no
clock, no real randomness, no I/O - `.claude/rules/kernel.md`); the label rules from task 01
(pull request 176, merged: `label::validate`'s widened bans, and `Tree::set_pane_label`'s
collision refusal, both already `built` per `asdlc requirement list --all`); and names already
merged in doc-15 (R128's shape - minted once, never reminted).

Out of scope: any change to how names look, the word lists, tabs and sessions.

Alternative considered and rejected: minting a fresh name on clearing a label when the old one
was taken, which breaks R5 and makes a pane's name change behind the user's back.

## Proposed outcome

- A generated name, once minted for a pane, is never usable by any other pane for as long as the
  first pane exists - whether or not a label currently shadows it.
- Minting a new pane's generated name retries against every pane's label and every pane's
  generated name on the server, not only each pane's single currently-shown name.
- Setting a label is refused if it equals any pane's label or any pane's generated name on the
  server, not only each pane's single currently-shown name - naming the pane that already holds
  it, the same way it is refused today (R7, pull request 176).
- Clearing a label still gives the pane back exactly the same generated name it had before (R5
  unchanged) - and, because the pool above now reserves it the whole time it was shadowed, no
  other pane can have taken it in the meantime.
- A pane given its own generated name as a label, and then unlabelled, ends up back at that same
  name with nothing having changed underneath it.
- `names-for-panes-nobody-named`'s own R4, R5, R6 and R7 are read against this: R5 and R6 need no
  change (this makes them true); R4 and R7's uniqueness wording is corrected.
- doc-15's new R128 (pull request 195, not yet merged) is written with the corrected rule before
  that pull request merges, not after.
- Pull request 195 continues to be built in place by its existing builder, not restarted as a
  fresh task.

## Affected users and systems

- Anyone addressing a pane by name (R6's bare-name lookup; `pane show`/`pane close`/etc. given a
  name instead of an id).
- The kernel: `crates/kernel/src/tree.rs` (`mint_and_assign_pane_name`, `set_pane_label`),
  `crates/kernel/src/name.rs` (`mint`, pull request 195, not yet merged), `crates/kernel/src/
  pane.rs` (`Pane::name`, `generated_name`).
- `docs/spec/doc-15 - Spec-domain.md`'s new R128, added by pull request 195, not yet merged.
- `names-for-panes-nobody-named/tasks/02-generated-names/task.md`, and pull request 195 itself,
  which continues to be built there.
- Later naming tasks that resolve names (R6's tree-wide search, R10's wire field, R11's client
  lookup) - each reads whatever pool this settles on.

## Constraints

- "The same name back" on clearing a label (R5) still holds exactly as it does today.
- The kernel stays pure: no clock, no real randomness, no file, socket or process I/O
  (`.claude/rules/kernel.md`).
- The label rules task 01 already built (pull request 176, merged: `label::validate`'s widened
  bans; `Tree::set_pane_label`'s collision refusal) keep working.
- Names already merged in doc-15 (R128's shape: minted once, never reminted for a pane's life)
  are not changed in what they guarantee, only in what pool they are checked against.
- No change to how names look, the word lists, tabs or sessions.

## Open questions
