---
kind: task
step: 4
delivers: [R8, R14]
depends: [03-window-shows-the-side-bar]
size: 3
---
# Task: The side bar's buttons, states and waiting drawing

## What to build

**Do not build this until Bruk says so** (spec C3, `intent/put-the-bar-on-the-side/spec.md`). Merging this task accepts its wording; it is not permission to build.

Read first: `intent/put-the-bar-on-the-side/spec.md` (the requirements this delivers) and step 4 of `intent/put-the-bar-on-the-side/plan.md`.

The design is the Design artifact of decision-10, read with the Artifact tool. The spec and plan cite version `1798168242-fe7a`: `project/App.dc.html` (`nav`, "Sessions and tabs"), the "Session row" card of `project/Molecules.dc.html`, "Bar, on the side" of `project/Organisms.dc.html`. Invent no visual value; where the design is silent, say so on the pull request.

**Have this before starting:** Bruk's answer to what a first connect draws ("For Bruk" under "Risks" in the plan). The plan draws the lights and no bar in either position, which is not what R14 says. Unless he has accepted that departure and this task has been amended to say so, build what is below, which keeps R14 for the default.

Wire the side bar's controls and draw its states, in `crates/app/src/side_bar.rs` (and `window.rs` where it draws it).

- Both + buttons (new session above the list, new tab on the open session's row only), the palette button, and a tab's close, which asks first when something runs in it, as in the top bar. The move button is task 06 and the row's x is task 05.
- A tab has one slot at its right end: the ring at rest, the close button under the pointer or with keyboard focus; the selected tab shows no ring. A session row, open or closed, shows no ring, count or other sign of status (R8). Draw hover, focus and selected states of tabs and rows. The keyboard-focus halves need `use-the-window-without-a-mouse` R2 and R10 (focus traversal) on `main`; if it is not, say so on the pull request and leave them to task 05.
- Connecting or disconnected: with `side` remembered, the side bar with the lights' strip and no rows; with `top`, the strip with the lights and no tabs. On the first connect of a run the position is not yet known: until `setting.show` answers, keep the top strip `window.rs` draws today (the lights, no tabs, and it still moves the window) (R14). Where this differs from the plan's step 4 and its R14 proof, this task follows R14; say so on the pull request.

## Done when

- Tests of the ring, hover, focus and selected states of a tab, and of a session row with a tab in each status (R8), with stills.
- Window tests of each wired button and of a tab's close.
- Window tests of the connecting state: `side` remembered, `top` remembered, and a first connect, where the top strip is there with the lights and no tabs and a drag on it moves the window; unit tests of the first control's place in each position; stills with a session and with none; the lights checked by hand (R14).
- `just check` passes.
