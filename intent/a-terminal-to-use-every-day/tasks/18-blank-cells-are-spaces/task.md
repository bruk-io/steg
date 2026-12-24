---
kind: task
step: 11
delivers: [R7]
depends: [03-kernel-mode-facts]
size: 2
---
# Task: A gap a program leaves by moving the cursor is drawn as a gap

## What to build

A cell no program ever wrote carries no text, and the kernel's two row builders add that empty text to the run. The app counts columns by characters, so everything after such a gap is drawn too far left: `a`, then a cursor move of ten, then `b` draws `b` beside `a`. Selecting text (task 11) would copy the wrong letters, so this comes first.

Two commits: the failing tests, then the fix. File: `crates/kernel/src/terminal.rs`.

```rust
/// Adds one cell. A cell with no text waits in `blanks` and becomes a space, in its own
/// style, only if text follows it, so trailing blanks stay unsent.
fn push_cell(runs: &mut Row, blanks: &mut Vec<CellStyle>, text: &str, style: CellStyle);
```

- Both builders call it; the `SpacerTail` skip stays.
- A row with no text at all must still give exactly one empty run, because a test indexes `page.rows[0].1[0]` (`:3318`). Use one shared finishing step.

Tests, each read through both `screen()` and `page()`:
- `a\x1b[3Cb` reads `a   b`.
- `\x1b[2;3Hx` reads `  x` on row 1.
- `好\x1b[2Cb` puts `b` in column 4.
- `hi` stays `hi`.
- `ab\x1b[31m\x1b[3Ccd` gives `ab   ` in the default style and only `cd` red.
- An untouched row gives exactly one empty run.

Say in the PR:
- `pane.capture` joins the same runs (`crates/server/src/pane.rs:1094-1103`), so its output gains these spaces too.
- A running server keeps the old behaviour until restarted.
- This does not make every cell one grapheme. A joined emoji may cover four columns but count as two. That is a separate bug.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed: its clipboard is a value in memory.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- Each test above exists, and those for a gap fail without the fix.
- A capture-scenario still shows text after a gap in its right column.
- `just check` passes at the final commit.
