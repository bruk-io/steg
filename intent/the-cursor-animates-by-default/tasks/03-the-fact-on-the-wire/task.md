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

   **Corrected, 2026-12-21** (see "Amended 2026-12-21" below): the field is `#[serde(default)]`,
   with `BlinkRequest::NoRequest` as the enum's own `#[default]`, not the bare, always-present
   field this paragraph describes - `.claude/rules/sdk.md`'s own field-addition rule, added after
   this task's text was written, requires it.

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

6. **State the version-skew consequence plainly, on the pull request.**

   **Corrected, 2026-12-21** (see "Amended 2026-12-21" below): with `blink_request` defaulted,
   nothing fails to decode. An app built at or after this task, talking to a server built before
   it (a server with no `blink_request` key in its own `Cursor` at all), decodes the field as
   `BlinkRequest::NoRequest` rather than failing - and once painting (task 04) reads this field, a
   pane on such a server animates by default even when its own program explicitly asked for a
   steady cursor, because the missing key reads as no request at all. No version negotiation is
   added here; the owner restarts the server to pick up this task's own build and clear the
   consequence, matching decision-2's own stated precedent for this exact shape of change.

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
  precedent. **Corrected, 2026-12-21**: the consequence is a pane that animates by default on an
  un-restarted older server even when its own program asked for steady (`blink_request` decodes
  as `NoRequest`), not a decode failure - see "Amended 2026-12-21" below.
- `just test -p steg-sdk -p steg-kernel` passes. `just check` passes on this task's own
  branch, built on top of task 02.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, and both are
  posted on the pull request, along with the pull request's own verified push.

## Amended 2026-12-21: the field is defaulted, not bare, following a rule added after this
## task's own text was written

This task's text, above, asks for `Cursor::blink_request` as a plain, always-present field, with
no fallback - written 2026-12-20 (`git log`, `intent/the-cursor-animates-by-default/tasks/
03-the-fact-on-the-wire/task.md`, commit `c8e52252`). `.claude/rules/sdk.md` gained its own
field-addition rule the next day, 2026-12-21 (`git log -- .claude/rules/sdk.md`, commit
`e8d3610f`, "sdk: `PaneRecord::name` tolerates a missing key when decoding"), before this task
was built:

> A field added to an already-shipped record is optional (`Option<T>`) or defaulted
> (`#[serde(default)]`), never a new bare required field: an older server a newer client's sdk
> talks to may predate it, and a required field with no default fails the whole decode rather
> than just leaving the one field unknown. `names-for-panes-nobody-named` task 08 added
> `PaneRecord::name` as a bare required field; task 11 is the precedent this rule is drawn from,
> correcting it to `#[serde(default)]` after the gap was found in review.

The builder followed the rule rather than this task's own literal text, and pull request 218's
review (https://github.com/bruk-io/steg/pull/218#issuecomment-7920580230) confirmed it was right
to: `#[serde(default)]` on `Cursor::blink_request`, with `BlinkRequest::NoRequest` as the enum's
own `#[default]` (`BlinkRequest` itself still gains no other change; `Cursor` itself still derives
no `Default`, so point 2 of this task's own text - every existing literal construction states its
own value explicitly - still holds exactly as written). The reviewer's own negative control,
re-run independently: removing `#[serde(default)]` as a scratch edit makes `a_cursor_with_no_
blink_request_key_decodes_as_no_request` fail with `Error("missing field \`blink_request\`"...)`;
restored, it passes - the rule's own mechanism, proven, not assumed.

**"What to build" and "Done when", corrected** (point 1, point 6, and the matching Done-when
line, above, now say `#[serde(default)]`/defaulted rather than bare/required, and state the
corrected consequence):

- An app built at or after this task, talking to a server built before it - a server whose own
  `Cursor` carries no `blink_request` key at all - still decodes successfully; the missing key
  reads as `BlinkRequest::NoRequest`, not a decode failure. `NoRequest` is the right default for
  this: spec.md's own convention is that `Steady` is only ever reported on a confident, exact
  match, and defaulting a missing field to `Steady` would assert a request no program on that
  older server ever made.
- **The consequence that actually matters, stated plainly** (pull request 218's own review, nit
  2, confirmed here rather than left only in a review comment): once painting
  (`04-painting-animates-by-default-unless-steady`) reads `blink_request`, a pane talking to an
  un-restarted older server animates by default even when its own program explicitly asked for a
  steady cursor - because the missing field decodes as `NoRequest`, and `NoRequest` is exactly
  what task 04 treats as "animate" (R1's own default). The owner's own remedy - restart the
  server after taking a build at or after this task - clears this the same way it already clears
  every other version-skew consequence decision-2's addendum names; no version negotiation is
  added here.
- The other direction (an older client's own, smaller `Cursor` shape decoding a newer server's
  reply) still decodes too, the extra `blink_request` key simply ignored - ordinary `serde`
  behaviour, since nothing in this crate declares `#[serde(deny_unknown_fields)]` (confirmed by
  grep, `crates/sdk/src`), proven by its own test
  (`an_older_clients_cursor_shape_decodes_a_newer_servers_extra_field`) rather than assumed.

This is a documents-only correction, for the record, following pull request 218's own nit 1: the
departure from this task's literal text was the right one and is thoroughly disclosed and tested
on that pull request, but the task document itself was not amended by its own pull request first,
as the standing process expects when a repository rule changes under an already-cut task - this
amendment is that correction, made while the task's own pull request (218) is still open and
unmerged, so the record and the build agree before either is accepted. Nothing built on pull
request 218 changes as a result of this amendment; frontmatter is unchanged.
