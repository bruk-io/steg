---
kind: task
step: 5
delivers: [R3]
depends: [01-marks-never-erase-rows, 04-pane-prompts]
size: 5
---
# Task: steg's zsh marks where each prompt starts

## What to build

Step 5 of `../../plan.md`: R3 of `../../spec.md`, and the step that lets steg's zsh meet R1. It is
a 5 because it runs inside the person's own shell, where the order of their hooks is the risk.

In `crates/server/src/zsh/zshenv`, one function, `_steg_prompt`, puts `%{` `ESC]133;P BEL` `%}`
at the start of `PS1` unless it is there already. Never `133;A`, which starts a new line. One
function writes the mark: `see-what-a-program-is-doing` and `let-an-agent-drive-steg-unaided`
read or extend the same one. If a prompt mark is already there on `main`, keep one.

- It must run after every hook of the person's that sets `PS1`. At the first prompt,
  `_steg_precmd` appends it to `precmd_functions`. zsh walks a copy of that array, so the
  appended hook first runs at the second prompt. For the first one, `_steg_precmd` also does
  `zmodload zsh/sched && sched +0 _steg_prompt`, which runs after all `precmd` hooks. Both facts
  were tried on zsh 5.9 with a theme that sets `PS1` in `precmd`, on 2026-12-25. If the module
  does not load, print the mark from `_steg_precmd` instead.
- A hook added later runs after it. When `_steg_prompt` finds it is no longer last, it moves
  itself to the end and schedules itself once more for this prompt.
- With `prompt_percent` off (tested before `emulate`, which would reset it), take the mark out of
  `PS1` and print it to `/dev/tty` instead.
- Keep `$?` as `_steg_precmd`'s first line, and keep it working under `ksharrays` and `nounset`.

New `crates/server/tests/zsh_prompt_marks.rs`, on the harness `zsh.rs` uses, compares
`pane capture --scrollback` with steg's part and with it blocked (`blocked`), for: a two-line
prompt, a theme that sets `PS1` in `precmd`, a hook added after the first prompt,
`prompt_percent` off, an empty line, Ctrl-L, `clear`, and `reset-prompt`, then a width change.
It also asserts that the person's files are unchanged.

Those comparisons would pass if no mark were ever written, so each case also asks `pane.prompts`
and reads the named rows with `pane.page`: they are the first row of every prompt drawn, the
first one included, after the theme's prompt, the later hook, an empty line, Ctrl-L,
`reset-prompt` and the width change. With `prompt_percent` off, a prompt drawn again is not
expected (R1). After Ctrl-L and `clear`, the answer names the redrawn prompt and no old copy of
it (R17).

`crates/server/tests/zsh.rs` changes, in the three `..._loads_the_same` tests. `AT_THE_PROMPT`
prints `$PS1`, so with steg's part its line starts with the mark. `loads_the_same` asserts that
the `shown` line from steg's part starts with the exact bytes `_steg_prompt` adds (`%{`,
`ESC]133;P BEL`, `%}`), removes that one occurrence, asserts there is no other, and then makes
its two assertions as they are now. `ran` is compared as it is. The status tests keep passing
unchanged.

The plan accepts this as still meeting `a-window-to-work-in.R25`: the same files load, in the
same order, with the same `ZDOTDIR` and history file and nothing written, and the prompt the
person sees is unchanged. A blank row with a mark is kept by reflow where an unmarked one is
trimmed (`third_party/ghostty/src/terminal/PageList.zig`); the width change is there to show
whether R3 sees it.

## Done when

- `zsh_prompt_marks.rs` shows the same screen and history with and without steg's part in every
  case listed above, and the person's files unchanged.
- In each case `pane.prompts` names, and `pane.page` shows, the first row of every prompt, the
  first prompt included.
- After Ctrl-L and `clear`, no old copy of a prompt is named.
- `zsh.rs`'s three `..._loads_the_same` tests assert that the mark is there once and is the only
  difference, and its status tests pass unchanged.
- The mark is `133;P`, written by one function, and no file of the person's is changed.
- `just check` passes.
