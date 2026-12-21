---
kind: plan
---
# Plan: A marked identifier behind an explicit prefix resolves inside it, not anywhere

## Files that change

- `crates/kernel/src/target.rs` (`Tree::resolve_pane_path_new`, its own test module)
- `docs/spec/doc-2 - Spec-CLI.md` (section 4, "Targets")

## Order of work

One step: an `asdlc` task needs a branch with a diff to open its pull request, and R1/R3/R4's
own half of this work changes no file, so it cannot be cut as a task of its own - it is this
step's own first part, folded into the one task that also builds R2, and both parts' evidence
goes on that task's single pull request.

### Step 1: Confirm R1, R3 and R4 are already built, and build R2 - a session-only prefix on a pane target stops consulting the caller's context
- delivers: R1, R2, R3, R4

**R1, R3, R4 first, no file changes.** The citation the spec's own "Built" paragraphs promise,
run rather than merely copied:

- R1's own proof: `a_sigil_marked_pane_with_no_prefix_is_found_anywhere_on_the_server_ignoring_context`,
  `a_sigil_marked_tab_with_no_prefix_is_found_anywhere_on_the_server_ignoring_context`,
  `a_sigil_marked_session_is_found_by_raw_id`, `a_sigil_marked_client_is_found_by_raw_id`,
  `a_sigil_marked_pane_with_no_prefix_resolves_with_no_context_at_all`,
  `a_sigil_marked_tab_with_no_prefix_resolves_with_no_context_at_all`,
  `a_sigil_marked_pane_behind_a_correct_explicit_session_and_tab_succeeds`,
  `a_sigil_marked_pane_behind_a_correct_session_but_a_different_tab_is_not_found`,
  `a_sigil_marked_tab_behind_a_correct_session_but_a_different_session_is_not_found`,
  `a_sigil_marked_tab_behind_a_session_that_does_not_exist_fails_there`,
  `a_sigil_marked_pane_behind_a_session_that_does_not_exist_fails_there`,
  `a_malformed_sigil_is_not_found_never_invalid_target_path` (twelve).
- R3's own proof: `both_identifier_shapes_need_a_tab_with_no_context_at_all`,
  `both_identifier_shapes_need_a_tab_with_a_session_but_no_tab_in_context`,
  `both_identifier_shapes_are_found_when_the_pane_is_in_the_scoped_tab`,
  `both_identifier_shapes_are_truthfully_not_found_when_the_pane_is_in_another_tab`,
  `looks_like_a_full_identifier_matches_label_validates_own_boundary`,
  `resolve_pane_path_never_tries_the_r6_fallback_for_an_all_digit_part`,
  `an_explicit_tab_part_with_no_session_in_context_needs_a_session` (seven).
- R4's own proof: `an_empty_leading_dot_reads_the_same_as_a_bare_name` (one).

Twenty tests, all already in `crates/kernel/src/target.rs` on `main`. The task runs them through
the repository's own command and records that run as R1/R3/R4's evidence: since this part of the
task, read alone, touches no file, `just test`'s diff-based selection
(`.claude/rules/testing-rust.md`) would pick nothing for it on its own - once the task's other
part (below) touches `crates/kernel`, the same `just check`/`just test` run this task records for
R2 already carries these twenty, so no separate, diff-less run is needed; the task's evidence
names these twenty by the names above, from that one run, as R1/R3/R4's own proof.

**Then R2 - a session-only prefix on a pane target stops consulting the caller's context.**

The one branch the spec's own Design section already names:
`Tree::resolve_pane_path_new` (`crates/kernel/src/target.rs`, currently lines 635-711)
resolves a `tab` for every shape of pane target the same way - an explicit tab part, or
`default_tab` when the pane target left it out - before ever looking at the pane part's own
shape. This step adds the one case that must stop doing that: `session_part.is_some() &&
tab_part.is_none()` (a session was given in the target string itself; the tab was not) - the
only one of `split_pane_new`'s four `(session_part, tab_part)` shapes not already handled by
its own path through the function (the other three: neither given, already R1/R3's scope-free
or whole-server reach; a tab given, with or without a session, already resolves the session
then the tab exactly as a full target does).

Add a private helper beside `resolve_pane_by_name_anywhere`, a true sibling of it scoped to one
session instead of the whole tree:

```
fn resolve_pane_within_session(session: &Session, part: &str) -> Result<PaneId, Error>
```

over `session.tabs().iter().flat_map(Tab::panes)`, in the order R2 and the spec's own table fix,
checked in this order so the identifier-shaped and position guards cannot overlap
(`names-for-panes-nobody-named.R2`'s own length guard, unchanged):

1. `part.strip_prefix('@')` - `pane_by_id` (already built, already generic over the
   collection) over the flattened panes; `Found`/`NotFound` only, as every sigil lookup already
   is (two things cannot share a raw id).
2. `crate::label::looks_like_a_full_identifier(part)` - an exact string match on `Pane::id`
   among the flattened panes; `Found` on one match, `TargetNotFound` with empty candidates
   otherwise (ids are unique server-wide, so never `Ambiguous`).
3. `part.len() < 8 && part.chars().all(|c| c.is_ascii_digit())` - never searched at all:
   `Error::IncompleteTarget { part: part.to_string(), needs: "tab" }`, unconditionally
   (`incomplete_pane_target`'s own reasoning, inlined here since there is no `tab_part` in
   scope to decide between `"tab"` and `"session"` - a session-only prefix is, by this branch's
   own guard, always missing the tab).
4. Everything else - `crate::label::eq_ignoring_case(pane.name(), part)` among the flattened
   panes; `Found` on one match, `TargetAmbiguous` listing every match on more than one,
   `TargetNotFound` with empty candidates on none - the same three-way shape
   `resolve_pane_by_name_anywhere` already returns, over a narrower collection.

Wire it in: once `session_part` is matched as `Some(part)` and `tab_part` as `None`, resolve
the session (`self.resolve_session(part)?`, propagating its own real error exactly as the
existing `session_id` match already does), look it up (`self.session(session_id).ok_or(Error::
SessionNotFound(session_id))?`), and return `resolve_pane_within_session(&session, pane_part)`
directly - before the function's existing `session_id`/`tab` computation runs at all, so
`default_tab` (and `default_session`, moot once the string itself names a session) is never
read for this one shape. Every other shape of `(session_part, tab_part)` falls through to the
function exactly as it reads today - one new early return, not a rewrite of the function's
existing paths.

Tests, in the same module, covering every cell of the spec's own table - the table's four pane-
part kinds (marked, name, identifier-shaped, position) across its four context shapes (the
connection's own tab holding `target`; the connection's own tab, a different one; another
session's own tab; no context at all) - a session `work` with two tabs (the first holding one
other pane, the second holding `target`, with its own generated name) beside a sibling session
`other` with one tab and one pane, the same fixture the spec's own table was tried against:

- One test per context shape (four tests), each looping over the four pane-part kinds and
  asserting, independently able to fail per kind: marked, name and identifier-shaped all
  `Found` as `target` regardless of which of the four `(default_session, default_tab)` values
  the test passes - including the two that would, before this step, have changed the answer
  (the "different tab" and "another session's own tab" shapes) or refused it outright (no
  context at all) - and position always `Error::IncompleteTarget { needs: "tab", .. }`,
  regardless of context, including the one cell (position, no context at all) that already
  reads this way today by the coincidence the spec's own table names, so that cell's test
  passes for the right reason once this step lands, not by accident.
- A fifth test pinning the `NotFound`/`Ambiguous` shapes `resolve_pane_within_session` itself
  owns, not the context question: a name with no match in the session (`TargetNotFound`, empty
  candidates), a name shared by two panes of the named session (`TargetAmbiguous`, both
  listed), and an identifier-shaped part naming no real pane (`TargetNotFound`, empty
  candidates) - none of these needs more than one context shape, since the branch has already
  been shown not to read context by the four tests above.
- A sixth test for the spec's own normalisation, named in R2's text but not one of its table's
  sixteen cells: `work:.1` (an empty leading tab separator after an explicit session) reads
  exactly as `work:1` does - `split_pane_new`'s existing normalisation already turns a `.`
  with nothing before it into `tab_part: None`, so this is the same `session_part.is_some() &&
  tab_part.is_none()` branch reached a second, differently-spelled way; asserted directly against
  one of the four pane-part kinds (position is enough, since the normalisation happens before any
  kind is even read) rather than repeating all four.
- Negative control, stated and run: every one of these tests fails without this step's own
  branch (the function falls through to its existing, context-reading paths instead) - the task
  commits the sixteen-cell tests (and the sixth, normalisation test) first, against the
  unmodified function, and records them failing, before adding the branch that turns them green
  (`.claude/skills/testing/SKILL.md`, `.claude/rules/testing.md`: a bug is reproduced as a
  failing test, committed, before the fix).

Update `docs/spec/doc-2 - Spec-CLI.md` section 4 in the same change, written against the
section's own text as it reads on pull request 226's branch (`task/names-for-panes-nobody-
named/06-migrate-every-in-repo-target`, open, not yet merged, rewording this same section
wholesale to the tmux-style grammar) rather than against what is on `main` today - read
directly from that branch while writing this plan (`git show` against the pull request's own
head). If 226 has not merged by the time this task starts, the task confirms it first, or asks,
rather than building against a section that may still change under it.

Two edits to that section, once 226's own wording is the baseline:

- The "A part left out..." bullet currently reads "A `pane` target's own left-out tab comes
  from the context too... but only a name can do without a tab in context at all" with no
  carve-out for a session given explicitly - which is this spec's own gap (R2's "Not yet
  built"), stated in the CLI's own words rather than only the kernel's. Add the carve-out: when
  a session part is given explicitly and the tab part is not, the context is never consulted at
  all - the named session's own tabs, every one of them, are searched directly, by the same
  four-kind order (id, then name, then position - never, for position, since it needs a tab a
  session-only prefix cannot supply): a sigil or a name is found if it is anywhere in the named
  session; a position fails outright, naming `tab`, with no tab in context able to rescue it the
  way one could before.
- The partial-target table gains the shape it is missing: a row for `work:1` - now
  `IncompleteTarget` naming `tab`, not "position 1 of whatever tab the connection happens to be
  in" - and a row for `work:quirky-hopper` (or `work:@1a2b`, or `work:0000000c`) reading "the
  pane, anywhere in session `work`, never the caller's own context tab."

## Risks

- **C1, named in the spec: `work:1` stops resolving.** A position behind a session-only prefix
  answers something today, whenever the connection's own context tab happens to sit inside the
  named session - silently, and not necessarily the tab the caller meant. This step removes that
  answer outright, with no replacement syntax to reach "position 1 of session `work`" without
  also naming a tab. Nothing else this step changes removes a target that resolves today - the
  other three kinds only turn an existing failure into a success, or leave a failure a failure.
  This is the owner's own call, not a risk this plan can retire by writing the step more
  carefully.
- **Tab and session targets are confirmed unaffected, not merely assumed so.** A pane target's
  grammar (`[session:][tab.]pane`) can omit its tab part while still naming a session
  (`work:quirky-hopper`) - the shape R2 is about. A tab target's own grammar (`[session:]tab`,
  `split_tab_new`) has no equivalent: the one part a tab target can omit is the session, never
  the tab itself - `split_tab_new` already refuses an empty tab part as `InvalidTargetPath`, and
  there is no "session given, tab omitted" shape for a tab target the way there is one level
  deeper for a pane target's own tab part. `Tree::resolve_tab_path_new` is read in full and left
  untouched by this plan; its own tests (`an_explicit_tab_part_with_no_session_in_context_needs
  _a_session` and the sigil-behind-a-session tests named in R1's own proof above) keep proving
  the case that does exist for a tab - an explicit tab part with no session in context -
  unchanged.
- **Nothing in the repository today sends a session-only-prefixed pane target - checked, not
  assumed.** Searched for every hand-built target string that could be this shape: every
  `format!` joining two or three parts with `:`/`.` in `crates/app`, `crates/server`,
  `crates/steg` (`tests/cli_target_grammar.rs`'s `{session_id}:{tab_id}` and
  `{session_id}:{tab_id}.{pane_id}`, `crates/server/tests/dispatch/pane.rs`'s `"work:logs.1"`/
  `"work:logs.quirky-hopper"`, `crates/server/tests/dispatch/tab.rs`'s `"work:logs"`/`"work:@
  {hex}"`, `crates/server/src/dispatch/lookup.rs`'s `format!("{session}:{tab}.{pane}")`); every
  literal `work:`-prefixed string anywhere in the repository (`.rs` and `.md`) outside this
  intent's own documents. Every hit found is either a tab target (session and tab both explicit,
  unaffected - above) or a pane target with all three parts given explicitly. None omits the tab
  part while naming a session. The app and the capture tool build their own pane targets under
  the *old*, `/`-joined, untouched grammar, always as a full `session/tab/pane` triple, read
  directly: `crates/app/src/startup.rs:299,301` (`format!("{session_id}/{tab_id}")`, then
  `format!("{tab_target}/{pane_id}")`) and `crates/app/examples/capture_scenario/main.rs:187,194`
  (the same two-step join) - never this grammar, and never a session-only prefix. Nothing sends
  this shape today, so nothing besides what the table already tried needs to change its
  behaviour; the risk is entirely in C1's own, deliberate removal.
- **The riskiest part of this step is the kernel branch**, the one production code change.
  Its guard (`session_part.is_some() && tab_part.is_none()`) is checked directly against every
  call to `resolve_pane_path`/`resolve_pane_path_new` in `crates/kernel/src/target.rs`'s own test
  module - every one of them, read in full, not sampled: none passes a target string whose
  session part is given explicitly with no tab part, so the new branch cannot be reached by any
  test that exists before this step, and cannot silently change an answer the R1/R3/R4 run above
  already confirms. The server's own call site (`crates/server/src/dispatch/lookup.rs`'s
  `resolve_pane_str`, lines 287-312) hands the kernel `context.default_session`/
  `context.default_tab` unchanged and does nothing of its own before dispatch, so nothing
  server-side pre-empts or needs to change for this fix. The doc-2 edit depends on pull request
  226's own wording landing first; if it changes before this task builds, the task re-reads the
  merged section rather than applying a diff written against its pre-merge text.

## Proof

- **R1**: the twelve tests named above, through the one `just check`/`just test` run this task's
  own kernel change already triggers (`.claude/rules/testing-rust.md`'s diff-based selection
  picks up `crates/kernel` once the branch below is added), all passing.
- **R2**: the sixteen table cells, the fifth test's three cases, and the sixth (empty-leading-
  separator) test, in `crates/kernel/src/target.rs`, each shown failing before the branch and
  passing after, through that same run - plus a person reading the two edited passages of
  `docs/spec/doc-2 - Spec-CLI.md` section 4 against R2's own words and confirming they agree,
  since no tool checks a spec document's prose against another's.
- **R3**: the seven tests named above, same run, all passing.
- **R4**: the one test named above, same run, passing.
