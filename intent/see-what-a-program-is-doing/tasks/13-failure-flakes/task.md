---
kind: task
step: 11
delivers: [R14]
depends: [06-window-shows-waiting-and-progress]
size: 5
---
# Task: Flakes spill from a failed bar, or a measurement shows why not

## What to build

Plan step 11, the flakes (R14). The step is split in three along its independent effects (flakes here, wave in task 14, roll-out in task 15), since together they are past an 8. This one is a 5: a small particle motion that has to hold the frame budget, plus the draw-time measurement the other two reuse. The two are not split, as the flakes are the heaviest of the three and judge the measurement.

Look first at the design artifact (decision-10, version `1798168242-fe7a`): `project/Status.dc.html`, whose script (`snow`) is the source for the motion, and `project/Tokens.dc.html`, "09 Rules: status". decision-10 says the flakes' counts and timings are not confirmed by the owner.

- `crates/ui/src/atoms/flakes.rs` (new): as the script has them: for 10 seconds from where a failed bar stopped, tumbling, bouncing and piling on the header's bottom edge, each lying 2 to 6 seconds. None with Reduce Motion.
- `crates/app/examples/capture_scenario/sampler.rs` prints how long each frame's draw takes, without the read-back.
- `crates/app/scenarios/status-failure-flakes.toml` (new) captures them.
- Measure for R19: the 95th percentile with several panes moving, flakes on and off, in a release build, against doc-9 R19's 12ms. Leave the flakes out only if the figures show they break it, and then the figures are what R14 asks for.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- A command that fails in the shown pane drops flakes, and typing while they fall still echoes.
- The pull request records the 95th percentile draw times with flakes on and off in a release build.
- The pull request has a recording of the flakes, or the draw times show they break 12ms and they are left out.
- With Reduce Motion on there are no flakes.
