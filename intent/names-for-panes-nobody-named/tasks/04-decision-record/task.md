---
kind: task
step: 4
delivers: []
depends: [03-real-randomness-in-the-server]
size: 2
---
# Task: decision record: the at-sign sigil, generated names and the steg:// scheme

## What to build

This is plan step 4: groundwork, no requirement number of its own. **This task's pull request
contains nothing but one new file** - `CLAUDE.md`'s own rule ("a decision record changes only
by a pull request that contains nothing else") means no code and no spec edit belongs here, only
a record of why the requirements the earlier tasks in this intent already deliver, and the
grammar tasks after this one are about to, were decided this way. `asdlc branch check` on this
task's own branch is what proves it. This task lands after label rules, generated names and real
randomness (the earlier three tasks) are already real on `main`, and strictly before the task
that builds the new parser - a decision record is never bundled with the behaviour it records.

New file, `docs/decisions/decision-12 - Pane-targets-an-at-sign-sigil-generated-names-and-a-
steg-uri-scheme.md`, in the exact Context/Decision/Consequences shape `decision-1` through
`decision-11` already use (read `decision-4` as the closest model: a decision the orchestrator
applied on Bruk's behalf, with the record of what was asked and decided).

Decided by the orchestrator standing in for Bruk, on 2026-12-20. Write two parts, attributed
differently and precisely - do not blur them:

1. **What Bruk himself chose**, cited from `intent/names-for-panes-nobody-named/intent.md`'s
   own quotes: that an unnamed pane gets a generated, human-readable name ("I think we also need
   to be able to generate some sort of human label for unnamed panes... think about how docker
   and docker compose work"); that a target is typed tmux-style, `session:tab.pane` ("I think
   generated names and tmux style makes sense"); and that the same target is also written and
   accepted as `steg://...` for links and logs - this last point by Bruk's explicit agreement to
   a split the orchestrator proposed to him directly ("tmux style is what a person types; a
   `steg://` form is the same target printed in links and logs"), which he answered "ok i agree
   with your suggestion. lets make that change." Word this so the typed/printed split reads as
   what he agreed to, not as his own original idea - the intent's own text is explicit that the
   split itself was the orchestrator's suggestion, not his.
2. **What is the orchestrator's own decision**, standing in for Bruk, not asked for in these
   words: the sigil is `@`, not `%` or any other candidate (the spec's own Design section gives
   the two reasons - it round-trips through `steg://` unescaped where `%` does not, and it was
   checked directly as a literal, unquoted shell argument in bash and zsh, with fish read from
   documentation only); the `/`-path form is retired outright, with no transition period, and
   the identifier-suffix kind is removed, not narrowed (the two already collide on an
   eight-digit, all-decimal id, and one user with no released scripts makes a clean break
   cheaper than two live grammars); steg's ids stay sequential and hexadecimal rather than
   random or UUIDs (short, ordered, already on the wire, in the environment variables and in
   every existing test - a person now addresses a pane by name or position far more than by raw
   id, which is the readability problem a UUID would have been bought to solve, solved instead
   by the generated name); and the label rules widen to ban a collision with any pane's current
   name, a leading `@`, the new separators, and an eight-or-more-hex-digit label.

Cite the spec's R1, R2, R3, R4, R6 and R8 by number. Do not cite this plan's own step numbers -
a decision record outlives any one plan's numbering.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `docs/decisions/decision-12 - Pane-targets-an-at-sign-sigil-generated-names-and-a-steg-uri-
  scheme.md` exists, in the Context/Decision/Consequences shape `decision-1` through
  `decision-11` already use.
- It cites R1, R2, R3, R4, R6 and R8 by number, and cites no plan step number.
- It quotes the intent's own words for what Bruk himself chose (generated names; typing
  tmux-style; agreeing to write and accept the same target as `steg://` for links and logs), and
  separately marks the sigil `@`, the outright removal of `/` and of the suffix form, keeping
  sequential hexadecimal ids, and the widened label rules as the orchestrator's own decision,
  made standing in for him on 2026-12-20 - the two parts are not blurred together.
- This task's pull request contains nothing but this one new file, proven by `asdlc branch
  check` on this task's own branch.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
