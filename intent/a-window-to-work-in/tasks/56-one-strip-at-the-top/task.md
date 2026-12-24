---
kind: task
step: 37
delivers: [R45, R46, R47, R48]
size: 5
---
# Task: One strip at the top of the window

## What to build

One thing a person can see: the title bar is gone, and the traffic lights and the tabs share one strip that moves the window.

Plan Step 37, all of it: read it first, with R45 to R48 and C-title-bar in the spec, and the top bar in the design artifact (`project/App.dc.html`, `aria-label="Sessions and tabs"`). Two points of the step are settled here:

- **Every press is recorded in the window's capture phase**, before anything can stop it: a tab's close button stops propagation (`crates/ui/src/molecules/tab.rs`), so the bar's own listener never hears it. The record starts as "not empty bar", which also clears a pending drag. Only the bar's own listener, later in the same press, turns it into "empty bar", and only if no control marked that press.
- **Each press is judged afresh**, from that record and never from `Pointer`'s held spot (`crates/app/src/pointer.rs`), where the plan has the bar ask. A tab closed by key while it is pressed may never hear its mouse up, and would stay held and stop empty bar from moving the window.

It is a 5 because what macOS does with the window cannot be tested here, and a wrong press either moves the window from a tab or leaves it stuck. It is not split: without a title bar, a strip that does not move the window is not safe to merge.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.
- Copy nothing from Zed's `platform_title_bar` or `title_bar` crates: they are GPL.

## Done when

- Every test in the step's proof passes, the sums with five other sessions among them, which fail without the change to `arrange`.
- A test that a press on a tab's close button, then a drag, asks for no move; and that two quick clicks there, the second on empty bar, ask for no zoom.
- A test that a tab is pressed, closed by key before the mouse comes up, and the next drag on empty bar asks for a move. It fails when the bar asks `Pointer` what is held.
- The step's stills are on the pull request, which says they show only the room for the lights.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are given C-title-bar's list to check by hand.
