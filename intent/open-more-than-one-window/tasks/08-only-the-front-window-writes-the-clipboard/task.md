---
kind: task
step: 8
delivers: [R16]
depends: [03-open-a-further-window]
size: 2
---
# Task: Only the window in front writes the clipboard

## What to build

Step 8 of `intent/open-more-than-one-window/plan.md`, delivering R16 of its spec, which replaces `bring-work-in-front-of-the-person.R9`. Which window is in front and which session each shows come from `crates/app/src/windows.rs`, built by task `03-open-a-further-window`.

**It also waits on two other intents. Do not start until both are on `main`:** `a-program-copies-to-clipboard` plan step 3 (the window writes a copy) and `bring-work-in-front-of-the-person` plan step 6 (a session a command put there cannot copy).

In the one method of `crates/app/src/window.rs` that writes a program's copy, and in bring-work's "may this session copy": write only when `windows.rs` says this window is in front, the pane belongs to the session this window shows, and the session is not marked as put there by a command. Otherwise drop the text; do not keep it. Every window receives the copy for its own sessions, so this check is all that is needed. Change those two functions and add no second one. The window in front only is the safer reading of the spec's C1.

If task 03 already had to make this check (because copies were written when it was built), finish what is missing and prove it here.

## Done when

- With two windows on two sessions and a copy from each, only the one from the window in front reaches the test clipboard.
- A copy from any tab of the front window's session, current or not, is written.
- A copy from a session a command put in the front window is dropped until the person has typed or clicked in that window while it shows the session.
- A dropped copy is not written later, when its window comes to the front.
- No second "may this session copy" function exists.
- The tests are in `two_windows.rs` and `just check` passes.
