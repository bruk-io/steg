---
kind: task
step: 10
delivers: [R12]
depends: [03-open-a-further-window]
size: 2
---
# Task: The app reopens the session of the window in front

## What to build

Step 10 of `intent/open-more-than-one-window/plan.md`, delivering R12 of its spec. Which window is in front and which session it shows come from `crates/app/src/windows.rs`, built by task `03-open-a-further-window`.

**It also waits on another intent. Do not start until it is on `main`:** `restore-layout-after-restart` plan step 8, which owns `last_session.rs` and the lasting key its record holds (that intent's R17).

The record of that step is written from `windows.rs` alone: when the window in front changes and when the front window shows another session. A window behind no longer writes it. Quitting writes nothing, so closing order does not matter. A Dock click and "New window" with no window open already open `Remembered` (task 03). What the record holds does not change.

Tests in `crates/app/src/window/attachment_tests/two_windows.rs`: two windows on two sessions, quit with each in front in turn, and a `Remembered` opening lands on that session, also after a server restart with restore built.

## Done when

- After quitting with two windows open, one window opens, on the session of the window that was in front, whichever was opened or closed last.
- Bringing the other window to the front, or changing the front window's session, updates the record; a change in a window behind does not.
- The session is found again after a server restart.
- When there is none to go back to, the app finds or makes `steg-app`, as before.
- The tests listed above exist and `just check` passes.
