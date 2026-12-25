---
kind: intent
author: Bruk Habtu
---
# Intent: Shift-Return and other key combinations reach programs exactly

## Problem

An agent drafted this intent while looking for work that steg's specs require and no intent has taken up. Nobody has reported it from use. Its basis is that the terminal spec requires it: doc-9 R14 (M1) says "Full-screen programs render correctly: vim, htop, tmux, and Claude Code are the acceptance set" and lists "the kitty keyboard protocol" among the supported features. That protocol is how a program asks its terminal to send key combinations that are otherwise the same bytes.

A program in a pane cannot tell Shift-Return from Return, or Ctrl-I from Tab.

Read in the code on `main`, 2026-12-25:

- The app does not use the kitty keyboard protocol (`crates/app/src/keys.rs`). Shift-Return sends the same byte as Return, and Ctrl-I the same byte as Tab.
- A program that asks whether the protocol is there gets no answer, on purpose, because the app does not send its keys (`is_reply_to_pass_on` in `crates/kernel/src/terminal.rs`).
- `steg pane send --key` takes a named key with no modifier, so the CLI cannot send Shift-Return either (`crates/sdk/src/keys.rs`, doc-2).
- `intent/a-terminal-to-use-every-day/spec.md` built part of R14 and left the kitty keyboard protocol "open for a later cut".

## Proposed outcome

- In a program that asks for the protocol, a person can press Shift-Return and get what that program does for Shift-Return, such as a new line, not what it does for Return.
- In such a program, Ctrl-I and Tab do different things where the program binds them differently.
- A program that does not ask receives the same bytes for every key as it does today.
- After a program that turned the protocol on has crashed or been killed, typing at the shell prompt in the same pane works as before it ran.

## Affected users and systems

- A person using steg as their terminal, and the coding agents and full-screen programs they run in it. R14 names vim, htop, tmux and Claude Code.
- The app, which turns keystrokes into bytes; the kernel, which holds what each program has asked for and answers its questions; and the server and sdk, which carry that to the app and hold the key names `pane send` takes.

## Constraints

- This work changes no bytes sent to a program that has not asked for the protocol. `type-as-in-any-mac-terminal`, proposed separately, does change what Option with a character and Cmd with Left, Right and Backspace send, and its choice about Option should hold under the protocol too.
- A program is not told the protocol is supported until the keys it asked for are sent that way.
- No code is read from or adapted from a GPL terminal (doc-13 R59).
- The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none.

## Open questions

The recommendations are the drafter's, not Bruk's.

### Q1: How much of the protocol is wanted?

The protocol has levels: only telling keys apart, and beyond that reporting key release, key repeat and more about each key. R14 names the protocol and no level. Recommendation: only telling keys apart to begin with, and tell a program that asks for more that only this is on.

### Q2: Must the CLI be able to send these keys too?

doc-1 has it that what the app can do, the CLI can do, and `pane send --key` has no way to say Shift-Return. Recommendation: yes, in two parts. `send-a-prompt-or-interrupt-to-a-pane`, proposed separately, adds the way a modified key is written after `--key`, with Ctrl and a letter and Shift-Tab. This intent adds Shift-Return and the other combinations the protocol tells apart, written the same way, and encodes them as the program in the pane has asked, so that an agent driving another pane gets what a person at the keyboard gets. Whichever is built first changes doc-2 for the way a modified key is written.

### Q3: Which programs will it be judged with?

Which of R14's four programs ask for this protocol, and which ask for extended keys some other way, has not been checked. tmux in particular may ask by xterm's `modifyOtherKeys` instead. Recommendation: the spec checks each at its own source, and Claude Code is the one Shift-Return is judged with. If a program Bruk uses only asks the other way, he decides whether that is added here.
