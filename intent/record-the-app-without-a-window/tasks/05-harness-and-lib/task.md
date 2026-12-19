---
kind: task
step: 5
delivers: [R1, R2, R3, R4, R5, R6, R7, R11]
depends: [02-move-gpui, 04-cursor-clock-seam]
size: 5
---
# Task: crates/app gains lib.rs, the example target, and a headless one-frame harness

## What to build

The first half of plan step 5, cut because the step is too large for one task. This task delivers R11's own isolation structure and the `lib.rs` surface; it does not build the scenario format, the sampler, the bounded wait's final shape, the recipe, or the echoed-keys scenario - those are task 06, the step's second half, which depends on this task. Step 5 as a whole delivers R1, R2, R3, R4, R5, R6, R7, R11; this task's own slice is the groundwork those need. Depends on task 02 (the GPUI move) and task 04 (the clock seam, since `AppWindow::new` below takes the `clock` parameter task 04 defines).

New `crates/app/src/lib.rs`: move the module declarations and the `AppWindow` struct and impls that `main.rs` holds today into this file. Make `AppWindow` `pub`. Add a `pub fn run()` holding today's `fn main()` body (the `gpui_platform::application()` call, opening the window, `cx.activate(true)`). `main.rs` becomes a thin wrapper: `fn main() { steg_app::run(); }`. Add `pub mod clock;` alongside the rest. This is the one surface an example target reaches, and it must stay exactly that - the same surface `main.rs` itself already calls, not a wider one opened for the tool's own sake.

The harness needs one capability `main.rs` does not have today: a scenario-chosen pane program (R4), never `$SHELL`. The public API already carries this as a plain `"program"` argv parameter on `session.new` (`crates/server/src/program_param.rs`'s `program_from_request` - present names `Program::Command`, absent falls back to `Program::Shell`, the login shell). Widen, do not add: give `AppWindow::new` and `startup::spawn`/`startup::run` each one more plain parameter, `program: Vec<String>` (empty keeps today's behaviour, the login shell, unchanged), threaded through to the one `session.new` call inside `startup::run`. Also give `AppWindow::new` the `clock: Rc<dyn Clock>` parameter from task 04, so `apply_startup_result`'s own `cursor_fade_state(...)` call can pass it on. `main.rs`'s `run()` passes `(Vec::new(), Rc::new(clock::SystemClock))` - its own call site, unchanged in effect. Because `main.rs` keeps calling both functions, with the scenario's own values supplied only from the example, this does not open a function whose only caller is the example target - it widens two functions `main.rs` already calls.

**Explicit check this task must settle before writing anything further - stop and report if it cannot be met, rather than add a new accessor "for the tool's own sake":** R6's bounded wait (built fully in task 06) needs the harness to tell when the pane's own echoed output has actually reached the model, not merely that *some* repaint notification fired (`on_key_down`'s own `cx.notify()` fires immediately on every key, before any echo arrives, so counting notifications alone is not enough). Check, against the real `crates/server/tests/attach.rs`, whether the server permits a second attachment to the same pane at all. If it does, the harness can open its own second `steg_sdk::Connection` attached to the same pane and wait on that connection's own `ScreenUpdate` stream directly - the same public SDK API `startup.rs` already calls, nothing new in `crates/app/src`. If it does not, read the real `steg-sdk` surface for whatever bounded content-wait primitive it already exposes before building one against `AppWindow`'s own notification stream (`Entity::next_notification`/`cx.background_executor().timer(...)` raced against it, the shape `schedule_fade_wake` already uses) - and if neither path works without a new accessor whose only caller would be the example, stop and report that, rather than add the accessor quietly.

Build, as this task's own proof of the mechanism before task 06's larger harness relies on it: a frame drawn through the real `AppWindow` (via `lib.rs`, not Step 2's `headless_smoke` solid-square example - this is a separate, smaller proof that the restructured `lib.rs` surface itself works off screen) to a file, using the `[dev-dependencies]` edge and an `[[example]]` target on `crates/app/Cargo.toml` (exact example name is this task's to choose; task 06 extends it into the full `capture_scenario` example).

Standing limits on this task, as on every task in this intent: do not launch the app in a window; do not inject keyboard or mouse input; do not capture the screen or touch the clipboard; run project commands only through `just`, never cargo directly; never run Zig by hand or edit `third_party/`; never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `crates/app/src/lib.rs` exists, `AppWindow` is `pub`, `main.rs` is the thin wrapper calling `steg_app::run()`, and the same surface `main.rs` already called is what the new example reaches - no wider one.
- `AppWindow::new`, `startup::spawn` and `startup::run` all take the new `program: Vec<String>` parameter, with `main.rs`'s own call site passing `Vec::new()` and unchanged in effect; `AppWindow::new` also takes the `clock: Rc<dyn Clock>` parameter from task 04.
- The second-attachment question against `crates/server/tests/attach.rs` is answered and recorded, with the chosen wait mechanism named - or this task stops and reports that neither path works without a new accessor.
- The one-frame-to-file proof, built through the restructured `lib.rs` surface, runs and produces a file; it is reviewed by eye as working, distinct from task 02's `headless_smoke` square.
- `just check` passes (this includes `check-shipped-features` from task 03, reaffirmed still passing with the new dev-dependency edge in place).
- `asdlc document check --root <worktree>` and `asdlc branch check --root <worktree>` print nothing on this task's branch.
