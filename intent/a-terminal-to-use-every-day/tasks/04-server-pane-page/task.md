---
kind: task
step: 4
delivers: [R4]
depends: [02-sdk-scrollback-and-mode-shapes]
size: 3
---
# Task: server: pane.page's worker-thread half

## What to build

Mirrors `pane.capture`'s own shape exactly, since `Terminal::page`/`oldest_row` (kernel, lines
325-378) are already built - this is only wiring them to the wire.

- `crates/server/src/pane.rs`: add `PaneCommand::Page { first: RowId, max_rows: u16, reply:
  Sender<Result<Page, Error>> }` beside `PaneCommand::Capture` (lines 392-...); a `PAGE_TIMEOUT`
  constant beside `CAPTURE_TIMEOUT` (line 106); a `PageSender(Sender<PaneCommand>)` type beside
  `CaptureSender` (lines 880-...) with `page(&self, first, max_rows, timeout) -> Result<Page,
  Error>`; `PaneHandle::page_sender(&self) -> PageSender` beside `capture_sender` (lines
  640-645). In `worker_loop`'s own `match command` (line 1114), add `PaneCommand::Page { first,
  max_rows, reply } => { let _ = reply.send(terminal.page(first, max_rows).map_err(Error::
  from)); }` beside the `Capture` arm (line 1133).
- `crates/server/src/dispatch/pane.rs`: add `("pane", "page")` to `HANDLED` (line 14-27); add
  `"page" => page(tree, context, request)` to the `match verb` (line 36-53); a new `page`
  function with exactly `capture`'s own shape (lines 389-391) - resolves the target, nothing
  else (`target_pane(tree, context, request)?; Ok(Outcome::Nothing)`), since the real read needs
  a `PaneHandle` this function's signature can't reach, the same reasoning `capture`'s own doc
  gives.
- `crates/server/src/runtime/input.rs`: add `Runtime::page_and_dispatch`, `capture_and_
  dispatch`'s own shape (lines 115-165): validate/resolve under the lock via `dispatch::
  dispatch_raw`, re-resolve the target and clone a `PageSender` under the same lock, release it,
  then call `page_sender.page(first, max_rows, PAGE_TIMEOUT)` unlocked, turning the result into
  `Response::Ok(serde_json::to_value(page).unwrap())` or `Response::Error(map_pane_error(...))`.
  Read `epoch`/`offset`/`rows` from the request's params the same way `capture_and_dispatch`
  reads `scrollback` (`dispatch::param_bool`/an `Integer`-param equivalent).
- `crates/server/src/runtime/mod.rs`: add `"pane.page" => self.page_and_dispatch(description,
  context, &resolved),` to `handle`'s own match (beside line 303).

This task's own dependency is on Task 02 alone (the sdk's `Page`/`RowId` now serialise, and the
method is in the API description to dispatch against) - checked directly against these four
files, none of which any other server-side task in this plan touches first.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `pane.page` dispatches through the server the same way `pane.capture` does, proven by a
  functional test shaped like the server's existing `pane.capture` tests, over a real socket.
- `just check` passes on this task's own branch, built on top of Task 02.
