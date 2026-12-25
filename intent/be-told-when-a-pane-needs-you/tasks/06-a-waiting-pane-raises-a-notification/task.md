---
kind: task
step: 5
delivers: [R1]
depends: [03-a-busy-pane-and-a-lost-server, 05-each-kind-can-be-turned-off]
size: 2
---
# Task: A pane that starts waiting while steg is in the background raises a notification

## What to build

Step 5 of `intent/be-told-when-a-pane-needs-you/plan.md` (spec R1; R2, R3 and R6 for the reported states).

This also waits on another intent: `see-what-a-program-is-doing` plan step 4 must be on `main`, for the field `shown` on `pane.status_changed` and on the pane records of `event.watch`'s first reply. Do not start before it is. Release it together with task 05.

- `crates/app/src/notify.rs` reads `shown.state` and adds waiting as the second kind, under `notify-waiting` and its own 30 seconds, with the title "Waiting for you" and the same body as "Failed". `status` is null while a pane waits.
- Finished, running and bell map to neither kind, and `pane.bell` raises nothing. A waiting report replaced by another raises nothing. A failure a program reports, with `status` null and `shown.state` failed, raises the failed kind.
- Ask for no report's `title`, `msg` or `app`.

Try it: in a pane, run something that sends a waiting report after a pause, in the form that intent's tests use, and go away.

## Done when

- Core tests show that `shown.state` going from running to waiting, and from none to waiting, each gives one post, for a pane in a session no window shows.
- Core tests show that waiting twice gives one post, and finished or running and then waiting again 31 seconds later gives a second.
- A core test over every state of `Shown`, every `Status` variant and `pane.bell` shows that only waiting and failed post.
- A core test shows that a waiting post and a failed post do not hold each other back, and that `notify-waiting` off posts nothing and drops what is held.
- A shell test shows the title "Waiting for you" and the body exactly `session name, pane name`.
- The pull request records that a person, in another app, was notified of a waiting pane.
- `just check` passes.
