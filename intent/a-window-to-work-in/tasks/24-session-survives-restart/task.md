---
kind: task
step: 21
delivers: [R23]
size: 1
---
# Task: A session is still there after quitting and reopening the app

## What to build

Plan step 21. Fully independent of every other task in this batch - needs nothing from them. Could be built first, last, or any time in between.

`crates/app/src/startup.rs`'s `find_or_make_session` already does the whole mechanism (finds or makes one labelled session, `SESSION_LABEL`, and reattaches to it); this task is only the missing test (the old board's TASK-1.65). A functional test with no window (`crates/app/CLAUDE.md`'s own rule): against one real server, run the app's own startup resolution twice in sequence, asserting the second run finds the same session, tab and pane the first run did, rather than minting a fresh one.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The test above exists and passes against one real server.
- Negative control: change `find_or_make_session` to always mint a fresh session and confirm the test fails.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`), posted on the pull request.
