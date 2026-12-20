---
kind: task
step: 4
delivers: [R8]
depends: [02-move-gpui]
size: 3
---
# Task: The cursor dissolve reads its phase from a clock the app owns

## What to build

Plan step 4, delivering R8. Depends on task 02 (the GPUI move lands before everything else, per the plan's own ordering), even though this task's own edits do not touch GPUI symbols directly.

New `crates/app/src/clock.rs`: a `pub trait Clock { fn now(&self) -> std::time::Instant; }` and a `pub struct SystemClock;` whose one `impl Clock for SystemClock` calls `std::time::Instant::now()` - nothing else.

Edit `crates/app/src/terminal_element.rs`: `CursorFadeState` gains a `clock: Rc<dyn Clock>` field. Its four `Instant`-reading sites change:

- `Default`'s `Instant::now()` becomes `self.clock.now()`.
- `show_whole`'s `Instant::now()` becomes `self.clock.now()`.
- `paint_cursor`'s focus-regain re-target, `fade_state.cycle_started_at = Instant::now()`, becomes `fade_state.clock.now()`.
- The phase read in `paint_cursor_fade`, `cycle_started_at.elapsed()`, needs a real change, not a drop-in replacement: `Instant::elapsed()` always calls the real `Instant::now()` internally regardless of what `cycle_started_at` holds, so it can never be made to read a controlled clock. Replace it with a plain subtraction, pulled out as a small pure function: `fraction_through_cycle(now, cycle_started_at, cycle) -> f32`, computing `fade.clock.now().saturating_duration_since(cycle_started_at)` and replacing the inline `.elapsed().as_secs_f32()` and the cycle-seconds division together.

`cursor_fade_state()` gains a `clock: Rc<dyn Clock>` parameter threaded through from its one caller. `CursorFadeState`'s existing `Default` impl (used by this file's own unit tests) keeps working by defaulting to `Rc::new(SystemClock)`.

Edit `crates/app/src/main.rs`'s one call site: `terminal_element::cursor_fade_state(Rc::new(clock::SystemClock))`. `SystemClock::now()` always returns the real `Instant::now()`, so the shipped app's dissolve reads exactly the same wall clock it does today, through one more trait call.

Tests: unit-test `fraction_through_cycle` against known `(now, cycle_started_at, cycle)` triples - a pure function, no window, no `Clock`. Add a second test that gives `CursorFadeState` a small fake `Clock` (a `Cell<Instant>` the test sets directly) and shows `show_whole` and the focus-regain branch read that fake's value, rather than drifting with real time.

**What this task does not, and cannot, prove:** that the dissolve looks and behaves exactly as it does today on the shipped wall-clock path. This is shown by the arithmetic being unchanged (the same subtraction, now reached through one trait call that still only ever returns `Instant::now()`) and by the tests above, not by any image - nothing in this intent's plan ever exercises the wall-clock `SystemClock` path through a scenario, since every scenario drives the dissolve through a scenario-controlled clock on purpose. Say this plainly in the task's evidence; do not claim more.

Standing limits on this task, as on every task in this intent: do not launch the app in a window; do not inject keyboard or mouse input; do not capture the screen or touch the clipboard; run project commands only through `just`, never cargo directly; never run Zig by hand or edit `third_party/`; never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `fraction_through_cycle`'s unit tests and the fake-`Clock` test both pass under `just test` (this task's change to `crates/app` selects `steg-app`).
- `CursorFadeState`'s `Default` impl still compiles and its own existing unit tests still pass.
- The task's evidence states plainly that the wall-clock `SystemClock` path is not visually proved by this task.
- `just check` passes.
- `asdlc document check --root <worktree>` and `asdlc branch check --root <worktree>` print nothing on this task's branch.
