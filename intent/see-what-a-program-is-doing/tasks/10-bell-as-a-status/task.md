---
kind: task
step: 9
delivers: [R11, R13]
depends: [05-tab-ring-and-event-limit, 08-dismiss-finished-and-failed]
size: 3
---
# Task: A bell is a pane's status until 30 seconds, a key or a click

## What to build

Plan step 9, the kernel and server half (R11). The step is split because what the bell status is and how it is drawn are built and proven apart; together they are a 5. Task 11 draws it.

This also waits on another intent: `hear-that-a-program-rang`'s `pane.bell`, `Terminal::take_bell`, `crates/server/src/bell.rs` and `PaneEvent::Bell` must be on `main` (its plan step 2). Read that signal; add no second path or limit.

- In the `PaneEvent::Bell` arm of `crates/server/src/runtime/events.rs`, `Tree::note_bell(pane, now)` sets the pane's bell to end 30 seconds on (each ring sets it again), before the event goes out, through task 04's helper.
- A key press, a click and `unset --status` end it; its deadline joins `next_status_deadline`. Waiting and failed are not covered by it (spec C3).
- `docs/spec/doc-15 - Spec-domain.md`: answer its open bell question (the pane returns to what it had).
- This replaces `hear-that-a-program-rang.R9`.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- `printf '\a'` in a pane shows `bell` in `steg pane show`, and it is gone after 30 seconds.
- Kernel tests cover 29 and 30 seconds, a second ring, a key and a click, and no cover over waiting or failed (R11); `crates/server/tests/events.rs` checks the event order.
- doc-15 answers the bell question.
