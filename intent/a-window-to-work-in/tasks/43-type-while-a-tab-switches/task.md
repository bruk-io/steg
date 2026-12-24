---
kind: task
step: 24
delivers: [R8]
size: 3
---
# Task: What is typed right after switching tabs goes to the new tab

## What to build

One thing a person can do: press Cmd-2 or Cmd-T, or click a tab, and type at once, with every key going to the new tab. Today those keys go to the old one until the server answers.

Plan Step 24, all of it: read it first. In short, in `crates/app/src/window.rs`:

- `Attachment` holds what is typed or pasted after `focus_tab` or `new_tab` asks, as keystrokes and text, not bytes, and sends it in order once the tab asked for is drawn.
- While it holds, nothing acts on a pane. The tab keys and the bar still work, and a new request starts an empty hold.
- `handle_cycle_reply`'s error arm stops going to `Idle` by itself: `NoSuchTarget` marks the panes closed as now and discards the hold, any other error goes through `abandon_cycle`.

**The one thing not to get wrong:** the hold must always end, or the keyboard is dead. Task 44 uses the same hold for sessions, so do not tie it to tabs more than it needs.

Typing between a split and its new pane has the same gap. Leave it.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- Tests with no server reply between asking and typing, for a click, a key and Cmd-T: nothing goes to the old pane, and all of it reaches the new one in order, a paste between two keys included. Asking for the tab already shown sends it there.
- A test for each way it ends without a switch: the request refused; the re-read refused with another error until the retries stop; the re-read refused with `NoSuchTarget`. In the first two the next key reaches the old pane.
- A test that nothing is held for a tab when `watching` is false.
- `tab-by-key.toml` and `tab-new-by-key.toml` pass unchanged. No new picture: nothing looks different.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try: Cmd-T and typing a command without waiting.
