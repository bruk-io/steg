---
kind: task
step: 1
delivers: [R2, R7]
size: 2
---
# Task: The kernel keeps what a program asked to copy

## What to build

Step 1 of `intent/a-program-copies-to-clipboard/plan.md`; the design is in "The kernel" of its `spec.md`. This work starts once the current conformance fixes are merged (the intent's constraint).

All of it is in `crates/kernel/src/terminal.rs`. Today `Terminal::drain_events` ignores `Event::ClipboardWrite`.

- `Terminal` gains one waiting copy and a public `take_copy`, beside `take_replies` and `take_command_marks`. It is one value, not a list: a later copy replaces an earlier one.
- `drain_events` handles `Event::ClipboardWrite`: it takes the `text/plain` contents when they are valid UTF-8 and not empty, whatever the destination, and replaces whatever was waiting. Anything else leaves the waiting value alone.
- `start_again` clears the waiting copy.
- `Terminal` derives `Debug`, so hold the text in a small type whose `Debug` prints only its length. Do not log the text.
- `is_reply_to_pass_on` does not change.

Tests go in the same file: OSC 52 naming `c`, `s`, `p` and none; line breaks, tabs, non-ASCII and leading and trailing blanks kept; an empty request, bad base64 and bad UTF-8 give nothing; two copies give the later one; `start_again` gives nothing. `a_question_about_what_steg_does_not_do_is_not_answered` gains an OSC 5522 question and asserts that a question leaves nothing to take.

A request naming several destinations (such as `pc`) is dropped by the engine (spec C5). Do not patch the vendored engine.

## Done when

- `take_copy` gives the exact text of an OSC 52 copy naming `c`, `s`, `p` or none, and gives it once.
- An empty request, bad base64 and bad UTF-8 give nothing and leave an earlier waiting copy in place.
- Of two copies the later is given, and after `start_again` there is nothing to take.
- An OSC 52 `?` and an OSC 5522 question are sent no reply and leave nothing to take.
- The `Debug` of the holder contains none of the text, and a test shows it.
- `just check` passes.
