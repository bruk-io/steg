---
kind: task
step: 1
delivers: [R1]
size: 2
---
# Task: The server has the bar-position setting

## What to build

On 2026-12-29 Bruk decided to go ahead with the side bar, in its place in the build order (spec C3, `intent/put-the-bar-on-the-side/spec.md`).

Read first: `intent/put-the-bar-on-the-side/spec.md` (the requirements this delivers) and step 1 of `intent/put-the-bar-on-the-side/plan.md`.

Add the server setting `bar-position` (R1). The window does not move yet.

- `crates/sdk/src/setting.rs`, `settings()`: append `bar-position` to the end of the list, `ValueKind::Choice` of `top` and `side`, default `top`. The default departs from the design's `side` (spec C2); keep `top`. Update the doc comments there.
- The kernel store (`crates/kernel/src/setting.rs`), the dispatch (`crates/server/src/dispatch/setting.rs`) and the CLI's `setting` commands work from the registry, so add no method, verb or wire shape.
- In `crates/server/tests/dispatch/setting.rs`, raise whatever count of settings the `setting.list` test has on `main` by one (it is 2 as this is written, and pull request #540 makes it 3), assert the new record last, and cover the four methods for the new one.
- Add kernel tests in `crates/kernel/src/setting.rs` for set, unset and a refused value.
- `crates/steg/tests/cli_settings.rs`: run `setting list`, `show`, `set`, `unset` against a real server. The file does not exist today; if another plan has made it by now, add to it.

Try it: `steg setting set bar-position --value side`.

## Done when

- `steg setting list` and `show` give `bar-position` as `top` on a fresh server.
- `set` with `side` or `top` changes it, `unset` returns it to `top`, and any other value is refused and changes nothing.
- Kernel tests, dispatch tests and `cli_settings.rs` cover this, and `just check` passes.
