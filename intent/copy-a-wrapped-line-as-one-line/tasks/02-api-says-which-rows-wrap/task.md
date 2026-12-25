---
kind: task
step: 2
delivers: [R9]
depends: [01-capture-unwrap]
size: 3
---
# Task: The API says which rows wrap

## What to build

Plan step 2. Uses `crates/kernel/src/wrap.rs` from task 01.

Do not start if task 01's pull request records a stale-mark case (text joined that is not one line on the screen, spec C1) without the owner's answer.

**The wrap rule** (the plan's, and every step follows it). Row `r` wraps when the engine marks it wrapped (`is_wrapped`) and marks row `r + 1` as its continuation (`is_wrap_continuation`, both in `third_party/ghostty-vt-patched/src/screen.rs`). Asking for both marks keeps the break in doubtful cases (spec C1, R6). The line of a wrapping row runs to the pane's width, or one column short of it when its last cell is `SpacerHead`, the gap before a wide character. Every cell up to there with nothing written in it is one space.

- `crates/sdk/src/screen.rs`: a field `wraps` on `Screen` and `ScreenUpdate::Delta` of `(row position, columns)`, and on `Page` of `(RowId, columns)`, each `#[serde(default, skip_serializing_if = "Vec::is_empty")]`. A `Delta` lists every wrapping row of the screen, not only the rows it carries. Document that an older server sends none. `Row` does not change. Follow `.claude/rules/sdk.md`.
- `crates/kernel/src/terminal.rs`: fill the field in `screen`, `changes_since` and `page` through `wrap.rs`. In `changes_since`, keep the last reported list beside `last_reported` (the list is not `Copy`), and report a `Delta` when only the list changed.
- `crates/server/src/fit.rs`: one pure function decides which entries may go with a payload. An entry for row `i` is left out while row `i` or `i + 1` is blank because it is still to be sent in a later part, or because it was too large for any frame. Use it in `payloads` (the `Full` part and each `Delta`, including for a client that already knows the size) and in `screen_within` (the attach snapshot). The last part carries every entry except those touching a row too large to send. Measure the room for rows in `deltas` with the whole list in the empty update.
- `crates/server/src/runtime/input.rs`: `trim_page_to_budget` drops the entries of the rows it drops, and keeps the entry of the last row it keeps.
- `docs/spec/doc-14 - Spec-wire-protocol.md`: the three fields, with the part rule under "A screen too large for one frame".
- Fix the struct literals the new field breaks: `crates/sdk/src/description/methods/tests.rs`, the server tests the plan lists under "Files that change", and the app files there (empty lists; the app does not read the field until task 03).
- Add the time of `changes_since` on a large screen, with and without the list, to `crates/server/tests/kernel_capture_time.rs`; the typing path pays one read for each screen row.

To try: `steg pane page` on a row of a wrapped line prints its `wraps` entry.

## Done when

- `terminal.rs` tests show the list in `screen`, in a `Delta` when only the list changed, and in `page`.
- Round-trip tests in `screen.rs` show that an update with no `wraps` key decodes as empty and that an empty list is not sent.
- `fit.rs` tests show that a row sent blank takes its own entry and the one above, and that no part joins onto a row not yet sent.
- `pane_page.rs` and the trimming test in `input.rs` show what a client receives from a page, a trimmed one included.
- Each new test was shown failing with its mechanism removed.
- The `changes_since` timings with and without the list are posted on the pull request.
- doc-14 describes the three fields and the part rule.
- `just check` passes.
