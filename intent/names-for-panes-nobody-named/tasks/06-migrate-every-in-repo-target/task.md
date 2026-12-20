---
kind: task
step: 6
delivers: []
depends: [05-new-parser-beside-the-old]
size: 3
---
# Task: migrate every in-repository / target to the tmux-style form

## What to build

This is plan step 6, the second of the three grammar tasks, landing immediately after the task
that added the new parser and immediately before the task that removes the old one - back to
back, nothing else merged between them. Groundwork, no requirement number of its own: R1 is not
true until the next task actually removes the old path; this task only stops using it anywhere
in the repository's own code, with no behaviour change of its own. Depends on the previous task:
the new form must already be accepted before anything here emits it.

Move every hand-built `/`-joined target string in the repository to `:`/`.`, with no change in
what it means - a literal-text edit only, proven unchanged by re-running each site's own
existing assertions:

- `crates/app/src/startup.rs`: `format!("{session_id}/{tab_id}")` → `format!("{session_id}:
  {tab_id}")`; `format!("{tab_target}/{pane_id}")` → `format!("{tab_target}.{pane_id}")`;
  `json!(format!("{session_id}/{new_tab_id}"))` → `json!(format!("{session_id}:
  {new_tab_id}"))` (inside `resolve_pane`'s stale-pane branch). Confirm the exact lines by
  searching the file rather than trusting any line number written down earlier - this is the
  one and only app change in this whole intent.
- `crates/server/src/dispatch/lookup.rs`'s own test module, and `crates/server/tests/attach.rs`,
  `pane_environment.rs`, `events.rs`, `pane_page.rs`, `pane_send.rs`, `pane_wait.rs`,
  `pane_capture.rs`, `routing.rs`.
- `crates/steg/tests/cli_output_formats.rs::full_pane_path`, `cli_api_call.rs`, and
  `crates/steg/tests/cli_terminal_context.rs` - **this last file also builds one ordinary
  `/`-joined positional target** (unrelated to the `STEG_*` environment-variable behaviour the
  file is otherwise about), which gets the same mechanical fix every other file in this list
  does.

`docs/spec/doc-2 - Spec-CLI.md` section 4 is reworded wholesale here (not in the previous task,
which built the behaviour, or the next one, which removes the old form): the grammar block, the
bullet list (folding in the earlier label-rules task's already-widened label-ban bullet), the
partial-target table (copied from the spec's own Design section), the `@` sigil and
`steg://local/` forms, and the per-parameter help sentence a later, independent task adds in
code (name it here since it shares this section; that later task does not itself edit this
document - see its own "What to build"). If the `steg://local/` task has already landed with its
own narrow addition to section 4 by the time this task starts, this wholesale reword simply
subsumes it - write the final text correctly rather than layering a second edit. The reword
describes the *target* state (new grammar, `/` gone) even though, until the next task lands, the
server underneath still quietly accepts `/` too.

**Build-mismatch note, restated for this task specifically:** after this task, the app and every
CLI/test fixture emit only the new form. A server built before the previous task cannot parse it
at all - it fails cleanly (`NotFound`/`InvalidTargetPath`), never a crash or a wrong pane acted
on. The owner restarts the server when taking a build at or after this task, unless the server
already running is itself at or after the previous task (which already understands both forms).

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `just check` passes on every touched file's own existing suite with no behaviour assertion
  changed - only the literal target strings.
- A repository-wide search for a hand-built `/`-joined target (`format!("{...}/{...}")`-shaped,
  and a literal `"/"` inside a `json!(...)` target) finds nothing outside
  `crates/kernel/src/target.rs`'s `_old` code and that code's own tests, posted on the pull
  request as the mechanical proof the migration is complete.
- `docs/spec/doc-2 - Spec-CLI.md` section 4 is reworded wholesale as described above.
- `crates/steg/tests/cli_terminal_context.rs`'s one ordinary target site is migrated alongside
  everything else, without reopening its `STEG_*` environment-variable behaviour.
- No negative control is owed: this task changes no mechanism, only literal target strings, and
  re-runs each touched site's own existing assertions unchanged - the grep above is the proof
  that nothing was missed, not a mechanism to disable and restore.
- No image owed: nothing drawn changes. The one `crates/app/src/startup.rs` edit is three
  target-string literals, not a visual change.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
