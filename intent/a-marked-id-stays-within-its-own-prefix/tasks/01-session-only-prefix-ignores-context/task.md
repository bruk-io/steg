---
kind: task
step: 1
delivers: [R1, R2, R3, R4]
size: 3
---
# Task: kernel: a session-only prefix on a pane target stops reading the caller's context

This is plan step 1 (`intent/a-marked-id-stays-within-its-own-prefix/plan.md`), its only step. It
delivers all four of the spec's requirements (`intent/a-marked-id-stays-within-its-own-prefix/
spec.md`): R1, R3 and R4 are already built on `main` and this task only re-confirms them by
re-running their own named tests and posting the result; R2 is the one requirement this task
actually builds.

## Preconditions - check before starting, not recorded by `asdlc`

1. Pull request 226 (`task/names-for-panes-nobody-named/06-migrate-every-in-repo-target`) must
   be merged: `gh pr view 226 -R bruk-io/steg --json state` must print `"state": "MERGED"`. This
   task's own edit to `docs/spec/doc-2 - Spec-CLI.md` section 4 (below) is written against that
   section as 226 leaves it, not as it reads on `main` before 226 merges. If 226 is still open,
   wait; do not start, and do not guess at its wording from this task's own quotations of it.
2. No other open pull request may be touching `crates/kernel/src/target.rs` when this task
   starts: `gh pr list -R bruk-io/steg --search "crates/kernel/src/target.rs in:body"` and a look
   at `asdlc task list names-for-panes-nobody-named` for any task of that intent with an open
   pull request. Two of that intent's own tasks will eventually touch this same file or its
   callers - `13-nothing-takes-a-target-string-apart` (adds a `pub` wrapper around
   `split_pane_new` and fixes `crates/server/src/connection.rs::parse_target_pane_id`; `ready`,
   not yet started as of this writing) and `07-remove-the-slash-form` (deletes the `_old` module
   and the `if part.contains('/')` dispatch branches in `resolve_session`/`resolve_client`/
   `resolve_tab_path`/`resolve_pane_path`; `waiting` on task 13 and `a-window-to-work-in`'s task
   `03-attach-and-draw-every-pane`, as of this writing). **This task goes before both, not after
   and not rebased on them.** Neither touches the lines this task changes: task 13 touches
   `split_pane_new`'s own signature (adding a wrapper beside it, not inside
   `resolve_pane_path_new`) and a different file entirely; task 07 touches the `_old` module and
   the dispatch branches inside `resolve_session`/`resolve_client`/`resolve_tab_path`/
   `resolve_pane_path` (the public wrappers), never `resolve_pane_path_new`'s own body, which is
   the only function this task edits. Task 07 is also `waiting` on a task of a different intent
   that may take a long time to land - making this task wait on it too would be a needless,
   open-ended delay for a change that does not touch the same lines. If either task has since
   opened a pull request that does touch the exact lines this task changes, rebase onto it
   instead of waiting; otherwise proceed.

## What to build

### The kernel branch (R2)

`crates/kernel/src/target.rs`'s `Tree::resolve_pane_path_new` (currently lines 635-711) resolves
a pane target's own tab the same way for every shape of target: an explicit tab part, or
`default_tab` when the target left the tab out entirely - before ever looking at the pane part's
own shape. Add the one case that must stop doing that.

Immediately after the existing `eligible_for_r6_fallback` computation (currently ending around
line 655) and before the existing `let session_id = match session_part { ... }` block (currently
line 662), add:

```rust
// R2 (a-marked-id-stays-within-its-own-prefix): a session part was given
// explicitly and the tab part was not - the caller's own context
// (`default_tab`) is never consulted; the named session itself is the
// whole of the scope.
if let Some(part) = session_part
    && tab_part.is_none()
{
    let session_id = self.resolve_session(part)?;
    let session = self
        .session(session_id)
        .ok_or(Error::SessionNotFound(session_id))?;
    return resolve_pane_within_session(session, pane_part);
}
```

This is the only one of `split_pane_new`'s four `(session_part, tab_part)` shapes not already
handled by the function's existing path: neither part given is already R1/R3's scope-free sigil
or R6's whole-server name search (the `no_prefix_at_all` branches above this one); a tab part
given, with or without a session, already resolves the session then the tab exactly as a full
target does (the existing code below this new branch, untouched). `no_prefix_at_all` and
`eligible_for_r6_fallback` are both unconditionally `false` whenever this new branch's own guard
is `true` (both require `session_part.is_none()`), so nothing above it needs to change, and
nothing below it is reached for this one shape any more.

Add a new free function, `resolve_pane_within_session`, beside `resolve_tab_within` (its closest
analogue: both resolve a part against one session's own tabs once a session has already
resolved, this one one level deeper, across every pane of every one of that session's tabs
rather than one tab's own panes):

```rust
/// Resolves a pane part against one session's own tabs, flattened
/// together - the session-only-prefix shape R2 adds
/// (`a-marked-id-stays-within-its-own-prefix`): `session_part` was given
/// explicitly and `tab_part` was not, so the caller's own context is
/// never consulted and the named session itself is the whole of the
/// scope. Checked in the same order every other pane part already is -
/// identifier-shaped before the all-ASCII-digit position guard, so the
/// two can never overlap (`names-for-panes-nobody-named.R2`'s own length
/// guard, unchanged).
///
/// # Errors
///
/// Returns [`Error::TargetNotFound`] (empty candidates) if a sigil's hex
/// does not parse, or names no pane of this session, or an unmarked
/// identifier-shaped part names no pane of it, or no pane of it has the
/// given name; [`Error::TargetAmbiguous`] if more than one pane of it
/// shares the given name; or [`Error::IncompleteTarget`] (naming `"tab"`)
/// if the part is a position - a session-only prefix never supplies the
/// one tab a position needs to be counted within.
fn resolve_pane_within_session(session: &Session, part: &str) -> Result<PaneId, Error> {
    let panes = || session.tabs().iter().flat_map(Tab::panes);

    if let Some(hex) = part.strip_prefix('@') {
        return pane_by_id(panes(), hex);
    }

    if crate::label::looks_like_a_full_identifier(part) {
        return panes()
            .find(|pane| pane.id().to_string() == part)
            .map(Pane::id)
            .ok_or_else(|| Error::TargetNotFound {
                part: part.to_string(),
                candidates: Vec::new(),
            });
    }

    if part.len() < 8 && part.chars().all(|c| c.is_ascii_digit()) {
        return Err(Error::IncompleteTarget {
            part: part.to_string(),
            needs: "tab",
        });
    }

    let matches: Vec<&Pane> = panes()
        .filter(|pane| crate::label::eq_ignoring_case(pane.name(), part))
        .collect();
    match matches.len() {
        0 => Err(Error::TargetNotFound {
            part: part.to_string(),
            candidates: Vec::new(),
        }),
        1 => Ok(matches[0].id()),
        _ => Err(Error::TargetAmbiguous {
            part: part.to_string(),
            candidates: matches
                .iter()
                .map(|pane| Candidate {
                    id: pane.id().to_string(),
                    label: Some(pane.name().to_string()),
                })
                .collect(),
        }),
    }
}
```

`pane_by_id` is already generic over any `IntoIterator<Item = &Pane>`, so it needs no change to
take the flattened `session.tabs().iter().flat_map(Tab::panes)` instead of a single tab's
`panes()`. No new `Error` variant: every arm reuses `TargetNotFound`/`TargetAmbiguous`/
`IncompleteTarget` exactly as the rest of the file does.

### The kernel tests (R2)

In `crates/kernel/src/target.rs`'s own `#[cfg(test)]` module, add a fixture mirroring
`tree_with_decimal_and_hex_letter_panes`'s own style - a session `work` with two tabs (its first,
`home`, holding one plain pane; its second, `logs`, holding the pane every test below tracks,
called `target`, with its own generated name - leave it unlabelled so `Pane::name` is its
generated name) and a sibling session `other` with one tab and one pane - and these six tests,
by name:

- `a_session_only_prefix_ignores_context_when_the_context_tab_holds_the_pane` -
  `default_session: Some(work)`, `default_tab: Some(logs_tab)` (the context's own tab is the one
  that really holds `target`). Loop over the four pane-part kinds for `work:<part>` - `@<target's
  hex id>`, `target`'s own generated name, `target`'s own full id string unmarked, and `"1"` - and
  assert, independently per kind: the first three `Found(target)`, the fourth
  `Error::IncompleteTarget { needs: "tab", .. }`.
- `a_session_only_prefix_ignores_context_when_the_context_tab_is_a_different_one` - same four
  parts, `default_tab: Some(home_tab)` instead (the context's own tab is really `work`'s *other*
  tab) - same four assertions, unchanged: before this task, the marked, name and identifier-
  shaped kinds would have failed here (scoped to the wrong tab); after it, all three still find
  `target`, because context is no longer read at all.
- `a_session_only_prefix_ignores_context_when_the_context_tab_belongs_to_another_session` - same
  four parts, `default_session: Some(other)`, `default_tab: Some(other's own tab)` - same four
  assertions, unchanged: before this task, the marked kind would have failed with `TabNotFound`
  naming the *context's* tab id (an id the caller never typed); after it, unaffected.
- `a_session_only_prefix_ignores_context_when_there_is_no_context_at_all` - same four parts,
  `default_session: None`, `default_tab: None` - same four assertions, unchanged: before this
  task, the marked, name and identifier-shaped kinds would have failed with `IncompleteTarget`
  naming `"tab"`; after it, found. The position cell here is the one of the sixteen that already
  reads `IncompleteTarget` naming `"tab"` today, by the coincidence the spec's own table names
  (`intent/a-marked-id-stays-within-its-own-prefix/spec.md`, R2's own table) - assert it anyway,
  so it is pinned for the right reason once this branch exists, not merely by accident of the
  code this task replaces.
- `a_session_only_prefix_name_and_identifier_searches_report_honest_not_found_and_ambiguous` -
  three independent assertions against `resolve_pane_within_session`'s own error shapes, not the
  context question (any one context - `Some(work)`/`None` is enough, since the four tests above
  already prove context is not read): `work:nonsense` (a name matching no pane of `work`) is
  `TargetNotFound` with empty candidates; a second pane minted in `work`'s other tab given the
  same generated name as `target` (forced directly, the way
  `resolve_pane_by_name_anywhere_answers_ambiguous_if_the_uniqueness_guarantee_is_ever_broken`
  already forces its own collision, since the real mint and the label-collision check both
  refuse this) makes `work:<that name>` `TargetAmbiguous` listing both; an identifier-shaped
  part that names no real pane anywhere (eight zeroes-and-a-letter, or any string
  `crate::label::looks_like_a_full_identifier` accepts and nothing mints) is `TargetNotFound`
  with empty candidates.
- `a_session_only_prefix_with_an_empty_leading_tab_separator_reads_the_same_as_no_separator` -
  `work:.1` (an empty leading tab separator after an explicit session) must read exactly as
  `work:1` does: `split_pane_new`'s own normalisation already turns a `.` with nothing before it
  into `tab_part: None`, so this reaches the same new branch a second, differently-spelled way.
  One pane-part kind (position) is enough to prove it, since the normalisation happens before any
  kind is even read: assert `Error::IncompleteTarget { needs: "tab", .. }`, the same as plain
  `work:1`.

**Negative control, required and run, not merely described:** commit all six tests first,
against the function exactly as it reads on `main` today (no new branch, no new helper) - every
one of them must fail, and for the right reason (the old `default_tab`-reading path answering
differently, not a typo in the test itself). Post that failing run on the pull request. Then add
the branch and the helper above; all six must now pass. Post that run too, at the same final
commit, per the testing skill's own recording rules (`.claude/skills/testing/SKILL.md`,
`.claude/rules/testing.md`).

### Confirming R1, R3 and R4, not rebuilding them

No file change for these three; they are already built on `main` (the grammar task's own
decision 1, 2026-12-21, pull request 213). Re-run their own named tests, already in
`crates/kernel/src/target.rs`, as part of the one `just check`/`just test` run this task's own
kernel change already triggers, and post that result on the pull request as these three
requirements' own evidence, naming each test:

- **R1** (twelve): `a_sigil_marked_pane_with_no_prefix_is_found_anywhere_on_the_server_ignoring_context`,
  `a_sigil_marked_tab_with_no_prefix_is_found_anywhere_on_the_server_ignoring_context`,
  `a_sigil_marked_session_is_found_by_raw_id`, `a_sigil_marked_client_is_found_by_raw_id`,
  `a_sigil_marked_pane_with_no_prefix_resolves_with_no_context_at_all`,
  `a_sigil_marked_tab_with_no_prefix_resolves_with_no_context_at_all`,
  `a_sigil_marked_pane_behind_a_correct_explicit_session_and_tab_succeeds`,
  `a_sigil_marked_pane_behind_a_correct_session_but_a_different_tab_is_not_found`,
  `a_sigil_marked_tab_behind_a_correct_session_but_a_different_session_is_not_found`,
  `a_sigil_marked_tab_behind_a_session_that_does_not_exist_fails_there`,
  `a_sigil_marked_pane_behind_a_session_that_does_not_exist_fails_there`,
  `a_malformed_sigil_is_not_found_never_invalid_target_path`.
- **R3** (seven): `both_identifier_shapes_need_a_tab_with_no_context_at_all`,
  `both_identifier_shapes_need_a_tab_with_a_session_but_no_tab_in_context`,
  `both_identifier_shapes_are_found_when_the_pane_is_in_the_scoped_tab`,
  `both_identifier_shapes_are_truthfully_not_found_when_the_pane_is_in_another_tab`,
  `looks_like_a_full_identifier_matches_label_validates_own_boundary`,
  `resolve_pane_path_never_tries_the_r6_fallback_for_an_all_digit_part`,
  `an_explicit_tab_part_with_no_session_in_context_needs_a_session`.
- **R4** (one): `an_empty_leading_dot_reads_the_same_as_a_bare_name`.

### The CLI spec (R2)

`docs/spec/doc-2 - Spec-CLI.md` section 4, "Targets", once pull request 226 has merged (the
precondition above) - read the section as it actually lands on `main`, not as quoted here, since
wording can shift between a plan being written and a pull request merging. Two edits:

1. The bullet beginning "A part left out, for the level it is missing, comes from the context"
   currently treats every pane target whose tab part is left out the same way - "comes from the
   context too... but only a name can do without a tab in context at all" - with no carve-out for
   a session given explicitly. Add one: when a session part is given explicitly and the tab part
   is not, the context is never consulted at all - the named session's own tabs, every one of
   them, are searched directly, by the same order this section's first bullet already gives (id,
   then name, then position - never, for position, since it needs a tab a session-only prefix
   cannot supply): a sigil or a name is found if it is anywhere in the named session; a position
   fails outright, naming `tab`, with no tab in context able to rescue it the way one could
   before.
2. The partial-target table gains two rows: one for `work:1` reading "`IncompleteTarget`, naming
   `tab` - a session-only prefix never supplies the one a position needs," replacing any reading
   that answers a specific pane; one for `work:quirky-hopper` (or `work:@1a2b`, or
   `work:0000000c`) reading "the pane, anywhere in session `work`, never the caller's own context
   tab."

## Out of scope

- The old `/`-joined grammar (`crates/kernel/src/target.rs`'s `_old` module and functions,
  `resolve_old`, `split_path_old`) - untouched. Its own removal is task
  `names-for-panes-nobody-named/07-remove-the-slash-form`, not this task.
- Tab and session targets. `Tree::resolve_tab_path_new`'s own grammar (`[session:]tab`,
  `split_tab_new`) has no "session given, tab omitted" shape to begin with - the one part a tab
  target can omit is the session, never the tab itself - so there is nothing for this task to
  change there, and nothing in this task touches `resolve_tab_path_new`, `resolve_session` or
  `resolve_client`.
- The app (`crates/app/src/startup.rs`'s `attach_target`, `crates/app/examples/
  capture_scenario/main.rs`'s `pane_target`) and the capture tool. Both build full
  `session/tab/pane` triples under the old, untouched `/`-joined grammar today, never this
  grammar and never a session-only prefix - confirmed directly
  (`crates/app/src/startup.rs:299,301`, `crates/app/examples/capture_scenario/main.rs:187,194`),
  not assumed - so neither needs a change for this task and neither is touched by it.
- Anything server-side: `crates/server/src/dispatch/lookup.rs::resolve_pane_str` already hands
  the kernel `context.default_session`/`context.default_tab` unchanged and does nothing of its
  own before dispatch - no change needed or made there.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- Both preconditions are checked and posted on the pull request before any code is written: pull
  request 226 merged, and no other open pull request touching `crates/kernel/src/target.rs`.
- The six named tests above are committed first, against the unmodified function, and that
  failing run is posted on the pull request.
- `Tree::resolve_pane_path_new` gains the one new branch (`session_part.is_some() &&
  tab_part.is_none()`) and the new free function `resolve_pane_within_session`, exactly as
  specified above - confirmed by reading the diff, not assumed - and all six tests now pass, that
  run posted on the pull request at the same final commit as the failing one.
- The twenty tests named under "Confirming R1, R3 and R4, not rebuilding them" all pass in that
  same run, posted as their own evidence for R1, R3 and R4.
- `docs/spec/doc-2 - Spec-CLI.md` section 4 carries both edits above, written against the section
  as pull request 226 actually left it on `main`, not against any earlier draft of it.
- Nothing under "Out of scope" above is touched - confirmed by reading the diff's own file list.
- No image owed: nothing drawn changes.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
