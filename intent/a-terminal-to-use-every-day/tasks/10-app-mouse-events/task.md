---
kind: task
step: 10
delivers: [R5, R6]
depends: [06-app-key-mouse-paste-encoders, 08-app-scroll-view, 09-app-model-mode-fields]
size: 5
---
# Task: app: mouse event handling and the scroll-or-select-or-report decision

## What to build

This task is sized 5, not split: the decision function (report/scroll/arrow-keys/select) is one
unit by its own nature - splitting "report" from "scroll" from "select" would mean deciding the
same inputs twice in two places, which this task's own design explicitly avoids.

**Before writing any window-touching code**, check the root `Cargo.toml`'s `gpui` pin, the same
check Tasks 08 and 09 make. Stop and report if it still reads `gpui = { version = "=0.2.2" }`.

Wire `.on_mouse_down`/`.on_mouse_up`/`.on_mouse_move`/`.on_scroll_wheel` onto the same `div()`
chain `render()` (`main.rs`, lines 536-602) already attaches `.on_key_down` to. A pure decision
function (new, beside `mouse.rs`'s own encoder, or folded into it): given the model's current
mouse mode, whether the alternate screen is active, and whether Shift is held, answer one of
"report" (call Task 06's `mouse_report_bytes`, send over `Writer::send_input`), "scroll"
(primary screen, no mouse mode, no Shift - move `scrollback.rs`'s offset), "arrow-keys"
(alternate screen, no mouse mode - send plain Up/Down the wheel direction already maps to key
bytes for, R6's own "no scrollback to scroll into" case), or "select" (Shift held, or a drag
with no mouse mode at all - Task 11's own job to act on, this task only has to recognise it and
hand off). Every window-touching call these listeners make goes through this one decision
function, kept pure and tested directly with literal inputs - the window-touching glue around
it is the only part this task cannot test without a window.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The root `Cargo.toml`'s `gpui` pin was checked before any window code was written, and the
  outcome is reported on this task's own pull request.
- The decision function's own tests cover "report" being chosen when mouse mode is on, and
  "scroll"/"arrow-keys"/"select" being chosen in their own cases, including Shift overriding an
  active mouse mode.
- `just check` passes on this task's own branch, built on top of Tasks 06, 08 and 09, and the
  sibling intent's GPUI move.
