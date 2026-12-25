---
kind: task
step: 11
delivers: [R14]
depends: [06-window-shows-waiting-and-progress, 13-failure-flakes]
size: 3
---
# Task: The bar rolls out of the ring and back, or a measurement shows why not

## What to build

Plan step 11, the roll-out (R14). Split from tasks 13 and 14 as independent work. It needs task 13's draw-time measurement.

Look first at the design artifact (decision-10, version `1798168242-fe7a`): `project/Organisms.dc.html`, "06 Status in and out of view" (read it before anything), and `project/Status.dc.html`, "Rolling out". The bar rolls out from a ring when a pane comes into view, or a status begins in a pane in view (250ms), and rolls back when its status clears. With Reduce Motion it is there or not. decision-10 says the roll-out time is not confirmed by the owner.

- `crates/ui/src/molecules/pane_caption.rs` and `crates/app/src/status_motion.rs`.
- Measure with the draw-time output of `sampler.rs`, on and off, in a release build, with several panes moving, against doc-9 R19's 12ms. Leave it out only if the figures show it breaks that.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- Opening a tab whose pane has a status rolls the bar out of a ring, and clearing the status rolls it back.
- The pull request records the 95th percentile draw times with the roll-out on and off, and has a recording of it, or the figures show why it is left out.
- With Reduce Motion on the bar does not roll.
