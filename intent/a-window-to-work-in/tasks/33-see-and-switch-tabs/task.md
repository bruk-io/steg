---
kind: task
step: 12
delivers: [R1, R10, R14, R16, R18]
depends: [12-ui-caption-and-tab-molecules, 15-capture-arbitrary-point]
size: 8
---
# Task: See the session's tabs, and switch between them by click or key

## What to build

One thing a person can do: see the tabs of the session and move between them, by click or by key, and have the window follow when the tab is changed from the command line. Plan Step 12 has the four parts, the keys and the artifact's words.

**Before any code:** check this text against `main` and the design artifact, and say on the pull request what either has made wrong. Work in small commits that each compile.

Sized 8 because it is one feature in four parts. Build them in this order, each its own commit or more: follow the current tab, draw the tabs, click, keys. If the first part alone turns out large, it can merge first, since `steg tab focus` then moves the window.

### Following the session's current tab

`TabRecord` carries no session field, and `Attachment` keeps only `tab_target`, already joined and never to be parsed apart. Keep a typed session id from `startup.rs`'s `attach_over`, where it is already resolved, through to `Attachment`.

On `tab.focused` (for any tab of the shown session, not only the one already shown) and on the
shown tab itself closing (`tab.closed` naming the tab `Attachment.tab_target` already points
at): call `session.show` (task 29's own general path) for its `current_tab`. If that tab is the
one already shown, this is exactly task 11's own ordinary reconciliation and nothing more. If it
names a different tab: a full switch, not a diff, and in this order, stated outright rather than
left to be inferred - **attach first, replace second, detach last**:

1. Attach every pane of the new tab's own fresh layout (`pane.attach`, task 29) and size them
   (task 04's own order: each pane's own size first, then the tab's).
2. Only once every one of them is attached, replace what is drawn and every target in one step -
   `tab_target`/`layout`/`current_pane`, and every per-pane entry in `streams`/`panes` - the same
   way `apply_startup_result` builds them the first time, not patched in place, and never a
   moment where the drawn state is half the old tab and half the new one.
3. Only then detach every pane of the old tab (`pane.detach`, task 29) - after the window no
   longer shows or targets any of them, so nothing further is ever written to one before its own
   detach is requested (task 29's own rule).

This is also why the old tab's own panes stay drawn, exactly as they were, for every moment
between the triggering event and step 2: nothing is replaced until the new tab's own panes have
actually attached - never a blank window, and never the old tab's own panes removed before the
new one has anything to replace them with.

**A failed switch leaves the old tab exactly as it was, never half of each.** If attaching the
new tab's own panes fails partway: a pane named by the fresh layout but already gone by the time
its own `pane.attach` reply arrives is the ordinary soft, per-pane skip task 11 already
establishes - this is not a failure of the switch itself, the same as it is not a failure of
task 11's own reconciliation. But if the *tab itself* is gone by the time `tab.show` for it is
called, or the call is refused outright, the switch itself fails: nothing already attached for
the new tab is kept, nothing is replaced, and nothing of the old tab is detached - the window
stays on the old tab, exactly as it was, and reconciles again on whatever the next qualifying
event is (which, per R94/R114, will eventually reflect the tree's own current state correctly,
the same self-correcting property every other reconciliation already has). Never commit to step 2
on anything less than every one of the new tab's own panes having attached.

(The session's last tab closing is out of scope: C-empty-window.)

### Drawing, clicking and keys

- One Tab component (task 12) per tab in `SessionTree.tabs`'s order, above the panes. The panes' area shrinks by the bar's height and is declared again as any layout change is. The list is refreshed by the same tree events, including a tab made or closed elsewhere.
- The bar's height and the tabs' look come from the artifact and the generated foundations. Read whether a session with a single tab shows the bar at all.
- A click on an unselected tab sends `tab.focus`; a click in the bar never reaches a pane.
- The keys go in `actions.rs` if task 32 has made it; otherwise this task makes it as task 32 describes.
- No close button yet: task 34 draws it when it works.

## Standing limits

- Do not launch the app in a window, inject keyboard or mouse input, capture the screen or touch the clipboard. The headless `just capture-scenario` is allowed.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A window-less test asserts `tab.focused` naming a *different* tab than the one shown triggers
  `session.show`, then a full detach-and-reattach to the new tab's own fresh layout, never a
  `tab.show` reconciliation of the old one.
- A window-less test asserts `tab.focused` naming the *same* tab the window already shows
  reconciles exactly as task 11's own ordinary case does, with no detach or reattach of anything.
- A window-less test asserts the old tab's own panes stay drawn, unchanged, for every moment
  between the triggering event and the new tab's own panes successfully attaching.
- A functional/unit test asserts `Writer` reaches the new tab's own panes at their own targets
  after the switch, never a stale target left over from the old tab.
- A window-less test asserts a failed switch (the new tab's own `tab.show` refused, or the tab
  itself gone) leaves the old tab's own panes, targets and drawn state completely unchanged -
  nothing of the old tab detached, nothing of the new tab left half-attached.
- Capture-scenarios, each with a still before and after and no restart between: the bar at rest with two or more tabs; a tab clicked; a tab switched by key; a tab switched by a server call mid-scenario; a pane split by a server call mid-scenario.
- Every existing capture scenario is run again and any still that changed is posted and explained.
- The pull request carries the stills named above.
- `just check` passes at the final commit.
- The owner's installed app is rebuilt from `main` once merged, and they are told what to try.
