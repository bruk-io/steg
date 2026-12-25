---
kind: task
step: 4
delivers: [R8, R9, R10, R11]
depends: [03-choose-a-theme-and-keep-its-colours]
size: 5
---
# Task: Draw the chosen theme in every window

## What to build

Plan step 4: spec R8 to R11. It builds on the settings, kept colours and `theme.show` of task 03. If `crates/server/src/config_file.rs` is on `main`, task 04 is built before this one. It is a 5 because it has several moving parts (start-up, events whose replies can arrive out of order, drawing, and the capture runner) and is the plan's riskiest step. It is not split: the first draw and the later changes have to be right together, or a window draws one theme's colours and then another's.

- `crates/app/src/theme_colours.rs` (new): the two chosen names and their colours, and a pure function from them and the window's appearance to a `TerminalTheme`. For steg's own name it returns `steg_dark` or `steg_light` as `window.rs` does today. For a file theme `bg_inactive` equals `bg` and `cursor` is the session's colour.
- `crates/app/src/startup.rs`: before the first pane is drawn, take both names from the reply to the `setting.list` call that is already the only read of settings at start (`type-as-in-any-mac-terminal` task 01), and add only the `theme.show` calls, for any name that is not built in. A name missing from the reply, or a refused `setting.list` or `theme.show` (an older server), draws steg's own.
- `crates/app/src/window.rs`: on `setting.changed` for either name, ask `theme.show` (tagged, like `send_theme`) for the changed setting, and for the other too when both hold the same name, since no event is sent for that one and its kept colours have changed. Only the latest reply per setting counts. Under a theme other than steg's own, fill each pane's terminal area, padding included and caption not, with its opaque `bg`, under `terminal_element`. Caption, gaps, ground, bar, palette and `pane_fill` stay. If `give-a-session-any-colour` is built, keep its part of the fills.
- `crates/app/src/terminal_element.rs`: no change to how a colour is resolved (`drawn_colour`), only the tests of R9 and R10. The row cache already keys on resolved colours (`run_key`).
- `crates/kernel/src/terminal.rs`: the server already sends a colour's number only while the program has not changed that entry (`ansi_number`). Add the R9 and R10 tests where missing; change the code only if one fails.
- Capture runner (`crates/app/examples/capture_scenario/`): a scenario may give theme files (`themes`, name to text) beside its `zshrc`. `main.rs` writes them under `.config/steg/themes/` of the run's throwaway home only, served by `crates/server/examples/zsh_server.rs`, and `scenario.rs` refuses `themes` without a `zshrc`. No person's folder is touched.
- New scenarios in `crates/app/scenarios/`: `theme-file-chosen.toml` (chosen from outside the window, stills before and after, with a 24-bit colour and one of the 240), `theme-file-dark-in-light.toml` and `theme-file-light-in-dark.toml` (two panes).
- If `session.declare-theme-colours` (`trust-full-screen-programs` R14) is there, call it when the theme in force changes; if not, that work does.

## Done when

- `steg setting set terminal-theme-dark --value <name>` with a dark window open redraws running panes, scrollback included, with no program restarted.
- A window that is opening draws no frame in steg's colours before a chosen theme's, and a server without the settings gives steg's own, both shown by tests with a fake server.
- Tests cover replies out of order, and one file theme chosen for light, its colours changed, then chosen for dark, with a light window drawing the new colours.
- Tests in `terminal_element.rs` show one run under two themes (foreground, background, underline, inverse, run key differing), and 24-bit, 240, OSC 4 and OSC 104 colours under a file theme.
- Kernel tests in `terminal.rs` cover 24-bit, one of the 240, OSC 4 and OSC 104.
- A `window.rs` unit test shows which themes fill the terminal area.
- `terminal-colours-light`, `terminal-colours-dark`, `session-wash` and `session-wash-dark` stills are unchanged, and the three new scenarios' stills are on the pull request.
- If `session.declare-theme-colours` is on `main`, a test shows a program asking after a change is told the new colours.
- `just check` passes.
