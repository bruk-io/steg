---
kind: task
step: 12
delivers: [R22]
depends: [03-spike-what-claude-code-reports, 06-window-shows-waiting-and-progress]
size: 1
---
# Task: Claude Code's permission question shows as waiting

## What to build

Plan step 12 (R22). Read `docs/acceptance/program-status-claude-code.md`, task 03's answer, first.

- If Claude Code reported `blocked` on its own, repeat the trial on the finished window, with a capture of the pane and the tab, and record it in that file and on the pull request with the Claude Code version. No code.
- If it did not, stop and tell the owner. R22 is then met by entries added to `let-an-agent-drive-steg-unaided`'s hook (`claude/hook.rs`), which has to be on `main`, and this intent's plan is amended first with the hook events and files, read from Claude Code's hook documentation at that time. Guess nothing and change no code under this task.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- A real Claude Code permission question shows as waiting on the pane and on the tab, recorded on the pull request with the version and a capture (R22).
- If it does not, the owner has been told and nothing is claimed for R22.
