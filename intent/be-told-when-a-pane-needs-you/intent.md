---
kind: intent
author: Bruk Habtu
---
# Intent: macOS tells a person that a pane needs them while they are in another app

## Problem

An agent drafted this intent while looking for work that no intent covers. Nobody has asked for it in their own words. It rests on a requirement already written, doc-11 R51 (M3): "A waiting or failed status can raise a macOS notification naming the session and pane, only while steg is in the background and not more than once per pane per state. Finished does not notify. Each is switchable on its own (the design artifact, doc-10)." Decision-7 point 6 says the same of when to notify.

With steg in the background, nothing tells a person that an agent is waiting for them or that a job has failed. They find out when they go back to the window.

Notifications that programs send themselves are dropped: the terminal engine reports them, and `crates/kernel/src/terminal.rs` ignores the event (`Event::DesktopNotification`). R51 does not ask for these, so whether they belong here is Q3.

## Proposed outcome

- While steg is in the background, a pane that starts waiting for a person raises one macOS notification that names its session and pane.
- While steg is in the background, a pane that fails raises one macOS notification that names its session and pane.
- A pane raises no more than one notification each time it starts waiting or fails, however long that lasts (Q8).
- No notification is raised while steg is in front.
- A pane that finishes without failing raises none.
- Clicking a notification brings steg to the front at that pane.
- A person can turn off the waiting notifications and the failed notifications, each on its own.

Clicking to go to the pane is not in R51. The drafter added it, after what Rex does; see below.

## Affected users and systems

- A person using steg on a Mac who is working in another app.
- Coding agents and long jobs running in panes, whose waiting and failing are what is told.
- The kernel, the server, the sdk, the CLI and the app.

The reference product, Rex, has a setting "Show system notifications" ("Send a macOS notification when a program reports a status while Rex is in the background", and clicking it opens the program's tab) and another, "Terminal notifications", which lets programs send their own with OSC 9 or OSC 777 (its Mac Settings page, read on 2026-12-25).

## Constraints

- Only waiting and failed notify, only while steg is in the background, and not more than once per pane per state (decision-7 point 6; the Design artifact's Tokens page says the same).
- A status still ends only by its own rule (R83): raising or clicking a notification is not a new rule for ending one.
- Anything the app can do, the CLI and Python can do, through the same API (doc-1, principle 1).
- Steg works with no configuration (doc-1, principle 2).
- The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none, except R51's release, if Q1 is answered by moving it.

## Open questions

The recommendations are the drafter's, not Bruk's.

### Q1: Should this come forward from M3?

R51 is labelled M3 in doc-11 and listed under M3 in doc-1's release table; decision-7 point 6 names no release. It is most useful when agents run in panes. A failed status is shown from M1 (R82), so the failed half could be built now; waiting needs the status protocol (R49, M2), which is `see-what-a-program-is-doing`, proposed separately, and cannot be built before it. Recommendation: build it with R49 in M2, or bring the failed half forward only if missed failures are being felt in daily use. Moving it out of M3 means changing R51's label and doc-1's release table.

### Q2: Does a command a person typed that exits with an error notify?

R82 counts it as failed. Some failures are ordinary, such as a search that finds nothing, and could notify often. Recommendation: yes, as written, and look again after using it.

### Q3: Do a program's own notification (OSC 9 or OSC 777) or a bell notify?

R51 and decision-7 cover only steg's statuses, and decision-7 says only waiting and failed notify. Recommendation: neither in this intent. A program's own notification, if wanted, is a separate intent and needs a new decision record.

### Q4: What should a notification say, beyond the session and pane?

R51 names only those two. The Design artifact gives the rule for when to notify and nothing on the wording or on a setting's row; its pages were searched on 2026-12-25. Recommendation: which of waiting or failed, the session and the pane, and no text read from the terminal, which could hold a secret.

### Q5: Where does a person turn each kind off?

Recommendation: as actions in the command palette, on by default, as decision-9 settles for settings. Until `keep-settings-in-a-python-config` is built, a setting lasts only until the server stops (decision-9), so a kind turned off is on again after a restart. Recommendation: accept that, as the other settings do.

### Q6: Is anything told when no steg app is running?

Sessions outlive the app. "In the background" in R51 reads as an app that is running. Recommendation: nothing is raised when the app is not running, and nothing is saved up for when it next opens.

### Q7: Are a Dock badge or sounds wanted too?

Rex has both. Neither is in a steg requirement. Recommendation: no, not in this intent.

### Q8: Does "once per pane per state" mean once ever, or once each time the pane enters the state?

R51 and decision-7 do not say. Recommendation: once each time, so an agent that is answered and later waits again notifies again.

### Q9: Which window does a click bring forward?

`open-more-than-one-window` allows several, and the pane's session may be shown in none. Recommendation: a window already showing the session, and otherwise the window last used, which then shows it. The click is the person's own act, so doc-15 R88 allows the change.
