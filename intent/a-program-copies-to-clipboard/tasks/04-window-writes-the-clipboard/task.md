---
kind: task
step: 3
delivers: [R1, R5, R6, R9]
depends: [03-server-sends-the-copy]
size: 2
---
# Task: The window writes a program's copy to the clipboard

## What to build

Step 3 of `intent/a-program-copies-to-clipboard/plan.md`; the design is in "The app" of its `spec.md`. Task 03 sends `TreeEvent::PaneCopied` to a client viewing the session; the app ignores it. This work starts once the current conformance fixes are merged.

- In `apply_client_event` (`crates/app/src/window.rs`), the `ClientEvent::Tree` arm passes `PaneCopied`'s text to `cx.write_to_clipboard`, the call `Action::Copy` uses, in one small method of its own. It does so in every phase and does not check the pane against those drawn, because one in another tab may not be. It asks for no repaint. No setting, palette row, prompt or mark is added, so there is nothing to follow in the Design artifact.
- Add a `gpui::test` in `window.rs` that reads the test clipboard after a `PaneCopied`, and shows no repaint is notified.
- Add the scenario `crates/app/scenarios/program-copies.toml`: a program prints an OSC 52 sequence whose text has two lines and characters outside ASCII, then echoes what it is sent, as `select-text.toml` does; the scenario presses `cmd-v`. Run it with `just capture-scenario program-copies`. Its clipboard is a value in memory; do not launch the app in a window or touch the Mac's clipboard.

If `intent/copy-a-wrapped-line-as-one-line` has merged, read this step's R9 as that spec's R10, which replaces it.

After this Bruk can try it in the real window with a one-line `printf`, tmux's copy mode (which needs `set-clipboard on`) and Claude Code.

## Done when

- A `PaneCopied` puts its exact text on the clipboard, whether or not its pane is drawn, and notifies no repaint.
- The stills of `just capture-scenario program-copies` show both lines and the non-ASCII characters pasted back by `cmd-v`, with no prompt or mark, and are on the pull request.
- The existing selection tests pass and `select-text.toml` is unchanged.
- The diff touches neither `crates/sdk/src/setting.rs` nor the palette.
- `just check` passes.
