---
kind: intent
author: Bruk Habtu
---
# Intent: A person or agent can interrupt a program, or paste a prompt and submit it, with one command

## Problem

An agent drafted this intent. Nobody has asked for it: its basis is a gap against Rex, the tool steg follows in spirit, and not a fault met in daily use. It rests on doc-2, doc-9, the code on `main` (read 2026-12-25, not run) and Rex's published CLI reference.

doc-2 R35 (M1) says: "The CLI can send text and keys to a pane, capture a pane's screen and scrollback as text, and wait for an event such as a program exiting." `pane send` does this, but two common things are awkward:

- **Interrupting.** The key names are a fixed list (`crates/sdk/src/keys.rs`): enter, tab, backspace, escape, the arrows, home, end, pageup, pagedown, insert, delete and f1 to f12. There is no Ctrl-C, Ctrl-D or any other modified key. A caller has to put the raw control byte in the text or on standard input.
- **Several keys.** A call sends one key. doc-2 says so: "In M1 a call sends one key: `--key` given more than once waits on list-valued flags in the API description."
- **Text of several lines.** The server writes the text to the program as it was given, with no paste markers, even when the program has asked for bracketed paste. The app's own paste adds them. A shell may then run each line as it arrives.
- **Submitting.** Pressing Return after text takes a second call, since doc-2 refuses `--text` together with `--key`. Another sender's input can arrive between the two.

Rex's CLI reference has `rex send --submit` ("Paste TEXT, then press Enter") and `rex send-key ctrl+c`, which takes several keys in one call.

## Proposed outcome

- One `steg` command sends Ctrl-C to a pane by name, and the program running there is interrupted as if a person had pressed it.
- One command pastes text of several lines into a program that accepts bracketed paste, and then presses Return. The program receives the text as one paste, followed by the Return, with no other sender's input between them.
- Several keys can be sent in one call, and arrive in the order given.
- An unknown key name is refused, and the refusal lists the names that are accepted.
- The same can be done through the API, by a client that is not the CLI.

## Affected users and systems

- A person scripting steg, and the coding agents that drive programs in other panes (doc-1, section 2).
- The sdk (the API description and the key names), the server (which writes to the program and knows what it asked of its terminal) and the `steg` CLI.
- doc-2, which fixes the `pane send` flags and the key names.

## Constraints

- `pane send --text`, `--key` with today's names, and standard input keep working as they do now, so existing scripts do not change.
- Text sent without asking for a paste or a Return stays exactly as given, with nothing added.
- An unknown key name stays bad usage, exit status 2.
- Pasted text cannot end its own paste early and be read as typed keys, as the app's paste already ensures.
- A program that has not asked for bracketed paste is sent no paste markers.
- Anything the CLI can do here, the API can do (doc-1: "the server is the product").
- doc-2 is changed before anything that departs from it is built. Requirement numbers are not reused.

## Open questions

The recommendations are the drafter's, not the owner's.

### Q1: Is this wanted, and is it M1?

doc-2 already accepts one key a call for M1, and a control byte can be sent today as raw text. M1 is the drafter's proposal. Recommendation: take it in M1, because R35 is M1 and doc-1 names coding agents as users, with Ctrl-C and submit ahead of several keys a call.

### Q2: What does doc-2 become?

It fixes the key names, refuses `--text` together with `--key`, and says a call sends one key. Recommendation: change doc-2 first, to add the modified key names, a way to ask for paste and Return with the text, and `--key` more than once. Keep refusing `--text` with `--key`.

### Q3: Which modified keys are named?

Recommendation: Ctrl with a letter, which covers Ctrl-C, Ctrl-D and Ctrl-Z, and Shift-Tab. Shift-Return and the other combinations that need the kitty keyboard protocol belong to `press-shift-return-and-other-exact-keys`, proposed separately. The way a modified key is written is chosen once, so that intent can add names to it without changing these. Leave Alt until someone needs it.

### Q4: What happens to several lines when the program has not asked for bracketed paste?

Without it there is no way to mark the text as a paste, and each line may run. Recommendation: send it as the app's paste does today, without markers, and say so in the command's help, not refuse it.

### Q5: Are two known faults of `pane send` fixed here or before?

Pull request 371 records both: `pane send` answers ok when input was dropped because too much was unread, and Ctrl-C waits behind unread input, so a program in raw mode that never reads does not get it. The second would weaken the first outcome above. Recommendation: report dropped input as a failure as a separate fix before this, and leave the order of input alone.
