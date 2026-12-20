---
kind: task
step: 6
delivers: [R5, R9]
depends: [02-sdk-scrollback-and-mode-shapes]
size: 5
---
# Task: app: the pure key, mouse and paste byte encoders

## What to build

This task is sized 5, not split: R9's table, R10's and R11's pure halves and R5's encoder are
four separate deliverables the plan already groups as one independent step; they share no file
dependency that forces splitting, but review them together, as the plan's step does.

The plan's own step describes this as having "no dependency on Steps 1-5." That is true of
runtime behaviour, but this task's own `mouse.rs` encoder (below) takes a `steg_sdk::MouseMode`
parameter by name, a type Task 02 adds to the sdk - this task's code does not compile until
Task 02's sdk changes exist, so it is cut depending on Task 02, not standalone.

**R9, in full** (`crates/app/src/keys.rs`): between the C0 table (step 2) and the named-key
table (step 3) in `key_to_bytes` (lines 41-65), add the xterm modifier convention: a held
modifier together with an arrow/Home/End (ending in a letter) sends `CSI 1 ; n <letter>`; with
Page Up/Page Down/Delete (ending in `~`) sends `CSI <code> ; n ~`; `n = 1 + shift·1 + alt·2 +
ctrl·4`. Match Alt-Left/Alt-Right/Alt-Backspace *before* that table, sending `ESC b`/`ESC f`/
`ESC` `DEL` instead - macOS Terminal.app's own convention. At the very end (today's bare
`key_char.map(...)`, line 64): when Alt is held with no Control and `key` isn't otherwise
mapped, send `ESC` followed by `key`'s own bytes (not `key_char`'s - `key_char` is macOS's own
Option-composed character) instead of falling through to `key_char`. Update the module doc (the
"every other named key's own modifiers are dropped" sentence) and the `"ctrl-left (modifier
dropped, arrow still sent)"` test row (now `ctrl-left` sends `\x1b[1;5D`, the xterm form, not
the bare arrow) to match - update what the row asserts, never delete or skip it. Add a row for
every new combination this task maps: every arrow/Home/End/PageUp/PageDown/Delete with Shift,
Ctrl, Alt and each pair; Alt-Left/Right/Backspace; Alt-a (a plain Alt-letter, `ESC` + `key_
char`'s key).

**R10's pure half**: add a fourth parameter to `key_to_bytes`, `application_cursor_keys: bool`,
threaded only into the bare-arrow case of the named-key table (`named_key_bytes` itself,
`steg_sdk`, is untouched): a bare, unmodified arrow sends the `SS3` form (`\x1bOA` and so on)
when `true`, the `CSI` form (today's behaviour) when `false`; a *modified* arrow (R9, above)
always sends `CSI`, whichever this is. Update `on_key_down`'s one call to `keys::key_to_bytes`
(`crates/app/src/main.rs`, lines 381-385) to pass a literal `false` - a one-line, explicitly
temporary placeholder, replaced with the model's own field in Task 09, not wired here.

**R11's pure half**: add `fn wrap_bracketed_paste(text: &str, bracketed_paste: bool) -> String`
(a new, small function beside `send_pasted_text`, `crates/app/src/main.rs`) that wraps `text`
between `\x1b[200~` and `\x1b[201~` when `true`, returns it unchanged when `false`. Add a
`bracketed_paste: bool` parameter to `send_pasted_text` itself (lines 414-419), calling `wrap_
bracketed_paste` on `text` before `normalize_line_endings`. Update the one call site (line 376)
to pass a literal `false` - the same kind of placeholder, replaced in Task 09.

**R5's encoding half**: new `crates/app/src/mouse.rs`, the same plain-function shape `keys.rs`
already has (no `gpui::Window`, no socket). One function, `mouse_report_bytes(action: Action,
button: Option<Button>, modifiers: Modifiers, column: u16, row: u16, mode: steg_sdk::MouseMode)
-> Option<Vec<u8>>` (`Action`/`Button`, new small enums this module owns - press, release, drag;
left/middle/right/wheel-up/wheel-down), encoding the published xterm SGR convention (`CSI < Cb ;
Cx ; Cy M`/`m`, 1-based column/row, `Cb` built from the button and the held modifiers) when
`mode.format` is `Sgr`, and the legacy single-byte `CSI M Cb Cx Cy` encoding (`Cb`/`Cx`/`Cy` each
`+32`, no coordinate above 223) otherwise.

SGR (1006) and the legacy/default encoding are the two formats this task must get right and
test: they are what `infocmp`'s own capabilities confirm vim, tmux, htop and less (R12's four
named programs) actually ask for. `MouseFormat::Utf8` (1005) and `MouseFormat::Urxvt` (1015) are
left reporting nothing in this task: `mouse_report_bytes` returns `None` for either, rather than
reusing the legacy encoding - a program that asked for one of these two gets no report at all,
never bytes in a format it did not ask for and would misparse. SGR-pixels (mode 1016) needs no
case here at all: Task 02's `MouseFormat` enum deliberately has no variant for it, so there is no
match arm to write. State plainly in `mouse.rs`'s own module doc which of the three this task
covers (SGR, legacy/`Normal`) and which it leaves reporting nothing (`Utf8`, `Urxvt`), the same
way `keys.rs`'s module doc already states what it covers and what it does not.

Nothing calls `mouse_report_bytes` yet - that is Task 10's job, once there is a mouse event to
call it with. This task's own tests call it directly with literal arguments, the same shape
`keys.rs`'s own `table()`-driven tests already use. Because nothing outside this module's own
`#[cfg(test)]` block calls it yet, mark it (and `mouse.rs`'s new `Action`/`Button` enums, if
`clippy::dead_code` would otherwise fire on the plain, non-test build) with `#[expect(dead_code,
reason = "called by Task 10's mouse event handling, not yet wired")]`, never `#[allow]`
(`.claude/rules/rust.md`): the `#[expect]` itself fails the build once Task 10 wires a real
caller and the lint stops firing, forcing its own removal rather than going stale. First check
whether `cargo clippy --workspace --all-targets --all-features -- -D warnings` (the `lint`
recipe `just check` runs) actually flags it before adding the attribute - only add what the lint
really demands.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- Every new row in `crates/app/src/keys.rs`'s `every_row_in_the_plans_own_table_maps_as_the_
  plan_says` test passes, including the updated `ctrl-left` row and every new combination this
  task adds.
- `mouse.rs`'s own tests cover SGR and the legacy format, each button and action, for every
  combination R12's four named programs need; its module doc says plainly that `Utf8` and
  `Urxvt` report nothing (`None`) rather than reusing another format's bytes, and that
  SGR-pixels (1016) has no case because `MouseFormat` has no variant for it.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` was checked for a
  `dead_code` finding on `mouse_report_bytes` and its new enums; if it fired, they carry
  `#[expect(dead_code, ...)]` as above, if not, no attribute was added for no reason.
- `wrap_bracketed_paste`'s own tests cover both states.
- `just check` passes on this task's own branch, built on top of Task 02.
