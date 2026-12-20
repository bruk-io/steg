---
kind: task
step: 3
delivers: [R7]
size: 2
---
# Task: A partial target's error names what it is missing, instead of saying no target was given

## What to build

The plan's step 3, independent of step 1 and step 2: it touches only
`crates/server/src/dispatch/lookup.rs`.

**Found by the orchestrator, kept rather than struck (Bruk's own instruction on the
intent).** `steg pane list 00000002`, run outside a steg pane, fails today with "no
target given, and this connection has no session context to fall back on" - wrong,
since a target was given; it was only missing the part this connection has no default
for. `lookup.rs`'s `missing_context(kind)` (around `:70-74`) is reached by two different
situations and says the same sentence for both: `target_session`/`target_tab`/
`target_pane`'s own fallback when `request.params` has no `target` key at all (around
`:78-115`, where "no target given" is true), and `resolve_tab_str`'s and
`resolve_pane_str`'s own fallback when a `target` string was given but is too short for
this connection's context to complete (around `:222-264`).

**Split the message, not the status or the code.** Leave `missing_context` exactly as it
is, used only by `target_session`/`target_tab`/`target_pane`'s own `None` arm - "no
target given" stays accurate there. Add `incomplete_target(part: &str, kind: &str) ->
ApiError`, beside it, returning a `BadRequest` that names both the string given and the
part missing - something like:

```
target `{part}` has no {kind}, and this connection has no {kind} context to fall back on
```

Pick the exact wording yourself, but keep two things true: it names `part` (the target
string actually given, e.g. `tab` or `pane`, the same identifier doc-2 section 4's
grammar means by that segment) and names `kind` (the missing part, "session" or "tab") -
and it does **not** spell out the separator a full target would use (no `/`-joined
example), because the target grammar's own separator is about to change under a sibling
intent (`names-for-panes-nobody-named`); a message that shows one today would read as
instructions for a syntax this fix has no stake in.

`resolve_tab_str`'s own fallback (around `:227-233`) calls
`incomplete_target(part, "session")` in place of `missing_context("session")`.
`resolve_pane_str`'s own two fallbacks (around `:250-261`) call
`incomplete_target(part, "session")` and `incomplete_target(part, "tab")` the same way.
`ErrorCode::BadRequest` and exit status 2 (doc-2 section 6) are unchanged in every case -
only the sentence changes.

This reaches every tab-targeted command run with a one-segment target and no default
session (`tab show`, `tab close`, `tab move`, `tab set`/`unset`, `tab focus`, `tab
declare-size`, `pane list`, and `tab move`'s own `--to`) and every pane-targeted command
run with a one- or two-segment target missing a default session, or a one-segment target
missing a default tab (`pane show`, `pane split`, `pane close`, `pane move`, `pane
set`/`unset`, `pane focus`, `pane resize`, `pane swap`, `pane send`, `pane capture`,
`pane wait`, `pane attach`, `pane detach`, `pane page`, and `pane swap`'s own `--with`) -
the one fix in `resolve_tab_str`/`resolve_pane_str` reaches all of them at once, the same
way R6's fix reaches every negated switch at once.

**Test, `crates/server/src/dispatch/lookup.rs`'s own `#[cfg(test)] mod tests`** (logic
only - no server, no pty, no doubles). Extend the two existing tests that already reach
this exact branch:
- `a_partial_tab_target_omitting_the_session_part_from_context_none_is_bad_request`
  (around `:480-486`): also assert `error.message` names the tab string given and
  "session" as the missing part, and is not the literal `missing_context` text ("no
  target given...").
- `a_partial_pane_target_omitting_the_tab_part_from_context_with_no_tab_is_bad_request`
  (around `:520-530`): the same, naming the pane string given and "tab".

Add the exact case the intent itself names: `pane list` given a bare tab identifier
(`00000002`, or this test file's own `tree_with_one_of_each()` fixture's tab id), through
`target_tab` with a connection context that has no default session, and the same two
assertions (names the target, names "session", is not the old message).

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or
  comment.

## Done when

- `missing_context` is unchanged, in body and in every one of its existing callers
  (`target_session`/`target_tab`/`target_pane`'s own `None` arm only).
- A new `incomplete_target(part, kind)` exists beside it, naming both the target string
  given and the part missing, with no separator character spelled out in the message.
- `resolve_tab_str`'s and `resolve_pane_str`'s own fallbacks call `incomplete_target` in
  place of `missing_context`; `ErrorCode::BadRequest` and exit status 2 are unchanged.
- The two existing `lookup.rs` tests at the partial-target branch now also assert on
  `error.message`: it names the target given and the part missing, and is not the old
  "no target given" text.
- A new test for `pane list` given a bare tab identifier, from a connection with no
  default session, gets the new named-part message, not "no target given" - the case
  the intent itself asked to keep.
- No image is owed on this pull request: nothing here changes a drawing.
- `just check` passes on this task's own branch.

## Amended 2026-12-20

Proof was widened beyond this task's own scope (`lookup.rs`'s unit tests alone): a
test now reaches `resolve_pane_str`'s own session fallback directly (the pane-target-
without-a-session call site the two tests this task named did not reach on their
own), each of the three `incomplete_target` call sites got its own negative control
instead of one revert covering all three, and a CLI-level test - `steg pane list
<bare tab id>`, run through the real binary from outside a pane - was added in
`crates/steg/tests/cli_terminal_context.rs`, beyond the unit-test-only proof this
task specified.

This changes only how `closing-an-idle-pane.R7` ("A target that was given, but is
incomplete, gets a message that says so") is proved, not what it asks for: no "Done
when" line above is made false by the widening, so none is reworded.

The orchestrator decided this, standing in for the owner, on 2026-12-20. Built in
pull request 152 (bruk-io/steg).
