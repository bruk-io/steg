---
kind: spec
---
# Spec: A pane's generated name stays its own for its whole life

## Requirements

### R1: Minting a generated name retries against every pane's reserved name, whether or not it is currently showing
- replaces: names-for-panes-nobody-named.R4

`names-for-panes-nobody-named.R4` says a generated name "is unique, at the moment it is minted,
among every pane's current name (its label if it has one, its generated name otherwise - R7's
one namespace) on the whole server." "Current name" is `Pane::name()` - the label if one is set,
the generated name only when none is - so while a pane's generated name is shadowed by its own
label, that name is absent from the pool R4 itself defines, and a fresh mint can land on it with
no retry at all. Confirmed directly against pull request 195's own diff (open, not yet merged):
`Tree::mint_and_assign_pane_name` builds its retry pool as
`self.all_panes().map(Pane::name).collect::<Vec<&str>>()`, and the review this intent was
captured from reproduced the failure this causes (a scratch test: with pane A's name shadowed by
a label, `Tree::split_pane` minted pane B the exact same pair).

Everything else about R4 stands: a generated name is still two lowercase words, from curated
lists, joined by a hyphen; still minted once, when a pane is created, and never reminted for its
life; the mint still retries with a fresh pair until one is free. Only the pool changes: the
mint's retry now checks a candidate against every pane's label, if it has one, **and** every
pane's generated name, **always** - not only whichever one `Pane::name()` currently shows for
it - compared without regard to case, exactly as today
(`crates/kernel/src/label.rs::eq_ignoring_case`).

This also fixes `mint`'s own numeric-suffix fallback, with no separate change inside `mint`
needed. Confirmed directly against pull request 195's own diff:
`mint(existing: &[&str], random: &dyn RandomIndex) -> String` tries a fresh pair up to 20 times
against `existing` via `is_free`, then, once the 20th still collides, falls back to a loop
appending `-2`, `-3`, and so on to that
last candidate, checking each suffixed string against that same `existing` slice with the same
`is_free` call - one pool, read by both the retry and the fallback, inside `mint` itself. Once
`mint_and_assign_pane_name` (R1, above) builds `existing` from the reserved pool instead of from
`Pane::name()`, the fallback checks the reserved pool too, automatically, since it is the same
`existing` value the retry already received.

### R2: A label collides with every pane's reserved name, whether or not it is currently showing; the character-ban widening is unchanged
- replaces: names-for-panes-nobody-named.R7

`names-for-panes-nobody-named.R7` refuses a new label "if it equals any pane's current name
(generated or chosen) anywhere on the server" - the same `Pane::name()` pool R4 used, and the
same gap: a label can be set to another pane's generated name the moment that name is shadowed
by its own label. Confirmed directly against pull request 195's own diff: `Tree::set_pane_label`'s
collision check reads `other.id() != pane && label::eq_ignoring_case(other.name(), text)` -
`other.name()`, not every reserved name `other` holds.

The fix is the same pool as R1's: a new label is refused, naming the pane that already holds the
text, if it equals any *other* pane's label or any *other* pane's generated name anywhere on the
server - not only whichever one is currently showing.

R7's own character-ban widening carries over unchanged, quoted exactly as it stands today:
"`label::validate`'s bans widen from 'contains `/`, or is made only of digits' to also: contains
`:` or `.` (R1's own separators), begins with `@` (R3's sigil), or is eight or more characters of
nothing but hexadecimal digits (so a label can never itself be misread as a full identifier, the
same hazard R2 guards an unmarked part against) ... every ban that exists today (`/`, all-digit)
still applies." None of this is touched by this requirement; it was never part of the gap R1 and
this requirement close.

A pane may still be given its own generated name as a label, and relabelling a pane to a
different casing of its own current label still succeeds (both pull request 176's own, already-
built behaviour, which this requirement keeps): the pool above is every *other* pane's reserved
names, excluding the pane whose label is being set, exactly as the collision check excludes it
today. Clearing that label afterwards gives the pane back the exact same generated name it
already had (R5, unaffected by this requirement) - nothing about the pane's own name ever
changed underneath it, so there is nothing for "the same name back" to break.

## Design

### One pool, read by both the mint and the label check

A new private method on `Tree`, beside the existing `all_panes` (same file,
`crates/kernel/src/tree.rs`): a method yielding every pane's label, where it has one, chained
with every pane's generated name, where it is non-empty, across the whole tree, except one pane
given by id - sketched as
`fn reserved_names(&self, excluding: PaneId) -> impl Iterator<Item = &str> + '_`, left for the
plan to settle exactly (a closure over `excluding` needs its lifetime tied to `&self`, which
`all_panes`, capturing nothing, does not need to show). This is the pool
both R1 and R2 need - every name a pane currently reserves, shown or not - read from one
function so the mint and the label check cannot drift apart again the way `Pane::name()` let
them: `mint_and_assign_pane_name` (R1) and `set_pane_label` (R2) each call it in place of their
current `self.all_panes().map(Pane::name)` / `other.name()` reads (pull request 195's own diff,
cited under R1 and R2 above).

- For `mint_and_assign_pane_name`, `excluding` is the new pane's own id. Harmless either way, as
  the existing code's own comment already says: the new pane's generated name is still the empty
  string at this point and it has no label yet, so its own entry contributes nothing to the pool
  regardless of whether it is excluded.
- For `set_pane_label`, `excluding` is the pane whose label is being set - the same pane the
  collision check already excludes today (`other.id() != pane`). This is what keeps relabelling
  a pane to a different casing of its own label, and giving a pane its own generated name as a
  label, both succeeding (R2's own paragraph on this).

`crates/kernel/src/pane.rs` gains one new accessor for `Pane`'s existing `generated_name` field:
`pub(crate) fn generated_name(&self) -> &str`, returning that field directly - used only by
`reserved_names`. The field itself and its existing sibling accessor, `Pane::name()`, are pull
request 195's own addition (open, not yet merged), not pull request 176's; the new accessor
above is this spec's own, built beside them in that same pull request. `Pane::name()` is
unchanged by this spec and keeps its existing and future callers: `names-for-panes-nobody-named`'s
own R6 (bare-name addressing) and R10 (the wire's `name` field) both want the single name
currently showing for a pane, which is exactly what `Pane::name()` still gives; neither
requirement is touched here.

The comparison stays `label::eq_ignoring_case` (`crates/kernel/src/label.rs::eq_ignoring_case`,
built by pull request 176) at both call sites, unchanged - the same fold already used today, now
applied against the wider pool instead of against `Pane::name()`'s single string.

### Reserved, not addressable

Being in the pool this spec defines (R1, R2) only reserves a name against being minted or
labelled onto any other pane; it does not make a shadowed generated name resolve as a target.
While pane A's generated name is shadowed by its own label, a target naming that generated name
still does not find A - `names-for-panes-nobody-named.R6`'s own tree-wide name search looks up
"a pane name," which is `Pane::name()`, the single name currently showing for each pane; neither
is changed by this spec, and R6 is not asked to read the wider pool either. R6's own text is
silent on this exact case (next paragraph, and C1) - this is the default this spec leaves in
place, not a settled answer.

### What proves R1 and R2

- **Mint, both directions.** Positive: with pane A's generated name shadowed by its own label,
  minting a new pane B retries past A's shadowed name and lands on something else - the
  review's own first scratch case, turned into a named test. Negative control: narrow
  `reserved_names` back to reading only `Pane::name()` (the pre-fix behaviour) and show the same
  test then fails, landing B on A's exact shadowed name with no retry - reproducing the review's
  own finding as the control that proves this requirement, not merely a test that happens to
  pass.
- **Label, both directions.** Positive: with A's generated name shadowed,
  `set_pane_label(B, Some(a's shadowed name))` is refused, naming A - the review's own second
  scratch case. Negative control: the same narrowing, showing the call then succeeds.
- **The clear-label case, end to end.** Shadow A's generated name with a label; mint or label B
  with text that would have collided had A's name been visible; clear A's label; assert A's and
  B's names are distinct. This is the case the whole intent is about - "the same name back" (R5,
  unaffected) landing on a name nothing else has taken in the meantime.
- **The self-label case.** A is given its own generated name as a label - succeeds (a generated
  name is always `word-word`; the hyphen alone already defeats every one of `label::validate`'s
  six bans, so this is a legal label, not a special case carved out of them). A's label is then
  cleared - A's name is the identical string it was before, unchanged.
- **The fallback, forced.** Give A a generated name that is a plain, unsuffixed pair, then shadow
  it with a label. Force every one of pane B's 20 fresh-pair picks (`FixedRandom`, as task 02's
  own tests already do) to land on that exact same pair. Positive (the corrected pool): every one
  of the 20 picks collides with `<pair>`, which is still in the reserved pool even though it is
  shadowed, so the retry loop exhausts and `mint` falls back to a suffix, landing B on `<pair>-2`
  - the bare pair itself, still in the pool, is correctly never handed out. Negative control (the
  same narrowing as above, `reserved_names` reading only `Pane::name()`): B's very first pick
  already collides with nothing, since `Pane::name()` no longer reports `<pair>` for A once it is
  shadowed, so B mints `<pair>` on the first try, with no retry and no fallback ever reached -
  identical to A's own reserved (and shadowed) name, the same failure bullet one's own negative
  control shows, reached by a different path.

The review's own second Important finding - that the retry-on-collision negative control did
not isolate the retry from the numeric-suffix fallback - is a defect in task 02's existing test,
not in R4's or R7's wording; it is not fixed by this spec's pool correction and is not carried
here. It is the task amendment's (step 3) to require a control that isolates the retry alone.

### What this means for pull request 176's already-built code

Task 01's own collision check (`Tree::set_pane_label`, delivering
`names-for-panes-nobody-named.R7`, merged as pull request 176) is not wrong: at the time it was
built, `Pane::name()` and
`generated_name` did not exist yet (task 02's own addition), so it could only ever check against
`Pane::label()` - which is exactly what R7 as built does, and exactly what it was supposed to
do given what existed then. R2 does not ask for that code to be reopened or corrected; it is
narrower than R2's own rule, not broken by it. R2 is delivered by task 02's amended work
(pull request 195, already open, already rewriting this exact check to read `Pane::name()`
instead of `Pane::label()`): this spec asks that amendment to call `reserved_names` instead of
`Pane::name()`, landing R1 and R2 together in the one pull request that was already going to
touch this line. No task 01 work reopens, and no separate task is cut for R2.

### doc-15's own R128

`docs/spec/doc-15 - Spec-domain.md`'s R128 (pull request 195's own addition, not yet on `main`)
reads "unique, at the moment it is minted, among every pane's current name - its label if it has
one, its generated name otherwise." There is nothing on `main` yet for this spec's own
`- replaces:` mechanism to end - R128 does not exist as an accepted requirement until pull
request 195 merges. Its words are corrected to match R1 in that same pull request, before it
merges, as part of the amendment this spec's own child task amendment makes; this spec does not
itself edit `doc-15`.

### Order

R1 and R2 land together, in pull request 195, since they share the one `reserved_names` pool and
the same two call sites that pull request already touches. Nothing here changes
`label::validate`'s bans, the word lists, `Tree::new_session`/`new_tab`/`split_pane`'s three mint
call sites, or anything about sessions or tabs.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| "The same name back" on clearing a label (R5) still holds exactly as it does today. | R2's own paragraph: clearing a label never touches `generated_name`, regardless of what pool a collision check compares against; R5 itself is not replaced. |
| The kernel stays pure: no clock, no real randomness, no file, socket or process I/O (`.claude/rules/kernel.md`). | Design: `reserved_names` only iterates data already held in the tree's own fields (`Pane::label`, `Pane::generated_name`); no new trait, callback or dependency is introduced. |
| The label rules task 01 already built (pull request 176, merged: `label::validate`'s widened bans; `Tree::set_pane_label`'s collision refusal) keep working. | Design, "What this means for pull request 176's already-built code": `label::validate`'s bans and `eq_ignoring_case` are unchanged; the collision check's own narrower, already-built behaviour is not reopened, only widened in place by task 02's amendment. |
| Names already merged in doc-15 (R128's shape: minted once, never reminted for a pane's life) are not changed in what they guarantee, only in what pool they are checked against. | R1: "minted once ... never reminted for its life" is restated unchanged; only the retry pool is corrected. Design, "doc-15's own R128": its prose is corrected to match before pull request 195 merges. |
| No change to how names look, the word lists, tabs or sessions. | Design, "Order": R1 and R2 touch only `Tree::reserved_names`, `Pane::generated_name`, and the two existing call sites; no word list, no session or tab code, is touched. |

## Open questions from intent

## Areas of concern

### C1: A target naming a pane's own shadowed generated name does not resolve to that pane
- owner: Bruk

`names-for-panes-nobody-named.R6` says: "A single unmarked target part that is not all-digit and
does not match a full identifier is looked up as a pane name across every session and tab on the
server (R4's uniqueness is what makes this safe), not only within a context-supplied tab the way
a label lookup is scoped today." It does not say, either way, what happens when the text typed
is a pane's own generated name while that pane's label is currently shadowing it - R6 is silent
on this exact case, not merely unclear about it.

This spec leaves R6 itself untouched, and leaves `Pane::name()` - the single, currently-showing
name - as what R6's own search resolves against (Design, "Reserved, not addressable"). The
default that follows: a shadowed generated name is reserved (R1, R2) against being minted or
labelled onto any other pane, but it is not addressable while shadowed - typing it finds
nothing, not the pane whose label currently covers it, even though that pane is the only one
ever allowed to hold it again once the label clears.

The alternative - widening R6's own search to also consult the wider reserved pool, so a
shadowed generated name still finds its own pane - was not asked for by the intent and is not
built here; it would be a real widening of R6's own kind-2 lookup, not a consequence of R1 or
R2 alone, and R6 is not a requirement this spec replaces. Bruk's to decide whether the
left-in-place default is right, or whether a later requirement should widen R6 to match.
