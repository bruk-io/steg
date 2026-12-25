---
kind: task
step: 5
delivers: [R20, R21, R22, R24]
depends: [06-config-show-and-the-editor]
size: 3
---
# Task: Open the config file from the palette

## What to build

Plan Step 5. Read plan Step 5 and R20, R21, R22 and R24 in the spec first (`intent/keep-settings-in-a-python-config/`).

Design (decision-10's artifact): `project/States.dc.html`, card 07 "Settings", draws the row "Settings: Open the config file" as the last settings row, and its table says "the last row opens it in a pane". `project/App.dc.html`, `openSettingsFile`, adds a tab titled `settings` with one pane and makes it the active tab. Read the artifact before building; no visual value is added.

- `crates/app/src/actions.rs` and `palette.rs` gain the action; `crates/app/src/window.rs` runs it. It is listed only with a window session open. The palette asks `config.show` when settings are listed.
- `crates/app/src/config_file.rs` (new), pure, builds the program from the reply: the editor's words, `+<line>` only when it takes one, then the path, each a separate argument; or, with no editor, `/usr/bin/printf`, `%s\n`, the message and the path.
- When there is no file the folder may be missing, so the same function prefixes `/bin/sh -c '(umask 022; mkdir -p -- "$1") && shift && exec "$@"' sh <folder>`, with the folder and editor as separate arguments. That is the one thing steg creates, only when asked.
- `window.rs` sends `tab.new` with the label `settings`, focused. No server API is added.
- The function takes an optional line, which tasks 10 and 11 pass.

## Standing limits

- Run project commands only through `just`. Do not launch the app in a window, inject input or touch the clipboard; the headless `just capture-scenario` is allowed.
- No test or capture writes the developer's own `config.py`. New tests use `ServerConfig` or `fixture_server` with a throwaway home, never the shipped `steg` binary, which reads the real one.

## Done when

- App tests in `crates/app/src/window/attachment_tests/palette/config.rs` check the exact `tab.new` parameters, and that no row is listed without a session.
- Tests of the function cover a path with spaces, quotes and `;`, each listed editor and one unlisted, the `printf` arguments, and the wrapper used only with no file.
- The function reads only the `config.show` reply, so the CLI can do the same with `tab new`.
- A capture pictures the row, attached to the pull request.
- The pull request names, for the person to try: `vim` opens and saves with no folder beforehand, and with no editor the pane stays and shows the path.
- `just check` passes.
