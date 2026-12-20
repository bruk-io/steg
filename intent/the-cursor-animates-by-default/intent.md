---
kind: intent
author: Bruk Habtu
---
# Intent: The cursor animates by default

## Problem

On 2026-12-20, using the app built from main, Bruk asked "how do wenable the cursor animations". He was told the dissolve runs only when the pane's program requests a blinking cursor, so he had to type `printf '\e[1 q'` to see it. He then said: "small change but we should animate by default - do u think this is something that should be managed by the steg cli through the settings or no?"

The orchestrator answered yes and recommended four behaviours, and is proceeding on them because Bruk has delegated these decisions to it ("Please leverage fable in my place for okaying merge requests and other decisions"); they are recorded here as the orchestrator's recommendation, which Bruk has not objected to, not as his own words:

- the cursor's dissolve runs by default, with no request from the program;
- a program that explicitly asks for a steady cursor still gets one;
- the system's Reduce Motion setting still switches the animation off;
- a person can switch the animation off and on from the command line through the existing `steg setting` commands, the window following the change at once as it does for `appearance`.

Checked in the code, for the spec that follows this to build on:

- How the app decides the dissolve today: `cursor_paint_plan` (`crates/app/src/terminal_element.rs`) paints the six-piece fade only when the pane is focused, its `blink_requested` input is true, Reduce Motion is off, and the pane has not ended. `blink_requested` is `cursor.blinking`, read from the terminal engine's own render state by `read_cursor` (`crates/kernel/src/terminal.rs`). With no DECSCUSR request at all, this reports `false` (steady): nothing in `crates/kernel` ever calls the engine's `set_default_cursor_blink`, whose own doc says passing `None` "resets to libghostty's built-in non-blinking default" (`third_party/ghostty-vt-patched/src/terminal.rs`), and a kernel test establishes a steady block as its baseline before sending any DECSCUSR at all, because "the engine's own default cursor style is not assumed" (`crates/kernel/src/terminal.rs`, test `changes_since_reports_a_cursor_only_delta_when_only_the_shape_changed`).
- For DECSCUSR, the vendored engine (`third_party/ghostty/src/terminal/stream.zig`) maps parameter 0, or none at all, to "default" (the configured style and blink), 1 to blinking block, 2 to steady block, 3 to blinking underline, 4 to steady underline, 5 to blinking bar, and 6 to steady bar; blinking is a separate mode (12) from the bar/block/underline/hollow shape itself (`third_party/ghostty/src/terminal/cursor.zig`). The wire shape the kernel actually reports (`Cursor` in `third_party/ghostty-vt-patched/src/render.rs`, read by `read_cursor`) carries only `visible`/`blinking`/`shape`: DECSCUSR 0 ("default") and DECSCUSR 2 (an explicit steady block) both arrive as `Block` with `blinking: false`, with nothing in today's shape telling apart a program that asked for steady from one that never asked at all, even though the engine itself keeps that distinction internally.
- How `appearance` is defined, stored and changed: one entry in the sdk's closed setting registry (`crates/sdk/src/setting.rs`), a choice of `system`/`light`/`dark` defaulting to `system`; the server's `setting.set`/`setting.unset`/`setting.show`/`setting.list` dispatch (`crates/server/src/dispatch/setting.rs`) reads and writes it through the kernel's `Settings`. Checked separately: nothing in `crates/app/src` reads this setting today. The app's own window appearance (`crates/app/src/window.rs`, its `appearance` field and `appearance_from`) comes only from GPUI's `window.observe_window_appearance`, the operating system's own light/dark signal - never from a `setting.set appearance ...` override; a search of the whole crate for "setting" finds one hit, an unrelated comment in `accessibility.rs`. Pinning `appearance` from the palette and having an open window follow it at once is what `docs/spec/doc-10 - Spec-app.md` R24 and R80 ask for, not something this check found already built - so a second setting has the registry and server halves of a working pattern to copy, but not yet a window half.
- A setting lasts only until the server stops (`docs/spec/doc-2 - Spec-CLI.md`'s noun table: a setting "overrid[es] its default until changed again or until the server stops"; decision-9); a permanent preference belongs to the configuration file, which is M2.

## Proposed outcome

- In a fresh shell that made no cursor request, an idle, focused cursor dissolves.
- After a program requests a steady cursor, the cursor is steady; after it requests a blinking one, or resets to the default (DECSCUSR 0), it animates again.
- With Reduce Motion on, the cursor is steady.
- `steg setting list` shows a cursor animation setting, with its current value and its default.
- Switching that setting off makes the cursor steady in an open window without restarting anything; unsetting it brings the animation back.
- The unfocused hollow cursor, and the character showing through under the cursor, are unchanged.

The second line above is not independently checkable against today's code: see Q2. Today's wire shape cannot tell an explicit DECSCUSR 2 (steady) apart from no request at all, so "no request dissolves" and "an explicit steady request stays steady" cannot both hold without a change the spec must choose - either the wire shape grows to carry the distinction, or one of the two outcomes gives way. The spec decides which.

## Affected users and systems

- Bruk, using the app's window and the `steg` CLI.
- The cursor's paint decision and the dissolve itself (`crates/app/src/terminal_element.rs`, `cursor_paint_plan`).
- The terminal engine's reported cursor state (`crates/kernel/src/terminal.rs`, `read_cursor`; the vendored engine under `third_party/ghostty-vt-patched` and `third_party/ghostty`).
- The sdk's setting registry (`crates/sdk/src/setting.rs`) and the server's `setting.*` dispatch (`crates/server/src/dispatch/setting.rs`).
- The headless capture scenarios that exercise the cursor (`crates/app/scenarios/cursor-dissolve.toml`, `focus-change-dissolve.toml`, `echoed-keys.toml`).

## Constraints

- Time is read only through the app's own clock seam, never the wall clock directly.
- The headless capture scenarios stay deterministic. `crates/app/scenarios/echoed-keys.toml` never requests a blinking cursor, which is exactly why its own comment in `focus-change-dissolve.toml` notes that scenario's stills were unchanged by an earlier task; once the cursor animates with no request at all, that scenario is no longer insulated from this change and its stills need re-checking. Not run against this change: most of its stills follow a key press, which restarts the cycle at whole (`CursorFadeState::show_whole`) regardless of the default, so they may be unaffected; the one candidate is its single idle `wait_ms = 500` step before the first `text` step, which this intent has not measured against the dissolve's own `phase_whole` plateau (roughly 602ms of a 1400ms cycle). Finding out, and updating any still that changes, belongs to the task that makes this change, not to this document.
- No wire shape is removed. A field may be added, if that is what answering Q2 needs.
- `crates/app/src/accessibility.rs`'s `reduce_motion_enabled` is a stub that always returns `false`, until TASK-1.63 gives it a real system read. The Reduce Motion outcome above can be proven today against `cursor_paint_plan` directly, with Reduce Motion passed in as `true`, but not yet against an actual system Reduce Motion toggle.
- A setting lasts only until the server stops; a permanent preference belongs to the configuration file, which is M2 and out of scope here.

## Open questions

### Q1: What is the setting's name and its values?

Suggested: `cursor-animation`, with values `on`/`off`, held to the CLI design rules for a new setting.

### Q2: Can "default" from a program be told apart from an explicit steady request?

Checked: not with today's wire shape. DECSCUSR 0 (default) and DECSCUSR 2 (explicit steady block) both arrive at the app as `Block` with `blinking: false` (`Cursor` in `third_party/ghostty-vt-patched/src/render.rs`, read by `read_cursor` in `crates/kernel/src/terminal.rs`) - nothing in that shape says which one a program actually sent, even though the engine keeps the distinction internally (`third_party/ghostty/src/terminal/Terminal.zig`'s configured default vs. an explicit DECSCUSR style). The spec must decide what the new default does when it cannot tell them apart - whether that is an accepted limit, or needs a wider wire shape.

### Q3: Should the setting instead be three-valued - always, when the program allows, never - rather than a plain on/off?

### Q4: Should other drawing preferences already decided today, such as ligatures being off, become settings in this same change, or later?

### Q5: How does a changed setting reach an open window at all?

Checked while confirming the `appearance` pattern this intent was told to copy: `appearance` itself is not wired to the window today (see Problem). So there is no existing, working mechanism for "the window follows the change at once" to copy end to end - only the registry and server halves of one. The spec must decide the mechanism (something read once at attach, a live subscription to setting changes, or something else) for `appearance` and the new setting alike, not assume one already exists.
