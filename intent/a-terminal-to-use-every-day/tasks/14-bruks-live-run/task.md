---
kind: task
step: 14
delivers: [R12]
depends: [01-shell-reads-zshrc, 02-sdk-scrollback-and-mode-shapes, 03-kernel-mode-facts, 04-server-pane-page, 05-app-scrollback-request-path, 06-app-key-mouse-paste-encoders, 07-app-bundle-recipe, 08-app-scroll-view, 09-app-model-mode-fields, 10-app-mouse-events, 11-app-selection-and-copy, 12-app-selecting-into-scrollback]
size: 1
---
# Task: R12: Bruk's own run through vim, tmux, htop and less (no code in this task)

## What to build

No code: a person's own check, listed here exactly as Bruk runs it, once every task above (and
pull request 99) is on `main` and `just run` opens a real window. No worker runs this task - it
is Bruk's own run, reported back on this task's own pull request.

- **vim**: open a file, move with the arrow keys and Ctrl/Alt/Shift-arrow, scroll with the
  wheel while the cursor is away from the edges, select and yank text with the mouse and paste
  it back with Cmd-V, resize the window, quit.
- **tmux**: open it, click between panes, drag a pane's own border if there is more than one,
  scroll with the wheel inside tmux's own copy mode, select and copy a line with the mouse.
- **htop**: open it, click a column header or a process row (mouse reporting on, full-screen),
  scroll the process list with the wheel, quit with `q`.
- **less**: open a long file, scroll with the wheel (no mouse reporting, alternate screen - R6's
  own arrow-key fallback), select and copy a few lines, search with `/`, quit.

Met when nothing about scrolling, the mouse, selection, key handling or paste stops Bruk in any
of the four - not a pass/fail per bullet, a day's worth of ordinary use across all four.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- Bruk has run through vim, tmux, htop and less as listed above, and nothing about scrolling,
  the mouse, selection, key handling or paste stopped him in any of the four.
- Reported back on this task's own pull request.
