---
kind: task
step: 5
delivers: [R1, R2, R3, R4, R5, R6, R7, R11]
depends: [05-harness-and-lib, 03-check-shipped-features]
size: 5
---
# Task: The scenario format, just capture-scenario, and the echoed-keys scenario

## What to build

The second half of plan step 5, cut because the step is too large for one task. This task delivers R1, R2, R3, R4, R5, R6, R7, and re-proves R11 now that the real harness exists alongside task 03's narrow `headless_smoke` control. It consumes task 05's `lib.rs` surface, the widened `AppWindow::new`/`startup` functions (including the `program: Vec<String>` parameter), the clock seam, and the resolved second-attachment question - do not redo any of that work. Depends on task 05 (the harness and lib.rs) and task 03 (`check-shipped-features`, needed to re-run as this task's own control (c) below).

New `crates/app/examples/capture_scenario/` (`main.rs`, `scenario.rs`, `sampler.rs`, `wait.rs`), replacing or extending task 05's own smaller proof example into the real tool:

- `scenario.rs` parses a scenario's `.toml` into the program/argv, the sampling interval (default 100ms, overridable per scenario) and the scripted timeline. Add a new dev-dependency on a TOML-parsing crate (`toml`, with `serde`'s `derive` feature) in `crates/app/Cargo.toml`, with its own `boundaries.toml` reason as a dev-dependency (`steg-boundaries` reads every dependency kind alike, dev included).
- `sampler.rs` advances the scenario's own clock (a scenario-only `Clock` implementation living here, in the example, never in `src/`), samples a frame at the fixed interval across every wait (not only at each step's own boundary), writes the step-boundary stills to `target/scenarios/<name>/<step>.png` and the full ordered sequence to `target/scenarios/<name>/recording.gif` via the `image` crate's own GIF encoder. Before declaring a direct dev-dependency on `image`, confirm which version is already resolved transitively through `gpui_platform`'s `test-support` chain (`HeadlessAppContext`'s own `RgbaImage` already pulls it in) and declare that exact version so nothing new enters the licence graph. If it does not resolve to an already-allowed version, stop and report rather than widen `deny.toml`.
- `wait.rs` is the bounded wait itself, built on task 05's resolved second-attachment mechanism, with its own fixed bound so a stuck scenario fails loudly within it (R3) rather than hanging.

The scenario's own throwaway home directory and socket follow the existing convention this repository already uses for an isolated server in a test (`crates/steg/tests/support/mod.rs`'s `ScopedTempDir`/`scoped_socket_path`, reused by `server_start.rs`'s own autostart tests) - reuse that convention, do not invent a new one; deleted on drop, same as there.

New `crates/app/scenarios/echoed-keys.toml`: an explicit pane program that echoes each line it receives (never `$SHELL`), a scripted timeline sending arrow keys (left, right, up, down) and backspace as key sequences, each followed by a wait on the model holding that key's own effect, with a quiet wait (nothing sent) somewhere in the middle to prove the sampler still produces more than one frame across it (R5). This scenario is both the harness's own proof (a real pane behind a real pty, real motion, nothing timed by the pane program itself) and the proof of pull request 99 (R7's first half).

Edit `justfile`: add `capture-scenario name:` (verb `capture`, already allowed - no change needed in `tools/src/steg_tools/recipes.py`), running `cargo run --example capture_scenario -p steg-app -- "{{name}}"` through `{{quiet}}`. Never add it to `just check`'s own recipe list - the same reason `capture-gallery` isn't: `just check`'s own `lint` step already compiles and lints the example, not that it runs correctly.

Edit `.claude/skills/testing/SKILL.md`: reword the general rule on where a UI pull request's image comes from to: a UI pull request's image (and, for motion, its recording) comes from `just capture-gallery` for a component shown in the gallery, or from `just capture-scenario <name>` for the app's own running terminal view, never from a worker launching the app or capturing the screen. Do not touch doc-17 or any accepted spec document or decision record.

**Negative controls to record at the final head, each traced to its own mechanism, not merely described:**

(a) Remove the bounded wait: capture with no yield point at all between sending a key and capturing, so the executor never runs the task that would apply the echo to the model - a deterministic pre-key frame every time, by construction, not by timing luck. A version that still yields once, even through `run_until_parked`, can pass by accident and proves nothing - avoid that shape.
(b) Remove the fixed-interval sampling: revert to one frame per scripted step only; the quiet wait step then yields exactly one frame instead of several.
(c) Re-run `just check-shipped-features` (task 03) now that the real runner exists alongside task 05's narrow example, not only that one - still passing, recorded here so a reviewer does not look for task 05's own control a second time believing nothing changed.

Two-run byte-identical check (R2): run `just capture-scenario echoed-keys` twice, diff every still and the recording byte-for-byte - same bytes both times.

Code review alongside (a)-(c): grep the new example code for `NSWindow`, `CGWindowID`, `screencapture`, `NSPasteboard`, `CGEvent` - none should appear (R1).

Standing limits on this task, as on every task in this intent: do not launch the app in a window; do not inject keyboard or mouse input; do not capture the screen or touch the clipboard; run project commands only through `just`, never cargo directly; never run Zig by hand or edit `third_party/`; never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `just capture-scenario echoed-keys` writes stills and a recording with nothing shown on screen; the grep for `NSWindow`/`CGWindowID`/`screencapture`/`NSPasteboard`/`CGEvent` finds nothing in the new example code.
- Running `just capture-scenario echoed-keys` twice produces byte-identical stills and recording both times.
- Negative controls (a), (b) and (c) are each recorded: the failing or reduced-frame-count run, then the correct run restored.
- `crates/app/scenarios/echoed-keys.toml` names an explicit program and argv, never `$SHELL`, reviewable directly.
- The `toml` and `image` dev-dependencies each carry their own `boundaries.toml` reason; the `image` version is confirmed to match what already resolves transitively, or this task stops and reports that it does not.
- `.claude/skills/testing/SKILL.md` carries the reworded rule; no accepted spec document or decision record is touched.
- `just check` passes.
- `asdlc document check --root <worktree>` and `asdlc branch check --root <worktree>` print nothing on this task's branch.
