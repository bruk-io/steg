---
kind: task
step: 5
delivers: [R1, R6, R7, R8, R9, R11]
depends: [04-shown-keys-follow, 05-quit-follows-its-key, 06-config-sets-keys]
size: 2
---
# Task: A reload changes the keys of open windows

## What to build

The window half of plan step 5 (R11), and the first time a person can bind a key and see an open window follow. The server half is task 06.

- `crates/app/src/window.rs` reads `action.list` again on `action.changed` and uses the answer for the next press and for what is drawn, the quit binding included (task 05's function). No session or program is touched.
- The person's check, on a real Mac with a US keyboard: put `tab.close` on `cmd-shift-w`, give `pane.close` `[]`, then make a clash; press `cmd-shift-[`, `cmd-shift-1`, `ctrl-alt-left` and `f5` bound to actions (R3); put Quit on a shifted key such as `cmd-shift-[`, press it with no window open and read what the menu shows. A test keystroke cannot show what macOS sends; if a press fails, the US table from task 03 is what changes (spec C7).

The plan says this work does not start before `keep-settings-in-a-python-config` is built (spec C5), unless the owner says otherwise. Read `intent/bind-your-own-keys/spec.md` and `plan.md` for the requirements named here.

## Done when

- A `window.rs` test has its server send `action.changed`, and the next press and the drawn key follow the new answer.
- R7: a `window.rs` test, its server answering a list where `cmd-d` is in force for `tab.new` and `pane.split-right` has none: pressing it opens a tab and splits nothing.
- A reload with a window open changes its keys with no restart.
- The pull request records the person's check above, key by key, including what the menu shows.
- `just check` passes.
