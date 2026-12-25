---
kind: task
step: 6
delivers: [R1, R2, R5, R6, R11, R12, R13]
depends: [02-paging-keys, 04-pane-prompts, 05-zsh-prompt-mark]
size: 5
---
# Task: Cmd-Up and Cmd-Down jump between prompts

## What to build

Step 6 of `../../plan.md`: R1, R2, R5, R6, R11, R12 and R13 of `../../spec.md`. Cmd-Up moves the
view (the part of a pane's history and screen the window shows) to the previous shell prompt and
Cmd-Down to the next. It is a 5 because it adds a new module that orders presses against server
answers that can arrive after the view has moved.

In `crates/app/src/actions.rs`, add `ScrollAction::PreviousPrompt` and `NextPrompt` on `up` and
`down` under `COMMAND`, titled "Pane: Previous prompt" and "Pane: Next prompt". If
`crates/sdk/src/action.rs` is on `main` by then, add them there. This completes the six in the
palette, so correct the row counts again in `palette-actions.toml`,
`palette-actions-listed.toml`, `palette-help.toml`, `session-colour.toml`,
`session-colour-dark.toml`, `session-end.toml`, `session-wash.toml` and
`session-wash-dark.toml` under `crates/app/scenarios/`, and run those eight.

New `crates/app/src/jump.rs` decides the jump without a window. A jump remembers its direction,
the view's top row when it was asked, how many presses it stands for, the pane, the call's tag
and a count of the view's moves, which `Scrollback` raises on every `reset`, `scroll_by`, `show`
and `put_at_top`. `window.rs` keeps one per pane, sends `pane.prompts` with `params_for_pane` and
`send_call`, and hands the answer back.

- Previous asks with `before` set to the view's top row, so from the live screen it skips the
  prompts in sight. It takes the newest one, or the nth for n presses, asking for `next` while it
  has too few. With none at all, nothing moves.
- Next reads from the newest back to the view's top row and takes the last one below it, or the
  nth from that end. One on the live screen returns the view to live (`put_at_top` does that).
  From the live screen it asks nothing.
- The answer is dropped if the view has moved since (typing, paste, wheel, another of the six),
  the epoch has changed, it is `Gone` or `AlternateScreen`, or the server refuses the method (an
  older server).
- A fresh press while one is outstanding adds to its count. A held repeat does nothing then.

As for the paging keys: the two act on the focused pane only, do nothing with the palette open or
on the alternate screen, are not typing and send the program no bytes.

Add `crates/app/scenarios/jump-by-prompt.toml`, which prints its own `133;P` marks with `printf`
and jumps both ways. Window tests go in
`crates/app/src/window/attachment_tests/palette/scroll_keys.rs`.

## Done when

- `cmd-up` puts the previous prompt's first row at the view's top, and twice goes two back.
- `cmd-down` goes to the next prompt below the view's top, and returns to live when that prompt
  is on the live screen.
- In a stock zsh pane with a throwaway home, using steg's own mark (task 05) and none printed by a test, `cmd-up` reaches the previous prompt, including one drawn again after Ctrl-L.
- With no marks, none further in that direction, a pruned row or the alternate screen, the view
  does not move and the program receives nothing.
- An answer that arrives after the view moved, or after a resize changed the epoch, moves
  nothing.
- Against a server without `pane.prompts` the two jumps do nothing.
- A key typed while a jump's answer is awaited reaches the program.
- Only the focused pane of a split moves, an ended pane works, and a held key repeats.
- `no_binding_acts_without_cmd` in `actions.rs` covers all six, and typing, paste, the wheel and
  selection behave as before after a jump.
- The palette lists the six with their keys, and Return on each row does what the key does.
- The eight scenarios pass with their corrected counts, and `jump-by-prompt.toml` jumps both
  ways.
- `just check` passes.
