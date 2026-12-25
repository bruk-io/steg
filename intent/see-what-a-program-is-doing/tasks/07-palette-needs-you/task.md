---
kind: task
step: 6
delivers: [R4, R15]
depends: [06-window-shows-waiting-and-progress]
size: 2
---
# Task: The palette lists waiting panes first under "Needs you"

## What to build

Plan step 6, the palette half (R15). Split from task 06 because it is independent once the app holds `shown`.

`crates/app/src/palette.rs`: "Needs you" lists the waiting panes of every session, then the failed ones, without the pane the window is in. The design's rule is in the decision-10 artifact, `project/Tokens.dc.html`, "11 Rules: palette": "Go to, with nothing typed, lists the panes that need a person first". A reported failure has no `status`, so read `shown`.

Read the spec's requirements named here and the plan's step in `intent/see-what-a-program-is-doing/` first. Run with `just test`, then `just check`.

## Done when

- A pane in another session that reports `blocked` is listed first under "Needs you" when the palette opens.
- Tests in `palette.rs` show waiting before failed, across sessions, a reported failure listed, and the current pane not listed (R15).
- The pull request shows an image of the palette.
