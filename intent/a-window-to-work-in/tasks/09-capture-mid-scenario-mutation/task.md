---
kind: task
step: 8
delivers: [R11]
size: 3
---
# Task: Capture tool: run a server-side mutation mid-scenario

## What to build

Plan step 8. Touches only `crates/app/examples/capture_scenario/scenario.rs`, `sampler.rs` and `main.rs` - no `crates/app/src` change, independent of every task above.

`scenario.rs`'s `RawStep` gains a new variant naming an API method and its parameters, the same shape `main.rs`'s own `call()` helper already takes for its one-time setup calls (for example `{ call = "pane.split", target = "...", direction = "right" }`). `sampler.rs`'s step loop gains the matching arm: issue that call over the scenario's own existing "wait" connection (the same one `pane_input` already reaches the server through), block on its own reply, and only then resume the wait/sample machinery - wired into the same `SeqAdvances`/`NoOutput` confirmation logic the `key` step already uses, so the next sampled frame is never ahead of the mutation's own effect reaching the window.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A new scenario fixture splits a pane mid-timeline using the new step, and asserts the next sampled frame shows two panes where the previous one showed one.
- That fixture is run twice and its captures diffed byte-identical, the same proof `record-the-app-without-a-window`'s own requirements were built against - posted on the pull request.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`; the example target compiles under `cargo test`/`cargo build`, per `crates/app/CLAUDE.md`'s own note that neither command executes it).
