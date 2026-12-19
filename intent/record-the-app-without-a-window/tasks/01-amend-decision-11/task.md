---
kind: task
step: 1
delivers: []
size: 1
---
# Task: Amend decision-11's two stale sentences

## What to build

Plan step 1. Edit `docs/decisions/decision-11 - The-apps-components-are-built-on-GPUI-directly-in-a-package-of-their-own.md`. Two sentences change, word for word, and nothing else in the file changes:

- In Context, the `gpui-kit` paragraph's last sentence, "steg pins the published `gpui` crate at 0.2.2." becomes "steg pinned the published `gpui` crate at 0.2.2 when this was decided; it now pins a commit of Zed's own repository instead, never the published crate (`intent/record-the-app-without-a-window`'s spec, R9)."
- In Consequences, the last bullet's second clause, "or finding that the published `gpui` crate is not kept up, which is a question about which GPUI to build on and is separate from components. Whether the published crate is kept up was not checked when this was decided." becomes "or finding that the published `gpui` crate is not kept up, which is a question about which GPUI to build on and is separate from components - this trigger was hit: `intent/record-the-app-without-a-window`'s spec (R9) found the published crate did not carry the off-screen drawing a capture tool needs, and the workspace now pins a commit of Zed's own repository instead, not the published crate."

The decision itself - components built on GPUI directly, no `gpui-kit`, `steg-ui` a package of its own - is untouched. This is a decision record's own pull request, containing nothing else: do not touch any other file on this task's branch.

This task is not blocked by, and does not block, the GPUI move (task 02): the plan says nothing in that step depends on this one landing first.

Standing limits on this task, as on every task in this intent: do not launch the app in a window; do not inject keyboard or mouse input; do not capture the screen or touch the clipboard; run project commands only through `just`, never cargo directly; never run Zig by hand or edit `third_party/`; never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The diff against `main` touches only the decision-11 file, and within it only the two sentences above, changed exactly as quoted.
- `asdlc document check --root <worktree>` and `asdlc branch check --root <worktree>` print nothing on this task's branch.
- `just check` passes. Stop and report if it does not.
