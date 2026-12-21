---
id: decision-12
title: 'Pane targets: an at-sign sigil, generated names, and a steg:// URI scheme'
date: '2026-12-21T09:00:00Z'
status: accepted
---
## Context

On 2026-12-20 Bruk asked, in `intent/names-for-panes-nobody-named/intent.md`, for a shorter way
to address a pane than its full hexadecimal id, then withdrew the idea himself once he learned
the ids are hex, not decimal ("ok so ignore the shortform if its hex"). He asked for something
broader instead, pointing at Docker's own container naming: "I think we also need to be able to
generate some sort of human label for unnamed panes... think about how docker and docker compose
work." He also found the existing `session/tab/pane` target hard to read and asked about a
scheme form: "i find the / format hard to read.. can we use a scheme path? something with
steg://".

After reading the options he settled on generated names and a typed form - "I think generated
names and tmux style makes sense" - while still weighing tmux's style against `steg://` for how
a target is written. The orchestrator then proposed splitting the two: typed one way, printed
another ("tmux style is what a person types; a `steg://` form is the same target printed in
links and logs"). Bruk agreed directly: "ok i agree with your suggestion. lets make that
change."

Building this intent's spec (`intent/names-for-panes-nobody-named/spec.md`) found a contradiction
the intent itself had not noticed (R2, area of concern C1): ids are a shared counter printed at
least eight hex digits wide, so a fresh server's first ten things mint as `00000000` through
`00000009` - a string that is, at once, "still read as a full id" and "an unmarked all-digit part
is a position," which cannot both be true of the same string. Resolving that is what retires the
identifier-suffix kind (doc-15 R10's suffix clause) and the `/` path form (doc-2 section 4)
outright - neither of which Bruk was asked about in these words.

A later review of the task that mints generated names found a second gap: the uniqueness pool
this spec's own R4 and R7 each defined only covered a pane's single *currently-shown* name, so a
generated name could be minted onto, or labelled onto, a different pane the moment its own name
was shadowed by a label. A child intent, `intent/a-panes-generated-name-stays-its-own`, corrects
this: its spec's R1 and R2 replace this intent's R4 and R7.

## Decision

Decided by Bruk himself, cited from his own words above (`intent/names-for-panes-nobody-named/
intent.md`):

- Every pane with no person-given label gets a generated, human-readable name, the same shape of
  problem Docker's own container naming solves - spec.md's R4, now carried forward and corrected
  by `a-panes-generated-name-stays-its-own`'s R1 and R2 (Consequences, below); R5, "retired by a
  label and restored when it is cleared," is unaffected.
- A target's session, tab and pane parts are typed tmux-style, `session:tab.pane` - spec.md's R1.
- The same target is also written and accepted as `steg://...` for links and logs, typed one way
  and printed another - spec.md's R8. The typed/printed split itself was the orchestrator's
  suggestion, not Bruk's own idea: his own words left him undecided between tmux's style and
  `steg://` ("actually im between tmux and steg://") until the orchestrator proposed the split
  and he agreed to it, quoted above.

Decided by the orchestrator, standing in for Bruk, on 2026-12-20, not asked for in these words:

- The sigil marking a full identifier, typed with its leading zeros dropped, is `@`, not `%` or
  any other candidate the intent leaves standing - spec.md's R3. Two independent reasons, either
  enough alone (spec.md's Design): it round-trips through `steg://` unescaped, where `%` is the
  percent-encoding escape character and would not round-trip at all (R8); and it was checked
  directly as a literal, unquoted shell argument in bash and zsh on this machine, with fish read
  from its own documentation only, not a transcript (C8).
- The `/` path form (doc-2 section 4) is retired outright, with no transition period, and the
  identifier-suffix kind (doc-15 R10) is removed, not narrowed - spec.md's R1 and R2. The two
  already collide on an eight-digit, all-decimal id (R2, C1), and one user with no released
  scripts makes a clean break cheaper than carrying two live grammars.
- steg's ids stay sequential and hexadecimal rather than moving to random ids or UUIDs, which
  Bruk had asked about directly ("is there a reason we went with hex vs a uuid?"): they are
  short, ordered, already on the wire, in the environment variables and in every existing test,
  and a person now addresses a pane by name or position far more than by raw id - the
  readability problem a UUID would have been bought to solve is solved instead by the generated
  name (spec.md's own answer to the intent's Q2).
- A pane is addressable by its own name alone, with no session or tab part needed - spec.md's R6.
  This is the direct payoff of making a generated name unique across the whole server rather than
  only within its session or tab, which is itself the orchestrator's own answer to the intent's
  Q5, not something Bruk's own words asked for directly.
- The label rules widen - spec.md's R7, now itself corrected by `a-panes-generated-name-stays-
  its-own`'s R2 (Consequences, below) - to ban, beside the existing bans on `/` and on an all-digit
  label: a collision with any pane's current name; a leading `@`; the new `:`/`.` separators; and
  a label of eight or more characters of nothing but hexadecimal digits.

## Consequences

- What is already real on `main`, from the four tasks this intent has landed so far: task 01
  widened the label bans and added the pane-name collision refusal (R7); task 02 mints a
  generated, two-word name for every pane with no label (`a-panes-generated-name-stays-its-own`'s
  R1 and R2, and R5); task 03 delivers no requirement of its own (its own frontmatter says so) -
  it only wires a real randomness source into the running server, so task 02's names actually
  vary once the server is live; and task 08 put a pane's name on the wire and in the CLI's own
  output (R10).
- Decided by the orchestrator, standing in for the owner, on 2026-12-21: a field added to an
  already-shipped wire record is optional or defaulted, never required. Task 08's own `name`
  field (R10) merged as a required field; a review found that a newer client decoding an older
  server's record, which carries no `name` at all, would fail to decode it. `name` is being
  corrected to optional or defaulted by its own task, not by reopening task 08's already-merged
  pull request.
- What this decision describes is not all built yet: the `@` sigil (R3), the retired `/` form and
  suffix kind (R1, R2), bare-name addressing (R6), `steg://` (R8) and the CLI's own discoverability
  (R9) are still future tasks on this intent. A pane already has a generated name today; it is not
  yet a way to address one.
- `a-panes-generated-name-stays-its-own`'s R1 and R2 replace this intent's own R4 and R7: a pane's
  generated name is reserved against being minted onto, or labelled onto, any other pane for the
  pane's whole life, whether or not a label is currently shadowing it - not only while it is the
  pane's single currently-shown name, which is what R4 and R7 as first worded here let slip.
- This applies to panes only (the intent's own Q6, carried, not settled here): sessions and tabs
  get no generated name, and neither does a client target (spec.md's R11), for a later intent to
  take up if wanted.
- This decision revises decision-4's own answer to its point B3 (`docs/decisions/decision-4 -
  The-CLI-keeps-stegs-grammar-and-follows-Rex-where-undecided.md`): "a full identifier, then a
  label, then a position, then an identifier suffix of four or more characters, stopping at the
  first kind that matches" is no longer the order once this intent's grammar is built - the
  suffix kind is gone outright, a position is tried only under an eight-character length guard,
  and a marked identifier (`@`) resolves before either. **Corrected on 2026-12-21, by the
  orchestrator standing in for Bruk, in `intent/names-for-panes-nobody-named/tasks/
  05-new-parser-beside-the-old/plan.md`'s own decision 1:** this record, written before the
  grammar itself was built, said the marked identifier resolves before either kind, scope-free,
  full stop. What was decided and is built instead (`crates/kernel/src/target.rs`,
  `resolve_tab_path_new`/`resolve_pane_path_new`) is narrower: with no prefix given at all, a
  marked identifier is found anywhere on the server, ignoring the caller's own context; behind an
  explicit session or tab prefix, it resolves only inside what that prefix itself resolves to,
  never alongside it - a correct prefix that does not contain the thing named still fails, naming
  the part that failed, rather than falling through to the scope-free search anyway. decision-4
  is not edited by this record; its own text stands as what was asked and decided on 2026-11-15,
  superseded by this one for that one point.
- Fish's own job-expansion behaviour for a bare `%<digits>` word, and whether it would have broken
  a `%`-sigilled id, is read from documentation only, not a transcript (C8) - not a gap in the
  choice of `@` itself, since the `steg://` round-trip argument already settles it alone, but a
  corroborating leg left unchecked.
- Word-list sizing, the bans on a word, and the exact mint-retry rule (C4) are not decided here:
  the spec leaves them open, owner Bruk, for the plan to carry forward as a recommendation unless
  he overturns it.
