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

   Negative control: call `broadcast(state, &event, scope)` (the existing, session-scoped
   function) in place of `broadcast_to_every_subscriber` and confirm the test fails - the
   second connection, subscribed with `--all`/`session: None`, still receives nothing, since
   `setting.set` has no session of its own to pass as `scope`. Revert before committing,
   post the before/after on the pull request.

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
- The new connection-level test in `crates/server/tests/events.rs` passes against
  `appearance`; its negative control (plain `broadcast` in place of `broadcast_to_every_
  subscriber`) was run, shown to fail, and reverted - posted on the pull request.
- `just test -p steg-sdk -p steg-server` passes. `just check` passes on this task's own
  branch.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, and both are
  posted on the pull request, along with the pull request's own verified push.
