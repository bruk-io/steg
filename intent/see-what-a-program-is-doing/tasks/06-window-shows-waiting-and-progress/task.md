---
kind: task
step: 6
delivers: [R4, R15]
depends: [05-tab-ring-and-event-limit]
size: 3
---
# Task: The window shows waiting and progress on tabs and pane headers

## What to build

Plan step 6 (R4, and R15 which is task 07's). This is the rings-and-bars half of the step: the step is split because the palette list is independent work.

Look first at the design artifact (decision-10, version `1798168242-fe7a`): `project/Status.dc.html` and `project/Tokens.dc.html` ("09 Rules: status"). `Status.dc.html` draws "waiting, progress unknown" as a full amber ring with pause bars and as a full bar. The spec's C7 says the design does not draw it; the artifact does, and it matches what C7 proposes.

- `crates/app/src/tabs.rs`: `ring` takes `Shown` (falling back to `status`): waiting is `Status::Blocked`, known progress `Running { progress }`, no progress `RunningUnknown`, waiting with no progress `Blocked { progress: 100.0 }`.
- `crates/app/src/caption.rs` applies `shown` from the event and clears it on `pane.exited`; `window.rs` applies `tab.status_changed` to its tabs; `status_motion.rs` keys the 200ms fade on the state, not on progress; `startup.rs` and `closing.rs` follow the record.
- Check the ring and bar atoms in `crates/ui/src/atoms/status.rs` against `Status.dc.html` (amber with pause bars, the six sections, the one shake, Reduce Motion) and correct what differs.
- `crates/app/scenarios/status-reports.toml` (new) captures waiting, progress and failed, on a tab and on a pane header.

The bell is tasks 10 and 11; flakes and roll-out are tasks 13 to 15.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- A `working` report with progress and then a `blocked` one, in a pane of a tab behind the shown one, show on that tab's ring and on the pane's header once opened.
- Unit tests in `tabs.rs` and `caption.rs` cover known and unknown progress, running and waiting (R4).
- The pull request shows the `status-reports` capture, compared with `Status.dc.html`, and says what in the atoms was corrected or that nothing differed.
- With Reduce Motion on, nothing moves.
