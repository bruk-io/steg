---
kind: task
step: 1
delivers: [R5, R16]
size: 3
---
# Task: The viewer's escaper and file checks

## What to build

Plan step 1. Groundwork: nothing calls it yet. Create `crates/server/src/viewer.rs`, declare it in `crates/server/src/lib.rs`, and give it two pure parts with unit tests. The requirements (R5, R16) are in `intent/show-a-file-beside-your-work/spec.md`.

**The escaper**, one streaming function used later for both files and piped content. Every C0 control except newline and tab, DEL, U+0080 to U+009F, and any byte that is not UTF-8 are written as visible text (`^[`, `<9B>`). The CR of a CRLF pair is dropped. A character (or CRLF pair) split across chunks is carried over to the next chunk.

**The file check (R5).** The path must be absolute. Open it once with `O_NONBLOCK`, require a regular file from the open handle (so a named pipe or device cannot hang the server), read 64 KiB and require no zero byte and UTF-8, a character cut at the end allowed. Return the open handle, positioned so the whole file can be fed from its start: that handle is what a later task feeds to the viewer. A refusal is `ErrorCode::ProgramFailed` (status 1) with a message that says which reason. Widen that code's summary in `crates/sdk/src/description/methods/errors.rs` to cover it.

## Done when

- Unit tests show each C0 control but newline and tab, DEL, a U+0080 to U+009F character and a non-UTF-8 byte come out as visible text, and no raw control but newline and tab comes out.
- Unit tests cover a multi-byte character and a CRLF pair split across two chunks.
- Unit tests show a missing, unreadable, folder, device, named-pipe, relative, zero-byte and non-UTF-8 path each refused with its own message, without hanging.
- A unit test shows a file whose 64 KiB boundary cuts a character is accepted, and an empty file is accepted.
- The summary of `program_failed` in `errors.rs` covers a file that cannot be shown.
- `just check` passes.
