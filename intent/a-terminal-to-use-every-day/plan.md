---
kind: plan
---
# Plan: Steg works as a terminal Bruk can use every day

## Files that change

- crates/server/src/runtime/start.rs
- crates/sdk/src/screen.rs
- crates/sdk/src/lib.rs
- crates/sdk/src/description/methods/pane.rs
- crates/sdk/src/description/methods/tests.rs
- crates/kernel/src/terminal.rs
- crates/server/src/pane.rs
- crates/server/src/dispatch/pane.rs
- crates/server/src/runtime/input.rs
- crates/server/src/runtime/mod.rs
- crates/app/src/client.rs
- crates/app/src/scrollback.rs (new)
- crates/app/src/keys.rs
- crates/app/src/main.rs
- crates/app/src/mouse.rs (new)
- crates/app/src/model.rs
- crates/app/src/selection.rs (new)
- crates/app/src/terminal_element.rs
- justfile

## Order of work

Grouped the way the spec's "Order of work" sets out: the first block below starts now, the
second only once the sibling intent `record-the-app-without-a-window`'s own first task (the
GPUI pin move) has merged to `main`, and the last block has no code at all. Steps in the same
block are independent of each other unless a "Depends on" line says otherwise.

### Step 1: `.zshrc` test for the shell pane, and its fix if one is needed (R2, C1)
- delivers: R2

In `crates/server/src/runtime/start.rs`'s test module, add a throwaway-`$HOME` helper that
writes a `.zshrc` exporting a marker (`export MARK_ZSHRC=1`), the same shape
`crates/server/src/login_env.rs`'s own `ThrowawayHome::with_zprofile` already uses for
`.zprofile` (private to its own module - this is a new, separate helper in `start.rs`, not a
shared one, matching this crate's own existing style of per-module test helpers, `runtime/
testing.rs`'s own doc). Build a `LoginShell` whose `argv0` is a real `zsh` (not `/bin/sh`,
which the existing `login()` helper in `runtime/testing.rs` uses) and whose `home`/`base_env`'s
`HOME` entry point at the throwaway directory. Start a shell pane through `session.new` with
no `program` (the same path `a_shell_pane_not_only_a_command_pane_gets_the_same_composed_
environment`, lines 553-589, already takes), send `echo MARK=$MARK_ZSHRC\n` as input, and poll
the pane's screen for the marker the same way that test's sibling
(`the_servers_own_term_wins_...`, around line 508) already polls for one.

`launch_spec` (lines 232-270) resolves `Program::Shell` to `vec![self.login.argv0.clone()]` -
no `-l`, no `-i`. This test settles, empirically, whether that bare invocation already sources
`.zshrc`:
- If the marker appears, the test alone is the deliverable; `launch_spec` is untouched.
- If it does not, change the `Program::Shell` arm to `vec![self.login.argv0.clone(), "-i".
  to_string()]` and re-run the same test until it passes.

Either way, `capture_login_environment_sources_the_login_profile_not_the_interactive_one`
(`login_env.rs`) is untouched - C1 (decided) keeps that capture's own accepted limit exactly as
it is; this step is about the per-pane shell `runtime/start.rs` starts, never that capture.

### Step 2: sdk - paged scrollback rows and the input-mode shapes (C2, R4)
- delivers: R4

Two additions to `crates/sdk/src/screen.rs`, both already-designed shapes this step makes real:

1. **C2's wire shape.** Add `#[derive(Serialize, Deserialize)]` to `RowId` (currently `Debug,
   Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash` only, lines 211-219) and to `Page`
   (currently `Debug, Clone, PartialEq, Eq` only, lines 296-305) - the module's own doc (lines
   8-13) already names this as this task's own job ("`RowId`/`Page` stay undecorated here -
   scrollback paging is TASK-1.115's own").
2. **R4's four facts.** New types: `MouseTracking` (`Normal`, `Button`, `Any` - DEC private
   modes 1000/1002/1003; X10, mode 9, the oldest and least capable, is deliberately left out of
   this cut's own enum, since no program this cut's R12 names (vim, tmux, htop, less) ever asks
   for only X10 on its own terminfo-driven `smkx`-class entry into mouse mode - confirmed
   against `infocmp`'s own capabilities for each on this machine the same way R10's module doc
   already confirms `smkx`), `MouseFormat` (`Normal`, `Utf8`, `Sgr`, `Urxvt` - DEC private modes
   1005/1006/1015; SGR-pixels, mode 1016, is left out for the same reason X10 is - no named
   program asks for only it), and `MouseMode { tracking: MouseTracking, format: MouseFormat }`.
   Add four fields to `Screen` (lines 166-175): `mouse: Option<MouseMode>`, `bracketed_paste:
   bool`, `application_cursor_keys: bool`, `alternate_screen: bool`. Add the identical four
   fields to `ScreenUpdate::Delta` (lines 264-272) - not only to `Full` - the same way `cursor`
   already travels on both: a mode can flip with no cell changing under it (Step 3's own kernel
   change has to answer a `Delta` for exactly that case, mirroring how pull request 99 already
   answers a cursor-only change), so a `Delta` with no four-fields-of-its-own would leave the
   app's copy stale the moment that happens.

Extend `screen.rs`'s own round-trip tests (the `#[cfg(test)] mod tests` block) for every new
field and enum variant, the same shape `every_cell_style_combination_round_trips` already uses.
Add `MouseFormat, MouseMode, MouseTracking` to `crates/sdk/src/lib.rs`'s `pub use screen::{...}`
list (lines 51-54) - the explicit, named re-export the sdk's prelude already uses for every
other type in this module.

Add `pane.page` to `crates/sdk/src/description/methods/pane.rs`: `target` (defaults to the
current pane), three required `Integer` flags (`epoch`, `offset`, naming the starting `RowId`
split into its two plain fields - there's no compound `ValueKind`, confirmed from `shapes.rs`'s
own enum, lines 185-199 - and `rows`, the page size), `Returns::Nested { of: "Page", summary:
... }`, `Follows::Nothing` (a one-shot reply, the same shape `pane.capture` already has, not a
stream), errors `BadRequest`/`NoSuchTarget`/`AmbiguousTarget`. Add `"Page"` to `crates/sdk/src/
description/methods/tests.rs`'s `KNOWN_NESTED_TYPES` (line 377) - the completeness check that
would otherwise fail the moment this method's own `Returns::Nested` is added.

### Step 3: kernel - reading the engine's own input-mode state (R4, C4 - resolved)
- delivers: R4

**C4, resolved as fact, not as a process:** `ghostty-vt`'s safe Rust API already exposes all
three, read the same way `alternate_screen` (`crates/kernel/src/terminal.rs:530-532`) already
reads `active_screen` - no DEC-sequence tracking fallback is needed for any of the three.
- `Terminal::mode(&self, mode: Mode) -> Result<bool>`
  (`third_party/ghostty-vt-patched/src/terminal.rs:419-433`) is the one generic reader.
- DECCKM: `Mode::DECCKM = Self::new(1, ModeKind::Dec)` (line 1574).
- Bracketed paste: `Mode::BRACKETED_PASTE = Self::new(2004, ModeKind::Dec)` (line 1606).
- Mouse tracking level: `Mode::X10_MOUSE` (9, line 1581, deliberately unused - Step 2's own
  note), `NORMAL_MOUSE` (1000, line 1590), `BUTTON_MOUSE` (1002, line 1591), `ANY_MOUSE` (1003,
  line 1592).
- Mouse format: `Mode::UTF8_MOUSE` (1005, line 1594), `SGR_MOUSE` (1006, line 1595),
  `URXVT_MOUSE` (1015, line 1597), `SGR_PIXELS_MOUSE` (1016, line 1598, deliberately unused).

`Terminal::is_mouse_tracking()` (line 610) is a bare "is any mode on" bool - not enough for R5,
which needs *which* mode - so this step reads the four tracking-level constants and the three
format constants directly instead, each through `mode()`.

Add five accessors to `crates/kernel/src/terminal.rs`, beside `alternate_screen`:
- `mouse_tracking(&self) -> Result<Option<steg_sdk::MouseTracking>, Error>`: checks `ANY_MOUSE`,
  then `BUTTON_MOUSE`, then `NORMAL_MOUSE`, in that order, answering the first one that is on,
  `None` if none is. **This precedence (highest tracking level wins when more than one DEC mode
  happens to be set at once) is this plan's own reading of the published xterm convention, not
  a fact confirmed against `ghostty-vt`'s own docs** - its safe API documents no precedence for
  *reading* modes back (only `mouse::Encoder::set_options_from_terminal`'s own internal choice,
  which the Zig source behind it would have to be read to confirm, out of this task's own
  bounds - this plan does not build or read Zig). Named under Risks, with a test of its own.
- `mouse_format(&self) -> Result<steg_sdk::MouseFormat, Error>`: `SGR_MOUSE`, then
  `URXVT_MOUSE`, then `UTF8_MOUSE`, else `Normal` - the same kind of judgement call, same risk.
- `mouse_mode(&self) -> Result<Option<steg_sdk::MouseMode>, Error>`: `None` when
  `mouse_tracking()` is `None`, else `Some(MouseMode { tracking, format: mouse_format()? })`.
- `bracketed_paste(&self) -> Result<bool, Error>`: `self.engine.mode(EngineMode::BRACKETED_
  PASTE).map_err(Error::Engine)`.
- `application_cursor_keys(&self) -> Result<bool, Error>`: the same shape, `Mode::DECCKM`.

Wire all four facts into both `screen()` (lines 207-214) and `changes_since()` (lines 256-300),
alongside `rows`/`cursor`/`size`.

**The `changes_since` blind spot this step must not leave open:** `changes_since`'s own
`Dirty::Clean` arm (line 269) answers `None` (→ `ScreenUpdate::Unchanged`) whenever the engine's
own dirty flag is clean - which tracks cell content only, never a mode flip with no cell
written (a program can turn on bracketed paste or SGR mouse mid-session with nothing else
changing). Pull request 99 (R8) already builds the identical mechanism for the cursor: a new
`last_reported_cursor: Option<Cursor>` field, compared every call, forcing a `Delta` with empty
`rows` when only the cursor moved (`Dirty::Clean if Some(cursor) != self.last_reported_cursor =>
Some(Outcome::Delta(Vec::new()))`, PR 99's own diff to this same function). This step adds the
identical field and comparison for the four mode facts (a small private tuple or struct, `Option<
(Option<MouseMode>, bool, bool, bool)>`, not necessarily the sdk's own `Screen` type), so a
mode-only change also forces a `Delta` rather than silently going stale. **This collides, in the
same function and the same match arm, with whatever pull request 99 merges first or second** -
named under Risks, not guessed at here.

Test by writing real DEC sequences into a `Terminal` and reading the new accessors back
(`testing-rust.md`: "a terminal behaviour is tested by feeding bytes in and reading the screen
back"), the same shape `changes_since_reports_a_cursor_only_delta_when_only_the_cursor_moved`
already uses: `\x1b[?1h` (DECCKM), `\x1b[?2004h` (bracketed paste), `\x1b[?1006h` (SGR mouse,
alone, and together with `\x1b[?1002h` to prove the tracking-level precedence), each read back
through its own new accessor, and a `changes_since` call with no cell write in between that
proves a `Delta` with empty rows and the new fields set, not `Unchanged`. This test is itself
the empirical confirmation of C4 (Terminal::mode really answers these three), not a second,
separate check of it.

### Step 4: server - `pane.page`'s worker-thread half (C2)
- delivers: R4

Depends on Step 2 (the sdk's `Page`/`RowId` now serialise, and the method exists to dispatch).
Mirrors `pane.capture`'s own shape (`crates/server/src/pane.rs`, `crates/server/src/dispatch/
pane.rs`, `crates/server/src/runtime/input.rs`) exactly, since `Terminal::page`/`oldest_row`
(kernel, lines 325-378) are already built - this is only wiring them to the wire.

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

### Step 5: app - the scrollback request path, without a view (C2)
- delivers: R4

Depends on Step 2 (wire shapes) and Step 4 (server dispatch). No window code: a plain module and
plain additions to `client.rs`'s already-tested thread machinery, callable and testable with a
real test server over a real socket the same way `crates/app/src/client.rs`'s own tests already
run (`writer_connection`/`server_connection` pairs, lines 555-580 and others).

`crates/app/src/client.rs`'s own module doc states the current design plainly: "part 1 makes no
call at all once attached" (`ClientEvent::Disconnected`'s own doc, lines 33-39: "anything but a
`StreamControl` on the one open stream is a protocol-level surprise"). This step changes that
deliberately, so both comments are reworded, not left stating something no longer true:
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
  it has fetched, keyed by `RowId`, and the current offset (still `0` - nothing in this step sets
  it to anything else; that is Step 10's own job). One method, `request_page(writer: &mut
  Writer, first: RowId, max_rows: u16)`, calling `Writer`'s new page-request path; one method,
  `apply_page(&mut self, page: Page)`, folding a reply in. Tested directly, with no window:
  build one, request a page against a real test server (mirroring `client.rs`'s own test
  harness), assert the fetched rows land.

### Step 6: app - the pure key, mouse and paste encoders (R5's encoding half, R9, R10's pure half, R11's pure half)
- delivers: R5, R9

No dependency on Steps 1-5; independent of them. Touches `crates/app/src/keys.rs` and, for two
new, currently-parameterless functions' one call site each, a small, explicitly temporary edit
to `crates/app/src/main.rs` - kept to exactly the lines named below, so Step 13 (which replaces
each placeholder with the model's real field) touches no other line in either file.

**R9, in full** (`crates/app/src/keys.rs`): between the C0 table (step 2) and the named-key
table (step 3) in `key_to_bytes` (lines 41-65), add the xterm modifier convention: a held
modifier together with an arrow/Home/End (ending in a letter) sends `CSI 1 ; n <letter>`; with
Page Up/Page Down/Delete (ending in `~`) sends `CSI <code> ; n ~`; `n = 1 + shift·1 + alt·2 +
ctrl·4`. Match Alt-Left/Alt-Right/Alt-Backspace *before* that table, sending `ESC b`/`ESC f`/
`ESC` `DEL` instead - macOS Terminal.app's own convention, confirmed against this machine's
zsh `bindkey` table (spec R9). At the very end (today's bare `key_char.map(...)`, line 64):
when Alt is held with no Control and `key` isn't otherwise mapped, send `ESC` followed by
`key`'s own bytes (not `key_char`'s - `key_char` is macOS's own Option-composed character,
confirmed against the pinned `gpui-0.2.2` source, `platform/mac/events.rs`'s `parse_
keystroke`) instead of falling through to `key_char`. Update the module doc (the "every other
named key's own modifiers are dropped" sentence) and the `"ctrl-left (modifier dropped, arrow
still sent)"` test row (now `ctrl-left` sends `\x1b[1;5D`, the xterm form, not the bare arrow)
to match - `.claude/rules/testing.md`'s "never weaken a test to make a change pass" is honoured
by updating what the row asserts, not by deleting or skipping it. Add a row for every new
combination this step maps: every arrow/Home/End/PageUp/PageDown/Delete with Shift, Ctrl, Alt
and each pair; Alt-Left/Right/Backspace; Alt-a (a plain Alt-letter, `ESC` + `key_char`'s key).

**R10's pure half**: add a fourth parameter to `key_to_bytes`, `application_cursor_keys: bool`,
threaded only into the bare-arrow case of the named-key table (`named_key_bytes` itself,
`steg_sdk`, is untouched - R9's own design text says why): a bare, unmodified arrow sends the
`SS3` form (`\x1bOA` and so on) when `true`, the `CSI` form (today's behaviour) when `false`; a
*modified* arrow (R9, above) always sends `CSI`, whichever this is. Update `on_key_down`'s one
call to `keys::key_to_bytes` (`crates/app/src/main.rs`, lines 381-385) to pass a literal
`false` - a one-line, explicitly temporary placeholder, replaced with the model's own field in
Step 13, not wired here (spec's own order-of-work: "wiring paste and key paths to the modes...
where they touch `main.rs`" is named as after-GPUI-move work).

**R11's pure half**: add `fn wrap_bracketed_paste(text: &str, bracketed_paste: bool) -> String`
(a new, small function beside `send_pasted_text`, `crates/app/src/main.rs`) that wraps `text`
between `\x1b[200~` and `\x1b[201~` when `true`, returns it unchanged when `false`. Add a
`bracketed_paste: bool` parameter to `send_pasted_text` itself (lines 414-419), calling `wrap_
bracketed_paste` on `text` before `normalize_line_endings`. Update the one call site (line 376)
to pass a literal `false` - the same kind of placeholder, replaced in Step 13.

**R5's encoding half**: new `crates/app/src/mouse.rs`, the same plain-function shape `keys.rs`
already has (no `gpui::Window`, no socket). One function, `mouse_report_bytes(action: Action,
button: Option<Button>, modifiers: Modifiers, column: u16, row: u16, mode: steg_sdk::MouseMode)
-> Option<Vec<u8>>` (`Action`/`Button`, new small enums this module owns - press, release, drag;
left/middle/right/wheel-up/wheel-down), encoding the published xterm SGR convention (`CSI < Cb ;
Cx ; Cy M`/`m`, 1-based column/row, `Cb` built from the button and the held modifiers) when
`mode.format` is `Sgr`, and the legacy single-byte `CSI M Cb Cx Cy` encoding (`Cb`/`Cx`/`Cy` each
`+32`, no coordinate above 223) otherwise - the same citation style `keys.rs`'s own module doc
uses ("the published xterm/ECMA-48 convention... nothing here was adapted from Zed's or any
other GPL terminal's source", doc-13 R59). Nothing calls this yet - that is Step 11's job, once
there is a mouse event to call it with; this step's own tests call it directly with literal
arguments, the same shape `keys.rs`'s own `table()`-driven tests already use.

### Step 7: R1 - the app bundle recipe
- delivers: R1

No dependency on any other step. Add `build-app` to the `justfile` (`build` is already on
`tools/src/steg_tools/recipes.py`'s `ALLOWED_VERBS`, so `check-recipes` passes with no change
there): `cargo build --release` for both `steg-app` and `steg`; assemble `target/release/
steg-app.app/Contents/MacOS/{steg-app,steg}` and a minimal `Info.plist` (`CFBundleExecutable:
steg-app`, a bundle identifier, `CFBundleName: steg`) written inline via a heredoc, the same
shape `capture-gallery`'s own inline bash already uses (lines 255-...); no icon (doc-10 already
puts one out of scope); no signing (Q2). Copy the finished bundle to `~/Applications/steg.app`,
making that folder first if it does not exist (`mkdir -p`). `crates/app/src/startup.rs`'s own
`resolve_binary` (lines 117-131) already finds `steg` beside its own binary with no new
environment variable - this recipe only has to place both binaries side by side for that to
work.

---

Steps 8-12 below depend on the sibling intent `record-the-app-without-a-window`'s own GPUI-pin-
move task having merged to `main` first - **a dependency in words, not an `asdlc` task
dependency**, since that task belongs to a different intent and asdlc's own task dependencies
only reach tasks of the same intent (C6, decided). They also touch `crates/app/src/main.rs` and
`crates/app/src/keys.rs` on top of what Step 6 already changed there, so they are ordered
strictly in the sequence given (each one depends on the step before it landing first), rather
than built in parallel, to keep two workers off the same lines at once.

### Step 8: app - the scroll view (R3, C2's view half, C3)
- delivers: R3

Depends on Step 5 (the request path) and the sibling intent's GPUI move. Give `scrollback.rs`
(Step 5) its view half: the current offset (now meaningfully non-zero, not only ever `0`), and a
method returning whichever rows the window should draw - the live screen's own rows from
`Model` when the offset is `0`, or the fetched scrollback rows spliced in front of it otherwise,
requesting more through `request_page` as the offset approaches what is already fetched.
`terminal_element.rs`'s `terminal`/`paint_grid` (lines 125-246) take this in place of always
reading `model.rows()` directly - `paint_grid`'s own `model.rows().iter()` (line 201) becomes a
parameter the caller supplies. `AppWindow::render` (`main.rs`) wires a wheel/trackpad gesture
with no mouse-reporting program under it (R6, mouse mode read from `Model`, wired in Step 11 -
built here only far enough that a key press or paste resets the offset to `0`, the one piece
this step owns outright: `send_bytes`/`on_key_down`/`send_pasted_text`'s own call sites, which
already run on every keystroke, call `scrollback.reset()`). C3 (decided): the offset lives only
in this new state, nothing added to the server.

### Step 9: app - R4's fields on the model, and the real values Step 6's placeholders owe (R10, R11 wiring)
- delivers: R10, R11

Depends on Step 3 (kernel/sdk R4 facts exist) and Step 6 (the placeholders exist to replace).
Add the four R4 fields to `Model` (`crates/app/src/model.rs`): set from `Screen`'s own fields in
`from_snapshot` (lines 61-67); updated in `apply`'s `Delta` arm (lines 93-100, the same place
`cursor` already is) and replaced wholesale in the `Full` arm (lines 101-105, beside `size`).
Add accessors (`application_cursor_keys()`, `bracketed_paste()`, `mouse()`, `alternate_screen()`
- `cursor()`'s own shape, lines 82-84). Replace Step 6's two placeholders: `on_key_down`'s call
to `key_to_bytes` (`main.rs`) now passes `state.model.borrow().application_cursor_keys()`;
`send_pasted_text`'s call passes `state.model.borrow().bracketed_paste()`. Extend `model.rs`'s
own tests for the four new fields' `from_snapshot`/`Delta`/`Full` behaviour, the same shape the
existing row/cursor/size tests already use.

### Step 10: app - mouse event handling and the scroll-or-select-or-report decision (R5's event half, R6)
- delivers: R5, R6

Depends on Step 6 (the pure encoder), Step 8 (the scroll view, for R6's "wheel scrolls back"
case), Step 9 (`Model`'s own mouse-mode field). Wire `.on_mouse_down`/`.on_mouse_up`/`.on_mouse_
move`/`.on_scroll_wheel` onto the same `div()` chain `render()` (`main.rs`, lines 536-602)
already attaches `.on_key_down` to. A pure decision function (new, beside `mouse.rs`'s own
encoder, or folded into it): given the model's current mouse mode, whether the alternate screen
is active, and whether Shift is held, answer one of "report" (call Step 6's `mouse_report_
bytes`, send over `Writer::send_input`), "scroll" (primary screen, no mouse mode, no Shift -
move `scrollback.rs`'s offset), "arrow-keys" (alternate screen, no mouse mode - send plain Up/
Down the wheel direction already maps to key bytes for, R6's own "no scrollback to scroll into"
case), or "select" (Shift held, or a drag with no mouse mode at all - Step 11's own job to act
on, this step only has to recognise it and hand off). Every window-touching call these
listeners make goes through this one decision function, kept pure and tested directly with
literal inputs - the window-touching glue around it is the only part this step cannot test
without a window (`app.md`: "what can be decided without a window is a plain function tested
without one").

### Step 11: app - selection and copy (R7)
- delivers: R7

Depends on Step 10 (recognising the "select" case). New `crates/app/src/selection.rs`: a pair
of `(row, column)` bounds, kept beside `Model` (a sibling `Rc<RefCell<...>>` field on
`AttachedState`, `main.rs`, not inside `Model` itself - the spec's own words, "a selection is a
pair of bounds the app keeps alongside the model"). A pure function building the plain text a
selection covers from `Model`'s own rows (trimming trailing blank cells per line, joining with
`\n` - no soft-wrap handling, an explicit non-goal). A double-click/triple-click reads gpui's
own click-count off the mouse-down event (the same event Step 10's listener already receives)
to select a word or a line instead of starting a drag. Paint the highlight in `terminal_
element.rs`, alongside `paint_grid`/`paint_cursor`. Copy on Cmd-C: a new case in `on_key_down`
(`main.rs`) beside the existing Cmd-V handling (`is_paste_keystroke`'s own shape, lines 392-401),
calling `cx.write_to_clipboard` with the selection's own text. Drop the selection the moment the
screen changes under it: `Model::apply` (or a thin wrapper `AppWindow` already calls on every
update) clears it on any `Delta`/`Full`.

### Step 12: app - selecting into scrollback (C5)
- delivers: R7

Depends on Step 8 (scrollback's own fetched rows) and Step 11 (selection). Extends Step 11's
bounds-building function to read from whichever rows Step 8's scrollback state holds once a
drag crosses above row `0` of the live screen, the same rows the view itself already draws in
that state - no new fetch path, no server change (C5, decided: built after C2's method and R3's
view exist, in that order, which Steps 5/8 already give it).

---

### Step 13: R8 - the cursor-move fix
- delivers: R8

No code in this plan: pull request 99 is the whole of it, already built
(`task-1.153-kernel-a-cursor-move-with-no-cell-change`), waiting on Bruk's own live run before
it merges. Named here only so `asdlc document check` sees R8 delivered somewhere, and so Step 3
above can name the exact collision its own `changes_since` edit has with this one.

### Step 14: R12 - Bruk's own run through vim, tmux, htop and less
- delivers: R12

No code: a person's own check, listed here exactly as he runs it, once every step above (and
pull request 99) is on `main` and `just run` opens a real window.
- **vim**: open a file, move with the arrow keys and Ctrl/Alt/Shift-arrow, scroll with the
  wheel while the cursor is away from the edges, select and yank text with the mouse and paste
  it back with Cmd-V, resize the window, quit.
- **tmux**: open it, click between panes, drag a pane's own border if there is more than one,
  scroll with the wheel inside tmux's own copy mode, select and copy a line with the mouse.
- **htop**: open it, click a column header or a process row (mouse reporting on, full-screen),
  scroll the process list with the wheel, quit with `q`.
- **less**: open a long file, scroll with the wheel (no mouse reporting, alternate screen - R6's
  own arrow-key fallback), select and copy a few lines, search with `/`, quit.

Met when nothing about scrolling, the mouse, selection, key handling or paste stops him in any
of the four (spec's own R12 wording) - not a pass/fail per bullet, a day's worth of ordinary use
across all four.

## Risks

- **C4's mouse precedence is this plan's own judgement, not a verified fact** (Step 3). Nothing
  in `ghostty-vt`'s safe API documents what "more than one DEC mouse mode set at once" should
  answer for a *reader* (only its own `mouse::Encoder::set_options_from_terminal`'s internal
  choice does, inside the Zig source this task does not read). If a real program sets two modes
  in a way this precedence gets wrong, R5 sends the wrong report shape; a kernel unit test with
  literal DEC sequences (Step 3) is the one guard against regressing it, not proof the order
  itself is right.
- **`ghostty-vt` exposes its own mouse and key encoders (`mouse::Encoder`, `key::Encoder`,
  `third_party/ghostty-vt-patched/src/mouse.rs:61-128`, `src/key.rs:56-198`), and the app cannot
  reach them.** Both take the engine's own `Terminal` by reference (`set_options_from_
  terminal`), which never leaves the kernel (`boundaries.toml`; `crates/app/CLAUDE.md`: the app
  may depend on `steg-sdk`, `steg-ui`, `gpui` only, never `steg-kernel`). Using them instead of
  this plan's own pure app-side encoders (R5, R9, R10, R11) would mean moving key/mouse encoding
  into the kernel and exposing *encoded bytes* over the wire in place of the four mode facts R4
  already defines - a materially bigger redesign than the spec's own design text asks for ("R5:
  encoded by the app, in a new module beside `keys.rs`"; "R9/R10: lives in `crates/app/src/
  keys.rs`, not the sdk"). This plan builds to the spec as written; the engine's own encoders are
  named here for whoever weighs a later cut's design, not adopted in this one.
- **Step 3's `changes_since` edit and pull request 99 touch the same function, the same `Dirty::
  Clean` match arm.** Whichever lands on `main` second has to be rebased onto the other's own
  `last_reported_...` field and comparison, by hand - this plan does not assume an order between
  them, since R8 names no step of its own to control when PR 99 merges.
- **R9's own stated default: Alt held with a printable key sends an `ESC`-prefixed byte, which
  takes away macOS's own Option-composed characters** (accented letters, `£`/`€` and other
  Option-layer symbols on some keyboard layouts) - the emacs/zsh Meta convention this cut builds
  to, not a bug. A setting to choose the other behaviour (`macos_option_as_alt`,
  `third_party/ghostty-vt-patched/src/key.rs:185`, exists on the engine's own key encoder, for
  whoever builds that setting surface later) is out of this cut; flagged here so Bruk sees the
  trade-off before living with it for a day.
- Steps 8 through 12 are the riskiest run in this plan: five steps in a row, each depending on
  the one before landing first, all touching `crates/app/src/main.rs` and `crates/app/src/
  terminal_element.rs`. A worker starting Step 10 before Step 9 has actually merged builds
  against a `Model` with no R4 fields yet and has to guess their shape; the strict ordering
  above is the mitigation, not merely a suggestion.
- Step 1's fix, if the test needs one, is a single-line change (`launch_spec`'s `Program::Shell`
  arm) with no way to know which branch is needed until the test is actually run - this plan
  does not guess, per the spec's own instruction not to.
- Scrollback (Steps 5, 8) is the largest single piece of wire-protocol work in this cut (C2's own
  risk, named in the spec): a wrong `RowId`/epoch comparison on either side would silently show
  the wrong rows rather than erroring, since `Page`'s own empty-rows-means-gone contract
  (`crates/kernel/src/terminal.rs:337-340`) looks the same as "nothing requested yet." Covered
  by `Terminal::page`'s own existing kernel tests (already built, TASK-1.115) plus Step 5's own
  fetch-and-apply test; nothing new is added to exercise epoch rollover specifically, since
  Step 2 through 5 touch no code that changes when an epoch ends.

## Proof

- R1: `just build-app` runs with no error; `ls ~/Applications/steg.app/Contents/MacOS/` (a
  person's own check, since workers do not run `just`) shows `steg-app` and `steg` side by side;
  Bruk opens the copy from the Dock or by name from Spotlight.
- R2: the new test in `crates/server/src/runtime/start.rs` passes; `grep -n "zsh" crates/
  server/src/runtime/start.rs` shows the real shell, not `/bin/sh`.
- R3: `crates/app/src/scrollback.rs`'s own tests prove the offset holds across new output and
  resets on a key/paste; `terminal_element.rs`'s `paint_grid` tests (new, mirroring the existing
  ones) prove it draws the swapped-in rows with no call to the writer.
- R4: `crates/sdk/src/screen.rs`'s round-trip tests cover every new field and enum variant;
  `crates/kernel/src/terminal.rs`'s new accessor tests (Step 3) read back all three facts from
  real DEC sequences, including the mode-only-change `Delta` case.
- R5: `crates/app/src/mouse.rs`'s encoder tests cover SGR and the legacy format, each button and
  action; Step 10's decision-function tests cover "report" being chosen when mouse mode is on.
- R6: Step 10's decision-function tests cover "scroll", "arrow-keys" and "select" being chosen
  in their own cases, including Shift overriding an active mouse mode.
- R7: `crates/app/src/selection.rs`'s own tests cover word/line/drag selection, trailing-
  whitespace trimming, join-by-newline, and the drop-on-screen-change rule; copy is proved by
  the text handed to `cx.write_to_clipboard`, not the real clipboard (app.md: no window in a
  test run).
- R8: pull request 99, unchanged by this plan.
- R9: `crates/app/src/keys.rs`'s `every_row_in_the_plans_own_table_maps_as_the_plan_says` test,
  extended with every new row this step adds (every modified arrow/Home/End/PageUp/PageDown/
  Delete, Alt-Left/Right/Backspace, a plain Alt-letter).
- R10: `key_to_bytes`'s own tests cover a bare arrow with `application_cursor_keys` both `true`
  and `false`, and a modified arrow ignoring it either way; Step 9's own test proves the real
  value reaches it from `Model`.
- R11: `wrap_bracketed_paste`'s own tests cover both states; `send_pasted_text`'s existing tests
  (extended) cover the wrapped and unwrapped cases; Step 9's own test proves the real value
  reaches it from `Model`.
- R12: Bruk's own run (Step 14), reported back on that step's own pull request.
- All requirements together: `just check` passes on every step's own branch; `asdlc document
  check` and `asdlc branch check` print nothing on this plan's own branch.
