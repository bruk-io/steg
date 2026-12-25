---
kind: task
step: 2
delivers: [R4, R11]
depends: [02-the-connection-ends-with-the-last-window-and-session]
size: 3
---
# Task: A busy pane notifies at most once in 30 seconds, and a lost server or a quit removes notifications

## What to build

Step 2 of `intent/be-told-when-a-pane-needs-you/plan.md` (spec R4, R11; R5 for what is held).

- In `crates/app/src/notify.rs`: the time comes in as a parameter. A second entry into the same state by the same pane within 30 seconds of the last post is held, and the answer says when to look again. At that time it is raised only if the pane is still in that state and steg is in the background. The 30 seconds is kept per pane and per kind. Becoming active drops everything held, so leaving again raises nothing.
- In `crates/app/src/notifier.rs`: one timer on `cx.background_executor()`. Hear `NSApplicationDidBecomeActiveNotification` the way `crates/app/src/accessibility.rs` hears Reduce Motion.
- On `ClientEvent::Disconnected` it removes its notifications, forgets everything and takes a new mark, using the removal that task 02 built. `cx.on_app_quit` removes them too.
- Make `notify.rs` keep the kind in the held entry and tag, so the waiting kind (task 06) adds no second mechanism.

Try it: close the window, have `steg pane run` fail something from another terminal, then repeat within 30 seconds.

## Done when

- Core tests, with the time passed in, show that a second failure inside 30 seconds is held, is raised at 30 seconds if the pane is still failed, and is not raised if it left the state or steg was active meanwhile.
- A core test shows that nothing held survives steg becoming active.
- A shell test shows that the second post of a kind has the first's tag.
- Shell tests show that a disconnect and a quit each dismiss every posted tag, and that the tags after reconnecting differ from those before.
- `just check` passes.
