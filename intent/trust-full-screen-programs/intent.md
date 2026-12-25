---
kind: intent
author: Bruk Habtu
---
# Intent: Claude Code, vim, htop and tmux draw whole, know the theme, and are shown to work

## Problem

An agent drafted this intent. Bruk asked for the intents steg is missing to be captured. He has not asked for this work in particular or reviewed these words. It rests on requirements already accepted.

The terminal spec names four programs steg has to get right. doc-9 R14 (M1): "Full-screen programs render correctly: vim, htop, tmux, and Claude Code are the acceptance set." doc-1 section 6 lists "the acceptance set of full-screen programs" among what is still to come in M1.

Read on `main`, 2026-12-25:

- No check of the four programs that can be run again was found. The one earlier cut that judged real programs, `intent/a-terminal-to-use-every-day` R12, named vim, tmux, htop and less, so Claude Code was not in it, and its check was a day's use by hand.
- A program can mark a redraw as one frame (synchronised output, mode 2026). Steg does nothing with the mark: the kernel drops the engine's notice of it (`Event::RenderHold` in `crates/kernel/src/terminal.rs`), so a redraw may be shown half drawn. This was read in the code; no one is recorded as having seen it. A program that asks whether the mode is supported gets no answer either.
- A program can ask to be told when its pane gains or loses focus (mode 1004). The mode is accepted and nothing is ever sent. `intent/a-window-to-work-in/spec.md` left it out of its scope (area of concern C-focus-report).
- A program can ask what the text and ground colours are, to choose light or dark colours. Steg gives no answer, so a program may choose dark colours in a light window. The same spec notes that an answer "needs a rule for a pane shown in a light and a dark window at once".
- doc-9 R19 (M1) says "Printing a 100 MB file does not freeze the app or delay input to other panes". The measurements found for this are from spikes (decision-2, decision-3); no check of steg as built was found.

## Proposed outcome

- Each of vim, htop, tmux and Claude Code passes a written check that can be run again, with its result recorded.
- A redraw that a program marks as one frame is shown as one frame, and a program that never ends its mark does not leave its pane frozen.
- A program that asks to be told is told when its pane gains or loses focus.
- A program that asks what the text and ground colours are is told.
- While one pane prints a 100 MB file, the window still responds and typing in another pane is not delayed.

Not in this intent: the kitty keyboard protocol, OSC 8 links and OSC 52 clipboard, also in R14 (copying has its own intent, `a-program-copies-to-clipboard`), and typing delay as R19 measures it on a quiet machine, which is a separate piece of conformance work.

## Affected users and systems

- A person using steg as their terminal on one Mac, and the programs in its panes, coding agents among them (doc-1 section 2).
- The kernel, the server, the sdk and the app.
- The repository's tools, for whatever records the check.

## Constraints

- A program that asks for none of this behaves as it does now.
- A question steg cannot answer truthfully stays unanswered.
- The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none.
- The kernel stays free of I/O and of the clock (`.claude/rules/kernel.md`, doc-16 R110).
- Workers do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard on Bruk's machine.

## Open questions

The recommendations are the drafter's, not Bruk's.

### Q1: What answers a colour query when no window is attached, or when two windows show different themes?

Recommendation: the theme of the latest client, the rule decision-6 already uses for a terminal's size, kept after that client leaves. Before any window has attached, give no answer.

### Q2: Has a half-drawn redraw been seen, or only read in the code?

Recommendation: the check of the four programs looks for it first. It stays in scope either way, since a program that marks its frames is asking for this.

### Q3: Which terminal name should steg give programs?

Panes get `TERM=xterm-256color` and `COLORTERM=truecolor` today (`crates/server/src/runtime/start.rs`). A program may choose what to use by the name. Recommendation: keep both unless the check of the four programs shows one of them holding a feature back.

### Q4: How is each program's check run, and who judges it?

Some of it needs a real window, which workers may not open. Recommendation: what can be checked without a window is a test that runs again in the repository, and the rest is a short written list Bruk goes through.

### Q5: Does being told about focus follow the window as well as the pane?

`intent/a-window-to-work-in/spec.md` says it "would need to follow pane focus as well as window focus". Recommendation: both, as that spec says.
