---
kind: task
step: 9
delivers: [R1, R10]
size: 3
---
# Task: The app subscribes to event.watch and decodes tree events

## What to build

Plan step 9, split into groundwork (this task) and behaviour (task 11), the same split `the-cursor-animates-by-default`'s own plan used for its own wire change. This task only opens the subscription and decodes what arrives - nothing yet acts on it.

In `crates/app/src/startup.rs`'s attach sequence, add one more subscription alongside the existing control requests, before the connection is handed to `Client`/`Writer` (the same "queue the attach result first, register the attachment's queue second" ordering `decision-2`'s addendum states): `event.watch --for <the six names below> <the shown session>`, with no `--all`. Checked directly, not assumed, before writing this: `pane.created`/`pane.closed`/`tab.created`/`tab.closed` (`crates/server/src/runtime/start.rs:338-391`, `close.rs:329-374`, `moving.rs:73-78`) and `pane.focused`/`tab.focused` (`emit_focus_event`, `events.rs:97`) are each broadcast through `broadcast(state, &event, scope)` with that session's own id as `scope` - never the scope-free `broadcast_to_every_subscriber` path `setting.changed` alone uses - so a session-filtered subscription with no `--all` already receives every one of them for the shown session and none from any other. Re-confirm this against `main` as it stands when this task is built; if any of these call sites has changed its own scope argument, this task's own design is wrong in that one detail and must be corrected, not assumed.

In `crates/app/src/client.rs`'s `drain`: today's fatal "protocol-level surprise" arm groups `Incoming::Event` with `Hello`/`Request`/`UnknownStream`/`Malformed` and returns `false`. Give `Incoming::Event` its own arm: decode it as a `steg_sdk::TreeEvent` and send a new `ClientEvent::Tree(TreeEvent)` to the foreground - do not act on it here. Any event name this build does not recognise, and every `Incoming::UnknownEvent`, is ignored (a `continue`), never fatal.

Nothing in `window.rs` reads `ClientEvent::Tree` yet in this task - that is task 11.

**Amended 2026-12-21 - a version skew must not be a hard decode failure with no explanation.**
`steg_sdk::TreeEvent`/`steg_sdk::TreeSnapshot` carry `steg_sdk::PaneRecord`
(`crates/sdk/src/record.rs:87-135`), and this task is the first thing in `crates/app` that ever
decodes either one (confirmed: `crates/app` has no call to `.watch()` and no decode of a
`TreeSnapshot` anywhere today, the same grep `names-for-panes-nobody-named`'s own review ran).
`PaneRecord` gained a required field, `name: String` (`:134`, added by pull request 204,
`names-for-panes-nobody-named` task 08), with no `#[serde(default)]` and no `Option` wrapper -
confirmed by reading the struct directly, immediately above the field (`:128-133`), which this
task re-confirms rather than taking the review's word for it. Every field this struct, and every
sibling record, has gained after its own first commit was declared `Option<T>` from the moment it
arrived, never changed since: `program_status`, `status` and `size` all arrived together in
commit `01a74fd8` ("Server: tab list, tab show, pane list, and the status a pane and a tab
show"), each already `Option<T>`; `TabRecord::shown_status` in the same commit, also `Option<T>`;
`ClientRecord::last_active` in `191fbf53` ("Server: client list and client show"), also
`Option<String>`. `name` is the first field ever added to an already-shipped record as a bare,
required type.

This matters because this task's own build can run against a server built before
`names-for-panes-nobody-named` landed (the owner's own installed binaries need not upgrade
atomically) - and the hello handshake does not catch that mismatch before a record is ever
decoded. Read directly, not assumed: decision-2 §7 freezes exactly one number, `protocol`, and
says why in its own words - "one number covers the framing, the control envelope and the
terminal data representation, because they ship in one binary... a mismatch between them is not
partly recoverable." A build from before `name` existed and a build from after it both still
declare the identical `protocol` integer and complete the handshake normally - `protocol` was
never meant to carry a single record gaining a field, the same precedent decision-2 §3's own
"Addendum, 2026-11-17" states for the `Ended` addition: "The protocol version (section 7) does
not change for this, as it did not when a screen gained its size: nothing built against version 1
has shipped." The API's own version, `api`, is self-described (decision-2 §7's own "a client may
know of methods this server does not have, and finds out by asking"), not gated by the handshake
either. Doc-2 §6's "`--json` is a contract... fields only ever added" and doc-14's own tree shape
(`pane id, label, title, cwd, program, exit_code, status, name`) both protect the other
direction only - an older client reading a newer server's extra field, which it can simply
ignore - never a newer client's own fixed-shape type meeting an older server's reply that lacks a
field the type requires. Doc-14 read in full: it says nothing at all about this direction either.

Decided here, not left to this task to guess: give `PaneRecord::name` `#[serde(default)]`, so a
reply from a server that predates the field decodes with `name: String::default()` (`""`) rather
than a hard "missing field `name`" error - the first of the review's two options, recommended
because the second (the handshake itself refusing a mismatched server before any record is
decoded) does not exist today and decision-2 §7 ties what the handshake *can* refuse to the one
frozen `protocol` integer, not to any one record's own fields; nothing short of a new decision
record could make the handshake do that, and nothing here proposes one.

**Stated plainly, per the owner's rule: this is not within this task's own files.** The change is
one `#[serde(default)]` attribute on `crates/sdk/src/record.rs` - a file this task's own "What to
build" never names (only `crates/app/src/startup.rs` and `crates/app/src/client.rs`), and one
`plan.md`'s own file list (`intent/a-window-to-work-in/plan.md:42`) names explicitly under "Read,
not changed" for this whole intent. This task does not touch it. The fix is its own task - small
(one field, one attribute, one test) - filed most naturally against `names-for-panes-nobody-
named` (the intent that added the field) rather than against this one, and this task depends on
it landing first.

If that task has landed by the time this one is built, this task's own test decodes a
`PaneRecord`/`TreeSnapshot` JSON payload with the `name` key removed and asserts it decodes
successfully with `name` empty, rather than failing with a decode error - proving the chosen
behaviour holds end to end, not only that the sdk's own type now permits it. Task 10 does not
display anything from what it decodes (this section's own first line); a missing `name` showing
as `""` to a person is whichever later task first draws a pane's name from a `TreeSnapshot`'s own
`PaneRecord` to answer for, named here so it is not assumed solved. If that other task has not
landed when this one is built, this task's own pull request says so plainly - the same way task
03's own "if `size::inset` is not yet on `main`" clause discloses an unmet prerequisite rather
than silently skipping the test - and still opens the subscription and decodes `Incoming::Event`
as planned; the missing-field test is then owed by whichever of the two tasks lands second.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The six broadcast-scope citations above were re-checked against `main` as it stands when this task is built, and the outcome is reported on this task's own pull request.
- A functional test (server crate) asserts a connection subscribed with `event.watch --for <one of the six> <session>`, no `--all`, receives that event when it is broadcast for that session and not when broadcast for a different one.
- A unit test asserts an `Incoming::Event` carrying a valid `TreeEvent` reaches `ClientEvent::Tree`, not the fatal-disconnect path; a second asserts an unrecognised event name is ignored, not fatal. Negative control: revert `Incoming::Event` to the old fatal arm and confirm both tests fail.
- The version-skew finding (Amended 2026-12-21) is settled: `PaneRecord::name` tolerating a missing key via `#[serde(default)]` is recommended, stated plainly as a change outside this task's own files (`crates/sdk/src/record.rs`, which `plan.md` lists as "Read, not changed" for this intent) and therefore its own task, filed against `names-for-panes-nobody-named`. If that task has landed by the time this one is built, a test decodes a `PaneRecord`/`TreeSnapshot` payload missing `name` and asserts it decodes with `name` empty rather than failing; if it has not landed, this task's own pull request says so plainly and that test is deferred to whichever of the two tasks lands second.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app` and `steg-server`), posted on the pull request.
