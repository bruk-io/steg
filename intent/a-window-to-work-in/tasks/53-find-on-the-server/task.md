---
kind: task
step: 34
delivers: [R44]
size: 3
---
# Task: The server finds text in a pane

## What to build

Groundwork for find: any client can ask the server for a text in a pane, scrollback included.

Plan Step 34, all of it: read it first, with R43 and R44 in the spec. In short:

- `pane.find`, on the path `pane.page` takes, answered by the pane's own thread with the server's lock released. One limited part for each request, and nothing kept between two.
- The matching is in `crates/kernel/src/find.rs` (new); the shapes and the 256-character limit are in `crates/sdk/src/find.rs` (new).
- `RowRef` in the vendored binding. Follow the step's list to the letter: `row-ref.patch`, `semantic-prompt.patch` made again, both changed-file notices, and the README with its re-verify steps.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- Every test in the step's proof passes, among them `at_column` refusing the width itself, `u16::MAX` and a column lost when the terminal narrows.
- The pull request has the time of a part at both ends of 10,000 rows, of 80 and of 1,000 columns, from a release build, and says how the limit follows from them.
- The pull request has the output of the README's re-verify steps, run as written, for both patched files.
- `just check` passes at the final commit.
