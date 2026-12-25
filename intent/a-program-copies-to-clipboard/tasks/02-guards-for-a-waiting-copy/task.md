---
kind: task
step: 2
delivers: [R3, R4, R8, R10, R11]
size: 3
---
# Task: A copy too large or too frequent cannot panic the server or disconnect a client

## What to build

This is the first piece of step 2 of `intent/a-program-copies-to-clipboard/plan.md`: the two guards that go in before anything sends a copy. The event, the pane worker and who is sent it are the task `03-server-sends-the-copy`. `delivers` in the frontmatter is the whole step's; this piece gives the guards behind R8 and R10. This work starts once the current conformance fixes are merged.

**`crates/sdk/src/wire/connection.rs`.** `Connection` gains `try_emit_event`, beside `emit_event`, which gives nothing for an event whose encoding is over `MAX_PAYLOAD`. The size is judged as encoded, because JSON writes a control character as six bytes. `emit_event` keeps its behaviour, the panic included.

**`crates/server/src/outbound.rs`.** `Queues` gains one waiting copy (an encoded frame), set by a new `Outbound::set_copy`, which replaces any waiting one.

- `pop_next` gives it after the control queue and before any data stream.
- One limit: after it has given a copy, one waiting data frame goes out before the next copy. A flag in `Queues` holds this and is cleared when a data frame is given; with no data waiting the copy goes at once. Without it a program that keeps copying large text to a client that is reading would starve screen updates, the echo of typing among them.
- It does not count towards `CONTROL_CAP` and never shuts a client down.

Nothing calls `set_copy` until task 03, so allow for the dead-code lint in the narrowest way (`#[cfg_attr(not(test), expect(dead_code))]`), which task 03 removes.

Tests are unit tests: in `outbound.rs`, order, replacement, a full control queue, and a slot refilled after every pop while data frames wait, which must all drain; for `try_emit_event`, an event that fits, one too large, and one of 1 MiB of control characters, which fits.

## Done when

- `try_emit_event` gives nothing for an event over `MAX_PAYLOAD` as encoded, and gives a frame for a copy-shaped body holding 1 MiB of control characters.
- A waiting copy is given after control frames and before data frames, and a newer one replaces it.
- With the slot refilled after every pop, every waiting data frame is still given.
- Many `set_copy` calls, with the control queue full too, leave the last copy waiting and do not shut the client down.
- `just check` passes.
