---
kind: task
step: 7
delivers: [R11]
depends: [06-caption-buttons-and-empty-window]
size: 3
---
# Task: Tooltips for keyboard focus

## What to build

Step 7 of the plan (spec R11): a button that is only an icon shows its tooltip after half a second of keyboard focus. It is the tooltip of `a-window-to-work-in` R53, with the same words, place, look and Reduce Motion form (design `project/Atoms.dc.html`, card 08, "shown for keyboard focus"). It goes when focus leaves and on the other events of that spec's R54.

- `crates/app/src/tooltip.rs`: `Tooltips::focused(Option<Button>, Moment)` beside `pointer_moved`. It waits, shows and fades as today, and whichever asked last wins: `drawn` no longer lets a pointer that has not moved take over from focus, and `may_begin` (no tooltip while the last input was a key) applies to the pointer only.
- `crates/app/src/window.rs`: call it after moving focus (task 04's root `capture_key_down` or the key handling has already ended the old one) and mark the icon-only controls: close tab, new tab, new session, palette and the caption buttons. The find buttons get theirs in task 11.
- New scenario `crates/app/scenarios/focus-tooltip.toml`.

## Done when

- `tooltip.rs` tests show focus waits half a second, goes when focus leaves, loses to a later pointer and wins over an earlier one; one tooltip shows at a time.
- The pointer's tooltips behave as before (existing tests and scenarios pass unedited).
- `focus-tooltip.toml`'s still shows the tooltip for "New tab" reached by keyboard, and is on the pull request.
- `just check` passes.
