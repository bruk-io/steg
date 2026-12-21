---
kind: task
step: 4
delivers: []
size: 3
---
# Task: The setting.changed event and the scope-free broadcast, proven against appearance

## What to build

This is plan.md's Step 4: a general event mechanism, built and proven against `appearance` -
the one setting that already exists - because `cursor-animation` does not exist until task
06. No requirement is delivered here; R4 itself does not hold until task 06, where the app
actually subscribes and a real window follows a real change.

1. `crates/sdk/src/tree_event.rs`'s `TreeEvent` (`:18-` on) gains `SettingChanged { name:
   String, value: String }`, `#[serde(rename = "setting.changed")]`, declared next to
   `PaneStatusChanged` (`:127`) - `to_wire`/`parse` (`:145`, `:166`) need no change, both
   already generic over the enum's own serde tag.

2. `crates/sdk/src/description/methods/event.rs`'s `events()` gains a matching record,
   `setting.changed`, with `name`/`value` fields (both `ValueKind::Text`). `event.watch`'s
   own `for` parameter (already `ValueKind::Choice(event_names.to_vec())`, built from
   `events()`) needs no separate change - the new record is what makes `--for setting.
   changed` a legal value at all.

3. This is the one place spec.md's own area of concern C2 asks for words, not only code:
   `event.watch`'s own method `details` string gains a sentence saying a setting change
   reaches every subscriber whose `filter.name` allows it regardless of session, unlike
   every other event here - so a CLI user watching one session with a plain `event.watch` is
   not surprised to see a setting change arrive too. Quote the sentence added, on the pull
   request.

4. Two existing tests grow with it, found by reading them, not assumed: `crates/sdk/src/
   description/methods/tests.rs`'s `events_has_r38s_fourteen_m1_names_each_once` (`:205`)
   asserts a fixed count and lists every name by hand - rename it (`events_has_fifteen_
   names_each_once`; the `r38s`/`fourteen` wording is no longer true, since `setting.
   changed` is not one of R38's own M1 names) with the count and the list both updated.
   `crates/sdk/src/tree_event.rs`'s `every_variant_matches_the_fields_its_own_event_
   declares` (`:259`) gains a `("setting.changed", TreeEvent::SettingChanged { name:
   "appearance".to_string(), value: "dark".to_string() })` entry and its own count updated.

5. `crates/server/src/runtime/mod.rs`'s generic dispatch arm (`:294-330`) gains a call,
   alongside the existing `emit_focus_event(state, context, &resolved)` (`:326`), to a new
   `emit_setting_changed_event(state, &resolved)` for `resolved.method` in `"setting.set"`/
   `"setting.unset"`: reads the setting's name from `resolved.params["target"]` and its
   *resulting* value from `state.settings.value_of(name)` - read after dispatch already
   ran, never re-derived from the request's own `value` parameter, since `unset` carries
   none. This fires for any registered setting, `appearance` included, today.

6. `crates/server/src/runtime/events.rs` gains `emit_setting_changed_event` (beside `emit_
   focus_event`, `:61`) and `broadcast_to_every_subscriber(state: &State, event: &steg_sdk::
   TreeEvent)`: the same loop `broadcast` (`:303`) already runs over `state.subscribers.
   values()`, the same `Connection::emit_event`/`enqueue_control`/shutdown-on-failure - but
   with `filter.session` never checked, only `filter.name`, since a setting has no session to
   match against (spec.md's own reasoning, "a deliberate asymmetry from every other event").

7. **Proof**: a connection-level functional test, new, `crates/server/tests/events.rs`,
   built from its own existing `start_server`/`connect_and_handshake`/`subscribe`/`call`/
   `read_event` helpers (the same pattern every test below `// --- AC #1` already uses),
   proven against `appearance`: a second connection calls `subscribe(&mut sub_stream, &mut
   sub_connection, None, Some("setting.changed"), true)`, a first calls `call(...,
   "setting.set", params![("target", "appearance"), ("value", "dark")])`, and `read_event`
   on the second's stream decodes `TreeEvent::SettingChanged { name: "appearance".into(),
   value: "dark".into() }`.

   Three tests prove this, each named for what it proves: `setting_set_broadcasts_setting_
   changed_to_every_subscriber_regardless_of_session` (the `--all` subscriber above),
   `setting_unset_broadcasts_setting_changed_with_the_reverted_default` (the same proof for
   `setting.unset`, read from `state.settings.value_of` after dispatch reverts the value, never
   from the request), and `a_session_scoped_subscriber_still_receives_setting_changed` (a
   subscriber filtered to one real session, never `--all`).

   Negative control (amended 2026-12-21, see below): removing the one call to `emit_setting_
   changed_event` in `runtime/mod.rs`'s dispatch arm fails all three tests - nothing is ever
   broadcast. Calling `broadcast(state, &event, scope)` (the existing, session-scoped function)
   in place of `broadcast_to_every_subscriber` fails only `a_session_scoped_subscriber_still_
   receives_setting_changed`: the two `--all` tests still pass under that swap, because
   `Filter::matches`'s own `scope_ok` (`crates/server/src/dispatch/event.rs:72`, `self.session.
   is_none_or(|session| session == scope)`) is vacuously true whenever `filter.session` is
   `None`, whatever `scope` a session-scoped `broadcast` is given - a `--all` subscriber cannot
   tell the two functions apart, and the session-scoped test is what actually proves the
   asymmetry. Both controls run, reverted before committing, posted on the pull request.

## Standing limits

- Run project commands only through `just`; never run Zig by hand, and never edit anything
  under `third_party/`.
- Never paste raw environment output or raw failing test output into a commit, pull request
  or comment.
- No change to `crates/sdk/src/setting.rs`, `crates/server/src/dispatch/setting.rs`, or
  anything app-side in this task - it proves the mechanism against `appearance` alone;
  `cursor-animation` does not exist until task 06.
- The branch and the task document come only from `asdlc` (`asdlc task start
  the-cursor-animates-by-default/05-the-setting-changed-event-and-broadcast`, never a branch
  or file made by hand); frontmatter is never hand-edited.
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

- `TreeEvent::SettingChanged` exists, declared the same way as `PaneStatusChanged`, with no
  change needed to `to_wire`/`parse`.
- `events()` lists `setting.changed` with `name`/`value` text fields, and `event.watch`'s
  own method description states the session-filter asymmetry in its own words.
- `events_has_fifteen_names_each_once` (renamed) and `every_variant_matches_the_fields_
  its_own_event_declares` both pass with the new event included.
- `emit_setting_changed_event` fires on `setting.set`/`setting.unset`, reading the setting's
  name from `target` and its value from `state.settings.value_of(name)` after dispatch;
  `broadcast_to_every_subscriber` delivers to every subscriber whose `filter.name` allows
  the event, regardless of `filter.session`.
- The three connection-level tests in `crates/server/tests/events.rs` - `setting_set_
  broadcasts_setting_changed_to_every_subscriber_regardless_of_session`, `setting_unset_
  broadcasts_setting_changed_with_the_reverted_default`, and `a_session_scoped_subscriber_
  still_receives_setting_changed` - pass against `appearance`; both negative controls
  (amended 2026-12-21: removing the call to `emit_setting_changed_event`, which fails all
  three; and the scope swap, which fails only the session-scoped test) were run, shown to
  fail, and reverted - posted on the pull request.
- `just test -p steg-sdk -p steg-server` passes. `just check` passes on this task's own
  branch.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, and both are
  posted on the pull request, along with the pull request's own verified push.

## Amended 2026-12-21

Decided by the orchestrator, standing in for the owner, after pull request 235's review
(verdict: https://github.com/bruk-io/steg/pull/235#issuecomment-7928034643) found the builder
had departed from this task's own text without the task being amended first. This section is
that amendment, and the correction of record for the wrong sentence named below.

**The §7-prescribed negative control cannot fail as written.** plan.md's Step 4 ("Proof",
`plan.md:305-316`) and this task's own §7 ("Negative control") both said, nearly verbatim:
swap in the existing, session-scoped `broadcast(state, &event, scope)` for
`broadcast_to_every_subscriber` and "confirm the test fails - the second connection,
subscribed with `--all`/`session: None`, still receives nothing, since `setting.set` has no
session of its own to pass as `scope`" (`plan.md:312-316`; this task's own §7 carried the same
wording before this amendment). That sentence sits in each document's "Proof"/"Negative
control" paragraph - explanatory prose about proof, neither an R-numbered requirement's words
nor a "Done when" line - so plan.md is not edited by this pull request; this section is the
correction of record for the sentence it carries, and §7 and "Done when" above are corrected
in place to match.

spec.md was checked and does not carry this sentence. Its own "Broadcasting it" paragraph
(`spec.md:161-172`) already states the opposite, correctly: "`session: None`, which makes
`scope_ok` true for any scope at all" (`spec.md:163-164`), and that reusing `broadcast` with
some made-up scope value "would make a plain (non-`--all`) subscriber's own receipt of a
setting change depend on which value was picked, by accident, not by design" (`spec.md:
164-166`) - correctly scoping the risk to a non-`--all` subscriber, never to the `--all`
subscriber §7's own control used. R4's own "Checked by" paragraph (`spec.md:46-56`) names no
negative control at all. spec.md is not edited either; it needed no correction.

The swap cannot fail against a `--all` subscriber because `Filter::matches`'s own `scope_ok`
(`crates/server/src/dispatch/event.rs:72`, `self.session.is_none_or(|session| session ==
scope)`) is vacuously true whenever `filter.session` is `None` - true for any `scope` a
session-scoped `broadcast` is given, so a `--all` subscriber cannot tell
`broadcast_to_every_subscriber` and `broadcast` apart. What is accepted instead, now in §7 and
"Done when" above: a third test, `a_session_scoped_subscriber_still_receives_setting_changed`,
subscribed to one real session rather than `--all`, against which the §7-prescribed swap
genuinely does fail; and a stronger control, removing the one call to
`emit_setting_changed_event` in `runtime/mod.rs`'s dispatch arm, which fails all three tests:
`setting_set_broadcasts_setting_changed_to_every_subscriber_regardless_of_session`,
`setting_unset_broadcasts_setting_changed_with_the_reverted_default`, and
`a_session_scoped_subscriber_still_receives_setting_changed`.

**The `setting.unset` test is part of this task.** §7, before this amendment, named a test for
`setting.set` alone, even though "Done when" already named both verbs for the mechanism.
`setting_unset_broadcasts_setting_changed_with_the_reverted_default` is accepted as that other
half, and both §7 and "Done when" above now name it.

**A repeated or unchanged value still broadcasts - recorded for task 06.**
`emit_setting_changed_event` (`crates/server/src/runtime/events.rs:299-316`) reads the
setting's resulting value from `state.settings.value_of` after dispatch and broadcasts it
unconditionally, with no comparison against the value before the request - confirmed by
reading the function, not only by the reviewer's own scratch test of a `setting.set` to the
value already stored, which the review verdict reports as passing. Neither this task's text
nor spec.md says whether a no-op set should emit; both are silent, not permissive. Decided
here, accepted as built: the event means "a set or unset succeeded," not "the value differs,"
and a subscriber must tolerate receiving it more than once for the same value. Task 06, where
the app subscribes for real, is built against this meaning.
