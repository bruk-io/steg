---
kind: task
step: 6
delivers: [R8]
size: 5
---
# Task: Server: a worked-out default session when no target is given at all

## What to build

**Check this before starting, and stop and report to the orchestrator if it is not yet
true:** this task lands after `names-for-panes-nobody-named`'s task `02` (generated
names) and tasks `05`, `06` and `07` (the new `session:tab.pane` grammar added,
migrated, then the `/` form removed) are themselves merged to `main`. `asdlc` cannot
encode a dependency on another intent's task, so this is a condition to check by hand
(`asdlc task list names-for-panes-nobody-named --root <worktree>`), not a `depends`
entry - named in the plan's own Risks as real but unencodable. Starting this task early
risks writing a default-session fallback that is correct, but whose own tests and
functional proof would need rewriting once that grammar lands.

This is the plan's step 6, delivering R8. Read `a-command-line-a-person-can-read.R8`
(`asdlc requirement show a-command-line-a-person-can-read.R8 --root <worktree>`) and the
plan's own Step 6 before starting. Independent of tasks `01` through `05` - this is
server-side target resolution, touching none of the files those tasks change.

**Why this is a 5, not split further:** the two-step default rule itself is small, but
its proof is not - `default_session` alone, plus C1's and C2's own negative cases, is at
least six distinct scenarios (one session; two sessions with no app client; one app
client viewing exactly one session; that client viewing two, or zero; two app clients
connected), each needing its own test, then re-proved end to end through all three of
`target_session`/`target_tab`/`target_pane`, then again as a functional test against a
real server reproducing the intent's own reported commands, plus the hand-built
`ApiError.candidates` population and the doc-2 reword. That is real surface and real
risk (the cross-intent wait this task's own first paragraph names), but it is one
behaviour: the helper alone merges nothing a caller can use, and the three call sites
and the refusal's candidates are one change to one code path, not independent pieces -
splitting it would leave a half-built fallback with nothing to test against.

`crates/server/src/dispatch/lookup.rs` gains a new private function, `fn
default_session(tree: &Tree) -> Option<SessionId>`: (1) if `tree.sessions().len() == 1`,
that session; else (2) if exactly one connected client is `ClientKind::App`
(`tree.clients()`, filtered) and `tree.sessions_viewed(that client)`
(`crates/kernel/src/tree.rs::sessions_viewed`, around `:1490-1501`) answers exactly one
session, that session; else `None`.

`target_session` (around `:94-104`) calls `default_session` before
`missing_context("session")`, when `context.default_session` is itself `None`.
`target_tab` (around `:109-118`) and `target_pane` (around `:122-131`), on the same
no-context, no-explicit-target path, call `default_session` too - **not**
`context.default_tab`/`default_pane` directly in that branch: once a default session is
found, its tab and pane are never ambiguous (`Session::current_tab()`,
`crates/kernel/src/tab.rs::Tab::current()` at `:142` - both infallible, per doc-15 R85),
so `target_tab`/`target_pane`'s own new fallback reads `tree.session(found).
current_tab()`/that tab's `current()` pane directly, with no second "exactly one"
attempt at that level. Inside a pane, nothing changes:
`context.default_session`/`default_tab`/`default_pane` are read first, as today, and
this new attempt never runs when any of them is already `Some`.

When `default_session` (and so every fallback built on it) answers `None`,
`missing_context`'s own refusal (around `:70-74`) is reached exactly as today, except
that it now carries candidates: a new helper builds `ApiError.candidates: Vec<String>`
from `tree.sessions()` (each entry's id, label if any, and position) by hand, since
nothing was looked up in the kernel to fail and `map_kernel_error` is never involved.
The exact string each candidate renders as is left to the task that actually prints
`err.candidates` on the CLI side (`names-for-panes-nobody-named`'s task
`09-cli-discoverability`, amended per task `07-r9-pointer-to-naming-task-09`'s own
pointer, below) - this task only populates the field on the wire side.

No change to exit statuses or the wire protocol: `missing_context` still answers
`ErrorCode::BadRequest`, status 2; only the attempt made before reaching it, and the
candidates it now carries, change.

**C1 and C2, already decided by the orchestrator, built exactly as the spec and plan
state - do not build anything beyond this:** with two or more connected app clients,
there is no second-level default; the refusal lists each connected app client's own
`sessions_viewed` result among the candidates. With a single app client whose
`sessions_viewed` answers more than one session, or zero, this also falls through to
"no default," never a guess at which one is meant.

Tests: unit tests in `lookup.rs`'s own `#[cfg(test)]` module (already present,
extended): `default_session` answers the one session when the tree holds exactly one;
answers `None` with two sessions and no connected app client; answers the one session an
app client's own `sessions_viewed` names when exactly one app client is connected and it
views exactly one session; answers `None` when that client views two sessions, or zero,
or when two app clients are connected (C1, C2 - each its own test, not inferred from the
"exactly one" cases alone). `target_session`/`target_tab`/`target_pane`, called through
a `Context::none()` connection with a tree built to hit each case, read the default
correctly end to end, not only through the lower-level helper. A functional test in
`crates/server/tests/dispatch/` (or wherever `names-for-panes-nobody-named`'s own tasks
extended `lookup.rs`'s coverage) drives the exact scenario the intent's own Problem
section reports (`steg pane list`/`steg pane show`, no target, outside any pane) against
a real server with one session, proving the command now succeeds where it refused
before.

`docs/spec/doc-2 - Spec-CLI.md` section 4's "Outside a steg terminal there is no
context, so a command that needs a target and is given none fails with status 2 and says
so" sentence (around `:166`) is reworded to describe this new attempt before that
refusal.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or
  comment.
- Follow in full every skill you load for this task (including `testing`), use `asdlc`
  for this task's own branch and documents, never typing frontmatter by hand.

## Done when

- The precondition above (`names-for-panes-nobody-named`'s tasks 02, 05, 06, 07 on
  `main`) is checked and confirmed true before this task's own branch is started, and
  this is stated on the pull request.
- `default_session` exists in `lookup.rs`, with the two-step rule stated above, covered
  by unit tests for every case including C1 and C2's own negative cases.
- `target_session`, `target_tab` and `target_pane` each call `default_session` (directly
  or through it) on the no-context, no-explicit-target path, and are covered end to end,
  not only through the lower-level helper.
- `missing_context`'s refusal carries `ApiError.candidates` built from `tree.sessions()`
  when no default is found.
- No exit status or wire-protocol change; `ErrorCode::BadRequest`/status 2 unchanged.
- A functional test reproduces the intent's own reported commands
  (`steg pane list`/`steg pane show`, no target, outside a pane) against a real server
  with one session, and now succeeds.
- doc-2 section 4's sentence is reworded to describe this new attempt.
- No image is owed by this task: nothing drawn in the app changes.
- `just check` passes on this task's own branch, posted as evidence on the pull request
  at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, both
  posted on the pull request.
- The pull request's push is verified on GitHub (`gh pr view <n> -R bruk-io/steg --json
  headRefOid,changedFiles`) before reporting this task done.
