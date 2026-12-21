---
kind: plan
---
# Plan: kernel and server: the tmux-style parser, added beside the / form

## Files that change

- crates/kernel/src/target.rs
- crates/kernel/src/tree.rs
- crates/kernel/src/lib.rs
- crates/server/src/dispatch/lookup.rs
- crates/server/tests/dispatch/client.rs
- crates/server/tests/dispatch/session.rs
- crates/server/tests/dispatch/tab.rs
- crates/server/tests/dispatch/pane.rs
- crates/steg/tests/cli_target_grammar.rs (new)

Read, not changed: `crates/kernel/src/error.rs` (no new variant - `NotFound`/`Ambiguous`/
`InvalidTargetPath` already say everything this task needs; its `Display` text is also not
edited - see "Error messages" below), `crates/kernel/src/label.rs` (its bans already widened by
task 01 - `validate` today refuses `/`, `:`, `.`, a leading `@`, all-digit, and eight-or-more
hexadecimal digits, read directly and confirmed, so no real label can collide with the new
separators or sigil), `crates/kernel/src/pane.rs` (`Pane::name()` already exists from task 02),
`crates/server/src/dispatch/client.rs` (`tree.resolve_client(part)` already calls straight into
the kernel - no dispatch-level code to change), `crates/sdk/src/description/methods/shared.rs`
(`target()`/`target_of_kind()` confirmed unchanged - the wire's target stays a plain `String`),
`crates/app/src/startup.rs` and `crates/app/examples/capture_scenario/main.rs` (see Risks -
neither is touched by this task).

## Decisions on this plan's own open points (orchestrator standing in for Bruk, 2026-12-21)

1. **A sigil-marked part behind an explicit prefix must resolve *within* it, not merely
   alongside it.** The prefix itself must resolve, **and** the thing the sigil names must be
   inside what it resolved to: `work:2.@1a2b` succeeds only if session `work` exists, tab `2` of
   `work` exists, and pane `@1a2b` is in that tab; any failure along the way is `NotFound`,
   naming the part that failed. A sigil-marked part with **no** prefix at all stays scope-free
   and ignores context entirely, as R3 already says. The same rule applies to a sigil-marked tab
   behind an explicit session (`work:@2` - the tab must be `work`'s own). Alternative considered
   and set aside: the sigil's scope-free lookup overriding an explicit prefix regardless (this
   plan's first draft) - set aside because a silently-ignored explicit prefix is worse than a
   refusal, and because it was the one place this plan's own treatment of an explicit prefix
   (C3's "an explicit prefix narrows") did not hold for a sigil the way it already does for a
   name.
2. **The `NotFound` candidate list, when R6's whole-server name fallback also fails, stays
   scoped** to the caller's own narrower candidates (this plan's original reading) - not widened
   to every pane on the server. The wording of this and every other refusal is left to R9, the
   discoverability task; the orchestrator will see that task also covers the kernel's own error
   text, not only the CLI's added sentence.
3. **The `.quirky-hopper`-equals-bare-name reading is accepted outright.** It is no longer
   flagged as overturnable by the orchestrator specifically; it remains the owner's own to
   overturn, the same as every decision made in his place in this document.
4. **No error-message changes in this task: agreed**, unchanged from this plan's draft.
5. **Step 5's own duplication.** (a) Leaving `segments_exactly` untouched and adding a sibling
   check for the new grammar: agreed, unchanged. (b) Calling the dispatch-layer check "a thin
   mirror": **not agreed**. The alternative this plan considered and set aside is the one built
   instead: the kernel exposes the one fact the server needs - whether a given target string
   supplies a session part, and a tab part, under the new grammar - as a small `pub` function
   beside the new splitter, built from the exact splitting code `resolve_tab_path_new`/
   `resolve_pane_path_new` themselves use, so the two cannot disagree; `resolve_tab_str`/
   `resolve_pane_str` call it instead of re-deriving the answer. The precedent this plan cited
   for keeping the duplication (`segments_exactly`) is itself the thing being deleted in two
   tasks, which is why it is not followed here for the *new* grammar. The risk this carried is
   removed; a test that the new function and the kernel's own resolution agree on every row of
   the grammar table replaces it.

6. **Review, first round, 2026-12-21 - superseding decision 5(b) above.** `tab_target_
   supplies_session`/`pane_target_supplies` (decision 5(b)'s own two functions) answered what a
   target string *supplies*, not what resolution actually *needs* - wrong exactly for a sigil or
   a bare name that resolves scope-free: a connection with no context at all was refused "has no
   session" before the kernel was even asked, even though neither needed any context. Fixed by
   removing both functions outright and changing `Tree::resolve_tab_path_new`/
   `resolve_pane_path_new`'s own signatures to `Option<SessionId>`/`Option<TabId>`: the kernel
   now decides, after every scope-free or fallback alternative has already been tried, whether a
   default was genuinely needed, via a new `Error::IncompleteTarget { part, needs }`; the server
   passes `context.default_session`/`default_tab` straight through (both already `Option`) and
   maps that one error to the existing `incomplete_target` wire text. One existing test's own
   expectation changed with it: a bare pane id with no context at all now reports `"tab"` missing,
   not `"session"` - made consistent with its own sibling test (same target, only the tab
   missing), which already expected `"tab"`.
7. **Review, second round, 2026-12-21 - an unmarked identifier-shaped part stays scoped.** Fixing
   decision 6 made a second case reachable: a bare, unmarked pane part shaped like a full
   identifier (eight or more hexadecimal digits, such as `"0000000d"`) was wrongly eligible for
   R6's whole-server name search (it is "not all digits", the only exclusion decision 6's own code
   checked), so it reported `NotFound` with the name search's own, always-empty candidate list
   instead of `IncompleteTarget` naming `"tab"` - its all-decimal sibling (`"00000004"`) already
   got the right answer, since the all-digit exclusion already caught it. Decided: an unmarked
   identifier-shaped part stays scoped, exactly like any other unmarked part - R3's scope-free
   reading is for the *marked* `@` form only. Fixed by excluding an identifier-shaped part from
   R6 eligibility the same way an all-digit part already is, reusing (not copying) the one test
   `label::validate` already has for this shape (`label::looks_like_a_full_identifier`, newly
   named and exported `pub(crate)` from the function `validate` already had inline) - no label or
   generated name can ever have that shape either, the same reasoning that already excludes a
   position. **The alternative not taken**: widening an *unmarked* full identifier to resolve
   scope-free across the whole server too, the way the *marked* `@` form already does - a real
   change beyond what R2 and R3 state, needing its own requirement, not decided here. Carried
   forward as a follow-up for the discoverability task (R9): that task's own added help sentence
   should point a person at the `@` form, rather than this task silently widening what an
   unmarked part does.

**On splitting this task further: accepted as one task**, on this plan's own reasoning - one
grammar, and a split would not let the migration task start any sooner. Each step below lands as
its own commit, in order, so a reviewer can read them in sequence.

**Carried forward, not this task's to fix:** the two client-suffix tests this plan found
breaking at Step 2 are this task's own to update, as planned. `crates/app/examples/
capture_scenario/main.rs`'s hand-built targets are not this task's to fix; the orchestrator will
have the migration task's own text name that file.

## What this plan settles

### Grammar

**Where one string is valid under both grammars.** Any target containing no `/` at all is, by
definition, read as new-grammar (the `/`-check is the whole of the disambiguation, Step 2) - but
for a part with no separator, old-`resolve_old` and new-`resolve_new` would have answered it the
same way too, *except* where the two matchers genuinely differ: a string that would only have
matched as a suffix (kind 4, now gone), or an unmarked string of eight or more ASCII digits
(tried as a position by `resolve_old`, never by `resolve_new`, R2/C1). Every session and client
target falls in this "no separator, ever" case by construction (an id, a label or a position
never legitimately contains `/`), which is why R11 and the two client-suffix test breaks below
are the concrete, inevitable instance of this general rule, not a special case of their own.

Every input below is read against a `Tree` holding session `work` (label), its first tab `logs`
(label) with panes `quirky-hopper` (generated name, no label) and a second pane, and a second
session with its own tab and pane - the same fixture the task's own partial-target table assumes.
"New" means this task's own matcher; "old" means `_old`, untouched.

| Input (pane command, unless stated) | Grammar | Resolves to, or refused as |
|---|---|---|
| `work` | new | the session `work` (as a session-command target) |
| `logs` / `2` | new | the tab `logs`, in the current session (context) |
| `:2` | new | same as `2` - leading `:` with nothing before it normalises away |
| `work:logs` | new | session `work`, tab `logs`, both explicit |
| `quirky-hopper` | new | the pane with that name, anywhere on the server (R6) |
| `2` / `.2` | new | pane position 2, in the current tab (context); leading `.` with nothing before it normalises away |
| `2.1` | new | tab 2 (current session, context), pane 1 of it |
| `1:2.1` | new | session 1 (by position), tab 2, pane 1, fully explicit |
| `work:logs.quirky-hopper` | new | the pane named `quirky-hopper` *inside* `logs` - fails if it is really elsewhere, even though the bare name would find it (C3) |
| `00000009` (an unmarked part) | new | tried only as a full id (kind 1) or a name (kind 2) - **never** a position, even though it is all ASCII digits: the length guard (R2) is `len() < 8`, so an 8-digit all-decimal id and a position can never be misread as each other (the R2/C1 contradiction this requirement exists to resolve) |
| `1234567` (7 digits, unmarked) | new | a position, since it is under 8 characters - the boundary the guard is built on |
| `@1a2b` | new | the identifier `0000000000001a2b`'s owner, found anywhere on the server, scope-free, regardless of the caller's own narrowed candidates (R3) |
| `@zz` | new | `NotFound` (not a valid identifier, and that is never a syntax error - `InvalidTargetPath` is reserved for malformed *structure*, not a bad id after a sigil) |
| `work:2.@1a2b` where `work` does not exist | new | `SessionNotFound` - the sigil exempts only its own part from scoping, not the parts ahead of it from resolving at all |
| `work:2.@1a2b` where `work` and its tab `2` both exist, but the pane with that raw id is in a *different* tab | new | `NotFound`, naming the pane part - a sigil behind an explicit prefix must resolve *within* it, not merely alongside it (decision 1, 2026-12-21) |
| `work:@2` where `work` exists but tab `2` (by raw id) is really in a *different* session | new | `NotFound`, naming the tab part - same rule, one level up |
| `@1a2b` with no prefix at all, from a connection whose context has a current session and tab | new | found anywhere on the server, ignoring context entirely - a sigil with *no* prefix stays scope-free (decision 1); only an explicit prefix narrows it |
| `""` (empty part, anywhere one is required) | new | `InvalidTargetPath` - never a match attempt, whether the empty part comes from the whole string or from a trailing/leading separator |
| `"work:"`, `"2."`, `"."` | new | `InvalidTargetPath` - a trailing separator with nothing after it |
| `.quirky-hopper` | new | identical to the bare `quirky-hopper` - an empty leading `.` normalises away, so this also gets R6's whole-server fallback (this plan's own, flagged reading) |
| `2.quirky-hopper` where `quirky-hopper` is in a *different* tab | new | `NotFound` - an explicit, non-empty tab part narrows the search and does **not** get R6's fallback, even though the bare name would find it |
| A label containing `:`, `.`, a leading `@`, or 8+ hex digits | refused at `label::set` time | `Error::InvalidLabel` (task 01's own widened bans, confirmed unchanged by reading `label.rs`) - this is what makes the "/" check and the per-part matcher unambiguous: no real label's text can ever be mistaken for a separator, a sigil, or an id |
| `work/2:1` | old | the `/`-check runs first; parsed as session `work`, tab `"2:1"` (one literal, unsplit segment under the old grammar) - `TargetNotFound` (nothing is labelled `"2:1"`), never `InvalidTargetPath` for the embedded `:` |
| `work/logs/quirky-hopper` | old | exactly as today - resolved by `_old`, untouched |
| Any client or session target (`work`, `1`, `deadbee`, a bare suffix of an id) | **always new** | a client or session target is never path-shaped (an id, a label or a position never legitimately contains `/`), so the old-vs-new `/`-check can never actually select the old path for one - the new matcher, with no suffix kind, applies unconditionally the moment this task's code exists (R11; see Risks for the two existing tests this breaks immediately) |

### Error messages

No error message changes in this task. `Error::InvalidTargetPath`'s `Display`
(`"{path:?} is not a valid target path"`), `Error::TargetNotFound`'s, and `Error::
TargetAmbiguous`'s all stay exactly as they are today - confirmed by reading `crates/kernel/src/
error.rs`, and by `crates/server/src/dispatch/lookup.rs::tests::a_malformed_tab_target_from_
context_none_is_the_kernels_own_error_not_missing_context`, which asserts
`InvalidTargetPath`'s exact string and is **not** touched by this task. This is a carried
departure from the `cli-design` skill's own rule ("an error says what was wrong and what to
do") and the readable-CLI intent's rule that an error names what was wrong: today's text names
neither. The task's own "Done when" list asks for no new error text, and R9 (the CLI's own
discoverability sentence, naming the forms a target can take) is explicitly a later, independent
task - this task does not pre-empt that work by rewording the kernel's own error text now. Flagged
for the orchestrator rather than fixed unilaterally: if R9's own task later finds the kernel's
text itself needs to improve (not only the CLI's added sentence), that is its own, separate
finding.

### Whether this task should be split further

**No - this plan agrees with the task's own reasoning, not merely repeats it.** A clean cut does
exist: Steps 1-2 (the per-part matcher, R2, and R11 as its consequence) versus Steps 3-4 (the
sigil, R3, and the bare-name fallback, R6) are independently testable and touch mostly disjoint
new code (Steps 3-4 add functions; Step 2 rewrites existing ones). But cutting there would widen
the span in which two grammars coexist on `main` from three tasks (this one, the migration, the
removal) to four or five, since the migration task (next) depends on *all* of R2/R3/R6/R11 being
in place before the app and every test fixture can safely move to the new form - splitting this
task would not let the migration start any sooner, only delay it, while leaving `main` able to
parse `/` in one package and not another for longer than the plan already (deliberately) allows.
The owner's own standing rule ("two changes are two tasks") is not violated here either: R2/R3/
R6/R11 are one change - one new grammar - not several unrelated ones that happen to share a
file. This plan does not split it.

### Tests found by grep, this task versus the migration task (06)

Every hand-built `/`-joined target string in the repository, found directly (`format!("{...}/
{...}")`-shaped and a literal `"/"` inside a `json!(...)` target), and whether this task changes
it:

| File | Changed by this task? | Changed by task 06 (migration)? |
|---|---|---|
| `crates/kernel/src/target.rs` (`_old`'s own tests) | renamed call sites only (Step 1); behaviour untouched | no - `_old` and its tests are deleted by task 07, not migrated |
| `crates/kernel/src/target.rs::tree_resolve_client_resolves_by_identifier_suffix` | **yes** - retired, replaced (Step 2; see Risks) | no |
| `crates/server/tests/dispatch/client.rs::client_show_resolves_by_id_label_position_and_suffix` | **yes** - suffix case dropped (Step 2; see Risks) | no |
| `crates/server/tests/dispatch/{session,tab,pane,client}.rs` | extended with new-grammar tests (Step 6) - their existing `/`-shaped assertions are untouched | yes - their `/`-shaped literals move to `:`/`.` |
| `crates/server/src/dispatch/lookup.rs`'s own test module (six `format!` sites) | no | yes |
| `crates/server/tests/attach.rs`, `pane_environment.rs`, `events.rs`, `pane_page.rs`, `pane_send.rs`, `pane_wait.rs`, `pane_capture.rs`, `routing.rs` | no | yes |
| `crates/steg/tests/cli_output_formats.rs::full_pane_path` | no | yes |
| `crates/steg/tests/cli_api_call.rs` (two sites) | no | yes |
| `crates/steg/tests/cli_terminal_context.rs` (one ordinary target site) | no | yes |
| `crates/app/src/startup.rs` | no (no app change in this task) | yes |
| `crates/app/examples/capture_scenario/main.rs` (not named by either task's own text - see Risks) | no | not named, but its own grep check will find it regardless |

No golden or snapshot output asserts on target grammar: `crates/steg/tests/cli_drift.rs`
(the CLI's own help/usage-drift check) has zero hits for `/`, `target`, or `Target`, confirmed by
reading it directly - nothing there needs updating by this task or the next.

## Order of work

### Step 1: the new per-part matcher, built fresh and tested in isolation (R2)
- delivers: R2

In `crates/kernel/src/target.rs`, rename today's `resolve` to `resolve_old` and `split_path` to
`split_path_old`, bodies untouched - this is the "copied aside, not touched" code the task's own
text asks for, since Step 4 (the task after this one that migrates every in-repository target)
and the one after that (which deletes `_old` outright) both depend on it staying textually
intact. Update only the call-site identifier in this module's own nine existing tests that call
`resolve(...)`/`split_path(...)` directly (`resolve_matches_a_full_identifier_before_any_other_
kind`, `resolve_matches_a_label_case_insensitively_when_no_identifier_matches`,
`resolve_matches_by_one_based_position_when_no_identifier_or_label_matches`,
`resolve_matches_an_identifier_suffix_of_four_or_more_characters`, `resolve_reports_ambiguous_
when_the_suffix_kind_matches_more_than_one`, `resolve_never_tries_a_suffix_shorter_than_four_
characters`, `resolve_stops_at_label_even_when_an_ambiguous_label_match_would_also_match_by_
suffix`, `resolve_reports_not_found_with_every_candidate_when_nothing_matches`, `resolve_reports_
ambiguous_with_only_the_matched_candidates_when_more_than_one_matches`, plus the three
`split_path_*` tests) - no other line of any of these twelve tests changes.

Rename `Tree::resolve_tab_path`/`Tree::resolve_pane_path`'s current bodies to `resolve_tab_path_
old`/`resolve_pane_path_old` (`pub(crate)`, not `pub` - only this module calls them once Step 2
wires the split), doc comments moved with them unedited.

Build a new per-part matcher beside `resolve_old` - same generic shape (`items`, `id_of`,
`label_of`/`name_of`), but written fresh, not copied: kind 1 (full id, identical match logic to
today), kind 2 (name, case-insensitive, identical fold), kind 3 (position, guarded: tried only
when `part.chars().all(|c| c.is_ascii_digit())` **and** `part.len() < 8`), no kind 4. Unit-test it
directly against a plain `Item`/`ItemId` fixture (the same one `resolve_old`'s own tests already
use) before it is wired into `Tree` at all: the 8-vs-7-character boundary, and the R2/C1
contradiction case itself - an 8-digit, all-decimal string (`"00000009"`) matches only as an id
or a name, never falling through to a position attempt.

Nothing in `Tree` calls this new matcher yet; `Tree::resolve_session`/`resolve_client`/
`resolve_tab_path`/`resolve_pane_path` still call only the renamed `_old` functions, so the crate
builds and the full existing suite passes unchanged at this step's own commit - proof that the
rename alone changed nothing.

### Step 2: wire the old-vs-new split into the four entry points; the new `:`/`.` splitting (R2 end to end; R11 falls out with no code of its own)
- delivers: R2, R11

`Tree::resolve_session(part)`: refuse with `Error::InvalidTargetPath` if `part` contains `:` or
`.` (the session-target rule - "a lone `.2` on a session command is bad usage"); otherwise run
the new matcher over `self.sessions()`. `Tree::resolve_client(part)` mirrors this exactly over
`self.clients()` - this is the whole of what delivers R11: a client's target is never path-shaped
(an id, a label and a position never contain `/`), so there is no separate "old vs new" branch to
write for it at all; it simply gets the new matcher's own rules (no suffix, the length guard)
unconditionally, the moment this step lands.

New `Tree::resolve_tab_path_new`/`Tree::resolve_pane_path_new`, built to the task's own splitting
rules: a tab target splits on the first `:` (`(Some(before), after)` or `(None, whole)`,
`before == ""` normalising to `None`); a pane target splits on the first `:` then splits what
follows on the first `.`, the same normalisation on each. Any part that would be empty where one
is actually required (`"work:"`, `"2."`, `"."`) is `InvalidTargetPath`, never a match attempt.
Each resolved part runs through the new per-part matcher against the right candidate set (a
session's own tabs, a tab's own panes), substituting the caller's default for a part left out,
exactly as today.

`Tree::resolve_tab_path`/`resolve_pane_path` become the dispatching wrappers: `if path.contains
('/') { self.resolve_tab_path_old(path, default_session) } else { self.resolve_tab_path_new(path,
default_session) }`, and the pane equivalent.

Two existing tests need updating here, not later - found by reading, not assumed from the task's
own text, which does not name either:

- `crates/kernel/src/target.rs::tree_resolve_client_resolves_by_identifier_suffix` calls `tree.
  resolve_client(suffix)` with a bare string containing no `/` at all. Once this step lands,
  every call to `resolve_client` goes through the new matcher unconditionally (see above), which
  has no suffix kind - this test's own assertion (a suffix resolves) becomes false the moment
  this step's code exists, not when a later task deletes `_old`. Retired here, replaced with a
  test proving the same suffix now fails to resolve (`NotFound`) - the regression evidence for
  R11 landing now.
- `crates/server/tests/dispatch/client.rs::client_show_resolves_by_id_label_position_and_suffix`
  has the identical problem one layer up, through a real `dispatch(...)` call to `client.show`:
  its fourth case, `labelled.to_string()[4..].to_string()`, is a bare suffix with no `/`. Renamed
  to drop "suffix" from its name, its suffix case removed, and a sibling test added asserting
  that same suffix is now `NoSuchTarget`.

Both are genuine departures from the task's own enumerated list (the three suffix-kind tests it
names as retired by the task after next are all inside `target.rs`'s own module, testing the
generic matcher directly - neither of these two is on that list), surfaced here rather than
discovered as a build failure partway through.

Also add, in `target.rs`'s own module: the regression test that every existing `/`-shaped target
still resolves exactly as today, called through the public `Tree::resolve_session`/
`resolve_client`/`resolve_tab_path`/`resolve_pane_path` entry points (not `_old` directly, so it
actually proves the dispatching wrapper, not just the renamed function); and the "both separators
present" test - `resolve_tab_path("work/2:1", ...)` returns `Error::TargetNotFound` (the `/`-check
ran first, so the `:` is just ordinary tab-part text that happens to match nothing), never
`Error::InvalidTargetPath` (which only the new grammar's own tab-part check could raise for a
`:`).

### Step 3: the `@` sigil, scope-free (R3)
- delivers: R3

In `crates/kernel/src/tree.rs`, widen the existing private `fn all_panes` to `pub(crate)`, and add
a sibling `pub(crate) fn all_tabs(&self) -> impl Iterator<Item = &Tab>`
(`self.sessions().iter().flat_map(Session::tabs)`) right beside it - the task's own words ("a new
tree-wide `all_tabs()` helper beside the earlier task's `all_panes()`") read as reusing this one
function, not duplicating its logic in `target.rs`.

In `target.rs`: `Tree::resolve_session_by_id`, `Tree::resolve_client_by_id`, and two
module-private functions, `tab_by_id`/`pane_by_id`, each taking the collection to search rather
than always the whole tree (see below) - every one parses the hex after `@` with the relevant id
type's own `FromStr` (`SessionId`/`ClientId`/`TabId`/`PaneId`, all accepting any width), mapping a
parse failure to `Error::TargetNotFound { part: ..., candidates: vec![] }` (never
`InvalidTargetPath` - a bad hex string is "no such id," not malformed syntax), then a linear scan
for an exact raw-value match: `Found` or `NotFound` with an empty candidate list, never
`Ambiguous` (documented: two things cannot share a raw id, so there is no arm to write for it).
`resolve_session_by_id`/`resolve_client_by_id` always scan the whole tree (`self.sessions()`/
`self.clients()`) - neither has a "prefix" to be scoped by, since nothing comes before a session
or a client in a target. `tab_by_id`/`pane_by_id` take an explicit collection to search
(`&[Tab]`/`&[Pane]`), scoped by their own caller (see below), rather than always reaching for
`self.all_tabs()`/`self.all_panes()` themselves.

**A sigil-marked part behind an explicit prefix resolves *within* it, never alongside it -
decision 1, 2026-12-21 (this plan's own first draft read R3 the other way; overturned by the
orchestrator, see "Decisions" above).** Each of `resolve_session`, `resolve_client`, and the
per-part resolution inside `resolve_tab_path_new`/`resolve_pane_path_new` checks
`part.strip_prefix('@')` before running the ordinary matcher. For a tab part: if no session part
was given at all, the sigil is scope-free - `tab_by_id` is called over `self.all_tabs()`,
ignoring any context default. If a session part *was* given (explicit, or itself sigil-marked -
resolved first, the ordinary way), the session must resolve, and then `tab_by_id` is called over
only *that session's own* `tabs()` - not the whole tree - so a tab that exists only in a
different session is `NotFound`, naming the tab part, never found "anyway." The pane level
mirrors this one level down: if neither a tab part nor a session part was given at all, the
sigil is scope-free over `self.all_panes()`, ignoring context; if either was given, the full
ordinary chain resolves first (session, then tab, defaulting from context only for a part that
was itself left out, exactly as the non-sigil path already does), and `pane_by_id` is then called
over only that resolved tab's own `panes()`. A target may still mix a plain session label with a
sigil-marked pane, or the reverse - only *whether a prefix was given at all* changes the sigil's
own scope, never which other parts carry a sigil.

Tests: one per kind (session, tab, pane, client) finding something minted in a different session
than the one named by context, with **no** prefix given (the scope-free case, unaffected by
decision 1); a malformed hex after `@` is `NotFound`, never `InvalidTargetPath`; the sigil never
answers `Ambiguous`; a sigil-marked pane behind a *correct* explicit session and tab succeeds; a
sigil-marked pane behind a correct session but the pane is really in a *different tab of that same
session* is `NotFound`; a sigil-marked tab behind a correct session but the tab is really in a
*different session* is `NotFound`; a sigil-marked pane/tab behind a prefix that does not itself
resolve (`SessionNotFound`/`TabNotFound`) fails there, never silently falling through to the
scope-free lookup.

### Step 4: bare pane name, whole server (R6)
- delivers: R6

New `Tree::resolve_pane_by_name_anywhere(&self, part: &str) -> Result<PaneId, Error>` in
`target.rs`: folds `label::eq_ignoring_case` against `Pane::name()` (the single, currently-showing
name - never the wider reserved pool `a-panes-generated-name-stays-its-own` added, which is about
what a name *reserves*, not what it *resolves to* - that child spec's own C1 leaves this exact
question as the default it leaves in place), over `self.all_panes()`, cost O(every pane on the
server) - a single linear scan, bounded in practice by one person's one machine's open panes, no
index built or needed. `Found` on exactly one match; `NotFound` with an empty candidate list on
none. On more than one match - which R4's and R7's own uniqueness guarantee should make
unreachable - `Error::TargetAmbiguous { part: part.to_string(), candidates }`, never a silent
first-match guess: `Error` already has this variant (`to_result`'s own existing use of it), the
`cli-design` skill's own rule is explicit ("never guess, and never act on the first match"), and
doc-15 R10 already says the same ("an ambiguous target is an error, never a guess"). The function's
own doc names this branch as unreachable while the uniqueness guarantee holds, answered correctly
rather than guessed if it is ever actually broken.

In `resolve_pane_path_new`, after the ordinary scoped attempt (kind 1/2/3 against the current
tab's own panes) answers `NotFound`, retry once against `resolve_pane_by_name_anywhere` when: the
original string had no `:` and no `.` at all, **or** had an empty leading `.` only
(`".quirky-hopper"` - **accepted outright, decision 3, 2026-12-21**: no longer flagged as
overturnable by the orchestrator specifically, though it remains the owner's own to overturn like
any decision made in his place); not when an explicit, non-empty tab part was given
(`"2.quirky-hopper"`); and the part is not all-ASCII-digits (so a numeric position miss never
falls through to a global name search - no real name is ever all-digit, since both label and
generated-name shapes already forbid it, so this exclusion never actually blocks a legitimate
lookup). On the fallback's own failure, the final `Error::TargetNotFound` keeps the *original*,
tab-scoped candidate list, not a tree-wide one - **decision 2, 2026-12-21: kept scoped, as this
plan already read it**; the wording of this (and every) refusal is left to R9, not reworded here.

Tests: a bare name finds a pane anywhere on the server, including a different session than
context's own; `work:2.quirky-hopper` fails when `quirky-hopper` is really in a different tab,
even though the bare name would find it (C3); the `.quirky-hopper` reading, proven identical to
the bare case; `Tree::resolve_pane_by_name_anywhere` called directly with an all-digit string
(`"7"`) is `NotFound` - the unit-level proof that the all-digit exclusion is live, since a
functional, through-`resolve_pane_path`-only test cannot show this branch is ever actually
skipped: no pane can ever have an all-digit current name (`label::validate` bans an all-digit
label, and a generated name is always `word-word`), so a digit-shaped bare part never finding
its way to this function is also provably true *by construction*, not only by this test - named
here so the plan does not claim a functional test proves something only the two constraints
together already guarantee.

### Step 5: the server's dispatch mirror
- no requirement of its own: mechanical plumbing that makes R2/R3/R6/R11 reachable through a real
  request, already delivered above

**Departure from the task's own text, named here rather than left for a reviewer to notice:** the
task says `resolve_tab_str`/`resolve_pane_str`/`segments_exactly` "gain the same old-vs-new
split," naming all three. This plan leaves `segments_exactly` itself untouched and adds a sibling
check instead, so the old grammar's own structural check stays deletable wholesale, unedited,
when the task after next removes `_old` - editing `segments_exactly` now to branch on both
grammars would mean un-editing it again two tasks later. `resolve_tab_str`/`resolve_pane_str`
still gain the split, as the task says.

`crates/server/src/dispatch/lookup.rs::segments_exactly` is untouched - it stays the old
grammar's own structural check, used only on that branch (decision 5(a), 2026-12-21: agreed as
this plan already had it).

**Decision 5(b), 2026-12-21, overturning this plan's own first draft (which called the obvious
alternative a duplication and kept it anyway, following `segments_exactly`'s own precedent): the
kernel exposes the one fact the server needs, built from the same splitting code the resolver
itself uses, instead of the server re-deriving it.** Two new `pub` functions in `target.rs`,
beside `resolve_tab_path_new`/`resolve_pane_path_new` and built from the very same splitting
logic those two call (`split_tab_new`/`split_pane_new`, factored out as the one place the
new-grammar's `:`/`.`-splitting and empty-leading-separator normalisation is written, called by
both the resolver and these two):

- `pub fn tab_target_supplies_session(part: &str) -> bool` - `true` exactly when
  `split_tab_new(part)`'s own session half is `Some`.
- `pub fn pane_target_supplies(part: &str) -> (bool, bool)` - `(session_given, tab_given)`, the
  same two facts `resolve_pane_path_new` itself branches on.

Re-exported from `crates/kernel/src/lib.rs` (`pub use target::{tab_target_supplies_session,
pane_target_supplies};`, beside the existing `pub use target::Candidate;`). `crates/server/src/
dispatch/lookup.rs::resolve_tab_str`/`resolve_pane_str` call these instead of writing their own
check, on the new-grammar branch only (the old grammar's own `segments_exactly` is untouched, per
5(a)): `if part.contains('/') { <segments_exactly, as today> } else { <steg_kernel::
tab_target_supplies_session(part), or the pane pair> }`. Because both the server's own decision
and the kernel's own resolution read the identical splitting function, the two cannot disagree by
construction - the risk this plan's first draft carried (the two readings drifting apart) does
not exist in this shape, so it is removed from Risks below. A new test, in `target.rs`'s own
module, calls `tab_target_supplies_session`/`pane_target_supplies` and the full resolver side by
side over every row of the grammar table above, asserting the two agree on which parts each row
gives - the proof that this is agreement by construction, not merely by current intention.

Confirmed, not re-decided: `missing_context`/`incomplete_target` (lines 70-90 of this file today)
are already on `main` in the shape the task describes - the `closing-an-idle-pane` intent's own
work has already merged (its `incomplete_target(part, kind)` function is already present,
unchanged, read directly). **The task's own second named risk - rebasing onto that intent if it
had not yet merged - is moot**; this step changes only the branch logic around these two
functions, touching neither's body or wording, exactly as planned either way.

`crates/server/src/dispatch/client.rs` needs no change at all: `tree.resolve_client(part)` already
calls straight into the kernel, which now accepts both forms on its own. No wire change: a
target's wire shape stays `ValueKind::Target`/a plain `String`, confirmed unchanged in
`crates/sdk/src/description/methods/shared.rs`.

### Step 6: tests, end to end
- records the proof for R2, R3, R6 and R11, each already delivered above

`crates/kernel/src/target.rs`'s own module gains: every row of the partial-target table (`work`,
`logs`/`2`, `:2`, `work:logs`, `quirky-hopper`, `2`/`.2`, `2.1`, `1:2.1`,
`work:logs.quirky-hopper`), each a direct call through the public `Tree::resolve_tab_path`/
`resolve_pane_path`, asserting the exact id it should answer.

`crates/server/tests/dispatch/session.rs`, `tab.rs`, `pane.rs` and `client.rs` each gain the same
rows (the ones that apply to that noun) and the old-form regression, through a real
`dispatch(...)` call - no change to `crates/steg/src/cli/*.rs` is needed for any of this (`cli/
values.rs`/`cli/params.rs` already pass a target through unread).

New `crates/steg/tests/cli_target_grammar.rs`: a CLI-level old-form regression (a `/`-shaped
target still resolves through a real `steg` binary and a real server), a CLI-level run of a
handful of new-grammar rows, and the shell-safety test the task names: `@d`, `1:2.@d` and
`steg://local/1:2.1`, each run as a literal, unquoted argument to a trivial command (`printf '%s'
"$1"`) under `bash -c` and under `zsh -c` where that shell is present on `PATH` (checked first,
skipping with a message rather than failing when it is not - this machine is confirmed to have
both), asserting the argument arrives byte-for-byte unchanged. Fish is recorded in a comment as
checked from its own documentation only (C8), with no fish process ever spawned - this machine
has none installed, confirmed earlier in this intent.

### Step 7: negative controls, recorded on the pull request
- the three the task itself names, each a reverted scratch edit

1. Wire the `if part_or_path.contains('/')` branch (in each of the four entry points) to call the
   *new* function instead of `_old` - the Step 2 old-suite regression test fails; restore; it
   passes. Expected failure mode, named in advance so a wrong-reason "pass" is visible: the
   old-form strings this test uses (`"work/logs"`, `"work/logs/quirky-hopper"`) are read by the
   new parser as one whole, `:`/`.`-free string containing a `/`: the new grammar never
   special-cases `/` at all, so the whole string is simply tried as one part against
   id/name/position, which a real `/`-joined path almost never matches - `Error::TargetNotFound`,
   not `Error::InvalidTargetPath` - if the control instead shows `InvalidTargetPath`, or passes
   outright, that is evidence the scratch edit did not actually take effect, not that the
   mechanism is sound.
2. Disable the leading-`@` check (fall through to the ordinary matcher) - a Step 3 sigil test
   fails; restore; it passes.
3. Disable the `resolve_pane_by_name_anywhere` call inside `resolve_pane_path_new` - a Step 4
   bare-name test fails; restore; it passes.

## Risks

- **Exhaustive coverage of the partial-target table (the task's own first named risk).** Mitigated
  by Step 6's row-by-row tests against every entry the spec's Design section lists, plus the
  mixed-character case (`work/2:1`), the eight-character guard, and the sigil-behind-a-prefix
  rows decision 1 added. Three sub-cases the task's own text left unstated are now settled by the
  orchestrator (see "Decisions" above), not left open: (a) a sigil behind an explicit prefix
  resolves within it, never alongside it; (b) `NotFound`'s candidate list stays scoped when R6's
  fallback also fails; (c) `resolve_pane_by_name_anywhere` answers `Ambiguous`, not a silent
  first match, if R4/R7's uniqueness guarantee were ever actually broken.
- **The `closing-an-idle-pane` ordering risk (the task's own second named risk) is moot, confirmed
  by reading `crates/server/src/dispatch/lookup.rs` directly**: `missing_context`/
  `incomplete_target` are already on `main` in the exact shape the task describes, so there is
  nothing to rebase onto.
- **R11 lands the moment this task's code exists, not when a later task removes `_old`**, because
  a client target (and, in the same way, a session target) is never path-shaped, so the
  old-vs-new `/`-check can never actually choose the old path for one - every client or session
  resolution goes through the new matcher unconditionally from Step 2 onward. This is exactly
  what the task's own `delivers: [R2, R3, R6, R11]` line already says, but it has a concrete,
  immediate cost the task's prose does not call out: two existing tests that exercise client
  suffix-matching through bare (non-`/`) strings break at Step 2, not at the task after next -
  `crates/kernel/src/target.rs::tree_resolve_client_resolves_by_identifier_suffix` and
  `crates/server/tests/dispatch/client.rs::client_show_resolves_by_id_label_position_and_suffix`.
  Both are updated in Step 2, found by reading the code, not by a failing build.
- **`crates/app/examples/capture_scenario/main.rs`** (lines 187 and 194 as read today) also
  hand-builds `/`-joined target strings (`format!("{session_id}/{tab_id}")`, `format!
  ("{tab_target}/{pane_id}")`), the same pattern `crates/app/src/startup.rs` has - but neither the
  intent's own plan's "Files that change" list nor the next task's own enumerated file list names
  it. This task touches neither file (confirmed: no app or example code changes here, matching
  the task's own "No app change in this task"), so it is not this task's problem to fix - but the
  next task's own grep-based "done when" check (a repository-wide search for a hand-built
  `/`-joined target) will find it regardless of whether its task text names it, so it is
  self-correcting there. Named here for the orchestrator because other builders are mid-flight on
  the app's own start-up and window code, and the brief asked specifically about this file.
- **`Tree::all_panes`'s visibility must widen** from private to `pub(crate)` for `target.rs` to
  reach it for R3's and R6's whole-tree lookups; this plan also adds a sibling `pub(crate) fn
  all_tabs`, both staying in `tree.rs` beside each other, reusing rather than duplicating the
  existing helper's logic.
- No step in this task touches `crates/app/src/startup.rs`, the window code, or
  `crates/kernel/src/cursor_blink_request.rs` - confirmed by the file list above, so there is no
  overlap with the other builders currently working in those files.

## Proof

- R2: Step 1's direct unit tests on the new matcher (the 8-vs-7-character guard, the R2/C1
  contradiction case) and Step 6's partial-target-table tests, both at the unit and the
  functional/CLI level.
- R3: Step 3's per-kind sigil tests (session, tab, pane, client), the malformed-hex test, the
  never-`Ambiguous` test, and the scoped-within-prefix tests (decision 1: a correct prefix still
  requires the sigilled thing to be inside it; an incorrect prefix fails before the sigil is ever
  tried).
- R6: Step 4's bare-name tests (found anywhere on the server; the explicit-prefix narrowing, C3;
  the `.quirky-hopper` reading; the all-digit exclusion proven directly against
  `resolve_pane_by_name_anywhere`).
- R11: Step 2's updated client tests (id, label and position still match; suffix no longer does)
  and Step 3's client sigil test.
- Decision 5(b) (the server asking the kernel, by construction): the Step 5 test that
  `tab_target_supplies_session`/`pane_target_supplies` and the full resolver agree on every row
  of the grammar table.
- All four together: Step 6's functional/CLI-level tests reaching the same rows through a real
  `dispatch(...)` call and a real `steg` binary; `just check` passing at the final commit; the
  three negative controls in Step 7, each posted on the pull request as a failing-then-passing
  pair at the same final commit; `asdlc document check` and `asdlc branch check` printing nothing
  on this task's own branch.
