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
  one and only app change in this whole intent. **Naming trap, read today's file before
  editing:** the variable at (today's) line 427, `let pane_target = format!("{session_id}/
  {tab_id}")`, is misnamed - it holds a two-part *tab* target (`resolve_pane`'s own `pane.list`
  call, scoped by session and tab, not a three-part pane path) and migrates to `format!
  ("{session_id}:{tab_id}")`, the same two-part substitution as every other tab target in this
  list. Do not "complete" it into a three-segment path; the variable's name is just stale from
  an earlier draft of this function, confirmed by reading `resolve_pane`'s own body.
- `crates/app/examples/capture_scenario/main.rs`: `format!("{session_id}/{tab_id}")` (building
  `tab_target`) and `format!("{tab_target}/{pane_id}")` (building `pane_target`) - the capture
  tool's own startup sequence hand-builds a target exactly the way the app's does, and was left
  off this task's own file list and the intent's `spec.md`/`plan.md` alike; found by the search
  below, not by either document naming it. Confirm with `just capture-scenario echoed-keys` and
  `just capture-scenario scrollback` before and after (see "Amended 2026-12-21" below).
- `crates/server/src/dispatch/lookup.rs`'s own test module (six `format!` sites); the `#[cfg(test)]`
  modules of `crates/server/src/connection.rs` (`new_pane_path`'s own helper) and `crates/server/
  src/runtime/attach.rs` and `crates/server/src/runtime/input.rs` (each builds a busy/other-session
  target for their own "another pane is flooded" tests) - all four are production-crate `src/`
  files with their own unit-test modules, not `tests/` integration files, which is why none of
  them was on this task's original list; and `crates/server/tests/attach.rs`, `pane_environment.rs`,
  `events.rs`, `pane_page.rs`, `pane_send.rs`, `pane_wait.rs`, `pane_capture.rs`, `routing.rs`.
- `crates/steg/tests/cli_output_formats.rs::full_pane_path`, `cli_api_call.rs`, `crates/steg/tests/
  server_start.rs` (also missing from the original list), and `crates/steg/tests/
  cli_terminal_context.rs` - **this last file builds *two* ordinary `/`-joined positional
  targets, not the one this task's text previously said**: `RealPane::path()` (its own three-part
  pane path, used by the `STEG_PANE`-context test at the end of the file) and a second, separate
  inline `format!("{session_id}/{tab_id}")` inside `new_pane_running`'s own setup, for a `pane
  list` call. Neither is the `STEG_*` environment-variable behaviour the file is otherwise about
  (that behaviour sets each of `STEG_SESSION`/`STEG_TAB`/`STEG_PANE` to a bare id, never a
  `/`-joined string) - both get the same mechanical fix every other file in this list does.
- Optional, cosmetic, found by the second search command below but not required for correctness:
  `crates/sdk/src/description/request.rs::a_valid_request_using_every_kind_is_accepted`'s
  `("to", json!("work/2/logs"))`. This is a schema-validation test (`validate` only checks a
  `Target`-kind parameter is *a string*, never its grammar) - the literal never reaches a parser,
  so leaving it as `/`-shaped does not make the test wrong. Migrate it anyway, for the same
  reason the search below should find nothing unexpected afterward: `("to", json!("work:2.logs"))`.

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

## Amended 2026-12-21 (orchestrator, before this task is built)

**(1) The file list above replaces this task's original one outright - re-run the search, don't
trust either list.** The previous parser task's own review rounds added tests after this task's
file list was first written (the dedicated old-form regression tests, below), so the repository
has moved under this task's own text. Re-run, against `origin/main` at the time this task
starts, both of:

```
rg -nE 'format!\("[^"]*\{[^}]*\}[^"]*/[^"]*"' crates/
rg -nE 'json!\("[^"]*/[^"]*"\)' crates/
```

The first finds every `format!`-built target (and catches a literal-digit segment too, such as
`format!("{session_id}/1/1")`, which a narrower `\{...\}/\{...\}` pattern misses); the second
finds a literal `/` inside a bare `json!("...")` string with no `format!` at all. Expect, and
ignore, exactly these non-target hits the two commands also surface: `crates/server/src/
login_env.rs`'s own `format!("echo {marker}; exec /usr/bin/env -0")` (a shell command, not a
target) and `crates/steg/tests/login_environment.rs`'s `format!("{}/custom-bin", ...)` (a
filesystem path); `json!("/tmp")` (a `cwd` parameter) and `json!("a/b")` (a label-validity test)
wherever either appears. Every other hit is a real site - either one this task's own file list
above now names, or one of the three deliberate exceptions below.

**(2) Three sites must stay `/`-shaped - do not migrate them, and say so on the pull request
if the search finds them (it will):** these are the dedicated old-form regression tests the
previous task's own review rounds added specifically to prove the old grammar still resolves
during this transition window, parallel to (not inside) `crates/kernel/src/target.rs`'s own
`_old` code and its tests (already excepted by this task's "Done when", below, and itself
holding two more regression tests of this same kind - `every_existing_slash_shaped_target_
still_resolves_exactly_as_today` and `a_target_containing_both_a_slash_and_a_colon_is_read_as_
old_grammar` - neither named `_old` but both exercising it through the public wrapper, so both
also stay as they are):

- `crates/server/tests/dispatch/pane.rs::pane_show_still_resolves_the_old_slash_shaped_target`
- `crates/server/tests/dispatch/tab.rs::tab_show_still_resolves_the_old_slash_shaped_target`
- `crates/steg/tests/cli_target_grammar.rs::an_old_slash_shaped_target_still_resolves_through_
  the_real_cli`

Migrating any of these would not be a text edit at all - it would delete the one thing each
test exists to prove, one task early. They stay slash-shaped until the task after this one
removes `_old` and the old grammar outright; that task's own text should name them for removal
or retirement at that point, not this one.

**(3) What a migrated target becomes: never `@`, always the full chain of unmarked ids, joined
by `:`/`.` in place of `/`.** Every hand-built site in the list above already holds a complete,
correctly-nested chain of real ids - a session that really contains the tab, a tab that really
contains the pane - because the code that builds it just created or just looked up each one in
order. An **unmarked** full identifier already matches by id (kind 1 of the per-part matcher,
`crates/kernel/src/target.rs`) at whatever level it is given, scoped to exactly the candidates
that level's own prefix resolved to - the same walk the `/` form does today, one separator
swapped for another:

- a tab target: `{session}/{tab}` → `{session}:{tab}`
- a pane target: `{session}/{tab}/{pane}` → `{session}:{tab}.{pane}`

No part is marked with `@`. Marking one would not be wrong by the grammar's own rule (decision 1
of the previous task's plan: a sigil-marked part behind an explicit prefix still has to resolve
*within* that prefix, so `@{session}:@{tab}.@{pane}` is legal) - but it buys nothing here, since
every part already has its real prefix in hand and an unmarked id matches it exactly the same
way. `@` earns its keep only where a part must be found *without* its prefix - R3's genuinely
scope-free case - which is never this task's situation: nothing on the list above resolves a
target with only a leaf id and no idea which tab or session it is really in. (If some future
hand-built site ever is in that position - knowing only a pane's raw id, not its tab - the
right form there is the bare sigil alone, `@{pane}`, with no prefix at all; no site on today's
list is.)

**(4) Coordination with the window work, checked rather than assumed.** `crates/app/src/
startup.rs` is also about to be rewritten by `a-window-to-work-in`'s task `03-attach-and-draw-
every-pane`, which carries a typed `steg_sdk::PaneId` from the layout instead of parsing one back
out of a target string. Checked directly, both ways:

- Task 03 is `claimed` but has written no code yet - its own task document records that its
  builder "was started and ... correctly stopped before writing any code" once a connection-
  sharing defect was found underneath it, and sibling task `26-one-connection-many-panes`
  (also `claimed`) was cut to fix that defect first; task 03 may not resume until task 26 is
  `done` (`asdlc task list`). There is no in-flight diff on `startup.rs` to collide with today.
- Task 26's own analysis (its task document, read directly) confirms `Writer::new` keeps taking
  `tab_target: String` and `pane_target: String` for the life of the struct - the strings this
  task edits keep being built and passed the same way after task 26 lands; task 26 does not make
  this task's edit moot.

This task's own `startup.rs` edit is three string literals; land it before window task 03
resumes writing code if the timing allows, so task 03 starts from the new form directly rather
than rebasing a parsing rewrite across a separate grammar edit. If the two land in the other
order instead, whichever merges second takes a plain merge - `startup.rs`'s hunks here are
narrow literal-text changes, not a structural rewrite, so there is nothing for either side to
resolve beyond the usual line-level merge.

**(5) Proof: the capture tool's own two deterministic scenarios, byte-identical.** Since
`crates/app/examples/capture_scenario/main.rs` is now on this task's own file list (and the
capture tool's targets therefore change too, even though the app's drawn output does not), run
`just capture-scenario echoed-keys` and `just capture-scenario scrollback` once before this
task's edits and once after, at the same commit on either side of the diff, and confirm every
deterministic still each scenario produces is byte-identical before and after - the mechanical
proof, parallel to the repository-wide search, that swapping the capture tool's own target
strings changed nothing it draws. Post both runs' pass/fail and the still-comparison method
(for example `cmp` or a checksum per file) on the pull request.

**(6) The migration is complete except for five named exceptions, each with its own reason and
owner - checked directly against pull request 226's own evidence comment, not assumed.** A
third search, over and above the two in point (1), finds where a target string is taken apart
again rather than built - the two searches above only find construction:

```
rg -n "rsplit\('/'\)|split\('/'\)|splitn\(.*'/'|rsplitn\(.*'/'|split_once\('/'\)|rsplit_once\('/'\)|strip_prefix\('/'\)|strip_suffix\('/'\)" -g '*.rs' crates/
```

Re-run at this task's own final commit, this finds exactly six lines (this search matches a
split call, not a call chain, so the three dedicated regression tests named in point (2) above
do not appear here at all - they build their target with `format!`, which is what point (1)'s
two searches already match them by; this search is a different, narrower list, of every site
that takes a target apart rather than builds one). One of the six is named non-target noise,
parallel to point (1)'s own list: `crates/kernel/src/terminal.rs`'s `steg://`-style URI's own
host/path split (`after_scheme.split_once('/')`), nothing to do with a session/tab/pane target.
The other five are every one of today's real exceptions:

- `crates/kernel/src/target.rs`'s `_old` code (its own `split('/')`, inside `split_path_old`) and
  `crates/server/src/dispatch/lookup.rs`'s matching `if ... contains('/')` branch - the old
  grammar's own structural code, untouched by design until the task after this one deletes it.
  Owner: task `07-remove-the-slash-form`.
- `crates/app/src/window.rs::pane_id_from_target`, reading a target's pane id as the last
  `/`-separated segment: fed by `crates/app/src/startup.rs`'s `attach_target` and
  `crates/app/examples/capture_scenario/main.rs`'s `pane_target`, both therefore also left
  `/`-shaped (found running `just capture-scenario echoed-keys`/`scrollback`, which panicked at
  `window.rs`'s own `.expect(...)` once migrated - not by either search). Owner:
  `a-window-to-work-in`'s task `03-attach-and-draw-every-pane`, whose own "Amended 2026-12-21"
  removes `pane_id_from_target` and its test module outright and carries a typed
  `steg_sdk::PaneId` from the layout instead, so nothing in `crates/app` parses one back out of
  a string at all.
- `crates/server/tests/attach.rs`'s `new_pane_path` (and the `tab_path_of` that consumes it),
  left `/`-shaped because migrating them breaks this file's own
  `detaching_a_pane_that_already_closed_still_releases_the_stream`: that pane path also reaches
  `pane.detach` after the pane has already closed, which falls back to
  `crates/server/src/connection.rs::parse_target_pane_id` once the tree can no longer resolve it
  normally - a defect in that function (it reads a target's pane id the same way
  `pane_id_from_target` does, and fails the same way on a `:`/`.`-joined, a marked, or a
  bare-name target) that predates this task and is reachable today, not opened by this
  migration. Owner: task `13-nothing-takes-a-target-string-apart`, which fixes
  `parse_target_pane_id` first, with its own failing test, then migrates this one fixture.

Posted on the pull request: this search's own output, so a reviewer can check nothing else,
outside these six lines, takes a target string apart.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `just check` passes on every touched file's own existing suite with no behaviour assertion
  changed - only the literal target strings.
- Both repository-wide searches in "Amended 2026-12-21" point (1) above are re-run at the final
  commit and find nothing outside: the named non-target noise (`login_env.rs`, `login_
  environment.rs`, a `cwd` of `"/tmp"`, a label-validity `"a/b"`); `crates/kernel/src/
  target.rs`'s `_old` code and its own tests, and that same file's two public-wrapper old-
  grammar regression tests named in point (2); and the two dedicated dispatch-level and
  CLI-level old-form regression tests also named in point (2) - every one of which stays
  `/`-shaped on purpose. Posted on the pull request as the mechanical proof the migration is
  complete, with the exact command output, not just a claim that it passed.
- The migration is complete except for exactly the six named exceptions in "Amended
  2026-12-21" point (6) above, each with its reason and its owner. Point (6)'s own
  consumption-side search is re-run at the final commit and its output posted on the pull
  request, so a reviewer can check nothing else, outside those six lines, takes a target string
  apart.
- `docs/spec/doc-2 - Spec-CLI.md` section 4 is reworded wholesale as described above.
- `crates/steg/tests/cli_terminal_context.rs`'s *two* ordinary target sites (`RealPane::path()`
  and `new_pane_running`'s own inline target) are both migrated alongside everything else,
  without reopening its `STEG_*` environment-variable behaviour.
- `just capture-scenario echoed-keys` and `just capture-scenario scrollback` each produce
  byte-identical deterministic stills before and after this task's edits to `crates/app/
  examples/capture_scenario/main.rs`, posted on the pull request (Amended 2026-12-21, point 5).
- No negative control is owed: this task changes no mechanism, only literal target strings, and
  re-runs each touched site's own existing assertions unchanged - the two searches above are the
  proof that nothing was missed, not a mechanism to disable and restore.
- No image owed: nothing drawn changes. The `crates/app/src/startup.rs` and `capture_scenario/
  main.rs` edits are target-string literals, not a visual change - the capture-scenario
  byte-identical comparison above is the proof of that claim, not merely an assertion of it.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
