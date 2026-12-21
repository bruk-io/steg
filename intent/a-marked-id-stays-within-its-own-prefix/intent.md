---
kind: intent
author: Bruk Habtu
parent: names-for-panes-nobody-named
---
# Intent: A marked identifier behind an explicit prefix resolves inside it, not anywhere

## Problem

The accepted spec of the intent `names-for-panes-nobody-named` says, in requirement R3's own
words (`intent/names-for-panes-nobody-named/spec.md`, around lines 52 to 60) and in its design
passage (around lines 203 to 213), that a marked identifier (`@` followed by the identifier's
hexadecimal digits) is found anywhere on the server, unconditionally, bypassing the caller's
candidates.

What was built is narrower, by a dated decision in the grammar task's plan
(`intent/names-for-panes-nobody-named/tasks/05-new-parser-beside-the-old/plan.md`, decision 1,
2026-12-21) and merged as pull request 213: with no prefix, a marked identifier is found anywhere
on the server and ignores the caller's context; behind an explicit session or tab prefix, it
resolves only inside what that prefix resolves to, and a correct prefix that does not contain the
thing fails, naming the part that failed.

The reason, quoted from the plan's own decision 1: "a silently-ignored explicit prefix is worse
than a refusal."

So the code goes against an accepted requirement's words. The repository's own rule (`CLAUDE.md`)
is that an accepted spec is not edited; a change against a requirement's words is a new
requirement that replaces it, in a child intent's spec (`- replaces: <intent>.R<n>`), the way the
existing child intent `a-panes-generated-name-stays-its-own` already did for this same spec's R4
and R7.

The decision record was already corrected to match what was built
(`docs/decisions/decision-12 - Pane-targets-an-at-sign-sigil-generated-names-and-a-steg-uri-scheme.md`,
under "Consequences": "Corrected on 2026-12-21 ... this record, written before the grammar itself
was built, said the marked identifier resolves before either kind, scope-free, full stop. What
was decided and is built instead ... is narrower", merged as pull request 231). The spec is now
the only document still saying the old, wider thing.

Checked and holds, read directly against the code (`crates/kernel/src/target.rs` and
`crates/sdk/src/ids.rs::parse_raw`) rather than taken from the spec's own assertions, so the next
reader does not have to re-check it: a marked form with no prefix at all is found anywhere on the
server for a tab exactly as for a pane, a session and a client; a marked identifier's leading
zeros and upper-case hex digits are both read correctly by the ordinary
`u64::from_str_radix(s, 16)` parse; a marked form may itself appear in a prefix position; and R1,
R2, R5, and R8 through R11 of this same spec are not narrowed by the plan's seven decisions.

Checking the plan's seven decisions against R3's and R6's own words also found two more places
that read differently from what is built - decision 7 and decision 3, folded into the proposed
outcome below - and one the owner has not yet weighed: what is built follows the orchestrator's
own decision 1 (2026-12-21); the orchestrator's later lean, on seeing this case, is the other way
(Q1, below).

## Proposed outcome

- `asdlc requirement list --all` shows `names-for-panes-nobody-named.R3` as `replaced`, with
  `replaced-by` naming this intent's own new requirement - the same way R4 and R7 already show.
- The requirement in force says exactly what a marked identifier does behind each shape of
  prefix, not merely that "nothing changes" - including the session-only-prefix case Q1 raises,
  whichever way the spec answers it.
- The requirement in force for bare names says an identifier-shaped part is not a name, and what
  the person is told instead when no tab is available to search at all (decision 7) - the spec
  decides whether this replaces R6 or stands beside it as its own requirement.
- The requirement in force says an empty part before the name's own part counts as "nothing
  before the name" (decision 3) - noting, as the plan itself does, that this remains the owner's
  own to overturn.
- The grammar task's own tests that already pin this behaviour are named as proof, not rebuilt or
  retested, for whichever reading the spec keeps - among them
  `a_sigil_marked_pane_behind_a_correct_explicit_session_and_tab_succeeds`,
  `a_sigil_marked_pane_behind_a_correct_session_but_a_different_tab_is_not_found`, and
  `a_sigil_marked_tab_behind_a_correct_session_but_a_different_session_is_not_found`
  (`crates/kernel/src/target.rs`).
- No edit to the accepted spec, to any decision record, and no code change - unless the spec
  decides Q1 against what is built, in which case this intent has a task.
- Whoever reads R3 (or R6, if the spec replaces it too) after this - by the file or by `asdlc
  requirement show` - is led straight to the requirement that replaces it.

## Affected users and systems

- `intent/names-for-panes-nobody-named/spec.md`'s R3, and its R6 if the spec decides decision 7
  replaces it too - the requirements being replaced.
- The grammar task, `intent/names-for-panes-nobody-named/tasks/05-new-parser-beside-the-old/`
  (`plan.md`'s decisions 1, 3 and 7, and `task.md`) - already-merged work this intent documents,
  not rebuilds, unless the spec decides Q1 against what is built.
- `crates/kernel/src/target.rs` (`Tree::resolve_tab_path_new`/`resolve_pane_path_new`,
  `tab_by_id`/`pane_by_id`) - the already-built code the new requirement describes; touched only
  if the spec decides Q1 against it, by a task not sized or chosen here.
- `docs/decisions/decision-12` - already corrected; cited, not edited.
- Anyone reading `asdlc requirement list --all` or `asdlc requirement show` for this spec, now or
  later.

## Constraints

- No edit to the accepted spec.
- No edit to any decision record.
- No code change, unless the spec decides Q1 against what is built.
- Small.

## Open questions

### Q1: Does a marked pane behind a session-only prefix search every tab of that session, or only the connection's own context tab within it?

`crates/kernel/src/target.rs::resolve_pane_path_new` (around lines 662-688): today, a target
giving a session part but no tab part (`work:@1a2b`) scopes the sigil search to `default_tab` -
the connection's own context tab - not every tab of session `work`. So `work:@1a2b` fails as
`NotFound` if the identifier is really in a different tab of `work` than the one the connection
is currently in, even though it is still inside the session the prefix names. This is what the
orchestrator's own decision 1 (2026-12-21) called for, not an undiscovered bug.

The orchestrator's own later lean, on seeing this case, recorded as a lean and not a decision -
the owner has not yet weighed it either way: a person who names a session and a marked pane most
plausibly means "that pane, in that session," so the sigil should be looked for in every tab of
the named session - a context tab silently filling in a part the person skipped is the same kind
of surprise decision 1 already refused for the session and tab parts themselves. If the spec
takes this lean, it is a code change and this intent then has a task; if it keeps what is built,
the requirement's words must say so precisely rather than repeating "resolves only inside what
that prefix resolves to" imprecisely. Either way, the spec establishes by test what happens when
the connection's own context tab is not itself in the named session, and when there is no
context at all.
