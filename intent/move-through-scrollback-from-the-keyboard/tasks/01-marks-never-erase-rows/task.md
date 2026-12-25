---
kind: task
step: 1
delivers: [R7, R17]
size: 3
---
# Task: The engine never erases or keeps rows because of a prompt mark

## What to build

Step 1 of `../../plan.md`: R7 and R17 of `../../spec.md`. A prompt mark (an OSC 133 sequence that
says a shell prompt starts) must never make a resize empty rows, or make clearing the screen keep
extra history, for any sender.

In `third_party/ghostty/src/terminal/Terminal.zig`, two changes:

- `resize` passes `.prompt_redraw = .false` to the primary screen instead of
  `self.flags.shell_redraws_prompt`.
- `eraseDisplay`'s `.complete` arm loses the `at_prompt` block that calls `scrollClear`.
  `.scroll_complete` (ED 22, which a program asks for by name) stays.

A change in the kernel alone cannot do this. The C API starts `shell_redraws_prompt` as `.false`
(`c/terminal.zig`), but `OSC 133;A;redraw=1` turns it on, and `fullReset` (RIS) puts back the Zig
default, `.true`. Nothing in the API turns the clear heuristic off.

Record the change as `third_party/ghostty-prompt-marks.patch` with its own part of
`third_party/README.md`, and correct that file's "nothing else changed" and its refreshing steps.

`ghostty-vt-sys`'s build script does not watch the engine's sources, so an existing `target/`, and
CI's cache, would go on linking the old engine. Respell `GHOSTTY_SOURCE_DIR` in
`.cargo/config.toml` (`third_party/./ghostty`), with a comment saying why: the script reruns when
the value changes, and the CI cache key includes that file.

Tests go in `crates/kernel/src/terminal.rs`. Run them in a `target/` that was built before the
change, because a stale build looks fixed and is not.

## Done when

- After `133;P`, and after `133;A` with no `C` or `D`, a resize in columns and a resize in rows
  keep every row's text, and tests show it.
- The same holds with `133;A;redraw=1`, with `redraw=last`, and after RIS, and tests show it.
- A test shows that `ESC[H ESC[2J` with the cursor after a mark leaves the same `Terminal::text`
  as the same bytes without the mark.
- `third_party/ghostty-prompt-marks.patch` holds the engine change, and `third_party/README.md`
  describes it and how to carry it over when the engine is refreshed.
- `.cargo/config.toml` spells `GHOSTTY_SOURCE_DIR` differently and says why.
- `just check` passes.
