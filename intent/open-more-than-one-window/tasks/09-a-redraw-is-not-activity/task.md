---
kind: task
step: 9
delivers: [R17]
depends: [06-server-tells-a-redraw-from-a-resize, 07-app-says-which-sizes-are-the-persons]
size: 2
---
# Task: A redraw does not count as activity

## What to build

Step 9 of `intent/open-more-than-one-window/plan.md`, delivering R17 of its spec, which replaces `bring-work-in-front-of-the-person.R12`. The `follow` flag comes from task `06-server-tells-a-redraw-from-a-resize`, and the app sends it from task `07-app-says-which-sizes-are-the-persons`.

**It also waits on another intent. Do not start until it is on `main`:** `bring-work-in-front-of-the-person` plan step 1 (`last_active`).

In the server, bring-work's one function that notes a client active (called from `crates/server/src/runtime/input.rs` on a declared size) is not called for a declaration with `follow`. Connecting, input, `pane.send` and a person's declaration stay as that plan builds them. Change that function's calls and add no second one.

Test in `crates/server/tests/declare_follow.rs`: read `client.show` for two clients before and after a following declaration and a person's one.

The spec also checks R17 from the app's side: each client's time read before and after a split made from one window, and after a resize of each. Add that to `crates/app/src/window/attachment_tests/two_windows.rs`.

## Done when

- A declaration with `follow` does not move the client's last-active time.
- A declaration without it does, as do connecting, input and `pane.send`.
- The time is never empty for a connected client.
- `two_windows.rs`: a split made from one window moves neither client's time through the redraw it causes, and a resize of each window moves that window's client's time.
- The test in `declare_follow.rs` exists and `just check` passes.
