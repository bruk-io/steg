---
kind: task
step: 8
delivers: [R17]
depends: [08-a-new-server-restores-the-layout]
size: 3
---
# Task: The app opens the session it showed last

## What to build

Step 8 of `intent/restore-layout-after-restart/plan.md` (R17). No window drawing changes.

- `SessionRecord` (`crates/sdk/src/record.rs`) and the description's session fields gain `key`, the session's lasting key, optional and defaulted.
- `crates/app/src/last_session.rs` (new) reads and writes `~/Library/Application Support/steg/last-session.json`, holding the key, and picks from a record and a session list.
- `crates/app/src/window.rs` writes it, through a second file and a rename, when it first shows a session and each time it shows another. `AppWindow::new` is given the path or none; the capture tool (`crates/app/examples/capture_scenario`) and tests give none or a folder of their own.
- `crates/app/src/startup.rs`: `attach_over` takes the remembered session when listed and otherwise calls `find_or_make_session`. If the remembered one ends before `tab.list`, `steg-app` is opened. A record in another form and a server with no key give `steg-app`.
- Every place that builds a `SessionRecord` literal gains the new field.

This replaces steps 45 and 47 of the plan of `a-window-to-work-in`; if either was built, change it here. `open-more-than-one-window` R12 and `rename-tabs-and-sessions-in-the-window` R14 use this record and write no second one.

A person can try: show another session, quit and reopen, and again after a server restart.

## Done when

- Quitting and reopening the app opens the session last shown, with its current tab and pane (`startup.rs` against a real server).
- It does so after two server restarts.
- An unknown key, no record, a record in another form, an ended session and a server with no key give `steg-app`.
- `last_session.rs` has unit tests.
- No test or capture writes the person's own record.
- `just check` passes.
