---
kind: spec
---
# Spec: macOS tells a person that a pane needs them while they are in another app

## Requirements

Here "in the background" means that steg is running and is not the Mac's active app. A pane "starts waiting" or "fails" when its status changes to that from anything else, or from no status. A pane fails both when a command typed in its shell exits with an error and when its own program does.

### R1: A pane that starts waiting while steg is in the background raises one macOS notification

Waiting is the status that `see-what-a-program-is-doing` adds (doc-11 R49). A pane in any session counts, shown in a window or not.

### R2: A pane that fails while steg is in the background raises one macOS notification

A typed command that exits non-zero and a pane's own program that exits non-zero each count, ordinary failures such as a search that finds nothing included.

### R3: A pane raises no second notification while it stays waiting or failed

A repeated or replaced report of the same status raises nothing. A pane that stops waiting and waits again, or runs another command that fails, raises again.

### R4: One pane raises at most one notification of each kind in 30 seconds

A later one inside that time is held back, and raised when the time ends only if the pane is still in that status and steg is still in the background. A new notification of a kind takes the place of that pane's earlier one of the same kind.

### R5: Nothing is raised while steg is the active app, then or later

This holds whether or not the pane is in view. A pane already waiting or failed when a person leaves steg raises nothing.

### R6: Only waiting and failed raise a notification

Finished, running, a bell, a notification a program sends itself (OSC 9 or OSC 777) and the closing of a pane raise none. There is no sound and no Dock badge.

### R7: A notification says only which of the two happened, the session and the pane

The title is "Waiting for you" or "Failed". The body is the session's name as the bar shows it, a comma, and the pane's name. No screen content, title, directory, command, exit status or message from a status report appears in it.

### R8: Notifications are raised with every window closed, and once however many windows are open

The app stays in the Dock with no window, and counts as running. The one exception: with no window open and no session on the server, the app closes the connection it hears through, so that an empty on-demand server still stops (doc-8 R99). A session made after that raises nothing until a window reaches a server again, and R9 then applies.

### R9: Nothing is saved up for when steg was not listening

With the app not running nothing is raised. Opening the app, or connecting to a server again, raises nothing for panes already waiting or failed.

### R10: Clicking a notification brings steg to the front at that pane

A window already showing the pane's session is used, else the window used last, else a new one. It shows the session and tab, with the pane current. Only the click does this.

### R11: A click that can no longer name its pane changes no session

The pane may have closed, or the notification may come from an earlier run of the app or an earlier connection to a server. Steg comes to the front and every window shows what it showed. The app removes its notifications when it quits and when it loses its server.

### R12: Neither raising nor clicking a notification ends a status or sends anything to a program

R83's rules end a status, and nothing new does.

### R13: A person can turn the waiting and the failed notifications off, each on its own

Two settings, `notify-waiting` and `notify-failed`, each a choice of `on` and `off` with the default `on`, the form `the-cursor-animates-by-default` sets for `cursor-animation`. The palette lists them as "Settings: Notify when waiting…" and "Settings: Notify when failed…", each showing its value and opening the two-choice step the other settings have, and `steg setting list`, `show`, `set` and `unset` read and change them. A change applies at once. Turning one off drops anything of that kind held back under R4.

### R14: Where macOS gives no permission to notify, steg works as before

This covers a person who declines, and a build run outside an app bundle. Nothing fails, and nothing asks again inside steg.

### R15: The documents list R51 in the second release

doc-11's R51 is labelled M2, and doc-1's release table lists it under M2 and no longer under M3. The words of R51 stay as they are.

## Design

**What is there.** A typed command's status reaches clients as `pane.status_changed` (`crates/server/src/runtime/events.rs`). A pane's own program ending sends only `pane.exited`, from which the app makes finished or failed (`crates/app/src/caption.rs`). The window already watches every session (`crates/app/src/startup.rs`). `Status` has no waiting yet (`crates/sdk/src/status.rs`). Closing the last window drops its connection and leaves the app running (`crates/app/src/window.rs`, `application.rs`). The kernel drops a program's own notification and bell (`crates/kernel/src/terminal.rs`). The pinned GPUI posts, replaces, removes and answers clicks on macOS notifications (`App::show_system_notification`, `dismiss_system_notification`, `on_system_notification_response` in `gpui`, and `gpui_macos/src/system_notifications.rs`), and does nothing outside an app bundle. `just build-app` makes the bundle, identifier `io.bruk.steg`, unsigned.

**The app decides** (doc-15 R90), with no new event, request or wire change.

- A new module, `crates/app/src/notify.rs` (new), holds the rules of R1 to R7 as a function of the events, the statuses last known, whether steg is active, the settings and a clock the tests own.
- It is fed by one connection for the whole app, not by any window, which meets R8. It watches every session, never attaches to a pane or declares a size, and never starts a server. Statuses in the watch's first snapshot are recorded and raise nothing (R9). It connects again when a window next reaches a server. With no window open, the app closes it once the server has no session, whether the last window closes on an empty server or the last session ends later, and removes its notifications as it does, their panes being gone.
- That connection says it is a `cli` client. An `app` client is a window (doc-15 R87), and a command that looks for one must not find this.
- The session's and pane's names are asked of the server when the notification is raised, so a rename is not missed.
- The notification's tag carries a mark of this run and connection, the pane and the kind, which gives R4's replacement and R11.
- A click is handled in the app (`crates/app/src/application.rs`, `window.rs`) by the path the palette uses to go to a pane (`go_to`): the same `pane.focus` call, and keys typed around the change go to that pane or nowhere. The palette and the find field close. This meets doc-15 R88, the click being the person's own act. With more than one window it follows `open-more-than-one-window`.

**The settings** are two entries in the registry, each a choice of `on` and `off`, in `crates/sdk/src/setting.rs`, kept by the server like `appearance` (decision-9), with rows in `crates/app/src/palette.rs`.

**The design artifact** (decision-10) was read. `project/Tokens.dc.html`, "Status", says "Outside the window, only blocked and error notify, only while steg is in the background, and not more than once per pane per state", and that waiting and failed each "notifies in the background". `project/States.dc.html`, "Settings", says settings are actions in the palette. It draws no row for these two, and no page read gives a notification's wording: the Tokens, Status, States, App, Organisms, Molecules, Storyboards and Details pages were searched. The titles, the body and the two row names are this spec's. macOS draws the notification, and no visual value is added.

**What this changes in what is in force.** No requirement of an earlier intent ends. doc-8 R99 stands: a connection counts as a client there, so the app holds none with no window and no session (R8). R51 (doc-11) is kept as written and met. R3 and R4 are how "not more than once per pane per state" is read. R10 goes beyond it. R15 changes R51's release, in doc-11 and doc-1. decision-7 needs no change: its point 6 names no release and says what R1, R2, R5 and R6 say. No decision record changes.

**Order.** Waiting cannot be built before `see-what-a-program-is-doing`, and the whole intent is built with it in M2.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| Only waiting and failed notify, only while steg is in the background, and not more than once per pane per state (decision-7 point 6; the Design artifact's Tokens page says the same). | R3, R4, R5, R6. |
| A status still ends only by its own rule (R83): raising or clicking a notification is not a new rule for ending one. | R12. |
| Anything the app can do, the CLI and Python can do, through the same API (doc-1, principle 1). | R13 for the settings. The status events and `pane focus` are already in the API. Raising the notification itself is not: see C5. |
| Steg works with no configuration (doc-1, principle 2). | R13's defaults and R14. macOS's own permission is still asked once: see C3. |
| The spec documents and decision records already accepted stay as they are, with their requirement numbers. This intent's spec cites them and rewrites none, except R51's release, if Q1 is answered by moving it. | R15 changes R51's release and nothing else. |

## Open questions from intent

### Q1: Should this come forward from M3?
- answer: answered

From the intent's recommendation, not confirmed by the owner: yes, to M2, built with R49 (R15). The failed half is not brought forward into M1.

### Q2: Does a command a person typed that exits with an error notify?
- answer: answered

From the intent's recommendation, not confirmed by the owner: yes, as R82 counts it (R2). To be looked at again after use.

### Q3: Do a program's own notification (OSC 9 or OSC 777) or a bell notify?
- answer: answered

From the intent's recommendation, not confirmed by the owner: neither (R6). R51 and decision-7 cover only waiting and failed.

### Q4: What should a notification say, beyond the session and pane?
- answer: answered

From the intent's recommendation, not confirmed by the owner: which of the two, the session and the pane, and no text read from the terminal (R7). The wording is this spec's, as the design gives none. What a name can still give away is C1.

### Q5: Where does a person turn each kind off?
- answer: answered

From the intent's recommendation, not confirmed by the owner: the palette, on by default, lasting until the server stops (R13, decision-9).

### Q6: Is anything told when no steg app is running?
- answer: answered

From the intent's recommendation, not confirmed by the owner: no, and nothing is saved up (R9). An app with no window is running (R8), which follows from the code.

### Q7: Are a Dock badge or sounds wanted too?
- answer: answered

From the intent's recommendation, not confirmed by the owner: no (R6).

### Q8: Does "once per pane per state" mean once ever, or once each time the pane enters the state?
- answer: answered

From the intent's recommendation, not confirmed by the owner: once each time (R3), with R4's limit added by this spec (C2).

### Q9: Which window does a click bring forward?
- answer: answered

From the intent's recommendation, not confirmed by the owner: a window already showing the session, else the one used last (R10).

## Areas of concern

### C1: A session or pane name can be read on a locked or shared screen
- owner: Bruk Habtu

macOS can show a notification on the lock screen and keeps it in Notification Center. A name a person or a script gave may say what should not be seen, and any program that reaches the server's socket can set one. Meanwhile R7 is required: nothing else goes in, and no text read from the terminal. Proposed: keep the names, which R51 asks for, and leave hiding previews to macOS's own setting.

### C2: A program can raise notifications without being asked to
- owner: Bruk Habtu

Any output in a shell pane can carry the marks or reports that set waiting or failed, a printed file included, and a program in a pane can start more panes. It could flood the person, or draw them by a click to a pane made to look like something else and have them type a password. R4 limits one pane; nothing limits many. Meanwhile R4, R7 and R12 are required. The 30 seconds is this spec's figure, not the owner's. Proposed: keep it, and add a limit across panes only if it is needed.

### C3: macOS may not let an unsigned build notify, and its first question may cost the first notification
- owner: Bruk Habtu

`just build-app` signs nothing. Whether macOS grants permission to such a bundle was not tried. GPUI asks for permission at the first post, which by R5 is while the person is elsewhere, so that notification may be lost. Proposed: the plan's first step tries both on a real Mac. If signing is needed, or asking while steg is in front, that is brought to the owner before the rest is built.

### C4: The second release now holds R51 on a recommendation
- owner: Bruk Habtu

R15 moves a requirement between releases in two accepted documents. Nobody asked for it in their own words. Merging this spec accepts the move.

### C5: The command line cannot raise a notification
- owner: Bruk Habtu

doc-1 asks that every action in the app has an API equivalent. This spec reads raising a notification as the app showing a status, like drawing a ring, and adds no command. Proposed: accept that reading.

### C6: Three intents this leans on are not built
- owner: Bruk Habtu

Waiting comes with `see-what-a-program-is-doing`, the choice among windows with `open-more-than-one-window`, and the rule that an `app` client is a window is used by `bring-work-in-front-of-the-person`. If any lands differently, R1, R10 or the watching connection's kind must be read against it. Until there is a second window, R10 means the one window.

### C7: A session made while the app has no window and the server had none goes unheard
- owner: Bruk Habtu

R8 closes the connection then, to leave R99 as it is, so a script or agent that starts a session afterwards raises no notification until a window is opened. The alternative is to keep the connection and narrow R99, so that an on-demand server with no sessions stays up for as long as the app is in the Dock. Proposed, and required meanwhile: close it.
