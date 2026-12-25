---
kind: task
step: 3
delivers: [R9]
size: 3
---
# Task: The design's focus ring, drawn whole

## What to build

Step 3 of the plan (spec R9), groundwork for task 04, which moves keyboard focus. The design (decision-10's artifact, `project/Details.dc.html`, "Focus ring") says: "A 2px ring in the session colour, 2px clear of the control, shown only when focus arrives from the keyboard. It is the one line the design draws in normal use. Its 12px corner follows the control's 8px corner at that distance." The values are `foundations::FOCUS_RING` in `steg-ui` and `theme.focus_ring_colour()`; invent none.

- `crates/ui/src/atoms/focus_ring.rs` (new), listed in `atoms/mod.rs`: the ring drawn over bounds it is given. It takes no room.
- `crates/app/src/window.rs`: draw it at the root, after the panes and the bar, from the focused control's unclipped bounds (a canvas mark, as `tooltip::Places` does), so the tabs' clip (`tabs.rs`) cannot cut it. Nothing sets a focused control until task 04; if the mark cannot be added without dead code, leave the root drawing to task 04 and say so on the pull request.
- `crates/ui/src/molecules/tab.rs`: remove `focus_visible` and the `focus_ring` wrapper and prop.
- `crates/ui/src/molecules/session_chip.rs`: leave its `focus_visible` border exactly as it is. A chip is 34px in a 40px bar, so it has 3px above it and the ring needs 4px; this is an open question in the plan's Risks and no other value is to be chosen.
- `crates/ui/gallery/main.rs`: show the atom in place of the tab's old ring story.

GPUI's `focus_visible` is not enough for R9: at the pinned commit it ends when the pointer moves, so the app says which control shows the ring.

## Done when

- The gallery shows the ring at the design's width, offset, corner and colour, and the pull request has a picture of it.
- `tab.rs` has neither `focus_visible` nor a `focus_ring` wrapper.
- `session_chip.rs` is unchanged.
- The app looks as before in its existing stills.
- `just check` passes.
