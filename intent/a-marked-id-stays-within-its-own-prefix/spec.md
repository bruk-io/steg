---
kind: spec
---
# Spec: A marked identifier behind an explicit prefix resolves inside it, not anywhere

## Requirements

### R1: A marked identifier is found anywhere on the server only when no prefix precedes it; behind an explicit session or tab prefix, it is found only within what that prefix itself resolves to
- replaces: names-for-panes-nobody-named.R3

**Built.** This requirement is already true of the code on `main` (pull request 213); see its own
proof paragraph below. It does not cover a pane target whose session part is given but whose tab
part is left out entirely - that one case, for every kind of pane part, not only the marked one,
is R2, below.

A part beginning with `@` is still parsed as hexadecimal, any width, by its raw numeric value
(`steg_sdk`'s own `FromStr` for each id type, which already accepts any width and any case on
the way in) - typed without its leading zeros, upper or lower case, exactly as
`names-for-panes-nobody-named.R3` already said. It is never `Ambiguous` (two things cannot share
a raw id) and a malformed hex string after `@` is `NotFound`, never `InvalidTargetPath`.

What changes from `R3`'s own words: a sigil with **no prefix at all** is still found anywhere on
the server, ignoring the caller's own context entirely - `R3`'s "anywhere on the server" holds
exactly as written for this one case. Behind an **explicit** prefix (a session, a tab, or
both), the sigil is searched only within what that prefix itself resolves to, never alongside
it: a session or tab part that does not itself resolve fails there, naming the part that failed,
before the sigil is ever tried; a session or tab part that does resolve scopes the sigil to that
session's own tabs, or that tab's own panes, and the sigil never falls through to a server-wide
search when it is not found within that scope. A target may mix a plain label or position with a
sigil-marked part at a different level, or the reverse; only whether a prefix was given at all
changes a sigil's own scope.

Already built (`crates/kernel/src/target.rs`'s `Tree::resolve_tab_path_new`,
`Tree::resolve_pane_path_new`, `tab_by_id`, `pane_by_id`, `resolve_tab_within`), by the grammar
task's own decision 1 (2026-12-21, pull request 213) - this requirement documents it, not
rebuilds it. Proven by tests already in `crates/kernel/src/target.rs`, run and passing: no
prefix, scope-free, ignoring context -
`a_sigil_marked_pane_with_no_prefix_is_found_anywhere_on_the_server_ignoring_context`,
`a_sigil_marked_tab_with_no_prefix_is_found_anywhere_on_the_server_ignoring_context`,
`a_sigil_marked_session_is_found_by_raw_id`, `a_sigil_marked_client_is_found_by_raw_id`; the
same with no context at all - `a_sigil_marked_pane_with_no_prefix_resolves_with_no_context_at_all`,
`a_sigil_marked_tab_with_no_prefix_resolves_with_no_context_at_all`; a full session-and-tab
prefix, the pane really inside it -
`a_sigil_marked_pane_behind_a_correct_explicit_session_and_tab_succeeds`; the same prefix, the
pane really in a different tab of it -
`a_sigil_marked_pane_behind_a_correct_session_but_a_different_tab_is_not_found`; a session
prefix, a tab sigil, the tab really in a different session -
`a_sigil_marked_tab_behind_a_correct_session_but_a_different_session_is_not_found`; the prefix
itself failing before the sigil is tried -
`a_sigil_marked_tab_behind_a_session_that_does_not_exist_fails_there`,
`a_sigil_marked_pane_behind_a_session_that_does_not_exist_fails_there`; a malformed hex string -
`a_malformed_sigil_is_not_found_never_invalid_target_path`.

### R2: Every kind of pane part behind a session-only prefix resolves within the named session itself; none of them ever depends on the caller's own context

**Not yet built.** One rule covers a pane target that names a session but leaves the tab part out
entirely (`work:@1a2b`, `work:quirky-hopper`, `work:0000000c`, `work:1`, and the same for an
empty leading tab separator, which normalises to the same "no tab part" reading as every other
empty leading separator): the caller's own context is never consulted - the named session, once
it resolves, is the whole of the scope, not a tab the connection happens to be sitting in. The
search never reaches into a different session (R1 still holds: scoped to what the prefix itself
resolved to) and it is never narrower than the whole named session either. A session part that
does not itself resolve fails there, naming the part that failed, before any of the below is even
tried.

Within that one rule, what "the named session is the scope" means differs by the pane part's own
kind - the same four kinds `names-for-panes-nobody-named.R2` and this spec's R3 already use, read
in the same order those already fix, so the split is a true partition and not merely four
descriptions that happen to overlap. A part of eight or more characters is never a position
(`names-for-panes-nobody-named.R2`'s own length guard, unchanged): identifier-shaped is tested
*before* all-ASCII-digit, so an eight-digit all-decimal string such as `"00000009"` - itself
all-ASCII-digit *and* identifier-shaped at once, the exact contradiction R2 exists to resolve -
falls to the identifier-shaped clause below, never the position one.

- **A marked identifier** (`@`-prefixed) is searched for by its raw id across every tab of the
  named session. `Found` on exactly one match; `NotFound`, naming the part, with no candidates,
  if the pane is in none of the session's tabs; never `Ambiguous` (R1's own rule: two things
  cannot share a raw id).
- **An unmarked part shaped like a full identifier** (eight or more hexadecimal digits,
  `crate::label::looks_like_a_full_identifier` - checked first, before the position check below)
  is looked up as an identifier - an exact string match - among the panes of every tab of the
  named session, and never attempted as a name: the same exclusion this spec's own R3 gives R6's
  bare search, applied here too, so the two cannot drift apart in spirit. `Found` on exactly one
  match (ids are unique server-wide, so this is never `Ambiguous` either); `NotFound`, naming the
  part, with no candidates, otherwise.
- **A position** - everything left that is all-ASCII-digit *and* under eight characters, the
  same guard `names-for-panes-nobody-named.R2` already fixes - cannot be resolved at all without
  pinning down exactly one tab to count positions within, and a session-only prefix never
  supplies one (decision 6's own spirit, kept: a position needs its tab, and "the caller's
  context is never consulted" above means a position does not borrow one from context either).
  The target fails `Error::IncompleteTarget`, naming `"tab"`, unconditionally - never trying to
  resolve a position at all under a session-only prefix, regardless of what the connection's own
  context tab happens to be.
- **A name** (a label, or - for a pane - a pane's generated name, R2's own kind 2) is everything
  else: not marked, not identifier-shaped, not a position by the rule above. It is looked up
  among the panes of every tab of the named session, ignoring case. `Found` on exactly one match;
  `NotFound`, naming the part, with no candidates, if nothing in the session has that name;
  `Ambiguous`, listing what matched, if more than one does - which R4's and R7's own uniqueness
  guarantee (server-wide, so session-wide too) should make unreachable in practice, answered
  correctly rather than guessed if it is ever actually broken, the same stance
  `resolve_pane_by_name_anywhere` already takes.

**What changes, read directly against `crates/kernel/src/target.rs::Tree::resolve_pane_path_new`
and tried on a server built for this spec, with a session `work` holding two tabs (its own first
tab holding one pane; its second tab holding the pane every row below tracks, called `target`,
with its own generated name) and a sibling session `other` holding one tab and one pane of its
own:**

| Pane part (`work:<part>`) | Context: own tab, holds `target` | Context: own tab, a different one | Context: another session's own tab | Context: none at all | This requirement |
|---|---|---|---|---|---|
| Marked (`@<target's id>`) | Found | `TargetNotFound`, scoped to the wrong tab's own (empty) candidates | `TabNotFound`, naming the *context's* tab id | `IncompleteTarget`, naming `"tab"` | Found, in every one of the four context shapes - context never consulted |
| Name (`target`'s own generated name) | Found | `TargetNotFound`, against the wrong tab's one real candidate | `TabNotFound`, naming the *context's* tab id | `IncompleteTarget`, naming `"tab"` | Found, in every one of the four context shapes |
| Identifier-shaped (`target`'s own full id, unmarked) | Found | `TargetNotFound`, against the wrong tab's one real candidate | `TabNotFound`, naming the *context's* tab id | `IncompleteTarget`, naming `"tab"` | Found, in every one of the four context shapes |
| Position (`1`) | Found (`target`, position 1 of the context's own tab) | Found - a *different* pane, position 1 of the context's own (wrong) tab | `TabNotFound`, naming the *context's* tab id | `IncompleteTarget`, naming `"tab"` | `IncompleteTarget`, naming `"tab"`, in every one of the four context shapes |

Every cell above was tried directly, not assumed. Only one of the sixteen already matches this
requirement as built: position, with no context at all, already refuses as `IncompleteTarget`
naming `"tab"` - a coincidence of today's own "nothing to default from" path, not evidence this
requirement is otherwise built. The other fifteen all change. The two position rows are their
own warning, read side by side: the identical text `work:1` answers two genuinely different
panes today, purely depending on an invisible context variable the caller never typed - this
requirement does not try to pick the "right" one between them; it refuses the target outright,
the only answer that does not depend on an accident of context.

All of this makes the marked, name and identifier-shaped kinds exactly as context-independent as
R1 already made a sigil behind a *full* session-and-tab prefix, or a tab sigil behind a session
prefix (R1's own `a_sigil_marked_tab_behind_a_correct_session_but_a_different_session_is_not_
found` - a tab sigil already searches every tab of a named session, since nothing nests between a
session and its tabs; this requirement brings the pane level, which does nest one level deeper,
into line with it). The reasoning is decision 1's own (quoted in the intent) and its converse: a
context silently filling in a part the caller chose to skip, when they went to the trouble of
naming the session, is the same kind of surprise a silently-ignored explicit prefix already is.

Checked for the one way this could be the wrong rule rather than merely a new one: R4's own
uniqueness guarantee holds server-wide, so it holds within any one session too - a name or an id
found among a session's own tabs cannot be a different pane from the one a search of the whole
server (R6's own bare-name fallback, or R1's own scope-free sigil) would have found, so widening
the name and identifier-shaped searches from "one tab" to "every tab of the session" cannot ever
make `work:<part>` and the bare `<part>` *disagree* about which pane a shared name or id means -
only about whether the narrower, session-scoped search succeeds at all, which R6's own words
already sanction for an explicit prefix (`work:2.quirky-hopper` already fails when the bare name
would succeed). The one place two different strings could collide - a tab's own label and a
pane's own name sharing the same text, since the two are different namespaces with no uniqueness
guarantee against each other - is not new here either: `work:logs`, on a pane command, already
reads `logs` as the pane part, not the tab's, confirmed directly in Q1's own answer below: it
would already have searched for a pane named `logs` within whatever single tab context supplied,
coincidence with a tab's own label and all. Widening the scope this requirement asks for changes
*which tabs* that search covers, never *what* `work:logs` means. No disagreement, and nothing
found that the orchestrator has not already weighed.

**Design, and the task this needs:** one branch, not four. Where
`Tree::resolve_pane_path_new` currently resolves a `tab` from `default_session`/`default_tab`
before even looking at the pane part's own shape, the case "a session part was given and the tab
part was not" stops consulting `default_tab` at all and instead reads the pane part's own shape
first, checked in the same order the bullets above fix (identifier-shaped before the
all-ASCII-digit position check, so the two guards cannot overlap): a sigil searches
`session.tabs().iter().flat_map(Tab::panes)` by raw id (`pane_by_id`, already built, taking a
wider collection); an identifier-shaped part searches the same flattened collection by exact id
string, never by name; a position (all-ASCII-digit and under eight characters, checked only once
the identifier-shaped test has already failed) never searches anything and goes straight to
`Error::IncompleteTarget { needs: "tab", .. }`; everything else searches the same flattened
collection by `Pane::name`, ignoring case (a new sibling to `resolve_pane_by_name_anywhere`,
scoped to one session instead of the whole tree). `default_tab` keeps every other
role it has today (an explicit or defaulted tab part; the ordinary tab-scoped match; the
no-prefix-at-all case R3 and R4 already cover) - only this one case, where a session is named and
the tab is not, stops reading it. A plan sizes the exact shape; this is one branch rewritten, not
several new ones.

No existing test pins any of the sixteen cells above, for any of the four kinds - confirmed by
reading every test in `crates/kernel/src/target.rs`'s own module that touches a session-only
scope. The closest in name, `both_identifier_shapes_need_a_tab_with_a_session_but_no_tab_in_
context`, is not this case at all: it calls `resolve_pane_path_new` with a *bare* part string
(no `:` in it anywhere) and a *default* session parameter standing in for context, which is the
"nothing before the name at all" shape R3 and R4 already cover, not an explicit `work:` prefix in
the string itself. No test anywhere gives an explicit session prefix and leaves the tab part out,
for any kind of pane part. The task this requirement needs cuts tests for all four kinds, across
the context shapes the table above already worked out, built fresh.

### R3: An unmarked part shaped like a full identifier is never searched for as a pane's name; when nothing is left to try because no tab is in scope, the refusal names what is missing

**Built.** See its own proof paragraph below. This requirement is about `names-for-panes-nobody-
named.R6`'s own bare, no-prefix-at-all search; R2's own identifier-shaped clause applies the same
exclusion again, in the different slot R2 covers.

`names-for-panes-nobody-named.R6`'s own words exclude a part from its whole-server name search
on two conditions read as a pair - "is not all-digit **and** does not match a full identifier."
The first is plainly a shape test (no real name is ever all-digit); read the second the same way,
not as a literal value check against every id on the server: by the time R6's own search is
reached, the ordinary per-tab match (kind 1, a full identifier, exact string, among the caller's
own narrowed candidates) has already failed, so "matches a full identifier" at R6's own,
different, whole-server scope would need a second, full-space identifier search nothing in R2's
or R6's own design text describes; R6's design instead ties this exclusion to the same
precaution the position guard already uses - no real label or generated name can ever have this
shape (`label::validate`'s own bans), so excluding it never blocks a real name, exactly the
reasoning the position exclusion already rests on.

Read this way, this requirement stands beside R6, not against its words: an unmarked part shaped
like a full identifier (eight or more hexadecimal digits, `crate::label::
looks_like_a_full_identifier`) is excluded from R6's whole-server name search, the same way an
all-digit part already is - never searched for as a name, whether or not any pane on the server
actually holds that literal id as its own. When this exclusion, together with there being no tab
to scope the ordinary match to and no tab to scope R6's own fallback to either, leaves nothing
left to try, the refusal is `Error::IncompleteTarget`, naming `"tab"` or `"session"` - whichever
is actually missing - never R6's own `NotFound` with an empty, misleading candidate list.

Already built (`crates/kernel/src/target.rs::Tree::resolve_pane_path_new`'s
`eligible_for_r6_fallback` check, `crate::label::looks_like_a_full_identifier`,
`incomplete_pane_target`), by the grammar task's own decision 7 (2026-12-21, pull request 213),
fixing a defect the review's second round found: before it, a part of this shape was wrongly
eligible for R6's fallback and reported its own, always-empty candidate list instead of the
scoped search's real one. Proven by tests already in `crates/kernel/src/target.rs`, run and
passing: both an all-digit and an identifier-shaped part need a tab, with no context at all -
`both_identifier_shapes_need_a_tab_with_no_context_at_all`; the same with a session given but no
tab in context - `both_identifier_shapes_need_a_tab_with_a_session_but_no_tab_in_context`; both
found when the pane is in the scoped tab -
`both_identifier_shapes_are_found_when_the_pane_is_in_the_scoped_tab`; both honestly not found,
against the scoped tab's own real candidates, when the pane is really in another tab -
`both_identifier_shapes_are_truthfully_not_found_when_the_pane_is_in_another_tab`; the shape test
itself matches `label::validate`'s own boundary -
`looks_like_a_full_identifier_matches_label_validates_own_boundary`; the all-digit exclusion
proven directly - `resolve_pane_path_never_tries_the_r6_fallback_for_an_all_digit_part`; and, one
level up, an explicit tab part with no session in context needing one -
`an_explicit_tab_part_with_no_session_in_context_needs_a_session`.

### R4: An empty part before the name's own part counts as nothing before it, and still gets R6's own whole-server search

**Built.** See its own proof paragraph below.

A bare leading `.` with nothing before it (`.quirky-hopper`) reads identically to the bare name
alone (`quirky-hopper`) - both are "a target with nothing before the name's own part"
(`names-for-panes-nobody-named.R6`'s own words), so both get R6's whole-server fallback. R6 is
silent on this exact case, not contradicted by it, so this requirement stands beside it, not
against it.

Already built (`crates/kernel/src/target.rs::split_pane_new`'s empty-leading-separator
normalisation, read by `Tree::resolve_pane_path_new`'s own `no_prefix_at_all` check), by the
grammar task's own decision 3 (2026-12-21, pull request 213) - accepted outright, no longer
flagged by the orchestrator as overturnable specifically, but still the owner's own to overturn,
the same as every decision made in his place in that plan. Proven by a test already in
`crates/kernel/src/target.rs`, run and passing: `an_empty_leading_dot_reads_the_same_as_a_bare_
name`.

## Design

R1, R3 and R4 describe code already on `main` (pull request 213); no file changes for them. R2's
own design, its table of what changes, and the one branch its fix touches are written under its
own heading above, beside the proof that pins it - kept there rather than repeated here, since a
reader of one requirement should see its whole design in one place.

**What "Built" and "Not yet built" mean here, and why the tool cannot say it for you.** `asdlc
requirement list --all` and `asdlc requirement show` report every requirement in this spec as
`approved` - the state the tool derives from the document and from git, which can only tell a
requirement that has a pull request from one that does not, not an already-built behaviour this
spec is documenting from a build instruction this spec is asking for. That distinction lives only
in each requirement's own text, which is why R1 through R4 above each open with a bold "Built."
or "Not yet built." line naming which they are. A plan built from this spec delivers R2 alone;
R1, R3 and R4 each cite the existing, passing tests that already prove them, and need no step of
their own beyond carrying those citations forward.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| No edit to the accepted spec. | `intent/names-for-panes-nobody-named/spec.md` is not touched; `R3` is retired only through this spec's own `- replaces:` field (R1, above). |
| No edit to any decision record. | `docs/decisions/decision-12 - Pane-targets-an-at-sign-sigil-generated-names-and-a-steg-uri-scheme.md` is not touched; it was already corrected by pull request 231. |
| No code change, unless the spec decides Q1 against what is built. | Met for the marked case by its own carved-out exception: Q1 (which asked only about a marked pane) is decided against what is built, so R2's marked-identifier clause is the code change that exception allows. R2's other three clauses - name, identifier-shaped, position - are not Q1's own exception; they are the orchestrator's own further instruction, widening the one small branch R2 changes to the same rule for every kind of pane part this slot can hold, once the same finding showed the marked case was not alone (C1, below). R1, R3 and R4 all match what is already built and ask for no code change. |
| Small. | One new requirement (R2) with a single, small branch to change, and three requirements (R1, R3, R4) that document already-built, already-tested behaviour with no code of their own. |

## Open questions from intent

### Q1: Does a marked pane behind a session-only prefix search every tab of that session, or only the connection's own context tab within it?
- answer: answered

Answered the orchestrator's own way (standing in for Bruk, 2026-12-21), after checking it both
against the code and on a server built for this spec, with no blocking consequence found.

The one condition that would have stopped this rather than answered it - that the grammar reads
`work:@1a2b` as a session and a tab, so the marked identifier would be a tab's, not a pane's, and
the case would be something else entirely - does not hold. Read directly
(`crates/kernel/src/target.rs::split_pane_new`) and confirmed on a server built for this spec: a
pane target's grammar (`[session:][tab.]pane`) splits on the first `:` and, with nothing left to
split on `.` after it, puts everything after the `:` into the pane's own part, not the tab's.
Tried directly: `work:tab2`, where `tab2` is really a tab's own label and not any pane's name, is
searched as a pane name within the current context tab alone and fails there - it is never read
as resolving to tab `tab2`'s own current pane the way it would if the part after `:` were read as
a tab part. So `work:@1a2b` is a session prefix plus a marked *pane* part, exactly the shape Q1
is about, and the stop condition does not apply.

The decision itself: a marked pane behind a session-only prefix is looked for in every tab of
the named session and nowhere else, never depending on the caller's own context. Checked
directly on a server built for this spec, with a session `work` holding two tabs and the marked
pane in the second one: today, the caller's own context tab decides the search outright, and
that context tab need not even belong to the named session - with the context's tab set to a
different session's own tab, the sigil is never even reached, and the target instead fails
naming that other tab's own id as missing from `work` (`TabNotFound`), an id the caller never
typed; with the context's tab correctly inside `work` but the wrong one, the target fails
`NotFound`, as the intent already said; with no context at all, the target fails
`IncompleteTarget`, naming `"tab"`, even though resolving a pane by its own raw id inside an
already-named session needs no tab default at all. All three depend on an accident of context
rather than on where the pane actually is within the session named, which is exactly the
surprise decision 1 already refused, read the other way: context silently filling in a part the
caller chose to skip when they named the session.

This same finding - that `work:<anything>`'s own tab, not only its marked id, is decided by an
accident of context rather than by the session the caller actually named - is not particular to
the marked form: a bare name (`work:quirky-hopper`) and an unmarked identifier-shaped part
(`work:0000000c`) both go through the exact same `default_tab` lookup today, and both fail the
same way for the same reason, confirmed in the table under R2. Widened on the orchestrator's own
further instruction to cover every kind of pane part this slot can hold, by one rule rather than
one rule per marker: R2 (above) is that rule, written as the requirement in force; it is not yet
built, so this intent now has a task.

## Areas of concern

### C1: R2's own widening goes beyond what the intent's constraints foresaw, and removes a target that resolves today
- owner: Bruk

The intent's own constraint ("no code change, unless the spec decides Q1 against what is built")
was written with only the marked case in view - Q1 names a *marked* pane, and the intent's own
"Proposed outcome" and "Affected users and systems" sections both speak only of the sigil. R2's
other three clauses - name, identifier-shaped, position - are not an answer to Q1; they are the
orchestrator's own further instruction, given after seeing that the same `default_tab` defect
Q1 found for the marked case holds identically for the other three kinds (confirmed directly,
the table under R2). Decided by the orchestrator standing in for Bruk, not by Bruk himself, and
wider than the intent as written asked for - flagged here rather than folded into R2's own text
as though the intent already covered it.

One part of it removes something that works today, not only something that fails more honestly.
`work:1` (a position, behind a session-only prefix) currently resolves, whenever the connection
happens to have a tab of its own inside the named session - it answers whatever pane sits at
position 1 of *that* tab, silently, regardless of whether that is the tab the caller meant. R2
refuses this outright, in every context shape, with no replacement: there is no longer any way
to reach "position 1 of session `work`" without also naming a tab. The table under R2 is the
argument for this - the same text answering two different panes purely by accident of context is
not a target worth keeping working - but it is still a real, currently-reachable target going
away, which is the kind of thing an owner, not a stand-in, ordinarily weighs. Nothing else in
R2 removes a target that resolves today: the marked, name and identifier-shaped clauses each only
turn an existing failure into a success, or leave a failure a failure.
