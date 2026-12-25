---
kind: task
step: 7
delivers: [R11, R12, R13, R19]
depends: [07-replace-what-a-viewer-shows, 08-show-piped-content]
size: 2
---
# Task: pane set --file - replaces a viewer's content with what is piped in

## What to build

Plan step 7. `steg pane set --file - --type <name>` replaces a viewer pane's content with what is piped in (R11, R12, R13).

Add `content` (text, `stdin`) and `type` to `pane.set` (`crates/sdk/src/description/methods/pane.rs`), with the refusals and limits that task 08 gave `pane split` (in `crates/steg/src/cli/show_file.rs` and the server), replacing through the path task 07 built in `crates/server/src/runtime/mod.rs`. The replaced bytes are dropped. It works on a viewer of a file or of piped content, and `pane set --file <path>` on a viewer of piped content drops the bytes.

## Done when

- `cli_show_piped.rs`: a viewer of a file and one of piped content are each replaced with piped content, keeping identifier and place; a piped viewer is replaced with a file.
- `cli_show_piped.rs`: over-limit, zero-byte and non-UTF-8 input are refused with status 1 and the pane is left as it was; a shell pane is refused with status 1.
- `cli_show_piped.rs`: `--file -` without `--type` and `--type` without `--file -` on `pane set` exit 2 and change nothing.
- A marked string of replaced content is in no file, and the reviewer confirms its bytes are dropped on replacement.
- `just check` passes.
