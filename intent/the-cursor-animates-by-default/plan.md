---
kind: plan
---
# Plan: The cursor animates by default

## Order differs from the spec's own slices, decided after the spec merged

The spec's own "Slices" section orders painting (R1) before the watcher and the wire (R5),
on purpose: slice 1 "gives Bruk an animated cursor by default" with R5 "not met in this
slice... named here, not papered over." The owner was offered exactly that interim state as
a stopgap and declined it, 2026-12-20, relayed by the orchestrator: "im not looking to get
this sooner." So `main` must never carry a build where the cursor animates regardless of an
explicit steady request, even temporarily between two merged pull requests. This plan
reorders the spec's own slices accordingly: the watcher and its fact land first, with no
behaviour change; the default only flips once the fact already exists to honour a steady
request against. R1 and R5 become true together, in the same step, never one before the
other. This note is the record of that reversal; the spec itself is not amended - the order
of work is the plan's own to decide, no requirement's words change, and `asdlc` gives no way
to edit an accepted spec in place.

## Files that change

- crates/sdk/src/screen.rs
- crates/kernel/src/cursor_blink_request.rs (new)
- crates/kernel/src/lib.rs
- crates/kernel/src/terminal.rs
- crates/app/src/terminal_element.rs
- crates/app/scenarios/echoed-keys.toml
- crates/app/scenarios/scrollback.toml
- crates/app/scenarios/mouse-report.toml
- crates/app/scenarios/mouse-alt-screen-arrow-keys.toml
- crates/app/scenarios/mouse-alt-screen-arrow-keys-decckm.toml
- crates/app/scenarios/mouse-release-outside-grid.toml
- crates/app/scenarios/cursor-animates-by-default.toml (new)
- crates/sdk/src/tree_event.rs
- crates/sdk/src/description/methods/event.rs
- crates/sdk/src/description/methods/tests.rs
- crates/server/src/runtime/events.rs
- crates/server/src/runtime/mod.rs
- crates/server/tests/events.rs
- crates/server/tests/kernel_write_throughput.rs
- crates/sdk/src/setting.rs
- crates/app/src/startup.rs
- crates/app/src/client.rs
- crates/app/src/window.rs

Read, not changed - already generic over the registry, confirmed directly:
- crates/kernel/src/setting.rs (`Settings::set`/`unset`, `:59-82`)
- crates/server/src/dispatch/setting.rs (`list`/`show`/`set`/`unset`, `:70-97`)
- crates/sdk/src/wire/connection.rs (`Incoming::Event`/`UnknownEvent`, `:153-166` - already
  keyed off `description.event(&name).is_some()`, so adding `setting.changed` to `events()`
  is what makes it arrive as `Event`, not `UnknownEvent`; nothing here needs to change)
- crates/app/src/accessibility.rs (`reduce_motion_enabled`, the stub R6 reads unchanged)
- crates/app/src/model.rs (`Model::cursor()` already returns the whole `steg_sdk::Cursor` by
  value, confirmed directly - `Cursor` derives `Copy` and is assigned wholesale, `self.cursor
  = cursor`/`cursor: screen.cursor` - so `Cursor` gaining `blink_request` in Step 2 reaches
  `Model::cursor().blink_request` with no code change here at all)

## Order of work

### Step 1: The kernel-side watcher, alone

Groundwork - no behaviour change, no wire change, nothing yet reads its fact outside its own
tests. No `- delivers:` line: R5 does not hold until Step 3, where painting actually honours
the fact this step only computes and tests in isolation.

**Sized 8, at this plan's own ceiling.** When tasks are cut from this step, try splitting it
in two, each leaving `main` green: first "the watcher and its direct tests" (the struct, the
four recognised sequences, the fallback, the `?12l`/`?12h` departure, and the direct
kernel-level test suite above, with no caller at all yet); then "called from the write path,
with the differential and throughput proof" (wiring `observe` into `Terminal::write_piece`/
`feed_settling_an_owed_anchor_if_the_alternate_screen_is_left`, and the two tests that need
that wiring to exist - the differential test, which feeds bytes through the real write path
to compare against the engine, and the throughput test, which measures that same path). This
plan still carries it as one step; the split is for whoever cuts tasks from it to try, not
decided here.

`crates/sdk/src/screen.rs` gains the `BlinkRequest` enum (`NoRequest`/`Blinking`/`Steady`)
exactly as the spec's Design gives it - on its own, with no field on `Cursor` yet and no
wire shape change (`Cursor` is untouched in this step; adding an unused `pub enum` to this
crate changes nothing already serialised). Round-trip tests for the enum alone, beside
`every_cursor_shape_round_trips` (`:719-735`). Building the real wire shape change (`Cursor`
gaining a field of this type) is still Step 2, not this one.

`crates/kernel/src/cursor_blink_request.rs` (new): a small struct holding the watcher's
running state (the current `BlinkRequest`, the sdk's own type, read straight from `steg_sdk`
- the kernel already depends on it for every other wire-facing shape it builds, so this
invents no second type and needs no later conversion), plus whatever partial-sequence state
a scan left mid-piece (a partial `CSI`, a partial parameter list, a lone `ESC`, or "inside a
string type"), and `pub(crate) fn observe(&mut self, bytes: &[u8])` and a reader of the
current fact - implementing exactly the four recognised sequences, the five skipped string
states, the conservative fallback and the `?12l`/`?12h` departure the spec's Design section
states in full. No I/O, no `third_party` touched, `#![forbid(unsafe_code)]` (already at
`crates/kernel/src/lib.rs`'s top) unaffected. `crates/kernel/src/lib.rs` gains `mod cursor_
blink_request;` (private - only `Terminal` uses it).

`crates/kernel/src/terminal.rs`'s `Terminal` struct gains a field holding one watcher
(constructed fresh alongside `Terminal::new`, "one watcher per pane, matching one engine per
pane"). `write_piece` (`:486-498`) and `feed_settling_an_owed_anchor_if_the_alternate_screen_
is_left` (`:641-668`) each gain a call to the watcher's `observe` with the exact same byte
slice passed to `self.engine.vt_write`, alongside it, never instead of it, in both of
`write_piece`'s branches that call `vt_write` directly and in the byte-at-a-time path the
second function takes. Nothing reads the watcher's own fact back out of `Terminal` yet -
`read_cursor`, `Cursor`, and every test that would observe a behaviour change are untouched
in this step; a test-only accessor on the watcher itself (or on `Terminal`, `#[cfg(test)]`-
gated if it should not be part of the crate's real public surface yet) is what this step's
own tests call.

**Kernel tests (direct, one named input at a time)**, in `cursor_blink_request.rs`'s own
`#[cfg(test)]` module: no bytes sent (baseline `NoRequest`); DECSCUSR 0 through 6, each with
no params and with an explicit `0`; mode 12 set then reset, alone and combined with an
unrelated mode (`?25;12h`/`?12;25h`); RIS; DECSTR; a reset to default after an explicit
steady choice; a sequence split at every byte boundary (the `for (0..case.input.len + 1)
|split|` idiom `third_party/ghostty/src/stream.zig`'s own tests use, and this crate's `find_
byte` tests already follow); each recognised sequence appearing, unrecognised, inside each of
the five string types and as plain printed text; `cnorm`'s own bytes (`\E[?12l\E[?25h`) get
their own named test asserting `NoRequest`.

**The differential test** (unit - logic, no doubles: the vendored engine is a compiled-in
dependency the kernel's Rust API already treats as pure computation, `crates/kernel/
CLAUDE.md`, not an outside-world boundary to fake; following `find_byte_agrees_with_a_plain_
scan_at_every_boundary_that_matters`'s and task 16's own differential-test precedent): a
corpus of real escape-sequence transcripts, and seeded random splits of each, fed to both a
real pinned engine instance and the watcher, asserting agreement with the engine's own
`blinking` wherever the two are defined to agree - except `?12l`, covered by the direct test
instead, named explicitly as excluded.

**The throughput test** (a direct measurement of kernel logic - `Terminal::write` - run from
`crates/server`'s own tests only because the kernel may not read the clock itself,
`kernel_write_throughput.rs:1-14`'s own doc; not one of the four named test kinds and not a
pass/fail gate in the file itself, judged by hand against the printed numbers, same as task
16's own precedent) extends `crates/server/tests/kernel_write_throughput.rs`'s own existing
`measure_one_write`/`measure_five_times` pattern (`:47-80`) with a before/after pairing
across this step, on a pane below the scrollback cap and one at/over it - the same
four-number budget `throughput_below_cap`/`throughput_at_cap` (`:81-107`) already measure,
re-run rather than assumed still cheap: stop and report, per doc-9 R19, if either "after"
number is more than 10% slower than its own "before" pairing.

Proof: every kernel test above, each with its own negative control - the `cnorm` test
(change the watcher's own `?12l` handling from `NoRequest` to `Steady` and confirm it fails);
the differential test (change the fallback to report `Steady` on an unresolved input instead
of leaving the fact unchanged, and confirm it disagrees with the engine on at least one
corpus input or random split); the throughput test (no scratch-edit control - run once
before this step's own commit, once after, both posted). `just test -p steg-sdk -p
steg-kernel -p steg-server` (the throughput test's own file lives in `crates/server/tests/`,
per its own doc, `kernel_write_throughput.rs:1-14` - or whatever `just show-affected`
selects for the real diff).

### Step 2: The fact on the wire

Groundwork - no `- delivers:` line: R5 still does not hold until Step 3 reads this fact in
painting. No behaviour change: "painting unchanged" is this step's own constraint, confirmed by what
it touches - `crates/app/src/terminal_element.rs` is not in this step's file list at all.

`crates/sdk/src/screen.rs`'s `Cursor` (`:132-144`) gains `pub blink_request: BlinkRequest`
(Step 1's own enum, already in this crate), next to the unchanged `blinking: bool`. This is
the step that actually changes `Cursor`'s own serialised shape - Step 1's enum alone changed
nothing already on the wire. Round-trip tests alongside `every_cursor_shape_round_trips`
(`:719-735`): one per `BlinkRequest` variant, on `Cursor` directly (the same shape that test
already takes).

`crates/kernel/src/terminal.rs`'s `read_cursor` (`:1823-1833`) gains a `blink_request:
BlinkRequest` parameter (Step 1's watcher already reports this exact type - no conversion
needed), filled by its two callers -
`Terminal::screen` (`:850-854`) and `Terminal::changes_since` (`:931-940`) - from `self`'s
own watcher's current fact (Step 1), read fresh on every call the same way `cursor.blinking`
itself already is.

`crates/app/src/model.rs` needs no change (confirmed above, "Files that change"): `Model`'s
own `cursor: Cursor` field and `cursor()` accessor already carry the whole struct by value,
so `blink_request` reaches `model.cursor().blink_request` the instant `Cursor` carries it,
with nothing in this crate written for it.

This is the wire change (decision-2's own precedent: a screen gaining its `size` field did
not bump the protocol version either, "nothing built against version 1 has shipped" - the
same reasoning applies again here). **The owner restarts the server after taking a build at
or after this step** - an app built before it talking to a server built after it, or the
reverse, fails to decode `Cursor` at all; no version negotiation is added.

Proof: the round-trip tests (ordinary serde round trips - no negative control needed, the
testing skill's own exemption for a pure-function unit test); `just test -p steg-sdk -p
steg-kernel`.

### Step 3: Painting animates by default, unless the fact says steady
- delivers: R1, R5, R6, R7

`cursor_paint_plan` (`crates/app/src/terminal_element.rs:452-482`) drops `blink_requested`
from its signature and gains `steady_requested: bool` in its place - the fact Steps 1-2
built, read by the caller (`paint_cursor`) as `matches!(cursor.blink_request, BlinkRequest::
Steady)`. The gate (`:471`) becomes:

```
if focused && !steady_requested && !reduce_motion && !ended {
    return CursorPaint::Dissolve;
}
```

(No `animation_enabled` term yet - the `cursor-animation` setting does not exist until Step
E, which adds it as this gate's fourth input. This step animates by default, honours an
explicit steady request, and nothing else, exactly R1 and R5 together, no more.) The
`!visible` check (`:462-464`), the non-`Block` shape arms (`:465-469`) and the `!focused` arm
(`:474-480`, R7) are untouched, read in the same order as today, above this one branch.

`cursor_paint_plan_matches_the_engineers_own_table` (`:1681-1735` and on) replaces
`blink_requested` with `steady_requested` in `EVERY_COMBO_OF_THREE` (still three inputs:
`steady_requested`/`reduce_motion`/`ended`, for the focused-`Block` case) and asserts
`Dissolve` whenever `!steady_requested && !reduce_motion && !ended`, `Steady` otherwise; the
unfocused and non-`Block` rows are unchanged, still asserting `Hollow`/`Underline`/`Bar`
regardless (R7's own regression guard, carried forward unedited).

**The design artifact (read directly, 2026-12-20, not taken on the spec's report of it):**
`https://claude.ai/artifact/Ex9HHnDNY8C8fxV6BR4WVZ`, `project/Atoms.dc.html`, the Cursor
atom's own "Rules" list, verbatim: "Filled in the session colour when active; a hollow
outline otherwise, as terminals have always done." / "While it waits for a key it dissolves
and re-forms: the cell is six pieces, two columns by three rows, which go out one at a time
in a fixed, scattered order and come back in the reverse order. Each piece is medium shade
for one step on its way out and on its way back. One cycle is 1.4 seconds: whole for about
600 ms, out over 250 ms, empty for about 300 ms, back over 250 ms." / "It moves only in the
active pane of the focused window, and only when the program has asked for a blinking
cursor. Everywhere else it is filled and steady, or the hollow outline." This step's own
change is to the third sentence's default only (C1, decided: "keep animate by default"); the
first two sentences, and the timing numbers in the second, are exactly what this step leaves
alone - the six-piece dissolve itself, and its 1.4s/600ms/250ms/300ms/250ms timing, are
unchanged by every step in this plan. Also read, as background rather than as the rule
itself: `project/CursorMotion.dc.html`, the exploration page the dissolve was chosen from
("Chosen: 2B, the scattered dissolve through medium shade. The Cursor atom now carries it as
its rule; the other options stay here as the record of what it was chosen from.") - history
of the choice, not a second statement of the current rule, not cited as authoritative over
Atoms.dc.html.

**Scenarios, one at a time - every file `crates/app/scenarios/` holds on `origin/main` as of
2026-12-20 (`git ls-tree -r --name-only origin/main -- crates/app/scenarios/`, eight files:
the four this plan's earlier draft already covered, plus four mouse scenarios that merged
with pull request 143 after that draft was written), not a hardcoded list:**

| Scenario | Treatment at this step | Why |
|---|---|---|
| `cursor-dissolve.toml` | Unchanged | Already sends an explicit `printf '\e[1 q'` (DECSCUSR, blinking) before any idle wait - `steady_requested` is `false` regardless of the new default, so nothing this scenario's own stills show changes. Confirmed by running it and comparing, byte-identical. |
| `focus-change-dissolve.toml` | Unchanged | Same reason, same confirmation. |
| `echoed-keys.toml` | Edited: `program` gains an explicit steady request (`printf '\e[2 q'`) before `exec cat`, the same place `cursor-dissolve.toml`'s own `printf` already sits | This scenario is about cursor *position*, not animation, and today sends no DECSCUSR at all - without this edit its idle waits would start dissolving under the new default for a reason unrelated to what it proves. The explicit steady request keeps every one of its stills byte-identical to today's, proven directly by running it before and after this step and diffing the captures. |
| `scrollback.toml` | Same edit (a steady request added to `program`), same reason | About scrollback paging, not animation; same proof, byte-identical stills. |
| `mouse-report.toml` | Edited: `program`'s own existing `printf '\033[?1006h\033[?1002h'` gains a steady request as the same printf's first bytes, `printf '\033[2 q\033[?1006h\033[?1002h'` | About mouse reports, not animation. Checked directly, not assumed: this program already `stty raw -echo`s before that printf, so input echo is irrelevant here regardless - the printf is the program's own direct output to the engine, never touched by `raw`/`-echo` (those termios settings govern *input*, not a program's own writes to its own stdout), so the same steady request reaches the engine exactly as the mode-enabling bytes already do, with no `-echoctl` concern at all (nothing here ever sends a key/text step with an `ESC` byte for echo to mangle). First idle wait (`wait_ms = 500`) stays byte-identical. |
| `mouse-alt-screen-arrow-keys.toml` | Same edit to its own printf: `printf '\033[2 q\033[?1049h'` | Same reasoning - `stty raw -echo` already follows, output-only printf, no key/text step. First idle wait (`wait_ms = 300`) stays byte-identical. |
| `mouse-alt-screen-arrow-keys-decckm.toml` | Same edit: `printf '\033[2 q\033[?1049h\033[?1h'` | Same reasoning. First idle wait (`wait_ms = 300`) stays byte-identical. |
| `mouse-release-outside-grid.toml` | Same edit: `printf '\033[2 q\033[?1006h\033[?1002h'` | Same reasoning (`stty raw -echo` precedes it, same as `mouse-report.toml`). First idle wait (`wait_ms = 500`) stays byte-identical. |
| `cursor-animates-by-default.toml` (new) | A new scenario, built for exactly this step. `program` must still be `sh -c "stty -echoctl; exec cat"`, the same `echoctl`-off technique every other scenario that sends an `ESC` byte already uses - `echoed-keys.toml`'s own comment says why: with `echoctl` on, a lone `ESC` echoes back as the two visible characters `^[` instead of the real byte, so a `Step::PaneInput` injection of `cnorm`'s bytes would never reach the terminal engine as the real sequence at all. If the scenario loader turns out not to pass a `\u001B` escape through `pane_input` unmangled (checked when this is written, not assumed), the fallback is the pane's own `program` sending the bytes itself through `printf`, the same technique `cursor-dissolve.toml` already uses for its own DECSCUSR. | Two things, and only these: (a) a fresh pane that sends no cursor request at all animates once idle and focused (R1) - an idle wait inside the dissolve's own cycle, long enough to land mid-fade, with a still showing it; (b) `cnorm`'s own bytes (`\E[?12l\E[?25h`), injected through `Step::PaneInput` (the same mechanism `scrollback.toml`'s own "new output while scrolled back" step already uses) rather than a real curses program, resolve to `NoRequest`, not `Steady` - a further idle wait after that injection, with a still showing the cursor animating again, not frozen (R5's own correction for the defect this intent exists to fix). |

Proof: the rewritten table test (negative control: restore the old `blink_requested &&`
form, dropping `steady_requested` entirely, and confirm an explicit DECSCUSR 2 row now
dissolves); every scenario's stills, confirmed and posted per `.claude/skills/testing/
SKILL.md` and `crates/app/CLAUDE.md`'s image rule - all eight existing scenarios run and
their stills compared (two, `cursor-dissolve.toml`/`focus-change-dissolve.toml`, confirmed
unchanged with no edit at all; six edited - `echoed-keys.toml`, `scrollback.toml`, and the
four mouse scenarios - each posted as byte-identical before/after its own one-line `printf`
addition), plus the new scenario's own stills posted as the proof of (a) and (b) above;
`just test -p steg-app`.

### Step 4: The `setting.changed` event and the scope-free broadcast

Groundwork - no `- delivers:` line. The event mechanism this step builds is general (any
registered setting, `cursor-animation` included once Step 5 registers it), proven here
against `appearance`, the one setting that already exists - R4 itself does not hold until
Step 5, where the app actually subscribes to this and a real window follows a real change.

**The event.** `crates/sdk/src/tree_event.rs`'s `TreeEvent` (`:18-133`) gains `SettingChanged
{ name: String, value: String }`, `#[serde(rename = "setting.changed")]`, declared next to
`PaneStatusChanged` - `to_wire`/`parse` (`:135-180`) need no change, both already generic
over the enum's own serde tag. `crates/sdk/src/description/methods/event.rs`'s `events()`
(`:58-180`) gains a matching record, `setting.changed`, fields `name`/`value` (both
`ValueKind::Text`). `event.watch`'s own `for` parameter (`event_methods`, `:7-52`, already
`ValueKind::Choice(event_names.to_vec())` built from `events()`) needs no separate change -
the new record is what makes `--for setting.changed` a legal value at all.

This is the one place the spec's own area of concern C2 asks for words, not only code:
`event_methods`'s `details` string (`:11-17`) gains a sentence saying a setting change
reaches every subscriber whose `filter.name` allows it regardless of session, unlike every
other event here - so a CLI user watching one session with a plain `event.watch` is not
surprised to see a setting change arrive too.

**Two existing tests have to grow with it, found by reading them, not assumed**:
`crates/sdk/src/description/methods/tests.rs`'s `events_has_r38s_fourteen_m1_names_each_
once` (`:204-224`) asserts `api.events.len() == 14` and lists all fourteen names by hand -
this fails the moment a fifteenth is added, renamed here (`events_has_fifteen_names_each_
once`, the `r38s`/`fourteen` wording no longer true: R38 is M1's own list and `setting.
changed` is not one of its names) with the count and the list both updated. `crates/sdk/src/
tree_event.rs`'s `every_variant_matches_the_fields_its_own_event_declares` (`:258-369`)
asserts `examples.len() == 14` against its own hand-built `Vec` of one example per variant -
gains a `("setting.changed", TreeEvent::SettingChanged { name: "appearance".to_string(),
value: "dark".to_string() })` entry and its count updated to 15.

**Emitting and broadcasting it.** `crates/server/src/runtime/mod.rs`'s generic dispatch arm
(`:294-330`) gains a call, alongside the existing `emit_focus_event(state, context,
&resolved)` (`:326`), to a new `emit_setting_changed_event(state, &resolved)` for
`resolved.method` in `"setting.set"`/`"setting.unset"`: reads the setting's name from
`resolved.params["target"]` and its *resulting* value from `state.settings.value_of(name)`
(read after dispatch already ran, never re-derived from the request's own `value` - `unset`
carries none). This fires for any registered setting, `appearance` included, today. `crates/
server/src/runtime/events.rs` gains both `emit_setting_changed_event` (beside `emit_focus_
event`, `:61-` on) and `broadcast_to_every_subscriber(state: &State, event: &steg_sdk::
TreeEvent)`: the same loop `broadcast` (`:303-326`) already runs over `state.subscribers.
values()`, `Connection::emit_event`, `enqueue_control`/shutdown-on-failure - but with
`filter.session` never checked, only `filter.name`, since a setting has no session to match
against (Design's own reasoning, "a deliberate asymmetry from every other event").

Proof: a connection-level functional test (new, `crates/server/tests/events.rs`, built from
its own existing `start_server`/`connect_and_handshake`/`subscribe`/`call`/`read_event`
helpers, `:29-190`, the same pattern every test below `// --- AC #1` already uses, proven
against `appearance` - the one setting this step can reach without Step 5) - a second
connection calls `subscribe(&mut sub_stream, &mut sub_connection, None, Some("setting.
changed"), true)`, a first calls `call(..., "setting.set", params![("target", "appearance"),
("value", "dark")])`, and `read_event` on the second's stream decodes `TreeEvent::
SettingChanged { name: "appearance".into(), value: "dark".into() }`. Negative control: call
`broadcast(state, &event, scope)` (the existing, session-scoped function) in place of
`broadcast_to_every_subscriber` and confirm the test fails - the second connection,
subscribed with `--all`/`session: None`, still receives nothing, since `setting.set` has no
session of its own to pass as `scope`. `just test -p steg-sdk -p steg-server`.

### Step 5: The `cursor-animation` setting, end to end
- delivers: R2, R3, R4

Everything needed for a setting to exist, be read at startup, be changed live, and reach the
running window, in one step - "a setting that is listed and settable but read by nothing
must not sit on `main`." Depends on Step 4 (the event and broadcast mechanism already
exist and are already proven against `appearance`) and Step 3 (`cursor_paint_plan`'s gate
already has `steady_requested`, so this step adds the next input alongside it, never
reopening Step 3's own change).

**The registry entry.** `crates/sdk/src/setting.rs`'s `settings()` (`:45-52`) gains a second
entry, built the same shape as `appearance`:

```rust
Setting {
    name: "cursor-animation",
    value: ValueKind::Choice(vec!["on".into(), "off".into()]),
    default: "on",
    summary: "Whether a focused, visible block cursor dissolves when idle, unless the \
              program has asked for a steady one (R1, R5)",
}
```

A test the same shape as `appearance_is_a_closed_choice_of_system_light_and_dark_defaulting_
to_system` (`:61-73`): `cursor_animation_is_a_closed_choice_of_on_and_off_defaulting_to_on`.
`every_name_is_unique` and `no_setting_declares_a_target_path_or_argv_value` (`:76-100`)
already iterate `settings()` generically and need no change, but now also cover this entry.
No dispatch or kernel change: `crates/server/src/dispatch/setting.rs`'s `list`/`show`
(`:70-84`) and `crates/kernel/src/setting.rs`'s `Settings::value_of`/`set`/`unset` (`:43-82`)
already iterate/validate against `steg_sdk::settings()` with no name hardcoded anywhere.

**Painting reads it.** `cursor_paint_plan` gains `animation_enabled: bool`, its gate reaching
its final form:

```
if focused && !steady_requested && animation_enabled && !reduce_motion && !ended {
    return CursorPaint::Dissolve;
}
```

`cursor_paint_plan_matches_the_engineers_own_table`'s three-input combination (Step 3) widens
to four (`steady_requested`/`animation_enabled`/`reduce_motion`/`ended`), restoring the
shape the table test had (R5's fact and the setting both real inputs) before this plan split
Design's own slices apart.

**As built (task 06).** The app had by then gained the subscription this step describes below,
for the `appearance` setting: `attach_over` calls `event.watch` for every event and `drain`
passes `setting.changed` on as `ClientEvent::Tree`, tolerating events it does not know. So the
step adds no second subscription, no `ClientEvent::Setting` and no change to `drain`. It reads
`setting.show cursor-animation` after `event.watch`, so a change made between the two is among
the buffered events, and the window applies `TreeEvent::SettingChanged` through
`resolved_cursor_animation_enabled`. R2 to R4 are unchanged.

**The app's own subscription.** `crates/app/src/startup.rs`'s `attach_over` (`:224-377`)
gains two more blocking control requests, in the same sequence, before `pane.attach`
(`:300-324`): `setting.show cursor-animation` (seeding the starting value - `event.watch`'s
own reply is a `TreeSnapshot`, which carries nothing about settings) and `event.watch --for
setting.changed --all`, registered before the connection is handed to `Client`/`Writer`
(matching decision-2's own "queue the attach result first, register the attachment's queue
second" ordering). `Attached` (`:94-119`) gains `pub cursor_animation_enabled: bool`.

`crates/app/src/client.rs`'s `ClientEvent` (`:25-54`) gains `Setting { name: String, value:
String }`. `drain` (`:433-515`)'s surprise arm (`:500-508`) stops folding `Incoming::Event`
and `Incoming::UnknownEvent` into the same fatal case: an `Incoming::Event` whose `name` is
`"setting.changed"` parses through `TreeEvent::parse` and sends `ClientEvent::Setting`; any
other event name, or a parse failure, and every `Incoming::UnknownEvent`, is ignored (a
`continue`, not a `return false`) - a future server sending an event this app's own `--for`
filter should have excluded, or a name this build predates, is tolerated, not fatal.

`crates/app/src/window.rs`'s `AppWindow` (`:84-108`) gains a field, `cursor_animation_
enabled: bool`, set from `Attached::cursor_animation_enabled` in `apply_startup_result`
(`:163-290`). The decision itself is a plain function, not inline in `handle_client_event`
(`.claude/rules/rust.md`'s "core and shell": the decision is a function that takes data and
returns a value; `handle_client_event` takes `cx: &mut Context<Self>` and calls `cx.
notify()`, so it cannot itself be the thing a window-free test calls - this module's own
existing tests, `paste_keystroke_tests`/`key_bytes_for_model_tests` at `:1063-1189`, test
free functions like `is_paste_keystroke`/`key_bytes_for_model`, never `AppWindow`'s own
methods directly, checked directly against this file): new `fn resolved_cursor_animation_
enabled(name: &str, value: &str) -> Option<bool>` - `Some(true)` for `("cursor-animation",
"on")`, `Some(false)` for `("cursor-animation", "off")`, `None` for any other name (and,
defensively, any other value, left unchanged rather than guessed). `handle_client_event`'s
new `ClientEvent::Setting { name, value }` arm (beside `Update`/`Ended`/`Disconnected`/
`Page`, `:299-376`) calls it and, on `Some(enabled)`, sets `self.cursor_animation_enabled =
enabled` and `cx.notify()`. `paint_cursor` (`:1040-1089`) reads `self.cursor_animation_
enabled` for the gate's new `animation_enabled` parameter instead of a hardcoded `true`.

Proof:
- **R2**: the registry unit test (negative control: remove the entry, confirm it fails
  "not a registered setting"); a functional test (new, `crates/server/src/dispatch/
  setting.rs`'s own test module) over `dispatch`'s `list`/`show`, asserting the new entry's
  `name`/`value`/`default` come back unchanged from the registry (same control).
- **R3**: the app-half unit test, extending `cursor_paint_plan_matches_the_engineers_own_
  table`: `animation_enabled: false` (focused, `Block`, visible, not steady-requested, not
  reduce-motion, not ended) returns `Steady`; `animation_enabled: true` with the same other
  inputs returns `Dissolve`. Negative control: drop `animation_enabled` from the gate and
  confirm the `false` row now fails (returns `Dissolve`). No separate kernel-half control:
  `Settings::set`/`unset` for `cursor-animation` exercises the same generic machinery
  `set_changes_the_value_the_next_read_sees`/`unset_after_set_reverts_to_the_default`
  already prove for `appearance` - nothing new to control.
- **R4**: the connection-level test from Step 4, re-run with `("target", "cursor-animation")`
  in place of `("target", "appearance")` - the same mechanism, now against the real setting;
  the unit test over `resolved_cursor_animation_enabled` (`Some(false)` for `("cursor-
  animation", "off")`, `Some(true)` for `("cursor-animation", "on")`, `None` for `("
  appearance", "dark")` - negative control: make the function always return `None`, or
  always `Some(true)`, and confirm the first case fails).

`just test -p steg-sdk -p steg-server -p steg-app` (or whatever `just show-affected` selects
for the real diff).

## Owed outside the code

Not a step any task builds, carried here because it is a real consequence of Step 3 landing,
not because this plan can close it. C1 is decided ("keep animate by default", R1 stands) -
but the design artifact's own Cursor atom still states the old default in words
(`project/Atoms.dc.html`, read directly: "It moves only in the active pane of the focused
window, and only when the program has asked for a blinking cursor. Everywhere else it is
filled and steady, or the hollow outline."), and only its owner changes it (decision-10: the
artifact is Bruk's, changed by him or on his explicit instruction, never by a builder). The
spec's own proposed replacement, for his edit, not built here: "It moves only in the active
pane of the focused window. It animates by default, and is steady when the program has asked
for a steady cursor, when cursor animation is switched off in settings, or when Reduce
Motion is on." No decision record changes either way (decision-10 already states "the design
is the artifact"; editing the artifact's own page is not a change to a file under
`docs/decisions/`).

## Not built here, carried as an open point (C3, slice 4)

Decided by the orchestrator, standing in for Bruk: not built in this intent. `appearance`
through the same `event.watch`/`ClientEvent::Setting`/`broadcast_to_every_subscriber` path
Steps 4-5 build for `cursor-animation` is carried forward as a named follow-up for the owner,
with C3's own unanswered sub-question still attached - the precedence between `window.
observe_window_appearance`'s OS-driven write to `AppWindow::appearance` and a setting
override writing the same field, so one does not silently discard the other. No step above
builds it, and none is added provisionally.

## Risks

- **The watcher is a second, hand-written parser against the vendored engine's own grammar
  (Step 1, C1-adjacent in spirit, spec's own "residual, named plainly")** - the riskiest
  step by a wide margin, for two reasons the spec itself does not close: a future pinned
  engine upgrade can drift from this watcher with nobody noticing until the differential
  test next runs, and the watcher's own simplified grammar check can diverge from the real
  engine's `csi_ignore` fallback on a malformed sequence this task's own reading did not
  anticipate. Both are accepted, named risks, not defects to fix here - but Step 1 is where
  a review should spend the most time, and where a regression is least likely to be caught
  by the table test alone.
- **The write-path throughput budget (Step 1).** `observe`'s own scan runs on every
  `write_piece` call, the same hot path `might_leave_the_alternate_screen`'s own scan
  already shares - a >10% regression on either pairing is a stop-and-report per doc-9 R19,
  not a cost to merge in quietly.
- **Work already in flight on `crates/app/src/terminal_element.rs`, updated against this
  plan's own write (`asdlc task list` and the open pull requests, 2026-12-20), not against
  the spec's own, earlier snapshot:**
  - `a-terminal-to-use-every-day`'s mouse task (pull request 143) and `closing-an-idle-pane`'s
    close-refusal task are merged to `main` as of this writing - no longer open risks against
    this file.
  - `drawing-defects-seen-on-first-use`'s task 04 (hollow cursor colour, pull request 167) is
    about to merge: it adds `cursor_paint_colour(plan, session_colour, hollow_colour)` right
    after `cursor_paint_plan`, and a new `unfocused_outline_colour: Hsla` parameter on
    `terminal()`/`paint_cursor` (confirmed directly against the pull request's own diff).
    Neither touches `cursor_paint_plan`'s own signature or gate - but Steps 3 and 5 both edit
    that signature in the same file these land in first. Whoever starts Step 3 (and, later,
    Step 5) reads `terminal_element.rs` as `main` then has it, not as read while writing this
    plan, and expects `cursor_paint_colour`/`unfocused_outline_colour` to already be there.
  - `drawing-defects-seen-on-first-use`'s task 03 (padding) starts once task 04 merges, and
    changes `paint_cursor`'s own origin computation (`cell_origin`/`padded_bounds`) - a
    different concern in the same function Steps 3/5 edit the gate and parameter list of.
    No line-level overlap expected, but the same re-read-before-starting caution applies.
  - `names-for-panes-nobody-named`'s task 08 (`sdk name field`, status `waiting`) widens
    `crates/sdk/src/screen.rs`'s own pane/target shapes - the same file Step 2 adds
    `BlinkRequest`/`Cursor::blink_request` to.
  - None of these block any step above; each is named so whoever builds a step checks for a
    merge conflict or a stale line reference at the moment they start, not only when they are
    ready to open a pull request (spec's own C6).
- **`a-command-line-a-person-can-read`'s plan (merged, pull request 170) rewrites every
  noun's plain-text `list`/`show` output into an aligned table, in `crates/steg/src/cli/
  output.rs`.** Its own tasks are not yet cut as of this writing (a local `tasks/a-command-
  line-a-person-can-read` branch exists with no pull request against it) - no explicit
  ordering against it: Step 5's own proof asserts through `dispatch` directly, never a
  literal byte-for-byte CLI rendering, so it does not need to guess which form is live. The
  task cut from Step 5 says plainly that if the CLI's table output has landed by the time it
  is built, any CLI-level golden it adds follows whichever form is live on `main` then.
- **The event.watch asymmetry (C2).** Documented in Step 4's own `event.watch` method
  description, not only in code - without that sentence, a person watching one session with
  a plain `event.watch` (no `--all`) is surprised the first time a setting change from a
  different session's own connection reaches them anyway.
- **Version skew across Step 2 (the wire change).** An app built before Step 2 talking to a
  server built after it, or the reverse, fails to decode `Cursor` at all the moment Step 2
  merges - no version negotiation is added, matching decision-2's own stated precedent. The
  owner restarts the server after taking any build at or after Step 2's own pull request.

## Proof

- **R1**: `cursor_paint_plan_matches_the_engineers_own_table` (Step 3's rewritten form,
  widened again by Step 5); `cursor-animates-by-default.toml`'s own still for a fresh pane
  with no cursor request, confirmed animating.
- **R2**: `cursor_animation_is_a_closed_choice_of_on_and_off_defaulting_to_on`
  (`crates/sdk/src/setting.rs`); the functional test over `dispatch`'s `list`/`show`
  (`crates/server/src/dispatch/setting.rs`).
- **R3**: the unit test over `cursor_paint_plan` with `animation_enabled` both ways (Step 5);
  the kernel/server `Settings::set`/`unset` behaviour, already proven generically for
  `appearance`.
- **R4**: the connection-level functional test in `crates/server/tests/events.rs`, built at
  Step 4 against `appearance` and re-run at Step 5 against `cursor-animation`; the unit test
  over `resolved_cursor_animation_enabled` in `window.rs`.
- **R5**: the direct kernel tests (Step 1: no input; DECSCUSR 0-6 and no-param forms; mode 12
  alone and combined; RIS; DECSTR; reset after steady; every byte-boundary split;
  unrecognised inside each string type and as plain text; `cnorm`'s own bytes); the
  differential test over the corpus and its random splits (excluding `?12l`); the throughput
  measurement in `kernel_write_throughput.rs`, against its own 10% budget;
  `cursor_paint_plan_matches_the_engineers_own_table`'s Step 3 form (an explicit DECSCUSR 2
  row stays `Steady` even though the default is now to animate); `cursor-animates-by-
  default.toml`'s own `cnorm`-injection still, confirmed animating again afterward.
- **R6**: unchanged - `reduce_motion: true` passed directly into `cursor_paint_plan` in the
  same table test, every step from Step 3 on. Negative control: delete the `!reduce_motion`
  term from the gate and confirm the `reduce_motion: true` rows now dissolve.
- **R7**: the same table test's `focused = false` rows (still `Hollow` regardless of every
  other input) and its non-`Block` shape rows (`Underline`/`Bar`/`BlockHollow` unchanged) -
  a regression guard carried through every step from Step 3 on, never re-derived. Negative
  control: let the `!focused` arm (`:474-480`) fall through to the `Block`-only gate above it
  instead of returning early, and confirm an unfocused, visible `Block` cursor now dissolves
  or reads `Steady` instead of `Hollow`.
