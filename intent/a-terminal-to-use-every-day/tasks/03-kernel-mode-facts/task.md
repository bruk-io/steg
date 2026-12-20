---
kind: task
step: 3
delivers: [R4]
depends: [02-sdk-scrollback-and-mode-shapes]
size: 5
---
# Task: kernel: read mouse mode, bracketed paste and DECCKM from the engine

## What to build

This task is sized 5, not split: the new accessors, the precedence judgement they need, and
wiring all four facts into both `screen()` and `changes_since()` are one change to one function
and its one match arm - splitting them would mean landing half a fix to `changes_since`.

**Before writing any code**, check whether pull request 99 has merged to `main`. Pull request 99
changes `crates/kernel/src/terminal.rs`'s `changes_since`, the same function and the same
`Dirty::Clean` match arm this task also changes, adding a `last_reported_cursor: Option<Cursor>`
field and comparison so a cursor-only change still forces a `Delta` rather than `Unchanged`.

- If pull request 99 has merged: extend its mechanism to the four mode facts below - fold them
  into the same tracked struct (or add sibling fields beside `last_reported_cursor`), rather than
  building a second, parallel "did anything but cells change" mechanism.
- If pull request 99 has not merged: stop before writing any code. Report that back rather than
  building a second copy of pull request 99's own mechanism; do not implement this task's own
  stand-in for `last_reported_cursor`.

`ghostty-vt`'s safe Rust API already exposes all three new facts (C4, resolved as fact):
`Terminal::mode(&self, mode: Mode) -> Result<bool>` (`third_party/ghostty-vt-patched/src/
terminal.rs:419-433`) is the one generic reader, read the same way `alternate_screen`
(`crates/kernel/src/terminal.rs:530-532`) already reads `active_screen`. No DEC-sequence
tracking fallback is needed for any of the three.

Add five accessors to `crates/kernel/src/terminal.rs`, beside `alternate_screen`:

- `mouse_tracking(&self) -> Result<Option<steg_sdk::MouseTracking>, Error>`: checks `ANY_MOUSE`
  (1003), then `BUTTON_MOUSE` (1002), then `NORMAL_MOUSE` (1000), in that order through
  `Terminal::mode`, answering the first one that is on, `None` if none is. This precedence
  (highest tracking level wins when more than one DEC mode happens to be set at once) is this
  task's own judgement call, not a fact confirmed against `ghostty-vt`'s own docs - cover it with
  its own test, and do not present it as a settled fact anywhere this task writes about it.
- `mouse_format(&self) -> Result<steg_sdk::MouseFormat, Error>`: `SGR_MOUSE` (1006), then
  `URXVT_MOUSE` (1015), then `UTF8_MOUSE` (1005), else `Normal` - the same kind of judgement
  call, same risk.
- `mouse_mode(&self) -> Result<Option<steg_sdk::MouseMode>, Error>`: `None` when
  `mouse_tracking()` is `None`, else `Some(MouseMode { tracking, format: mouse_format()? })`.
- `bracketed_paste(&self) -> Result<bool, Error>`: `self.engine.mode(EngineMode::BRACKETED_
  PASTE).map_err(Error::Engine)`.
- `application_cursor_keys(&self) -> Result<bool, Error>`: the same shape, `Mode::DECCKM`.

Wire all four facts into both `screen()` (lines 207-214) and `changes_since()` (lines 256-300),
replacing Task 02's `false`/`None` placeholders at those three sites with these real reads,
alongside `rows`/`cursor`/`size`.

Test by writing real DEC sequences into a `Terminal` and reading the new accessors back (a
terminal behaviour is tested by feeding bytes in and reading the screen back, never by
inspecting the engine's internals): `\x1b[?1h` (DECCKM), `\x1b[?2004h` (bracketed paste),
`\x1b[?1006h` (SGR mouse, alone, and together with `\x1b[?1002h` to prove the tracking-level
precedence), each read back through its own new accessor, and a `changes_since` call with no
cell write in between that proves a `Delta` with empty rows and the new fields set, not
`Unchanged`. This test is itself the empirical confirmation that `Terminal::mode` really answers
these three, not a second, separate check of it.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- Pull request 99's merge state was checked before any code was written, and the outcome
  (merged or not, and what was done as a result) is reported on this task's own pull request.
- The five new accessors exist, each tested against real DEC sequences fed into a `Terminal`.
- `screen()` and `changes_since()` report real values for all four facts, replacing Task 02's
  placeholders at all three sites.
- A mode-only change (a DEC sequence with no cell write) produces a `Delta` with the new fields
  set, proven by test, not `Unchanged`.
- `just check` passes on this task's own branch, built on top of Task 02.
