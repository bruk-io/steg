---
kind: task
step: 8
delivers: [R20]
depends: [05-side-bar-parity-and-end-session]
size: 3
---
# Task: Tabs and the open session are renamed in the side bar

## What to build

**Do not build this until Bruk says so** (spec C3, `intent/put-the-bar-on-the-side/spec.md`). Merging this task accepts its wording; it is not permission to build.

Read first: `intent/put-the-bar-on-the-side/spec.md` (the requirements this delivers) and step 8 of `intent/put-the-bar-on-the-side/plan.md`.

The design is the Design artifact of decision-10, read with the Artifact tool. The spec and plan cite version `1798168242-fe7a`: `project/App.dc.html` (`nav`, "Sessions and tabs"), the "Session row" card of `project/Molecules.dc.html`, "Bar, on the side" of `project/Organisms.dc.html`. Invent no visual value; where the design is silent, say so on the pull request.

Rename tabs and the open session in the side bar (R20).

Before you start: the name field of `rename-tabs-and-sessions-in-the-window` (R3 to R10; its session half also waits for what that spec's C5 names) has to be on `main`. If it is not, stop and say so. This task builds no field of its own.

- Put that field in the tab's side form (`crates/ui/src/molecules/tab.rs`) and in the open session row (`crates/ui/src/molecules/session_row.rs`), from `crates/app/src/side_bar.rs`.
- "Tab: Rename" and "Session: Rename" from the palette open it there when the bar is at the side.
- A double click on a tab's name or the open session's name renames; the name is otherwise part of its row (R15), and empty side bar still moves or zooms the window.

If the rename plan was built after tasks 01 to 07 and its own task already did this against `side_bar.rs`, check R20 against it and add only what is missing.

## Done when

- Window tests of the four ways in (double click on a tab's name and on the open session's name, "Tab: Rename", "Session: Rename"), each with Return and Escape.
- Stills of the field in a side tab and in the open session row, and `just check` passes.
