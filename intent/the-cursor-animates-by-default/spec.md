---
kind: spec
---
# Spec: The cursor animates by default

## Requirements

### R1: A focused, visible block cursor dissolves whether or not the program has asked for it

Today `cursor_paint_plan` (`crates/app/src/terminal_element.rs:452-482`) returns
`CursorPaint::Dissolve` only when its `blink_requested` input is `true` (`:471`), and
`blink_requested` is `cursor.blinking`, read by `read_cursor` from the engine's own render
state (`crates/kernel/src/terminal.rs:1823-1833`) - `false` whenever the program has made no
DECSCUSR or mode-12 request at all (intent, checked finding (a)). This requirement removes
that gate for the default case: a focused, visible `CursorShape::Block` cursor, with the
`cursor-animation` setting on (R2/R3) and Reduce Motion off (R6), dissolves regardless of
whether the program asked for blinking or made no request at all. No requirement in force
states today's gate as a rule (`asdlc requirement list` names nothing for it), so nothing is
formally replaced - this intent's own problem statement is the only place the old default was
written down. Checked by rewriting the existing table test,
`cursor_paint_plan_matches_the_engineers_own_table` (`:1682-1716`), for the function's new
parameter set (Design).

### R2: `steg setting list` and `setting show cursor-animation` show the new setting

A new entry in the sdk's closed registry (`crates/sdk/src/setting.rs`'s `settings()`, `:45-
53`, next to `appearance`): name `cursor-animation`, `ValueKind::Choice(vec!["on".into(),
"off".into()])`, default `"on"` (Design, and Q1, explain the name and the choice of `Choice`
over `Boolean`). Checked by a test the same shape as
`appearance_is_a_closed_choice_of_system_light_and_dark_defaulting_to_system` (`:61-75`), and
unchanged by any dispatch code: `list`/`show` in `crates/server/src/dispatch/setting.rs`
already iterate `steg_sdk::settings()` generically (`:70-82`), so a registry entry alone is
enough for both to return it.

### R3: Switching `cursor-animation` off keeps a focused cursor steady; `unset` restores the default

`Settings::set`/`Settings::unset` (`crates/kernel/src/setting.rs:59-81`) already handle any
registered name with no kernel change. `cursor_paint_plan` reads the setting's resolved value
as a new boolean input, alongside Reduce Motion: `off` removes animation the same way
`reduce_motion = true` already does, never changing visibility, shape or the hollow/steady
split (R7). Checked by a unit test over `cursor_paint_plan` directly (no doubles needed -
`.claude/rules/testing.md`) with the setting's two values, and a functional test:
`setting set cursor-animation --value off` then an idle, focused pane's paint plan is
`Steady`; `setting unset cursor-animation` then it animates again.

### R4: A `cursor-animation` change reaches every open app window at once, with no restart

The app gains its first subscription to `event.watch`, and the server gains its first
setting-change event, `setting.changed`, delivered to every subscriber regardless of which
session (if any) it watched (Design, "Reaching an open window"). Checked by a connection-
level functional test (new, server crate): a second connection subscribed to `event.watch
--for setting.changed --all`, `setting.set cursor-animation off` issued on a first, the
second's stream receiving `setting.changed` with `value: "off"`; and an app-crate test
(`crates/app/CLAUDE.md`: a plain function, no window needed) that a `ClientEvent::Setting`
arriving on the app's own connection updates the window's cursor-animation flag before the
next paint.

### R5: A program's explicit request for a steady cursor (DECSCUSR 2, 4 or 6) is honoured, even though the default is now to animate

This is the outcome the intent's own Q2 named as not independently checkable against today's
code, and it is **not met by this spec alone**. Delivering it needs a fact - "has the program
asked for steady, for blinking, or made no request" - that the vendored engine's public
surface does not expose at the pinned version (Design, "The program's own choice"); how the
kernel obtains it is carried to area of concern C2, owned by Bruk, not decided here. Once that
fact exists, in whatever shape the owner's decision gives it: a `Block` cursor whose most
recent explicit request was steady, with no intervening blinking request, mode-12 set, or
reset to default, paints `Steady` regardless of the `cursor-animation` setting and regardless
of Reduce Motion - a program's own request is honoured the same way visibility and shape
already are, never overridden by a person's or a system's preference (the same relationship
R6 already has: Reduce Motion only ever removes animation the program would otherwise get, it
never restores animation over an explicit steady request). Checked, once the fact exists: a
kernel test against real escape sequences - none sent; DECSCUSR 0 through 6 in turn; mode 12
set then reset; a reset to default after an explicit steady choice - and `cursor_paint_plan`'s
table test, extended with this input.

### R6: With Reduce Motion on, the cursor is steady

Unchanged: `cursor_paint_plan`'s `!reduce_motion` term (`:471`) stays, reordered alongside
R1's and R3's new inputs, never replaced. Checked today, directly, by passing `reduce_motion:
true` into `cursor_paint_plan` (already how the existing table test exercises it). The real
system read stays `crates/app/src/accessibility.rs`'s `reduce_motion_enabled()` stub (`:16-
18`), owned by TASK-1.63 and not touched here (constraint table, row 4).

### R7: The unfocused hollow cursor and the character showing through under it are unchanged

`cursor_paint_plan`'s `!focused` arm (`:474-480`, `CursorPaint::Hollow`) and its handling of
`CursorShape::Underline`/`Bar`/`BlockHollow` (`:465-469`) are untouched by every requirement
above: each adds a new input only to the one branch that decides `Dissolve` vs `Steady` for a
focused, visible `Block` cursor. Checked by the same table test (R1): its existing rows for
`focused = false` and for every non-`Block` shape must still match the engineer's own table
exactly - a regression guard, not a new case.

## Design

### Painting (R1, R3, R5, R6, R7)

`cursor_paint_plan`'s gate (`:471`) becomes, once every slice below has landed:

```
if focused && !steady_requested && animation_enabled && !reduce_motion && !ended {
    CursorPaint::Dissolve
}
```

`steady_requested` is R5's fact; `animation_enabled` is R3's setting, resolved by the caller
(`paint_cursor`/`paint_cursor_fade`, `:1048-1111`) before each call, the same way
`reduce_motion` already is. Nothing else in the function changes: the `!visible` check, the
non-`Block` shape arms, and the `!focused` arm (R7) are read in the same order as today, above
this one branch.

Slice 1 (below) ships this function with `steady_requested` dropped entirely - R5's fact does
not exist yet, so there is nothing to pass. The table test's own eight-row combination
(`blink_requested`/`reduce_motion`/`ended`, `:1687-1716`) becomes four rows
(`animation_enabled`/`reduce_motion`/`ended`) until R5's slice adds the fifth input back.

### The setting (R2, R3)

`crates/sdk/src/setting.rs`'s `settings()` gains one entry, built the same way `appearance`
is. `crates/server/src/dispatch/setting.rs` is untouched: `list`, `show`, `set` and `unset`
are already generic over the registry (`:70-98`). The app reads the resolved value once at
startup and again on every `setting.changed` event (below) - never by polling `setting.show`
itself after startup.

### Reaching an open window (R4)

Comparable facts already reach a client this way: `pane.title_changed`, `pane.status_changed`
and every other row in `crates/sdk/src/description/methods/event.rs`'s `events()` (`:52-172`)
are `TreeEvent` variants (`crates/sdk/src/tree_event.rs`), broadcast by the server
(`crates/server/src/runtime/events.rs`'s `broadcast`, `:303-326`) to every connection
subscribed through `event.watch` (`crates/server/src/dispatch/event.rs`) whose `Filter`
(`:56-73`) allows it. This is the one general mechanism steg already has for "a client learns
of a state change without asking again," so this requirement extends it rather than building
a second one - but the app is not a client of it today: grepping `crates/app/src` for
`event.watch`/`TreeEvent`/`watch(` finds nothing. The subscription has to be created, not
extended.

**The event.** `TreeEvent` (`tree_event.rs`) gains `SettingChanged { name: String, value:
String }`, declared the same way `PaneStatusChanged` already is (`:1-180`'s own `#[serde(tag =
"event", content = "data")]` makes this mechanical: `to_wire`/`parse`, `:166-179`, need no
change). `events()` gains a matching record, `setting.changed`, with `name`/`value` text
fields. `event.watch`'s own `for` parameter is declared `ValueKind::Choice(event_names.to_vec
())`, built from this same `events()` list (`event.rs:16-24`) - adding the record is what
makes `--for setting.changed` a legal value at all; no separate registration anywhere else.

**Emitting it.** `Runtime::handle`'s generic dispatch arm (`crates/server/src/runtime/mod.rs:
305-329`) already runs `emit_focus_event` after a successful response, for whichever request
it was (a no-op for everything but `tab.focus`/`pane.focus`). This requirement adds
`emit_setting_changed_event` to the same spot, for `resolved.method` in `"setting.set"`/
`"setting.unset"`: it reads the setting's name from the request's `target` parameter and its
*resulting* value from `state.settings.value_of(name)` - read after dispatch, not re-derived
from the request's own `value` parameter, so `set` and `unset` share one path to the same
correct value (`unset`'s own request carries no `value` at all).

**Broadcasting it.** `broadcast` (`events.rs:303-326`) takes a `scope: SessionId` and
`Filter::matches` (`dispatch/event.rs:56-73`) only ever lets an event through to a subscriber
whose own `session` filter matches that scope, or who passed `--all` (`session: None`, which
makes `scope_ok` true for any scope at all). A setting has no session, and reusing `broadcast`
with some made-up scope value would make a plain (non-`--all`) subscriber's own receipt of a
setting change depend on which value was picked, by accident, not by design. This requirement
adds a second, scope-free broadcast, `broadcast_to_every_subscriber(state, event:
&TreeEvent)`, used for `setting.changed` alone: it iterates `state.subscribers.values()` the
same way `broadcast` does, and delivers to every one whose `filter.name` allows the name,
`filter.session` never checked at all - a deliberate asymmetry from every other event (named
in area of concern C3, since it means a plain `event.watch` on one session also receives every
setting change, not only a global one via `--all`).

**The app's own subscription.** `startup.rs`'s `run()` already does a sequence of blocking
control requests over the one connection it builds - resolving the session and pane, then
`pane.attach` (`:229-367`) - before handing that connection to `Client`/`Writer`
(`window.rs:200-229`). This requirement adds two more requests to that same sequence, in the
same place: `setting.show cursor-animation`, to seed the window's starting value (`event.
watch`'s own reply is a `TreeSnapshot`, which carries sessions, tabs and panes and nothing
about settings, so the live stream alone cannot answer "what is it right now" for a freshly
opened window), and `event.watch --for setting.changed --all`, to subscribe before the
connection is handed off - the same ordering decision-2's addendum already states for an
attachment's own stream ("queue the attach result first, register the attachment's queue
second"): both control replies are read, and the subscription registered, before `Client::
start`/`Writer::new` ever run, so no `setting.changed` sent between subscribing and the
handoff is lost. `Attached` (`:94-123`) gains the setting's starting value.

`client.rs`'s `drain` (`:434-511`) currently treats *any* `Incoming::Event` as a protocol-level
surprise and disconnects (`:502-508`, grouped with `Incoming::Request`/`Malformed`/etc.) - the
one place this requirement changes existing behaviour, not only adds to. A `setting.changed`
event becomes its own `ClientEvent::Setting { name: String, value: String }`, the same shape
`ClientEvent::Update`/`Ended` already are. Any other event name - the server-side `--for`
filter should prevent this, but a future server talking to an app built before it exists could
still send one - is ignored, not fatal: `Incoming::UnknownEvent` already exists in the wire
layer for exactly this (`crates/sdk/src/wire/connection.rs:160-162`) and today is folded into
the same disconnect arm; this requirement gives it, and a recognised-but-unexpected `Incoming::
Event`, the "ignore" treatment the surprise arm's other members keep.

`AppWindow` (`window.rs:84-108`) gains a field read by `cursor_paint_plan` on every paint, set
from `Attached`'s starting value and updated on every `ClientEvent::Setting { name: "cursor-
animation", .. }`.

### The program's own choice (R5's fact)

What the engine's public surface gives today, confirmed by reading every getter `Terminal` and
`render.rs`'s `Snapshot` expose (`third_party/ghostty-vt-patched/src/terminal.rs`,
`render.rs`): `cursor_x`/`cursor_y`, `is_cursor_visible`, `cursor_visual_style` and
`Snapshot::cursor()` (`render.rs:299-372`), which is exactly `visible`/`blinking`/`shape` -
nothing more. None of them distinguishes DECSCUSR `0`/absent from an explicit `2`/`4`/`6`.

What the engine keeps internally but never surfaces: `cursor.is_default: bool`
(`third_party/ghostty/src/terminal/Terminal.zig:271`), set to `value == .default` inside
`setCursorStyle` (`:459-463`) - exactly the distinction the intent's own finding names,
confirmed by reading the function, not assumed. No FFI selector threads it anywhere: grepping
every `.rs` file under `ghostty-vt-patched/src` for `is_default`/`IS_DEFAULT` finds one hit,
`style.rs:49-51`, an unrelated SGR-style `is_default` with no connection to the cursor at all.

The task's own suggested fallback - "if the kernel already observes sequences" - does not
apply, checked directly: the kernel has no sequence observation of its own. `crates/kernel/src
/terminal.rs`'s `write` (`:363`) feeds every byte straight to `self.engine.vt_write` (`:489`,
`:493`, `:644`, `:666`), and every fact the kernel reads back comes from the engine's own
structured getters or its `events()` drain - whose `Event` enum (`ghostty-vt-patched/src/
terminal.rs:1275-1310`) has no cursor-style-change variant, not even in the steg-specific patch
(TASK-1.79) that added `SemanticPrompt` for a different, then-missing fact.

Two candidate sources exist, and this spec decides neither:

1. **Patch `ghostty-vt-patched`** to expose `cursor.is_default` through a new FFI selector,
   the same shape the existing `SemanticPromptEvent` patch already used for a different gap.
   The smallest fix, and the only single-source-of-truth one - but a `third_party/` change,
   and the task's own instruction is explicit that this is the owner's decision, not made
   here.
2. **A narrow, kernel-side watch** of the same bytes already flowing through `write()`,
   recognising only `CSI Ps SP q` (DECSCUSR) and `CSI ? 12 h`/`l` (mode 12), tracked in
   parallel with - never in place of - the engine's own parse. Needs no owner decision, but
   duplicates a piece of the one parser decision-3 vendored precisely to avoid a second one
   ("There is one terminal emulator in the system," decision-2's own stated consequence):
   parameters split across separate `write()` calls (the kernel already hand-rolls a byte-at-
   a-time path for something else, `terminal.rs:644`), intermediate bytes, malformed
   sequences, and interaction with RIS/DECSTR and alternate-screen cursor save/restore are all
   real ways for this second, partial parser to disagree with the real one over bytes they
   both see.

Carried to area of concern C2, owner Bruk.

### Slices

This intent is not the small change it first looked like: it is a wire change (R5), a new
app-side subscription mechanism and a new kind of server broadcast (R4), on top of the pure
painting change (R1). Four slices, each leaving `main` green, in this order:

1. **Painting alone** (R1, R6, R7). `cursor_paint_plan` loses its dependence on the engine's
   `blinking` field for gating; no wire change. R2/R3/R4 do not exist yet either, so
   `animation_enabled` is not a real parameter in this slice - the function animates
   unconditionally once focused/visible/`Block`/not-reduce-motion/not-ended, the same as if
   the setting were hardcoded `on` (slice 2 adds the parameter back as a real, caller-supplied
   value). The smallest slice that gives Bruk an animated cursor by default. R5 is **not met**
   in this slice: an explicit DECSCUSR 2 still animates, because the fact slice 3 would read
   does not exist yet - named here, not papered over.
2. **The setting** (R2, R3, R4). While slice 3 is still blocked on the owner's decision, this
   is the only escape hatch for a program, or a person, that wants a steady cursor - making it
   the right second slice, not the third. This is also where the app's first `event.watch`
   subscription is built, which is why folding `appearance` in (recommended, area of concern
   C4) is cheapest here.
3. **The fact and the wire** (R5). Waits on C2's owner decision. A required new field on
   `Cursor` (`crates/sdk/src/screen.rs:133-144`) is a wire-shape change every build from this
   point on expects - decision-2's own addendum precedent applies (a screen gaining its `size`
   field did not bump the protocol version, "nothing built against version 1 has shipped," the
   2026-11-17 addendum) - so an app built before this slice talking to a server built after
   it, or the reverse, fails to decode `Cursor` at all. The fix is the same one stated there:
   the owner restarts the server after taking the new build; this spec adds no version
   negotiation.
4. **`appearance` through the same subscription** (recommended, not required - area of concern
   C4).

### Lineage: requirements in force this spec touches

`asdlc requirement list` read in full, then checked individually with `asdlc requirement show`
against every requirement that names the cursor, capture-scenario stills, or a setting. None of
R1-R7 above carries a `- replaces:` line, because none of them ends a requirement in force -
checked, not assumed:

- **`drawing-defects-seen-on-first-use.R1`** ("The character under a block cursor is legible
  whenever the pane holds keyboard focus"): not replaced. Its own checkable claim - the glyph
  is never fully hidden under a focused `Block` cursor - holds for every outcome
  `cursor_paint_plan` can reach after this spec, `Dissolve` and `Steady` alike, exactly as it
  does today: that requirement's own design already gives `Steady` the same glyph-reveal
  `Dissolve` has (`paint_cursor_glyph_reveal` with `[PieceState::Whole; 6]`). This spec's R1-R5
  change only *which* of `Dissolve`/`Steady` is chosen, never whether the chosen one reveals
  the glyph. That requirement's own design prose also describes today's gate as "exactly
  `should_show_cursor_fade`'s own gate" (`blink_requested && !reduce_motion && !ended`) - this
  spec's own R1 changes that gate, but the description of *how* the gate worked is prose inside
  that requirement's design, not its checkable clause, so changing the gate does not falsify
  the requirement.
- **`drawing-defects-seen-on-first-use.R2`** ("A pane without keyboard focus draws its block
  cursor hollow"): not replaced. R7 above keeps `cursor_paint_plan`'s `!focused` arm untouched.
- **`drawing-defects-seen-on-first-use.R3`** ("Bar and underline cursors are unaffected"): not
  replaced, for the same reason R7 states: nothing here touches the non-`Block` shape arms.
- **`a-terminal-to-use-every-day`**: every requirement in force read (`R1`-`R4`, `R9`-`R11`
  built; `R5`-`R8`, `R12` in tasks). Only `R8` ("A cursor move with no cell change still
  reaches the window at once") names the cursor at all, and it is about cursor *position*
  reaching the window promptly over an unrelated path (a mouse-driven move with no cell
  change), not about animation or a default blink state. Not replaced, not narrowed, not
  touched by anything here.
- **`record-the-app-without-a-window.R7`** ("The first two scenarios prove pull requests 99 and
  101") and **`.R8`** ("The cursor dissolve's phase reads from a clock the app owns"): neither
  replaced. `R8`'s own clock-seam claim is relied on unchanged (constraint table, row 1). `R7`'s
  claim is about what `cursor-dissolve.toml`/`echoed-keys.toml` proved, historically, about two
  pull requests (the capture tool's own determinism; the dissolve mechanism's existence) - that
  stays true even though C5 above names `echoed-keys.toml`'s own stills as a slice-1 candidate
  for re-capture. A still changing is not the same as this requirement becoming false: `R7`
  never claims those stills are frozen forever, only that those two scenarios are what proved
  those two historical pull requests.
- **doc-9 (`Spec: terminal`) and doc-14 (`Spec: wire-protocol`)**: grepped both for
  "cursor"/"Cursor". doc-14 has no mention at all. doc-9's only mention is an unchecked
  checklist item naming a future task (TASK-1.39, the cell model), not a numbered requirement.
  Neither names a numbered requirement this spec ends or rewords.
- **doc-10 (`Spec: app`) R24 and R80**: both already cited above (Design, "The setting";
  area of concern C4) as the convention R2-R4 copy, not as requirements this spec ends. R80
  ("a setting is changed from the palette, applies at once... an override the server
  remembers") is the general rule R2-R4 add a second instance of, and R4's own general
  subscription mechanism is new work toward it, not a reworded restatement of it. R24 ("the app
  follows the system's light and dark setting and can be pinned to either") stays exactly as
  written whether or not C4's `appearance` slice is accepted - this spec does not change its
  words, only (if accepted) builds code that makes it true for the first time.

`asdlc requirement list --all`, run on this branch after the edit above, shows every one of the
checked requirements unchanged - still `built` or `in tasks`, none moved to `replaced`,
`replaced-by` or `retired-by` for any of them.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| Time is read only through the app's own clock seam, never the wall clock directly. | Unchanged. `CursorFadeState`'s existing clock (`cursor_fade_state`, `terminal_element.rs:220-221`, already `Rc<dyn Clock>`) keeps governing the dissolve's own phase; no requirement here reads a clock of its own. |
| The headless capture scenarios stay deterministic. `crates/app/scenarios/echoed-keys.toml` never requests a blinking cursor, which is exactly why its own comment in `focus-change-dissolve.toml` notes that scenario's stills were unchanged by an earlier task; once the cursor animates with no request at all, that scenario is no longer insulated from this change and its stills need re-checking. Not run against this change: most of its stills follow a key press, which restarts the cycle at whole (`CursorFadeState::show_whole`) regardless of the default, so they may be unaffected; the one candidate is its single idle `wait_ms = 500` step before the first `text` step, which this intent has not measured against the dissolve's own `phase_whole` plateau (roughly 602ms of a 1400ms cycle). Finding out, and updating any still that changes, belongs to the task that makes this change, not to this document. | Area of concern C5 names every candidate scenario (`echoed-keys.toml`, `scrollback.toml`; `cursor-dissolve.toml` and `focus-change-dissolve.toml` are confirmed unaffected, both already sending an explicit DECSCUSR) and says the task building slice 1 must run each and update whichever stills actually change - this spec does not compute that outcome blind, matching the repository's own stated norm. |
| No wire shape is removed. A field may be added, if that is what answering Q2 needs. | R5/Design adds a field to `Cursor`, once slice 3's owner decision (C2) is made; nothing in any slice removes one. |
| `crates/app/src/accessibility.rs`'s `reduce_motion_enabled` is a stub that always returns `false`, until TASK-1.63 gives it a real system read. The Reduce Motion outcome above can be proven today against `cursor_paint_plan` directly, with Reduce Motion passed in as `true`, but not yet against an actual system Reduce Motion toggle. | R6: provable only against `cursor_paint_plan` directly, exactly as the constraint allows; the real system read stays out of scope (area of concern C6). |
| A setting lasts only until the server stops; a permanent preference belongs to the configuration file, which is M2 and out of scope here. | R2/R3: no file write, the same override-map mechanism `appearance` already uses (`crates/kernel/src/setting.rs:26-28`), nothing new. |

## Open questions from intent

### Q1: What is the setting's name and its values?
- answer: answered

`cursor-animation`, `ValueKind::Choice(["on", "off"])`, default `"on"` - the intent's own
suggestion, kept. `Choice` over `Boolean`: doc-2 section 5 ties `ValueKind::Boolean` to a CLI
switch's own value kind (`setting.rs`'s own module doc: "a switch," `shapes.rs:205-206`), but
`setting set` always takes `--value <text>` regardless of a setting's declared kind (doc-2
section 8's own table row, `setting set | setting | --value <text>`) - `Boolean` buys nothing a
setting needs, and would add a second on/off vocabulary (`true`/`false`) beside the one
`appearance` already established (`system`/`light`/`dark`, a `Choice`). Matching the one
existing setting's own shape, rather than inventing a new one, is this spec's reason, not a
rule stated anywhere else.

### Q2: Can "default" from a program be told apart from an explicit steady request?
- answer: carried

Not with today's wire shape, confirmed directly (Design, "The program's own choice"): DECSCUSR
0 and DECSCUSR 2 both arrive as `Block`/`blinking: false` with nothing else distinguishing
them, and the engine's own internal flag that could (`cursor.is_default`) is never exposed
through the FFI. The intent's own framing - "either the wire shape grows, or one of the two
outcomes gives way" - is answered as: the wire shape grows (R5), but only once the owner
decides how the kernel obtains the fact (area of concern C2); until then, the outcome gives
way, on purpose and by name (R5, slices 1-2 of the Design's own ordering), not silently.

### Q3: Should the setting instead be three-valued - always, when the program allows, never - rather than a plain on/off?
- answer: answered

Declined, per the task's own instruction: `on` means "animate unless the program asks for
steady," `off` means never. Nothing further to decide here.

### Q4: Should other drawing preferences already decided today, such as ligatures being off, become settings in this same change, or later?
- answer: answered

Declined for this intent, per the task's own instruction. Not carried anywhere - a future
intent would raise it fresh if it becomes relevant.

### Q5: How does a changed setting reach an open window at all?
- answer: answered

`event.watch`, extended with a new `setting.changed` event and a scope-free broadcast path
(Design, "Reaching an open window"), with the app gaining its first subscription to it at all
- there was nothing existing to extend end to end (confirmed: the app subscribes to nothing
today), only the registry and server halves the intent's own Problem section already named.

## Areas of concern

### C1: R1 reverses a rule the Design artifact itself states for the Cursor atom
- owner: Bruk

Read directly from the Design artifact (decision-10 makes it the app's design;
`https://claude.ai/artifact/Ex9HHnDNY8C8fxV6BR4WVZ`, `project/Atoms.dc.html`, the Cursor
atom's own "Rules" list - fetched and read, not taken on anyone's report): "It moves only in
the active pane of the focused window, and only when the program has asked for a blinking
cursor. Everywhere else it is filled and steady, or the hollow outline." R1 states the
opposite default. These cannot both be true: either the artifact's rule is wrong once this
intent ships, or R1 is.

The intent's own Problem section already quotes Bruk asking for the new default in his own
words, 2026-12-20 ("small change but we should animate by default"); nothing in that section,
or anywhere else checked, shows he had this specific rule in front of him when he said it.
This spec proceeds on his words, as the intent instructs, but the conflict itself is not
something this spec or the orchestrator resolves - decision-10 makes the artifact his, changed
by him or on his explicit instruction, never by a builder. Reconciling the two - by changing
the artifact's own rule, or by not building R1 as written, or some third reading neither this
spec nor the artifact states today - is his call, to make when he reviews this pull request;
nothing here claims he already has, and no slice that depends on R1 should be treated as design-
approved before he does.

If he accepts R1, the sentence that becomes wrong, and proposed replacement wording for his own
edit (not made by this spec, since the artifact is his to change): "It moves only in the active
pane of the focused window. It animates by default, and is steady when the program has asked
for a steady cursor, when cursor animation is switched off in settings, or when Reduce Motion is
on." No new decision record is needed either way: decision-10 already states "the design is the
artifact," and editing the artifact's own page is not a change to a file under
`docs/decisions/` - decision-10 itself does not change.

Checked against the design for everything else this spec touches, independently, not by
report:

- **The dissolve's own look and timing.** The artifact's own numbers ("One cycle is 1.4
  seconds: whole for about 600 ms, out over 250 ms, empty for about 300 ms, back over 250 ms,"
  same card) match what is already built: `MOTION_CURSOR_FADE_SHADED_DISSOLVE`'s `cycle` of
  1400ms and `phase_whole` of 0.43 (0.43 x 1400 = 602ms, "about 600 ms"). Nothing here changes
  either number.
- **The unfocused hollow cursor's colour - a pre-existing mismatch, not caused by this
  intent.** The artifact's own rendered swatch for "in any other pane" draws `border: 1px
  solid {{c.ink2}}` (a muted ink token) on a transparent fill. The shipped code
  (`crates/app/src/terminal_element.rs:1134-1139`'s `CursorPaint::Hollow`, painted with
  `colour = theme.cursor`, `:1079`) outlines in `theme.cursor`, which `crates/ui/src/
  foundations/generated.rs:766` and `:795` set to `session` - the session colour, the same
  colour the filled, focused cursor uses. The artifact's own Rules text already says "a hollow
  outline otherwise, as terminals have always done" without naming its colour in words, but
  its own rendered swatch uses the muted token, not the session one. This is a real,
  independently-confirmed divergence between the artifact and the merged code - R7 keeps it
  exactly as it is today, since nothing in this intent's own outcomes touches it; fixing it, if
  it is a defect rather than the artifact's swatch being stale, belongs to a task of its own,
  named here so it is not lost, not built by this one.
- **`appearance` (C4).** The artifact names the states as a demo prop, not as its own
  dedicated page: `project/Organisms.dc.html`'s own prop table for a bar-layout demo reads
  `theme: dark, light; follows macOS`, default `dark` (that default is the demo widget's own
  illustrative default, not evidence of what the shipped setting's default should be - doc-10
  R24 and the sdk's own registry independently settle that at `system`). The artifact describes
  the third state's behaviour ("follows macOS") rather than naming it; `system` is doc-10's and
  the sdk's own name for it, not a word the artifact itself uses.

Where the artifact is silent on something this spec decides, in one line each: it names no
`cursor-animation` setting, or any setting, by that mechanism at all (settings are described in
doc-10/decision-9, never in this artifact's own pages, as far as this spec checked); it says
nothing about Reduce Motion's or a setting's precedence over an explicit program request (R5's
"never overridden" rule is this spec's own, reasoned from R6's existing relationship, not the
artifact's words); and it says nothing about the three-valued DECSCUSR fact C2 discusses - the
artifact's own Cursor rule is stated at the level of "asked for blinking or not," the same two-
valued view today's wire shape already has.

### C2: R5's fact is not decided by this spec
- owner: Bruk

The engine's public surface at the pinned version cannot tell "no DECSCUSR request" apart from
"an explicit steady one" (Design, "The program's own choice," with the exact lines proving
both halves: the Zig-level flag that exists and the absence of any FFI selector for it). Two
candidate sources are named there - patching the vendored engine the same way the
`SemanticPrompt` patch already did, or a narrow kernel-side watch of the same bytes, parallel
to the real parser - and this spec picks neither: the first is explicitly the owner's own
decision to make (not the orchestrator's), and the second carries a real, named risk of
disagreeing with the engine it watches alongside. R5 is not met until this is decided and
built.

### C3: A setting's own event reaches a subscriber no other event does
- owner: whoever plans the task that builds R4

`setting.changed` is delivered to every subscriber whose `filter.name` allows it, with
`filter.session` never checked - unlike every other event in `events()`, which only ever
reaches a subscriber whose session filter also matches. A plain `event.watch` on one session,
with no `--all`, still receives every setting change, global by nature. Say this plainly in
`event.watch`'s own method description once this lands (`description/methods/event.rs:16-24`'s
own `details` string), not only in code, so a future CLI user watching one session is not
surprised to see a setting change arrive too.

### C4: Whether `appearance` is wired through the same path in this intent
- owner: Bruk

Recommended: yes, in slice 2, as one more match arm on the same `ClientEvent::Setting` this
intent builds for `cursor-animation` - the subscription, the event, and the broadcast path are
all being built regardless, so the marginal cost of a second setting name is genuinely small.
One real question this reveals and does not answer: `AppWindow`'s own `appearance` field
(`window.rs:87`) is set today only by `window.observe_window_appearance` (`:126-134`), the
OS's own light/dark signal - adding a setting override into the same field needs the two
writers' precedence settled (an OS theme change after a setting override must not silently
discard the override, or vice versa), which R24/R80 (doc-10) already ask for in principle but
no code answers today. If accepted, this is its own requirement and its own task, not folded
silently into R4's; if declined, it is a named follow-up intent, not quietly dropped.

### C5: Which existing stills change, and when the stated remedy actually works
- owner: whoever builds slice 1's task

Every scenario whose cursor sits idle, focused, long enough is a candidate: `cursor-dissolve.
toml` and `focus-change-dissolve.toml` both send an explicit `printf '\e[1 q'` (DECSCUSR,
blinking block) before any idle wait, so `blink_requested` was already true under today's code
and neither is expected to change (confirmed by reading both files). `echoed-keys.toml` sends
no DECSCUSR at all; its one idle `wait_ms = 500` (after `backspace`'s own `show_whole` reset,
before the first `text` step) sits against the dissolve's own `phase_whole` boundary (~602ms
of a 1400ms cycle, `MOTION_CURSOR_FADE_SHADED_DISSOLVE`) - likely still "whole" and so possibly
unaffected, but this spec does not trust that arithmetic blind, matching the repository's own
stated norm (e.g. `focus-change-dissolve.toml`'s own comments: "confirmed directly... not
computed and trusted blind"). `scrollback.toml` also sends no DECSCUSR and has a 500ms settle
wait before any scroll step, while focused - the same candidate. `a-terminal-to-use-every-
day`'s mouse and selection scenarios are still "in tasks" and not in this worktree to check.
The task building slice 1 must run all four scenario files that exist today and update
whichever stills actually changed, posting the before/after per `.claude/skills/testing/
SKILL.md` and `crates/app/CLAUDE.md`'s own image/recording rule.

Separately: the recommendation ("should a scenario about something else request a steady
cursor to keep its stills quiet") only works once R5's fact exists (slice 3) - in slices 1 and
2, a scenario's own `printf '\e[2 q'` would still animate, since nothing yet reads the
distinction it asks for. Before slice 3, the only lever for a scenario that wants a quiet,
non-animating cursor is its own clock seam (keeping every idle wait inside `phase_whole`) or
accepting a still needs re-capturing when the default changes under it.

### C6: Reduce Motion's real system read stays out of scope
- owner: Bruk (tracks TASK-1.63)

R6 is checked only against `cursor_paint_plan` directly, with `reduce_motion` passed in by a
test - never against a real "System Settings > Accessibility > Reduce Motion" toggle, which
`crates/app/src/accessibility.rs`'s `reduce_motion_enabled()` stub (`:16-18`) still cannot read
(constraint table, row 4). Nothing here changes that stub; whoever picks up TASK-1.63 is the
one place this gets a real system read.

### C7: Work already in flight on the same files
- owner: whoever plans each of this intent's tasks

`terminal_element.rs`'s `cursor_paint_plan` and its caller are also where `drawing-defects-
seen-on-first-use`'s padding task (R5/R6, "in tasks") lands its own change, and `a-terminal-
to-use-every-day`'s mouse and selection tasks (R5-R7, "in tasks") touch the same file for
scroll and selection drawing. `names-for-panes-nobody-named` widens the sdk's own pane/target
shapes, in the same crate R5's own `Cursor` field addition would land in (`crates/sdk/src/
screen.rs`). Each of this intent's own tasks should check for open work against
`terminal_element.rs` and the sdk's screen shapes when it starts, not only when it is ready to
merge.
