---
kind: task
step: 8
delivers: [R7, R8]
depends: [02-record-rules-text-and-flood, 04-server-says-what-a-pane-shows]
size: 2
---
# Task: A new shell prompt ends what was running or waiting

## What to build

Plan step 8 (R7, R8).

This also waits on another intent: `move-through-scrollback-from-the-keyboard`'s prompt mark must be on `main` (its plan step 5, `133;P` in `PS1`, and step 1, the engine no longer erasing or keeping rows because of a mark). Do not start until both are there, and add no second mark. `crates/server/src/zsh/zshenv` is not changed here.

- `crates/kernel/src/terminal.rs` queues a primary prompt start into the same ordered queue as the reports (not continuation, secondary or right prompts), using the `prompt_kind` task 01 added.
- `crates/kernel/src/records.rs` drops running, waiting and idle there and keeps finished and failed. `compact` drops the pending records the prompt would end.
- A prompt drawn again (Ctrl-L, `reset-prompt`, a resize) carries the mark again and ends them too. That is accepted in the plan's risks.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- At a stock zsh prompt, `printf '\e]7501;state=blocked\a'` then Return ends the waiting status.
- Tests in `records.rs` cover primary against continuation and secondary prompts, the program ending, and a restart dropping all (R7).
- `crates/server/tests/zsh.rs` shows that in a stock zsh a waiting record ends at the next prompt, the screen's text equals a run without reports, and a resize removes none (R8).
