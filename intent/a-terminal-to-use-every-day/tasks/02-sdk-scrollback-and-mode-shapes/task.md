---
kind: task
step: 2
delivers: [R4]
size: 5
---
# Task: sdk: paged scrollback row shapes and the four input-mode facts

## What to build

This task is sized 5, not split: every piece below is one change (new fields on shapes that
already cross the wire) that is only safe to land as one commit - splitting it would leave the
workspace unable to build in between, which a plan's own steps are not allowed to do.

In `crates/sdk/src/screen.rs`:

1. Add `#[derive(Serialize, Deserialize)]` to `RowId` (currently `Debug, Clone, Copy, PartialEq,
   Eq, PartialOrd, Ord, Hash` only, lines 211-219) and to `Page` (currently `Debug, Clone,
   PartialEq, Eq` only, lines 296-305).
2. Add three new types: `MouseTracking` (`Normal`, `Button`, `Any` - DEC private modes
   1000/1002/1003; X10, mode 9, is deliberately left out), `MouseFormat` (`Normal`, `Utf8`,
   `Sgr`, `Urxvt` - DEC private modes 1005/1006/1015; SGR-pixels, mode 1016, is deliberately left
   out), and `MouseMode { tracking: MouseTracking, format: MouseFormat }`. Derive each with
   `Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize` - the set `Screen` itself needs to
   keep deriving once it holds an `Option<MouseMode>` field.
3. Add four fields to `Screen` (lines 166-175): `mouse: Option<MouseMode>`, `bracketed_paste:
   bool`, `application_cursor_keys: bool`, `alternate_screen: bool`. Add the identical four
   fields to `ScreenUpdate::Delta` (lines 264-272) - not only to `Full` - the same way `cursor`
   already travels on both.

Adding fields to `Screen`/`Delta` breaks every struct literal across the workspace that builds
one. This task keeps `just check` green on its own, with no other task's code built yet, by
setting the four new fields to their off value (`mouse: None`, `bracketed_paste: false`,
`application_cursor_keys: false`, `alternate_screen: false`) at every one of these - not only
inside this crate:

- `crates/sdk/src/screen.rs`'s own test module: `sample_screen()`'s `Screen { .. }` literal and
  `screen_update_delta_round_trips`'s `ScreenUpdate::Delta { .. }` literal.
- `crates/sdk/src/description/methods/tests.rs:427`'s `Screen { .. }` literal.
- `crates/kernel/src/terminal.rs:213` (`screen()`'s `Screen { rows, cursor, size }`), and the two
  literals inside `changes_since()` at `:283` (`ScreenUpdate::Delta { .. }`) and `:292`
  (`ScreenUpdate::Full`'s own `Screen { .. }`).
- `crates/app/src/model.rs:218` (`snapshot_with_size`'s `Screen { .. }`) and `:281` (a
  `ScreenUpdate::Delta { .. }` test literal).
- `crates/app/src/startup.rs:769` (`sample_pane_attached`'s `Screen { .. }` literal).

This task does not compute a real value for any of these four fields anywhere outside its own
crate's tests - every pane reports all four modes off regardless of what its program has
actually turned on, until Task 03 (kernel) replaces the three `crates/kernel/src/terminal.rs`
placeholders with real reads, and later app tasks replace the two app-side placeholders.

Add `MouseFormat, MouseMode, MouseTracking` to `crates/sdk/src/lib.rs`'s `pub use screen::{...}`
list (lines 51-54).

Extend `screen.rs`'s own round-trip tests (the `#[cfg(test)] mod tests` block) for every new
field and enum variant, the same shape `every_cell_style_combination_round_trips` already uses.

Add `pane.page` to `crates/sdk/src/description/methods/pane.rs`: `target` (defaults to the
current pane), three required `Integer` flags (`epoch`, `offset` - the starting `RowId` split
into its two plain fields, since there is no compound `ValueKind` - and `rows`, the page size),
`Returns::Nested { of: "Page", summary: ... }`, `Follows::Nothing` (a one-shot reply, the same
shape `pane.capture` already has), errors `BadRequest`/`NoSuchTarget`/`AmbiguousTarget`. Add
`"Page"` to `crates/sdk/src/description/methods/tests.rs`'s `KNOWN_NESTED_TYPES` (line 377).

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `RowId` and `Page` derive `Serialize`/`Deserialize`; `MouseTracking`, `MouseFormat` and
  `MouseMode` exist and are re-exported from `crates/sdk/src/lib.rs`.
- `Screen` and `ScreenUpdate::Delta` each carry the four new fields, round-tripped by test for
  every new field and enum variant.
- Every construction site listed above - in `crates/sdk`, `crates/kernel` and `crates/app` -
  compiles with the four new fields set to their off value, and each crate's existing tests
  still pass.
- `pane.page` is in the generated API description, with `"Page"` in `KNOWN_NESTED_TYPES`.
- `just check` passes on this task's own branch, with no other task's code built on top of it.
