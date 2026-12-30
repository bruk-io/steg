---
kind: task
step: 5
delivers: [R10, R11, R12, R15]
depends: [04-side-bar-buttons-and-states]
size: 5
---
# Task: Everything the top bar does, and ending a session from its row

## What to build

On 2026-12-29 Bruk decided to go ahead with the side bar, in its place in the build order (spec C3, `intent/put-the-bar-on-the-side/spec.md`).

Read first: `intent/put-the-bar-on-the-side/spec.md` (the requirements this delivers) and step 5 of `intent/put-the-bar-on-the-side/plan.md`.

The design is the Design artifact of decision-10, read with the Artifact tool. The spec and plan cite version `1798168242-fe7a`: `project/App.dc.html` (`nav`, "Sessions and tabs"), the "Session row" card of `project/Molecules.dc.html`, "Bar, on the side" of `project/Organisms.dc.html`. Invent no visual value; where the design is silent, say so on the pull request.

Everything the top bar does with sessions and tabs works from the side bar, and each session row can end its session.

This is a 5: it has four moving parts (the x, scrolling, window dragging, parity tests). It is not split because parity can only be shown once the other three are in, and the plan makes them one step.

Before you start: the keyboard traversal of `use-the-window-without-a-mouse` (R2, R10) has to be on `main`, for the "with keyboard focus" halves of R8 and R11. If it is not, stop and say so. That plan's names, roles and states (its task `09-names-roles-and-states`) come with it; if `described()` in `crates/app/src/controls.rs` is not on `main`, stop and say so too.

**The x (R11).** A row's slot shows it under the pointer or with keyboard focus. `tabs::Click::EndSession(SessionId)` reaches `ask_to_end_session` in `window.rs`, which takes the session as an argument; "Session: End" passes the open one. Today `ask_to_end_session` returns early when `may_act_on_tabs` is false, which is so when the open session has ended and none is open, while the other sessions still have rows. Keep that part of the guard for "Session: End" only, so the x on another row still asks. `closing.rs` and `send_close` already take any session id, and `Target::is_closed_by` already drops the question when the session ends by itself. The question keeps its rules: always asked, names the row's session and counts its tabs and programs, "Keep the session" selected, a held key ignored, only that session ended, and the open one stays showing if another is ended. Every session row, open or closed, has the x, ending always asks, and there is no setting that turns the question off (spec C1, decided by Bruk on 2026-12-29).

**Focus, names and states.** Finish the focus states of tabs and rows if task 04 left them: a tab whose button or close button has focus shows the close button in its slot (R8), and a row shows its x (R11). Every side bar control joins the keyboard order as drawn, top to bottom, each tab followed by its close button and each session row by its own buttons; Return or Space does what a click does. Each also gets a name, role and state: extend `described()` in `crates/app/src/controls.rs` and wire `role`, `aria_label`, `aria_selected` and `on_a11y_action` for the session row (the session's whole name; selected when open), its x ("End session") and + ("New tab"), the side tab and its close button (as the top bar's), the new-session button and the palette button. The move button is task 06's.

**Scrolling (R12).** `side_bar.rs` gets a vertical `Column` like `tabs::Row`, decided with no window: rows never shrink, the buttons and header stay, the current tab is brought whole into view by the shortest way, held back while the pointer is over the bar. A click made before the tabs of a newly opened session arrive must not land elsewhere.

**The window (R15).** The side strip is the whole side bar: `tabs::strip` takes its bounds, rows and buttons call `Strip::press_on_control`, and `strip.rs` keeps its state machine. In the side bar a name is part of its row, so dragging it does not move the window. The double click on a name is task 08. Empty side bar does what empty top bar does on `main` (`rename-tabs-and-sessions-in-the-window.R2`, or `a-window-to-work-in.R46` until that is built).

**Parity (R10).** Repeat the top bar's click and key window tests with the side bar, in `crates/app/src/window/attachment_tests/palette/side_bar.rs` (new). Add the side bar's controls to the keyboard traversal; that plan owns how focus moves.

## Done when

- Window tests press the x of the open session and of another, keep then end each, and check the calls sent and what is left; one has `session.closed` arrive first; one, with the open session ended and none open, presses the x of another row and gets the question (R11).
- Window tests that keyboard focus reaches every side bar control in order, both ways round; that a focused tab shows the close button in its slot; and that a focused session row shows its x, and Return on the x asks the question.
- Unit tests of `described()` for each side bar control and state.
- A person has walked the side bar with VoiceOver and pressed each control; what was said is on the pull request.
- `Column` unit tests at both ends with forty rows; window tests of a scroll and of a tab chosen by key while out of view (R12).
- Tests of a drag and a double click on empty side bar and on each kind of control, with the window's move recorded (R15).
- The top bar's click and key window tests pass repeated with the side bar (R10).
- `just check` passes.
