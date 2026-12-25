---
kind: task
step: 9
delivers: [R11, R13]
depends: [06-window-shows-waiting-and-progress, 10-bell-as-a-status]
size: 3
---
# Task: The bell is drawn on the tab's ring and the pane header

## What to build

Plan step 9, the drawing half (R13, which this completes; task 10 is the other half).

Look first at the design artifact (decision-10, version `1798168242-fe7a`): `project/Status.dc.html` (amber ring with a small bell that swings once; a full amber bar with the bell in its middle) and `project/Tokens.dc.html`, "09 Rules: status".

- `crates/ui/src/atoms/status.rs`: add the bell's ring (the atom's note that the design has none is wrong) and check the full amber bar with the bell in its middle. With Reduce Motion neither moves.
- `crates/app/src/tabs.rs` maps `bell`.
- `crates/app/scenarios/status-bell.toml` (new) captures it.

The wave running out from the bell is task 14.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- `sleep 2; printf '\a'` in a pane, then looking at another tab, shows the bell ring on the first tab.
- Unit tests in `status.rs` cover the bell ring, swing, shake and fade, and stillness with Reduce Motion (R13).
- The pull request shows the `status-bell` capture compared with `Status.dc.html`, and a person's recording of the swing.
