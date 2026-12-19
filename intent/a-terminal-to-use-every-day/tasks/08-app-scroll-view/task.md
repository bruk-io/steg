---
kind: task
step: 8
delivers: [R3]
depends: [05-app-scrollback-request-path]
size: 5
---
# Task: app: the scroll view

## What to build

This task is sized 5, not split: the plan's own ordering gates every window-touching task on
the sibling intent's GPUI move, and this is the first of them - it carries that same risk (the
plan names Steps 8-12 together as "the riskiest run in this plan") and is not usefully smaller.

**Before writing any window-touching code**, check the root `Cargo.toml` for the git-pinned
`gpui` dependency. If it still reads `gpui = { version = "=0.2.2" }`, the sibling intent
`record-the-app-without-a-window`'s own GPUI-pin-move task is not yet on `main`. Stop and report
that back rather than building this task against the version pinned today - that sibling
intent's own work will move it, and this task must not be built twice. asdlc's own task
dependencies cannot express this, since the GPUI move belongs to a different intent; it is
checked by hand, not by `asdlc task list`.

Once confirmed moved: give `scrollback.rs` (Task 05) its view half: the current offset (now
meaningfully non-zero, not only ever `0`), and a method returning whichever rows the window
should draw - the live screen's own rows from `Model` when the offset is `0`, or the fetched
scrollback rows spliced in front of it otherwise, requesting more through `request_page` as the
offset approaches what is already fetched. `terminal_element.rs`'s `terminal`/`paint_grid`
(lines 125-246) take this in place of always reading `model.rows()` directly - `paint_grid`'s
own `model.rows().iter()` (line 201) becomes a parameter the caller supplies. `AppWindow::
render` (`main.rs`) wires a wheel/trackpad gesture with no mouse-reporting program under it to
move the offset - the full mouse-mode-aware decision (R5/R6 together) is Task 10's job; this
task only needs the plain "scroll the view" case to exist. A key press or paste resets the
offset to `0`: `send_bytes`/`on_key_down`/`send_pasted_text`'s own call sites, which already run
on every keystroke, call `scrollback.reset()` - the one piece this task owns outright. The
offset lives only in this new state; nothing is added to the server (C3, decided).

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The root `Cargo.toml`'s `gpui` pin was checked before any window code was written, and the
  outcome is reported on this task's own pull request.
- `scrollback.rs`'s tests (extended) prove the offset holds across new output and resets on a
  key press or a paste.
- `terminal_element.rs`'s `paint_grid` tests (new, mirroring the existing ones) prove it draws
  the swapped-in rows with no call to the writer.
- `just check` passes on this task's own branch, built on top of Task 05 and the sibling
  intent's GPUI move.
