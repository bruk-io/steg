---
kind: task
step: 5
delivers: [R2, R3, R6, R11]
depends: [02-generated-names, 04-decision-record]
size: 8
---
# Task: kernel and server: the tmux-style parser, added beside the / form

## What to build

This is plan step 5, the first of three consecutive tasks (this one, then the migration task,
then the removal task) that together build what the spec itself treats as one step - the plan's
own split, made for review size. These three land back to back, nothing else between them, and
are merged in that order. R1 ("the `/` form no longer exists") is **not** delivered here - the
old form still works, on purpose, until the third of the three removes it.

**This task is sized 8, the ceiling, and is deliberately not split further**: splitting it again
would widen the span during which two grammars coexist on `main` beyond the three-task window
the plan already bounds, which is the one property worth protecting here. Because it is sized
8, its first commit on this task's own branch is a plan of its own: run `asdlc plan new
names-for-panes-nobody-named/05-new-parser-beside-the-old` before any other code, naming as its
risk the two things most likely to go wrong at this size - proving the old-vs-new split
exhaustively over every row of the partial-target table below without missing one, and the
ordering dependency on the sibling intent named next, which may not have merged yet when this
task starts.

**Ordering against `closing-an-idle-pane`.** That intent's own accepted plan (on `main`; its
tasks have not been cut yet as of this writing) has a step that edits this same file,
`crates/server/src/dispatch/lookup.rs`, replacing `missing_context("session")`/
`missing_context("tab")` calls with `incomplete_target(part, "session")`/`incomplete_target
(part, "tab")` for an *incomplete* target - its own `missing_context(kind)` function
(`lookup.rs:70-74` as of this writing) is left untouched by that intent, in body and wording.
This task changes only the separator-detection/parsing code around that function, never its
message text. Check whether that intent's task has merged before starting; if it has not, rebase
this task onto it once it does rather than redoing its message-text work; if it has, start from
whatever it leaves `missing_context`/`incomplete_target` as.

**How a target is told apart as old-grammar or new-grammar**, stated precisely so no string is
ambiguous: a target containing `/` is parsed the old way; a target containing no `/` is parsed
the new way. This is unambiguous because the earlier label-rules task already forbids `/`, `:`,
`.` and a leading `@` in any real label, so the presence of `/` never means a real label's own
text accidentally took the old path, and the presence of `:`/`.` with no `/` never means a real
label's text accidentally took the new one. A target containing *both* (`work/2:1`) is read as
old-grammar - the `/`-check runs first - and falls out of the unchanged old path with no new
case to write.

**The old path, copied aside, not touched by this task.** `crates/kernel/src/target.rs`'s own
`split_path`, `resolve` (all four kinds, suffix included) and `resolve_tab_path`/
`resolve_pane_path` keep their exact current bodies, renamed with an `_old` suffix (or moved
into a `mod old`) - this code is *deleted*, not edited, by the third of the three tasks, so keep
it textually intact rather than refactoring it along the way. `Tree::resolve_session`/
`resolve_client`/`resolve_tab_path`/`resolve_pane_path` each become `if part_or_path.contains
('/') { <call the _old function, unchanged> } else { <call the new function, below> }`.

**The new path.** Parsing, replacing nothing (the `_old` functions keep today's job for `/`
strings):
- A session target: `:` or `.` anywhere in it is `Error::InvalidTargetPath` - otherwise the
  whole string is the session part.
- A tab target splits on the *first* `:` if present: `(Some(before), after)` or `(None, whole)`.
  `before == ""` (a bare leading `:`) normalises to "no session part given," identical to no `:`
  at all. The tab part itself must contain neither `:` nor `.`, or it is `InvalidTargetPath`.
- A pane target splits on the first `:` the same way, then splits what follows on the first `.`:
  `(Some(before), after)` or `(None, whole)`, with the same empty-leading-separator
  normalisation. The final pane part must contain neither `:` nor `.`.
- Any part that would be empty where one is actually required (a trailing separator with
  nothing after it: `"work:"`, `"2."`, `"."`) is `InvalidTargetPath`, never a match attempt.

A new per-part matcher (the same "stop at the first kind that matches" shape `resolve` already
has, but built fresh, not copied from the `_old` one):
- Kind 1 (full id) and kind 2 (name, case-insensitive): kind 2 reads `Pane::name()` rather than
  `Pane::label()` wherever the candidates are panes (sessions and tabs have no generated name -
  their own `resolve_session`/`Session::resolve_tab` callers keep reading `label()`).
- Kind 3 (position): tried only when the whole part is ASCII digits *and* fewer than eight
  characters long.
- No kind 4. The suffix kind does not exist in the new matcher.

**A part beginning with `@` never reaches the new matcher at all.** Checked before it, at each
of the four top-level entry points named above - `Tree::resolve_session`, `Tree::
resolve_client`, and the per-part checks inside the new `resolve_tab_path`/`resolve_pane_path`
for whichever of their own parts carries the sigil (the session part, the tab part, or the final
pane part, independently). Each gets its own new, scope-free, whole-tree lookup, named by kind
(`Tree::resolve_session_by_id`, `Tree::resolve_client_by_id`, a new `fn tab_by_id`/`fn
pane_by_id`) - parse the hex after `@` with each id type's own `FromStr` (`steg_sdk::ids`'s id
types each already parse hex of any width), mapped to `NotFound` on a parse error (never
`InvalidTargetPath`) and then checked against the whole tree (`self.sessions()`/
`self.clients()`/a new tree-wide `all_tabs()` helper beside the earlier task's `all_panes()`)
rather than anything narrowed. A match is `Found`; no match is `NotFound` with an empty candidate
list - never `Ambiguous` (two things cannot share a raw id).

**A bare pane part with nothing before it.** The new `resolve_pane_path` already knows, from its
own splitting above, whether the original string had *no* `:` and *no* `.` at all. When it does
not, and the ordinary scoped resolve (kind 1/2/3 against the current tab's own panes) answers
`NotFound` *and* the part is not all-digit, retry once against a new `Tree::
resolve_pane_by_name_anywhere(part) -> Result<PaneId, Error>` (case-insensitive, over
`all_panes()`) before giving up. A part written with an empty leading `.` (`.quirky-hopper`) is
treated the same as no leading separator at all, so it also gets this fallback; an explicit,
non-empty tab part (`2.quirky-hopper`) does not. Write a test proving this reading explicitly -
it is this plan's own reading, not stated either way by the partial-target table, and is
overturnable.

`crates/kernel/src/error.rs` needs no new variant for any of this.

`crates/server/src/dispatch/lookup.rs` - `resolve_tab_str`/`resolve_pane_str`/
`segments_exactly` gain the same old-vs-new split (checking for `/` first), each branch calling
straight through to the matching kernel function - a thin mirror, not a second implementation.
`crates/server/src/dispatch/client.rs` needs no change: `tree.resolve_client(part)` already
calls straight into the kernel.

**The bash/zsh shell-safety check.** The kernel does no I/O, so this cannot live there: add a
CLI-level test under `crates/steg/tests/` that, where bash and/or zsh are present on the machine
running the test, invokes each of `@d`, `1:2.@d`, and `steg://local/1:2.1` as a literal,
unquoted argument to a trivial command (for example `printf '%s'`) and asserts each one arrives
unchanged. Record fish as checked from its own documentation only, not run, with a comment
saying so - this machine has no fish installed.

No app change in this task: nothing yet emits the new form (the next task's job), so there is no
build-mismatch risk yet - an old server and a new one parse every string the app or CLI actually
sends identically. Needs a server restart to observe the new acceptance at all.

The grammar this task adds is not reworded into `docs/spec/doc-2 - Spec-CLI.md` section 4 here;
the plan's own order puts that wholesale reword in the migration task that follows, once the
whole repository also emits the new form - documenting the target end state once it is true
end to end, not partway through.

No image owed: nothing drawn changes. This task touches the kernel, the server and tests only.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- This task's own plan (`asdlc plan new names-for-panes-nobody-named/05-new-parser-beside-the-
  old`) is the first commit on this task's own branch, naming the exhaustive-table-coverage risk
  and the `closing-an-idle-pane` ordering risk.
- `crates/kernel/src/target.rs`'s `_old` functions are textually unchanged copies of today's
  `split_path`/`resolve`/`resolve_tab_path`/`resolve_pane_path`, not refactored.
- A regression test proves every existing `/`-shaped target (the old suite, unchanged) still
  resolves exactly as it does today, proving the old path is genuinely untouched.
- A test proves a target containing both `/` and `:`/`.` (`work/2:1`) resolves as old-grammar,
  not as a parse error.
- Unit tests cover every row of the partial-target table, written as new-grammar strings with no
  `/` (`work`, `logs`/`2`, `:2`, `work:logs`, `quirky-hopper`, `2`/`.2`, `2.1`, `1:2.1`,
  `work:logs.quirky-hopper`), each asserting the exact id it should answer.
- The eight-character position guard is proven at exactly 8 and exactly 7 characters.
- The sigil's scope-free lookup finds a session/tab/pane/client by raw value anywhere in the
  tree, including one minted in a different session than the one named by context, and never
  answers `Ambiguous`.
- The tree-wide name fallback (R6) and its explicit-prefix narrowing are each proven: a bare
  name finds a pane anywhere on the server; `work:2.quirky-hopper` fails when `quirky-hopper` is
  really in a different tab, even though the bare name would have found it.
- The `.quirky-hopper`-equals-bare-name reading is proven by its own test.
- Functional/CLI-level tests in `crates/server/tests/dispatch/*.rs` and under
  `crates/steg/tests/` repeat the partial-target table and the old-form regression through a
  real CLI call against a real server, needing no change to `crates/steg/src/cli/*.rs`.
- A CLI-level test runs `@d`, `1:2.@d` and `steg://local/1:2.1` as literal, unquoted arguments in
  bash and zsh where present, confirming each reaches the program unchanged; fish is recorded as
  checked from documentation only.
- Negative control, posted on the pull request, for the "old `/` suite still resolves exactly as
  today" regression test (a never-changes claim): with the `if part_or_path.contains('/')`
  branch wired, by a scratch edit, to call the *new* parser instead of the `_old` one, the
  regression test fails; restored to the final commit, it passes.
- Negative control, posted on the pull request, for the sigil's scope-free lookup: with the
  leading-`@` check disabled by a scratch edit (falling through to the ordinary matcher), a test
  addressing a pane by `@<hex>` fails; restored, it passes.
- Negative control, posted on the pull request, for the tree-wide name fallback (R6): with
  `resolve_pane_by_name_anywhere`'s own call disabled by a scratch edit, a test addressing a bare
  pane name with no session or tab part fails; restored, it passes.
- No image owed: nothing drawn changes.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
