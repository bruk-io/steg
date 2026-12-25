---
kind: task
step: 1
delivers: [R2, R3, R7, R8]
size: 5
---
# Task: steg pane capture --unwrap prints a wrapped line as one line

## What to build

Plan step 1 (`intent/copy-a-wrapped-line-as-one-line/plan.md`; requirements in `spec.md`). Nothing on the wire changes.

**The wrap rule** (the plan's, and every step follows it). Row `r` wraps when the engine marks it wrapped (`is_wrapped`) and marks row `r + 1` as its continuation (`is_wrap_continuation`, both in `third_party/ghostty-vt-patched/src/screen.rs`). Asking for both marks keeps the break in doubtful cases (spec C1, R6). The line of a wrapping row runs to the pane's width, or one column short of it when its last cell is `SpacerHead`, the gap before a wide character. Every cell up to there with nothing written in it is one space.

- New `crates/kernel/src/wrap.rs`, declared in `lib.rs`: the one reading of the rule, for a row named by an engine `Point`, returning the columns its line runs to, or nothing. If `crates/kernel/src/link.rs` (from `open-links-from-a-pane`) exists by now, move its wrap test onto this function. Leave `find.rs` as it is.
- `crates/kernel/src/terminal.rs`: a joining form of the text, for either everything kept or the screen's rows only. Keep `Terminal::text` and its formatter call with unwrapping off, so there is still one formatted line for each row. For a wrapping row, take the line without its trailing spaces, count backwards from the row's last column the cells that are blank or hold a lone space, add that many spaces and no newline. A space carrying a combining mark is text. Trim trailing whitespace only once a line is complete. The screen form starts at the screen's first row and reads the active screen, so it works on the alternate screen; the kept form stays empty there, as `text` does now.
- `crates/sdk/src/description/methods/pane.rs`: a switch `unwrap` on `pane.capture`, off by default, with details saying what it does. The CLI flag comes from this description.
- `crates/server/src/runtime/input.rs`, `crates/server/src/pane.rs`: read `unwrap` with `dispatch::param_bool`, carry it in `PaneCommand::Capture` and `CaptureSender::capture`, and call the joining forms from `render_capture`. Without the flag, `render_capture` is as it is. The joining lives in the kernel, not the server as the spec's file table says, because the kernel knows each cell's width.
- `docs/spec/doc-2 - Spec-CLI.md`: add `--unwrap` to the table of recurring flags, to the `pane capture` row of the command table and to the capture row of the Rex comparison.
- **Stale marks, tested before anything is built on them.** Kernel tests in `terminal.rs` that write a wrapped line and then: rewrite its first and its second row by placing the cursor, with and without erasing; erase to end of line, erase the line and erase the display; insert and delete lines and characters; scroll inside a scroll region; resize narrower and wider on the primary and on the alternate screen (which does not reflow). Each asserts the exact joined text. **If any case joins text that is not one line on the screen, stop and take that case to the owner (spec C1) before task 02 is started.** Do not add a guess to the rule to hide it.
- New `crates/server/tests/kernel_capture_time.rs`: print, and compare nothing, the time of the kept text with and without joining at 10,000 rows of 80 and of 1,000 columns, as `kernel_find_time.rs` does for find.

A 5: the joining has several edge cases, the engine's wrap mark may be stale (the plan's largest risk), and the flag crosses kernel, SDK and server. Not split: the plan makes it one pull request, and the flag is how the kernel rule is tried.

To try: print a line longer than the pane, then run `steg pane capture --unwrap` and `steg pane capture`.

## Done when

- `steg pane capture --unwrap`, with and without `--scrollback`, prints a wrapped line as one line, including on the alternate screen (screen only), for a line that began above the screen (it starts at the screen's first row) and on an ended pane; `crates/server/tests/pane_capture.rs` covers each.
- Without `--unwrap` the output is one line for each row as before: the existing tests in `pane_capture.rs` and `pane.rs` pass unchanged, and a new one captures a wrapped line without the flag.
- Kernel tests in `terminal.rs` cover these with exact expected text: a line over two and three rows; a space, and unwritten cells, at the end of a wrapping row; a wide character that did not fit; a combined character; a line exactly the width ended by a newline; rows placed one at a time with the cursor.
- Each stale-mark case listed above has a test asserting the exact joined text, and none joins text that is not one line on the screen. The task is not done while any case joins unrelated text, unless the owner's decision is written on the pull request and the case is asserted as decided.
- Each new test was shown failing with its mechanism removed, and the pull request says so.
- The timing numbers from `kernel_capture_time.rs` are posted on the pull request.
- doc-2 lists `--unwrap` in the three places named.
- `just check` passes.
