---
kind: task
step: 3
delivers: []
depends: [01-answer-and-list-reports]
size: 1
---
# Task: Spike: what Claude Code reports when it asks for permission

## What to build

Plan step 3, the trial spec concern C5 asks for, made early. It is groundwork for R22 and delivers no requirement. No product code.

The question: does the installed Claude Code, in a steg pane, send OSC 7501 reports on its own once the query is answered, and does its permission question report `blocked`?

Run Claude Code in a pane of a build that has task 01, have it ask for permission, and take `steg status list` before, during and after the question. Note the Claude Code version. If it needs anything else from the terminal before it reports, say what was seen. Do not guess.

Write the answer to `docs/acceptance/program-status-claude-code.md` and on the pull request. Task 16 is decided by it.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- `docs/acceptance/program-status-claude-code.md` holds the Claude Code version and the `steg status list` output before, during and after a permission question.
- The file answers yes or no: did Claude Code report `blocked` on its own?
- No product code changed.
