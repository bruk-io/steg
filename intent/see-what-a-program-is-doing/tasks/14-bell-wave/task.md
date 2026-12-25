---
kind: task
step: 11
delivers: [R14]
depends: [11-bell-drawn, 13-failure-flakes]
size: 2
---
# Task: The bell's wave runs out along the bar, or a measurement shows why not

## What to build

Plan step 11, the bell's wave (R14). Split from tasks 13 and 15 as independent work. It needs task 11's bell bar and task 13's draw-time measurement.

Look first at the design artifact (decision-10, version `1798168242-fe7a`): `project/Status.dc.html` (`wavePath` in its script) and `project/Tokens.dc.html`, "09 Rules: status": as the bell swings, the bar draws its sound running outward on both sides, at full height at once and ringing down to a straight line in about a second.

- `crates/ui/src/atoms/status.rs` draws the wave. None with Reduce Motion.
- Measure with the draw-time output of `sampler.rs`, on and off, in a release build, against doc-9 R19's 12ms. Leave it out only if the figures show it breaks that.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- A ring in the shown pane runs a wave out from the bell on both sides.
- The pull request records the 95th percentile draw times with the wave on and off, and has a recording of it, or the figures show why it is left out.
- With Reduce Motion on there is no wave.
