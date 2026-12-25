---
kind: task
step: 8
delivers: [R18, R20]
depends: [09-replace-with-piped-content]
size: 2
---
# Task: A viewer pane's record says what it shows, and the help explains the flags

## What to build

Plan step 8. A pane's record says what it shows (R18), and the help explains the flags (R20).

`PaneRecord` (`crates/sdk/src/record.rs`) and `pane_fields` (`crates/sdk/src/description/methods/pane.rs`) gain `file` (the resolved path), `piped` (true for piped content) and `type`, added after the existing fields; `record_for` (`crates/server/src/dispatch/pane.rs`) fills them; see also `dispatch/outcome.rs`. Content is in no record or event. The app builds a `PaneRecord` field by field in `crates/app/src/caption.rs`, `startup.rs` and `window/attachment_tests/palette/closing.rs`; add the fields there, with no change of behaviour.

Finish the help of `pane split` and `pane set`: what `--file` shows, that focus does not move by default with it, and how `-` and `--type` are used. Reword `--focus`, whose help says it is on by default.

## Done when

- `cli_show_file.rs` and `cli_show_piped.rs` read `pane show` and `pane list` as JSON and find the resolved path for a file, `piped` and `type` for piped content, and no content (R18).
- `cli_show_piped.rs` or `cli_show_file.rs` calls `pane.split` and `pane.set` through `api call`.
- `cli_show_piped.rs`: both help texts say what `--file` shows, that focus stays by default, and how `-` and `--type` are used (R20).
- `just check` passes.
