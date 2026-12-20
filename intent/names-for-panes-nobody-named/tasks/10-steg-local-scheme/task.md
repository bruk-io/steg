---
kind: task
step: 10
delivers: [R8]
depends: [05-new-parser-beside-the-old]
size: 2
---
# Task: kernel: accept steg://local/ wherever a target is read

## What to build

This is plan step 10. Depends on the new-parser task (the four entry points' own new-grammar
branch must already exist to extend); independent of the migration and removal tasks otherwise
- `steg://` only ever wraps the new grammar, so it has nothing to attach to before that task, but
needs neither the migration nor the removal of the old form finished first.

`crates/kernel/src/target.rs` - a small private helper, `fn strip_local_scheme(s: &str) -> &str`
(`s.strip_prefix("steg://local/").unwrap_or(s)`), called at the very start of each of the four
top-level entry points the new-parser task already names (`Tree::resolve_session`, `Tree::
resolve_client`, `Tree::resolve_tab_path`, `Tree::resolve_pane_path`), in their new-grammar
branch only (a `steg://`-wrapped target is never old-grammar) - before anything else in that
branch, including the `@`-sigil check, so `steg://local/@1a2b` and `@1a2b` are the same input
past this point. This plan places the logic in the kernel, reached through these four functions
specifically because they are the complete set of places a whole target string (as opposed to
one already-split part) first arrives - no bullet in the spec's own "where the code changes"
list names a home for this at all, so this placement is the plan's own choice, not a literal
instruction.

**Spec passage for this task.** `docs/spec/doc-2 - Spec-CLI.md` section 4 is where
`steg://local/` is documented. If the migration task has already landed by the time this task
starts, section 4 already documents this form as part of its own wholesale reword - add nothing
further. If the migration task has not yet landed, add a narrow addition to section 4 naming the
`steg://local/<target>` form (the same "narrow edit ahead of the wholesale reword" pattern the
label-rules task already uses for its own one-bullet edit) - the migration task's later
wholesale reword will subsume it.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- One unit test per row of the partial-target table (nine rows: `work`; `logs` or `2`; `:2`;
  `work:logs`; `quirky-hopper`; `2` or `.2`; `2.1`; `1:2.1`; `work:logs.quirky-hopper`), each
  wrapped as `steg://local/<that row's string>`, round-trips to the same id a bare equivalent
  target would, through each of the four entry points at least once.
- A test proves a target with *no* `steg://local/` prefix is completely unaffected (the strip is
  a no-op).
- A test proves a malformed scheme (`steg://other-host/...`, `steg:/local/...`) is read as
  literal target text, almost always `NotFound`, rather than specially rejected.
- `docs/spec/doc-2 - Spec-CLI.md` section 4 documents `steg://local/<target>`, either because
  this task adds the narrow addition described above, or because the migration task's own
  wholesale reword already covers it (check which, before editing, to avoid writing it twice).
- Negative control, posted on the pull request: with `strip_local_scheme` disabled by a scratch
  edit (or its call sites removed), the nine round-trip tests fail; restored to the final
  commit, they pass.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
