---
kind: task
step: 2
delivers: []
depends: [02-the-watcher-wired-into-the-write-path]
size: 3
---
# Task: Cursor gains the blink-request fact on the wire

## What to build

This is plan.md's Step 2: the wire change, with painting itself still untouched -
"`crates/app/src/terminal_element.rs` is not in this step's file list at all", confirmed by
reading plan.md's own "Files that change" list. Depends on task 02: `read_cursor` needs the
watcher's own fact, which only exists on `Terminal` once task 02 wires it in. This task still
does not deliver R5 - the owner declined the interim state where the cursor would animate
regardless of an explicit steady request ("im not looking to get this sooner"), so the fact
reaches the wire before anything in painting (task 04) reads it, never after.

1. `crates/sdk/src/screen.rs`'s `Cursor` (`:133-144`) gains `pub blink_request:
   BlinkRequest` (task 01's enum, already in this crate), next to the unchanged `pub
   blinking: bool` (`:141`). This is the task that actually changes `Cursor`'s own
   serialised shape - task 01's enum alone changed nothing already on the wire. No
   requirement in force ends here (decision-2's own stated precedent applies again: a screen
   gaining its `size` field did not bump the protocol version either, "nothing built against
   version 1 has shipped" - cite it on the pull request).

2. Update every existing literal construction of `Cursor` across the workspace (`sample_
   screen` in `screen.rs` itself, `:673-679`, and any other test fixture that builds one by
   hand - grep the whole workspace for `Cursor {` to find every one) with an explicit `blink_
   request` value. `Cursor` derives no `Default` today (confirmed directly) and this task
   does not add one, so every fixture states its own value on purpose rather than falling
   back on `..Default::default()`.

3. Round-trip tests alongside `every_cursor_shape_round_trips` (`:719-735`): one per
   `BlinkRequest` variant, on `Cursor` directly now that it carries the field (the same
   shape that test already takes).

4. `crates/kernel/src/terminal.rs`'s `read_cursor` (`:1823-1833`) gains a `blink_request:
   BlinkRequest` parameter (task 02's watcher already reports this exact type - no
   conversion needed), filled by its two callers - `Terminal::screen` (`:850`) and
   `Terminal::changes_since` (`:931`) - from `self`'s own watcher's current fact (task 02's
   test-only accessor, now made real for this purpose), read fresh on every call the same
   way `cursor.blinking` itself already is.

5. `crates/app/src/model.rs` needs no change: `Model`'s own `cursor: Cursor` field and
   `cursor()` accessor already carry the whole struct by value, so `blink_request` reaches
   `model.cursor().blink_request` the instant `Cursor` carries it. Read this file to confirm
   it still holds exactly this way on `main` as this task starts, and say so on the pull
   request rather than re-deriving it blind.

6. **State the version-skew consequence plainly, on the pull request.** An app built before
   this task's pull request talking to a server built after it, or the reverse, fails to
   decode `Cursor` at all - every field of a struct must deserialise, and `blink_request` has
   no default to fall back to. No version negotiation is added here, matching decision-2's
   own stated precedent for this exact shape of change. The owner restarts the server after
   taking a build at or after this task.

## Standing limits

- Run project commands only through `just`; never run Zig by hand, and never edit anything
  under `third_party/`.
- No I/O in `crates/sdk` or `crates/kernel` (`clippy::disallowed_types`/`disallowed_methods`,
  `.claude/rules/architecture.md`).
- Never paste raw environment output or raw failing test output into a commit, pull request
  or comment.
- `crates/app/src/terminal_element.rs` and `crates/app/src/window.rs` are not touched by this
  task - painting is unchanged, confirmed by the diff containing no change to either file.
- The branch and the task document come only from `asdlc` (`asdlc task start
  the-cursor-animates-by-default/03-the-fact-on-the-wire`, never a branch or file made by
  hand); frontmatter is never hand-edited.
- Every skill this task's own work touches is followed in full, with the orchestrator
  standing in for the requester wherever a skill would otherwise ask the requester something
  - in particular the `testing` skill before writing or changing any test, and before this
  task is called done.
- This task delivers no requirement (confirm with `asdlc requirement list`, not assumed).
- The tree is never edited while `just check` is running.
- Anything found beyond this task's own text, or beyond `the-cursor-animates-by-default`'s
  plan and spec, stops work and is reported rather than built around - the task document or
  the spec is amended first, by its own pull request.
- The pull request's push is verified before this task is called done (e.g. `gh pr view <n>
  -R bruk-io/steg --json headRefOid,changedFiles`).

## Done when

- `Cursor` carries `pub blink_request: BlinkRequest`, and every existing literal
  construction of `Cursor` across the workspace states it explicitly.
- A round-trip test exists for each `BlinkRequest` variant on `Cursor` directly, and passes.
- `read_cursor` takes `blink_request: BlinkRequest`, and both of its callers
  (`Terminal::screen`, `Terminal::changes_since`) fill it from the watcher's current fact,
  read fresh on every call.
- No change to `crates/app/src/terminal_element.rs`, `crates/app/src/window.rs`, or anything
  that changes what the app draws: confirmed by diff, and by every existing app-crate test
  passing unmodified.
- The pull request states the version-skew consequence and the owner's own remedy (restart
  the server after taking this build) in its own words, citing decision-2's addendum
  precedent.
- `just test -p steg-sdk -p steg-kernel` passes. `just check` passes on this task's own
  branch, built on top of task 02.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, and both are
  posted on the pull request, along with the pull request's own verified push.
