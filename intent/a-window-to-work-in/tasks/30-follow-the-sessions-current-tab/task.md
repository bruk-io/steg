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
names a different tab: a full switch, not a diff - every pane of the old tab detached
(`pane.detach`, task 29), every pane of the new tab's own fresh layout attached (`pane.attach`,
task 29) and sized (task 04's own order: each pane's own size first, then the tab's), and
`tab_target`/`layout`/`current_pane` all replaced wholesale, the same way `apply_startup_result`
builds them the first time, not patched in place.

State plainly what the window shows between the old tab's own detach and the new one's own
attach, since more than one round trip separates them and this is visible, not merely internal:
the old tab's own panes stay drawn, exactly as they were, until the new tab's own panes have
actually attached - never a blank window, and never the old tab's own panes removed before the
new one has anything to replace them with. (The session's own last tab closing, ending the
session entirely, is out of scope - C-empty-window, doc-1's own release table; R94 guarantees
this case is never actually reached by anything this task handles.)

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
- The capture-scenario stills proving this with no restart are a later, named task's own
  (depends on this one, and on the capture tool's mid-scenario call) - not this task's "Done
  when."
- `just test` passes (it selects the affected crates itself; this change must select
  `steg-app`), posted on the pull request.
