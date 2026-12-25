---
kind: spec
---
# Spec: A program in a pane can copy to the Mac clipboard

**Not yet confirmed.** The answers to Q1 to Q5 are the recommendations the intent made. The owner has been shown them and has not objected, but has not explicitly confirmed them. R2 to R6 rest on them. Merging this spec accepts them; C1 lists them in one place.

In this spec "the window" is a running app that is showing a session. One that is minimised, or behind another app, still counts. "The clipboard" is the Mac's general clipboard, the one Cmd-C and Cmd-V use.

## Requirements

### R1: Text a program copies with OSC 52 is on the Mac clipboard, exactly as it was sent

This is the part of doc-9 R14 that says "OSC 52 clipboard". Line breaks, tabs and characters outside ASCII are kept, and nothing is trimmed or added. It holds whichever of the clipboard, the selection or the primary selection the program names (`c`, `s`, `p`, or none), because a Mac has one clipboard for all of them.

### R2: No escape sequence lets a program read the clipboard

A program that asks, by OSC 52 with `?` or by the kitty clipboard protocol (OSC 5522), is sent nothing: not the contents, not an empty answer, not a refusal. Nothing in steg's API carries what is on the clipboard to the server. This is what steg does today, and it stays so.

### R3: A program can copy from any pane of the session the window shows

It need not be the current pane, or in the current tab. A program in a session the window does not show changes nothing on the clipboard.

### R4: A copy made when no window shows the session is dropped

It is not kept, and it does not reach the clipboard when a window next opens or next shows that session.

### R5: The window asks nothing and shows nothing when a program copies

No prompt, notification or mark is drawn.

### R6: There is no setting to turn a program's copying off

`steg setting list` and the palette gain nothing.

### R7: A request with no text to copy leaves the clipboard as it was

That is an empty request, which some terminals take as "clear the clipboard", and one whose contents are not valid base64 or not valid UTF-8. Cmd-C with nothing selected already leaves the clipboard alone in the same way.

### R8: A copy of up to 1 MiB of text arrives whole, and one too large to carry changes nothing

A copy is never cut short. The limits are those already there: the engine keeps at most 8 MiB of an OSC 52 sequence, and a frame holds 8 MiB (decision-2, section 3).

### R9: Selecting with the mouse, Cmd-C and Cmd-V behave as they do now

After a program copies, Cmd-V pastes that text into a pane as it would any other text on the clipboard. A program's copy does not change what is selected.

### R10: A program that copies without stopping cannot disconnect the window or hold up typing

When copies arrive faster than the window takes them, those in between may be skipped. The last one is what ends up on the clipboard.

### R11: Copied text is sent only to a client viewing the session, and is stored nowhere

`steg event watch` does not print it, since that command views no session. The text is in no record, reply, log or error message, and steg keeps none of it once it has been sent or dropped.

## Design

Read in the code on `main` at 8ac3e7dc.

### What is there

- The engine already decodes OSC 52 and reports `Event::ClipboardWrite`, with a destination and one or more contents, each with a type (`third_party/ghostty-vt-patched/src/terminal.rs`). The kernel's `drain_events` ignores it (`crates/kernel/src/terminal.rs`).
- The engine asks its host for the clipboard through a separate callback. The Rust bindings never set it, so an OSC 52 question gets no answer. An OSC 5522 question makes the engine write a refusal, which `is_reply_to_pass_on` does not pass on.
- The app subscribes to every event of every session (`crates/app/src/startup.rs`) but attaches only to the panes of the tab it shows.
- The server can already say which clients view a session: `Tree::clients_viewing` (`crates/kernel/src/tree.rs`).
- A subscriber whose control queue reaches 256 frames is disconnected (`crates/server/src/outbound.rs`, `broadcast` in `crates/server/src/runtime/events.rs`).
- `Connection::emit_event` panics on an event larger than a frame (`crates/sdk/src/wire/connection.rs`).

### The kernel

`Terminal` keeps the last text a program asked to copy until it is taken, through a new method beside `take_replies` and `take_command_marks`. One value, not a list: a later copy replaces an earlier one, as on a clipboard.

It takes the `text/plain` contents if they are valid UTF-8, whatever the destination, and ignores everything else (R1, R7). `start_again` clears it, so a new program never sends what the last one copied. `is_reply_to_pass_on` does not change (R2).

The engine reports a plain-text copy made with OSC 1337 or OSC 5522 as the same event, so those reach the clipboard under the same rules. An OSC 5522 program still gets no acknowledgement, as today.

### The sdk

One new event in the API description (`crates/sdk/src/description/methods/event.rs`) and in `TreeEvent` (`crates/sdk/src/tree_event.rs`): `pane.copied`, carrying `pane` and `text`. It goes one way, server to client. There is no method to ask for the text, and none that sends a clipboard to the server (R2).

Its description says that only a client viewing the pane's session is sent it, so that a person who tries `steg event watch --for pane.copied` can learn why it prints nothing.

The protocol version stays as it is. A client that does not know the event skips it, as the app already does with any unknown event (`crates/app/src/client.rs`). An older server never sends it, so with one a program's copy does nothing, as now.

### The server

- The pane's worker takes the text after each write to the terminal, where it already takes command marks (`crates/server/src/pane.rs`), and sends it on as a new `PaneEvent`.
- `apply_event_locked` (`crates/server/src/runtime/events.rs`) sends it to each client that both views the pane's session and has a subscription whose filter allows it. With no such client the text is dropped there (R3, R4, R11).
- The rule is about viewing, not about being the app. doc-8 R36 says the app has no private channel, and any client that views a session and subscribes is sent its copies. Such a client can already read that session's screens.
- An event that does not fit in one frame is dropped before it is encoded for sending, so `emit_event` cannot panic (R8). The size is judged as encoded, because JSON writes a control character as six bytes. 1 MiB fits even then.
- Copies do not go through the ordinary control queue. `Outbound` holds at most one waiting copy for each client, and a newer one replaces it. It is written after waiting control frames and before screen updates. It never counts towards the 256 that disconnect a client (R10).

### The app

When `pane.copied` arrives, `crates/app/src/window.rs` writes its text with `cx.write_to_clipboard`, the call Cmd-C uses. It does not check the pane against those it has drawn, because one in another tab may not be (R3). Nothing is repainted (R5). The matches over `TreeEvent` in `window.rs` and `caption.rs` gain the new event and do nothing with it.

Nothing is drawn, so there is nothing to follow in the Design artifact (decision-10). The intent records that its pages say nothing about a program copying; they were not searched again for this spec.

### How it is proved

- Kernel tests feed the bytes and read the text taken: R1, R7, and R2 by the existing `a_question_about_what_steg_does_not_do_is_not_answered`, with an OSC 5522 question added.
- Server tests over a real socket, with clients that view and do not view the session: R3, R4, R8, R10 and R11.
- App tests, and one short capture scenario in which a program copies and Cmd-V pastes it back into the pane, the method `select-text` already uses: R1, R5 and R9.
- R6 is read from the setting list.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| It is built after the current conformance fixes, not alongside them. | The order of work, not a requirement. No task of this intent starts until the conformance fixes are merged. This spec changes documents only. |
| Selecting with the mouse, Cmd-C and Cmd-V keep working as they do now. | R9. Nothing here changes how a selection is made or how a paste is sent. |
| The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none. | This spec cites doc-9 R14 and R17, doc-8 R36 and R38, doc-14, doc-15 R86, R87 and R90, and decisions 2, 3, 5 and 9, and rewrites none of them. No decision record needs changing. Two sentences in doc-14 would no longer be exact: C3. |
| The kernel never calls the outside world itself (`.claude/rules/kernel.md`), so it does not touch the clipboard. | Design, "The kernel": the kernel hands the text to the server as a value. The app alone writes to the clipboard. |
| Workers do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard on Bruk's machine. The headless capture tool is allowed: its clipboard is a value in memory. | Every requirement is proved by the crates' own tests and the headless capture tool, whose clipboard is a value in memory. The check in the real window with real programs is Bruk's (Q6). |

## Open questions from intent

### Q1: May a program also read the clipboard?
- answer: answered

No, copying only (R2). From the intent's recommendation, not explicitly confirmed (C1). The code already gives no answer.

### Q2: May a program copy from a pane the person is not in?
- answer: answered

Yes, from any pane of the session the window shows, focused or not (R3). From the intent's recommendation, not explicitly confirmed (C1).

### Q3: What happens to a copy made when no steg window is there to receive it?
- answer: answered

It is dropped (R4). From the intent's recommendation, not explicitly confirmed (C1).

### Q4: Is the person asked or told when a program copies?
- answer: answered

Neither (R5). From the intent's recommendation, not explicitly confirmed (C1). C2 has what that costs.

### Q5: Can a person turn it off?
- answer: answered

Not in this intent (R6). From the intent's recommendation, not explicitly confirmed (C1). If it is wanted later it is an action in the palette (decision-9).

### Q6: Which programs will Bruk judge it with?
- answer: carried

The intent recommends those in R14's acceptance set (vim, htop, tmux and Claude Code) that copy this way. Nothing in this repository says which do, so the choice is carried to C4.

## Areas of concern

### C1: The recommendations this spec is built on have not been explicitly confirmed
- owner: Bruk

They are: programs copy and never read (R2); a pane that is not focused, in the session shown, may copy (R3); with no window the copy is dropped (R4); no prompt or notification (R5); no off switch (R6). Changing R3 or R4 changes who the server sends the text to. Changing R5 needs a design first. Changing R6 adds a setting. Merging this spec is taken as confirming all five.

### C2: Anything printed in a pane can replace the clipboard without the person knowing
- owner: Bruk

The terminal cannot tell a program's own request from the same bytes inside a file shown with `cat`, or in the output of another machine over ssh. So a hostile file can put a command on the clipboard for the person to paste into a shell later, and R5 and R6 mean nothing says so and it cannot be stopped. Copying silently is what the intent recommends, and this spec keeps to it. If that is not acceptable, the smallest change is an off switch, which would replace R6.

### C3: Two sentences in doc-14 would no longer be exact
- owner: Bruk

doc-14 calls asking a client to show a session "the one message addressed to a single client", and says in its open questions that "every other event goes to every subscriber". `pane.copied` goes only to subscribers viewing the session. The intent says accepted spec documents stay as they are, so this spec does not edit them. Proposed: a separate documents-only pull request once this is built, adding the event to doc-14 and to the list in doc-8 R38. Sending copies to every subscriber would keep the sentences true, but would print copied passwords in any `steg event watch --all`, which R11 forbids.

### C4: Some programs will not copy until they are set up to, and steg cannot change that
- owner: Bruk

- tmux: its manual says that with `set-clipboard external` it copies its own selections but ignores requests from programs inside it. For those it must be `on`.
- A program may look for `52` in the terminal's answer to "what are you" (DA1) before using OSC 52. Steg's answer is `62;22`, without it. Proposed: leave it, because `52` stands for clipboard access in general and steg refuses half of that. The cost is that such a program needs to be told to use OSC 52.
- vim and Claude Code were not checked for this spec.

Proposed for Bruk's check: a one-line `printf` of the sequence, tmux's copy mode, and Claude Code.

### C5: The engine drops a request that names more than one destination
- owner: Bruk

R1 covers a request naming one destination or none. OSC 52 also allows several at once, such as `pc`, and the engine's parser discards those whole (`third_party/ghostty/src/terminal/osc/parsers/clipboard_operation.zig`), so the text never reaches steg. The intent's outcome makes no such exception, so for these requests it is not met. Proposed: accept that until a program Bruk uses is found to send one. Meeting it means patching the vendored engine.
