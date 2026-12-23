---
kind: task
step: 9
delivers: [R1, R10]
depends: [11-tab-reconciliation-and-focus-belief, 29-client-call-and-stream-lifecycle]
size: 3
---
# Task: The window follows the session's own current tab, switching wholesale when it changes

Cut from a pre-check (2026-12-22) that read task 11 and the code on `main` before any of it was
built - its own findings are not repeated here, only what follows from them.

## What to build

Before writing any code, check this task's own text against `main` as it stands, and report any
prescription the code has made wrong, or any proof that cannot fail, rather than building around
it.

Plan step 9, the piece task 11 (narrowed to reconciling within the shown tab) does not cover:
*which tab* is shown, not only what is drawn inside it. R1's own text is exact about this, and
task 11 does not change it: "which tab within [a session] is drawn is... that session's own
`current_tab`... read fresh, never a value the window remembers between redraws." `TabRecord`
(`tab.show`'s own reply) carries no session field at all, and nothing in `Attached`/`Attachment`
keeps a session id today - only `tab_target: String`, already `"{session}:{tab}"`-joined, never
parsed back apart (`names-for-panes-nobody-named` R1's own rule). This task adds a typed session
id, kept from `startup.rs`'s own `attach_over` at the moment it already resolves one, through to
`Attachment` - never reconstructed from a string.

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

(The session's own last tab closing, ending the session entirely, is out of scope - C-empty-
window, doc-1's own release table; R94 guarantees this case is never actually reached by anything
this task handles.)

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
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
- The capture-scenario stills proving this with no restart are a later, named task's own
  (depends on this one, and on the capture tool's mid-scenario call) - not this task's "Done
  when."
- `just test` passes (it selects the affected crates itself; this change must select
  `steg-app`), posted on the pull request.
