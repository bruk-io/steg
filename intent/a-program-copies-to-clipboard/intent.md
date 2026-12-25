---
kind: intent
author: Bruk Habtu
---
# Intent: A program in a pane can copy to the Mac clipboard

## Problem

Bruk, choosing the first feature to build once the current conformance fixes are done: "clipboard copying first after the fixes".

A program in a pane cannot copy to the Mac clipboard. The terminal spec already requires it: doc-9 R14 (M1) lists "OSC 52 clipboard", the escape sequence a program prints to ask its terminal to copy, among the features steg supports. No intent has taken it up: `intent/a-terminal-to-use-every-day/spec.md` built part of R14 and left "the kitty keyboard protocol or OSC 52" "open for a later cut".

Read in the code on `main`, 2026-12-24:

- The terminal engine reports a program's request to copy, and the kernel drops it (`Event::ClipboardWrite` in `crates/kernel/src/terminal.rs`). Nothing reaches the app, and nothing tells the person.
- A program that asks what is on the clipboard gets no answer. A kernel test, `a_question_about_what_steg_does_not_do_is_not_answered`, holds that.
- A person can already select text and copy it with Cmd-C, and paste with Cmd-V. That is doc-9 R17, and is not what is missing.

## Proposed outcome

- When a program in a pane shown in steg's window asks to copy text with OSC 52, that text is on the Mac clipboard and can be pasted into another Mac app.
- The text pasted is the text the program sent, including line breaks and characters outside ASCII.

Not in this intent: zooming one pane to fill the tab, which comes after it, and the rest of what R14 lists.

## Affected users and systems

- A person using steg as their terminal on one Mac, and the programs they run in it.
- The kernel, the server and the sdk, which today carry nothing about a program's copy.
- The app, which is what reaches the Mac clipboard.

## Constraints

- It is built after the current conformance fixes, not alongside them.
- Selecting with the mouse, Cmd-C and Cmd-V keep working as they do now.
- The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none.
- The kernel never calls the outside world itself (`.claude/rules/kernel.md`), so it does not touch the clipboard.
- Workers do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard on Bruk's machine. The headless capture tool is allowed: its clipboard is a value in memory.

## Open questions

The recommendations are the drafter's, not Bruk's.

### Q1: May a program also read the clipboard?

OSC 52 can ask for what is on the clipboard as well as set it. R14 says "OSC 52 clipboard" and does not say which. Recommendation: no, copying only. Any program in a pane, including one on another machine over ssh, could otherwise take a password someone had just copied. Steg gives no answer today, so nothing is lost.

### Q2: May a program copy from a pane the person is not in?

It could be another pane of the tab, another tab, or a session no window shows. Recommendation: yes for any pane of the session a window shows, focused or not, so that a long job can copy its result while the person works elsewhere. The cost is that a background program can replace what the person last copied.

### Q3: What happens to a copy made when no steg window is there to receive it?

Sessions outlive the app. Recommendation: it is dropped, and is not put on the clipboard when a window next opens, because by then it would replace something newer.

### Q4: Is the person asked or told when a program copies?

The Design artifact (decision-10) says nothing about a program copying; all twelve of its pages were searched on 2026-12-24. Recommendation: neither, to begin with. Showing something needs a design first.

### Q5: Can a person turn it off?

Recommendation: not in this intent. If it is wanted later, decision-9 already says a setting is an action in the palette.

### Q6: Which programs will Bruk judge it with?

Recommendation: the ones in R14's acceptance set that copy this way, checked by Bruk in the real window.
