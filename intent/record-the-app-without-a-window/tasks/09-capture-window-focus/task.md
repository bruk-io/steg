---
kind: task
step: 5
delivers: [R1, R2, R3, R4, R5, R6, R7, R11]
depends: [06-capture-scenario-and-echoed-keys]
size: 3
---
# Task: The harness activates its window, and the scenario format gains a focus step

## What to build

The remainder of plan step 5's own R4 (task 06 built the scenario format's `Step::Key`/
`Step::Wait`/`Step::Type` only, never the "focus change" R4 also names), plus the one thing
standing between the harness and R7's second half: task 07 (`07-cursor-dissolve-scenario`)
stopped and reported (pull request 136) that `should_show_cursor_fade`'s `window_active` gate
can never open in any capture, with or without a focus step, because nothing in
`crates/app/examples/capture_scenario/` ever activates the headless window at all.

Both gaps are confirmed again here, against the pinned gpui commit's own source
(`crates/gpui/src/window.rs`, `crates/gpui/src/platform/test/{window,platform}.rs` at
`d01b134cddf5e4f71964deb2d6f81cdb38fcf1e7`), not only read from pull request 136's account of
it:

- `Window::is_window_active` reads a plain `active: Rc<Cell<bool>>`, seeded once at window
  construction from `platform_window.is_active()` and afterwards changed only by the
  platform's own `on_active_status_change` callback.
- `HeadlessAppContext::open_window` backs every window with that same module's own
  `TestPlatform`/`TestWindow` (never the `gpui_linux` headless platform the module's name
  suggests - task 07's own finding, re-confirmed here). `TestWindow::is_active()` is hardcoded
  `false`; the one way it ever changes is `TestPlatform::set_active_window`, reached only
  through `Window::activate_window()` (`self.platform_window.activate()`,
  `window.rs:6919` - a plain, always-public method, not gated by `test-support`).
  `TestPlatform::set_active_window` spawns one task on the foreground executor that calls
  `simulate_active_status_change(false)` on whichever window was previously active and
  `simulate_active_status_change(true)` on the new one - which is what actually flips the
  `Window`'s own `active` cell, through `on_active_status_change`'s callback. That spawned task
  only runs once something drains the executor (`run_until_parked`), never synchronously
  inside `activate_window()` itself.
- `TestPlatform` holds exactly one `active_window` slot, shared by every `TestWindow` it was
  ever asked to activate. There is no public "deactivate" call on `Window` or on
  `HeadlessAppContext` at all (`VisualTestContext::deactivate_window` exists, but on a
  different context type this harness does not use). The only way a window already active
  loses that status again is a second window being activated in its place.

**(a) Activate the real window once it is open, before the first step.** In
`crates/app/examples/capture_scenario/main.rs`, right after `AppWindow`'s headless window is
opened and before `sampler::wait_for_attach` runs, call `window.activate_window()` (through
`cx.update_window`, the same way `sampler::dispatch` already reaches the window) so the window
is active for the whole scripted timeline that follows - a capture starting the way a real
launch does (`crates/app/src/window.rs::run`'s own `cx.activate(true)`, app-level activation,
is the nearest existing parallel, though that call is a different, app-wide API on a different
context; this task's own call is the per-window one that actually flips `is_window_active()`
under `HeadlessAppContext`). Immediately after, drain the executor
(`cx.run_until_parked()`) and assert `window.is_window_active()` is now `true` before
`wait_for_attach` runs - panicking, named, if it isn't, rather than assuming the call landed.

**(b) A decoy window, and a `Step::Focus` the scenario format can script.** Since dropping the
real window back to inactive needs a second window to hand `TestPlatform`'s one active-window
slot to, `main.rs` opens one more never-shown `HeadlessAppContext` window alongside the real
one - any trivial `Render` (`gpui::Empty` is enough; it is never sampled, never attached to
anything, and its only job is to exist as something `activate_window()` can be called on).

Add a fourth variant to `scenario.rs`'s `Step` enum, in keeping with `Key`/`Wait`/`Type`:
`Focus(bool)` (`true` regains focus - activates the real window again; `false` loses it -
activates the decoy in its place), parsed from a `[[step]]` table spelled `focus = true` /
`focus = false`, as a fourth arm of `RawStep`'s existing `#[serde(untagged)]` match (one field
present, same as the other three - a step naming `focus` alongside `key`/`wait_ms`/`text`, or
naming none of the four, is already how `untagged` rejects a malformed step, and needs no new
mechanism).

`sampler.rs` gains a `Step::Focus(active)` arm in `run`'s own match: call `activate_window()`
on the real window if `active`, on the decoy otherwise; `cx.run_until_parked()`; assert
`window.is_window_active() == active` before calling `tick()` once for this step's own
boundary frame - panicking, named by step index, if the window's own status didn't flip. This
is the same "confirm the real effect landed, never assume" discipline R6 already applies to
pane output (`wait_for_model_seq`), carried to a window-level event that has no pane output to
wait for at all: a focus step never calls `wait::wait_for_pane_output`/`wait_for_model_seq`,
and never touches the wait connection. Nothing here reads the wall clock or sleeps a real
duration - `run_until_parked()` only drains gpui's own executor until nothing is left
scheduled, which is what keeps this deterministic (R2) the same way every other tick already
is.

**(c) Parser coverage, including a malformed step.** `scenario.rs` currently has no
`#[cfg(test)]` module at all (checked directly - task 06 never added one). Add one, covering:
`focus = true` and `focus = false` each parsing to the right `Step::Focus` value; a `[[step]]`
naming two of the four fields, or none, being refused the same way an existing malformed
`Key`/`Wait`/`Type` step already is. Before relying on these tests running under `just
test`/`just check` at all, confirm for real (not assumed) that they do: Cargo's own default for
an `[[example]]` target's `test` field is `false` (`crates/app/Cargo.toml`'s `capture_scenario`
and `headless_smoke` entries set nothing else), which ordinarily means `cargo test` never runs
a test module living in an example's own source, regardless of `just test`'s own crate
selection. If that is what's actually happening here, the fix is `test = true` on the
`capture_scenario` `[[example]]` entry (confirm this doesn't change what `just check`'s own
lint step already does to the target); if something else already makes these tests run (an
existing mechanism this task missed), say what it is on the pull request instead of guessing.

**(d) The determinism constraint, restated for this task specifically:** everything above -
the window's own activation, the decoy, the new step - must stay driven only by
`run_until_parked()` and the scenario's own scripted order, never `std::thread::sleep` or
anything reading the real wall clock, so two runs of any scenario touching a `Step::Focus`
still come out byte-identical (R2).

**Consequence for `echoed-keys.toml`, to check for real rather than assume either way:** with
the window now active for its whole capture (a), `echoed-keys`'s own pane
(`sh -c "stty -echoctl; exec cat"`) never requests a blinking cursor (no DECSCUSR), so
`cursor.blinking` stays the model's own default, `false`
(`crates/app/src/model.rs:329`) - and `should_show_cursor_fade`'s own gate needs
`blink_requested` true regardless of `window_active`. Reading the code suggests this
scenario's stills may therefore come out pixel-identical to what is already published for it,
not changed as might be assumed from the window merely becoming active. Check this directly:
regenerate `echoed-keys`'s stills and recording, diff them against what is already attached to
pull request 128 (task 06's own pull request, where this evidence currently lives - there is
no copy of it anywhere else in the repository). If they differ, replace the published evidence
wherever it is kept (a new comment on pull request 128, since it is merged and closed, naming
what changed and why) and say so on this task's own pull request. If they come out unchanged,
say that plainly instead, with the reasoning above, rather than silently skipping the
comparison. Either way, if `echoed-keys` no longer proves what pull request 99 needs (the
cursor in the right cell after each key, unmoved otherwise) - stop and report; do not improvise
past that finding.

**A small fixture proving the dissolve itself appears, kept separate from task 07's own
`cursor-dissolve.toml`** (not yet written - task 07 is still stopped, and depends on this task):
a minimal scenario - a committed `crates/app/scenarios/*.toml` fixture, or a fixture used only
from a test, whichever is simpler to keep deterministic - whose pane program requests a
blinking block cursor explicitly (`sh -c "stty -echoctl; printf '\e[1 q'; exec cat"`, the exact
technique pull request 136's own probe already confirmed opens `blink_requested`, with
`echoctl` off for the same reason `echoed-keys.toml` turns it off), scripted through an idle
wait long enough to show at least one dissolve piece, a `Step::Focus(false)` and a quiet wait
(showing the solid, non-fading cursor while unfocused), then `Step::Focus(true)` and another
idle wait (showing the dissolve resume). Name it so it cannot be mistaken for task 07's own
future `cursor-dissolve.toml`.

Standing limits on this task, as on every task in this intent: do not launch the app in a
window; do not inject keyboard or mouse input; do not capture the screen or touch the
clipboard; run project commands only through `just`, never cargo directly; never run Zig by
hand or edit `third_party/`; never paste environment output or raw failing output into a
commit, pull request or comment. No file under `crates/app/src` changes; if building this
turns out to need one, stop and report rather than widen the change past the example.

Task 07 (`07-cursor-dissolve-scenario`) depends on this task once it exists: its own "no file
changes beyond the scenario TOML" (that task's own "Done when") holds once this task's harness
changes (the activation, the decoy window, `Step::Focus`) are already on `main`, so task 07
itself adds only `cursor-dissolve.toml`.

## Done when

- `just capture-scenario echoed-keys` is byte-identical across two runs with the window now
  active throughout.
- A fresh comparison of `echoed-keys`'s regenerated stills and recording against what pull
  request 128 already published is recorded on this task's own pull request, stating plainly
  whether they differ and why; if they differ, the published evidence on pull request 128 is
  replaced (a new comment there, naming what changed); if `echoed-keys` no longer proves pull
  request 99's own requirement, this task stops and reports that instead of proceeding.
- The small fixture scenario (new, separate from task 07's own future `cursor-dissolve.toml`)
  produces a still that visibly differs between a focused and an unfocused moment, and the
  cursor dissolve visibly appears in at least one still of its focused idle capture; this
  task's own pull request states plainly that a blinking cursor shape had to be requested
  (DECSCUSR) for the dissolve to appear at all.
- Running that fixture scenario twice produces byte-identical stills and recording both times.
- `scenario.rs`'s new unit tests cover `Step::Focus(true)`, `Step::Focus(false)`, and a
  malformed `[[step]]` (two of the four fields, or none) being refused; the pull request states
  what was found, and fixed if needed, about whether a test module inside an `[[example]]`
  target actually runs under `just test`/`just check` at all.
- No process outlives a run (a normal exit, an interrupt, or a termination each leave nothing
  of this run's own server or scenario binary behind) - reviewed directly against the
  `capture-scenario` recipe's own teardown, unchanged by this task unless this task's own
  findings require otherwise.
- No file under `crates/app/src` changes; if it did, this task stopped and reported that
  instead of making the change.
- This task's own pull request carries the fixture's stills (and its recording, for the
  motion between focused and unfocused), the same way task 06's pull request carried
  `echoed-keys`'s.
- `just check` passes.
- `asdlc document check --root <worktree>` and `asdlc branch check --root <worktree>` print
  nothing on this task's branch.
