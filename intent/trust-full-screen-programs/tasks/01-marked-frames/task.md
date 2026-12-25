---
kind: task
step: 1
delivers: [R7, R8, R9]
size: 5
---
# Task: A redraw marked as one frame is shown as one frame

## What to build

Step 1 of `intent/trust-full-screen-programs/plan.md`: while a program holds synchronised output (mode 2026) on, attached windows, CLI clients, a client that attaches and `pane capture` of the screen all show the screen as it was when the mark began. It is a 5 because it changes the vendored engine binding, calls back into the engine from inside `vt_write`, and adds a timed ordering to the pane worker. It is not split: held frames without the one-second limit would freeze a pane.

Vendored crate:

- In `third_party/ghostty-vt-patched/src/render.rs` add `RenderState::held`, which returns the `Snapshot` without updating the state, and list it in that crate's `README.md`.
- Record it as the crate's other changes are: a new `third_party/ghostty-vt-patched/render-held.patch`, a changed-file notice at the top of `render.rs`, and in `third_party/README.md` the new patch, the files now changed and the check commands that apply each patch to the pristine crate.

Kernel, `crates/kernel/src/terminal.rs` (no clock and no I/O, `.claude/rules/kernel.md`):

- `render` becomes `Rc<RefCell<RenderState>>`, because the engine's callback must own a handle. `Terminal::new` registers `Engine::set_render_hold`.
- When a hold begins the callback updates that same render state and keeps beside it what else a `Screen` needs from that moment: palettes, mouse mode, bracketed paste, application cursor keys, alternate screen, size, a tracked reference to the viewport's top row (`track_grid_ref`), and a hold number one higher than the last. It does not call `clean`. The cursor's blink fact is the one read before the piece being written.
- While `mode(Mode::SYNC_OUTPUT)` is on, `screen` and `changes_since` build from the held state and never update it. `changes_since` gives a `Full` of the held frame when the hold number differs from the one it last reported or the caller is not current, and `Unchanged` otherwise. A held frame's `top_row` comes from the tracked reference after the piece's `reconcile_prune`, or is `oldest_row` if that row was pruned or the alternate screen is up.
- `text`, `page` and `find` are not changed (the exception R7 states).
- Add `Terminal::held_frame` (the hold number while holding, else none) and `Terminal::end_hold`, which turns the mode off with `set_mode`. `start_again` already turns 2026 off.
- `is_reply_to_pass_on` passes `CSI ? 2026 ; n $ y` and no other mode reply (mode 1004 is another task).
- If `copy-a-wrapped-line-as-one-line` is on `main`, take its wrap list with the held rows. The `disambiguate_keys` flag of `press-shift-return-and-other-exact-keys`, if present, stays live.

Server, `crates/server/src/pane.rs`:

- `worker_loop` keeps the held number and a deadline one second after it was first seen. A new number restarts it; no hold clears it.
- The deadline joins `next_tick` and `front.look_at()` in the wait, and is looked at before every command, so a program that never stops printing cannot put it off. When it passes, call `end_hold` and arm a tick.
- The `Exited` arm calls `end_hold` before `flush_ended`. `PaneCommand::Resize` needs nothing: the engine ends a hold on resize.

Tests: kernel tests in `terminal.rs`, and a new `crates/server/tests/marked_frames.rs` with a real program. Include a kernel test where a hold begins and ends many times in one write at the scrollback cap. The binding only says the callback must not write or drain: if tracking a row inside it proves unsound, stop and report rather than send an unchecked row identity.

A person can try: `printf '\e[?2026h'; echo held; sleep 5` shows `held` after one second, not at once and not after five.

## Done when

- Kernel tests show `screen` and `changes_since` give the old frame during a hold, a new caller included, and the whole change after it.
- `marked_frames.rs` shows the same through attach and `pane capture`.
- A kernel test and a `marked_frames.rs` test show each frame when one ends and the next begins in the same write, over and over (R8).
- `marked_frames.rs` shows a mark never ended releases what was written after about one second and not before, and a second `?2026h` does not restart the second.
- `marked_frames.rs` shows resize, reset and program exit each end a hold with nothing lost.
- The many-holds test at the scrollback cap passes with no crash, no lost row and a right `top_row`.
- A real program asking about mode 2026 is told; a question about another mode is answered as before.
- `render-held.patch`, the notice and both READMEs are in place.
- `just check` passes.
