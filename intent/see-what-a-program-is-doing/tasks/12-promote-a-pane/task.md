---
kind: task
step: 10
delivers: [R18]
depends: [05-tab-ring-and-event-limit]
size: 3
---
# Task: A pane's status can be given its tab's ring

## What to build

Plan step 10 (R18).

- `promoted` on `pane set` and `pane unset` (`crates/sdk/src/description/methods/pane.rs`, `crates/server/src/dispatch/pane.rs`); with no target the existing default is the caller's pane.
- `crates/kernel/src/pane.rs` holds the tick it was promoted at; `Tab::shown_status` in `tab.rs` gives the latest promoted pane that shows something, unless another pane is waiting or has failed, and then the ordinary order. Setting it clears the others in the tab; after a move the latest wins. Nothing is saved, so a restored pane is not promoted.
- A change of promotion that changes the ring sends `tab.status_changed` through the helper.
- `docs/spec/doc-2 - Spec-CLI.md` sections 5 and 8 gain the flag.

Against an older server, `--promoted` gets the server's ordinary error. It is not part of OSC 7501.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- In a split with the other pane finished, `steg pane set --promoted` gives the caller's status the tab's ring.
- Tests in `tab.rs` and `crates/server/tests/dispatch/pane.rs` cover promoted over running, not over waiting or failed, replaced by another, no status having no effect, `unset --promoted`, and no target from inside a pane (R18).
- doc-2 lists the flag.
