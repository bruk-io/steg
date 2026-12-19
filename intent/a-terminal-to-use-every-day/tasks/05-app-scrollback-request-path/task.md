---
kind: task
step: 5
delivers: [R4]
depends: [02-sdk-scrollback-and-mode-shapes, 04-server-pane-page]
size: 3
---
# Task: app: the scrollback paging request path, no window

## What to build

No window code: a plain module and plain additions to `client.rs`'s already-tested thread
machinery, callable and testable with a real test server over a real socket the same way
`crates/app/src/client.rs`'s own tests already run (`writer_connection`/`server_connection`
pairs, lines 555-580 and others).

`crates/app/src/client.rs`'s own module doc states the current design plainly: "part 1 makes no
call at all once attached" (`ClientEvent::Disconnected`'s own doc, lines 33-39: "anything but a
`StreamControl` on the one open stream is a protocol-level surprise"). This task changes that
deliberately, so reword both comments to state what is now true, not leave them stating
something this task makes false:

- Add `WriterCommand::Page { first: RowId, max_rows: u16 }` beside `WriterCommand::Input`/
  `DeclareSize` (lines 92-95); the writer thread's own `write_loop` turns it into a `connection.
  call("pane.page", ...)` and writes the bytes, the same transport `Writer::send_input` already
  uses, minting its own request id.
- Add `ClientEvent::Page(Result<Page, steg_sdk::ApiError>)` beside `Update`/`Ended`/
  `Disconnected` (lines 23-40); the reader thread's own `drain`/poll loop gains an arm that turns
  `Incoming::Reply` into this event - an ordinary case now, not the "protocol-level surprise" the
  old doc named, since a page reply can legitimately arrive on this connection at any time once
  an attachment is open.
- New `crates/app/src/scrollback.rs`: a plain struct (no `gpui::Window`) holding whatever pages
  it has fetched, keyed by `RowId`, and the current offset (still `0` in this task - nothing
  here sets it to anything else; that is Task 08's own job). One method, `request_page(writer:
  &mut Writer, first: RowId, max_rows: u16)`, calling `Writer`'s new page-request path; one
  method, `apply_page(&mut self, page: Page)`, folding a reply in. Tested directly, with no
  window: build one, request a page against a real test server (mirroring `client.rs`'s own test
  harness), assert the fetched rows land.

Nothing outside this module's own `#[cfg(test)]` block calls `Scrollback`, `request_page` or
`apply_page` yet - Task 08 is what wires them into the window. Check whether `cargo clippy
--workspace --all-targets --all-features -- -D warnings` (the `lint` recipe `just check` runs)
flags them as dead on the plain, non-test build; if it does, mark them `#[expect(dead_code,
reason = "wired into the window by Task 08")]`, never `#[allow]` (`.claude/rules/rust.md`) - the
`#[expect]` fails the build on its own once Task 08 lands and the lint stops firing, forcing its
removal rather than going stale.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `scrollback.rs`'s own tests prove a requested page's rows land in the struct, run against a
  real test server over a real socket, with no window.
- `client.rs`'s module doc and `ClientEvent::Disconnected`'s own doc no longer say a reply on
  this connection is always a protocol-level surprise.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` was checked for a
  `dead_code` finding on `scrollback.rs`'s new items; if it fired, they carry `#[expect(dead_
  code, ...)]` as above, if not, no attribute was added for no reason.
- `just check` passes on this task's own branch, built on top of Tasks 02 and 04.
