---
kind: task
step: 22
delivers: [R28]
size: 2
---
# Task: The capture tool draws a scenario in dark

## What to build

Plan Step 22, all of it. The capture tool can only draw light, because GPUI's test platform always answers light. The next task has to show dark.

- A scenario may say `appearance = "dark"` or `"light"` (`crates/app/examples/capture_scenario/scenario.rs`). Without it, light, as now.
- `AppWindow::new` (`crates/app/src/window.rs`) takes one more parameter, a function that reads the appearance from the window, beside `reduce_motion`. Both places that read it, at construction and in the change observer, go through it.
- The shipped app passes the system's own reading and keeps following it. The tool passes the scenario's.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`.

## Done when

- Parser tests cover dark, light, absent and an unknown word, which is refused.
- The pull request shows `caption-shown` in light and in dark. The dark one comes from a local edit that is not committed.
- `caption-shown` as committed gives the same still as before the change.
- `just check` passes at the final commit.
