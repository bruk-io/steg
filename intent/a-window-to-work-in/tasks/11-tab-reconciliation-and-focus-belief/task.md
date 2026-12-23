---
kind: task
step: 9
delivers: [R1, R10]
depends: [05-pane-focus-fill, 10-event-subscription-decoding, 29-client-call-and-stream-lifecycle]
size: 3
---
# Task: The window reconciles on a tree event, within the shown tab

Task 01 merged as pull request 193; the function is `crate::layout::pane_rectangles`.

**Narrowed 2026-12-22, by the orchestrator standing in for the owner, from a pre-check this task's
own builder ran before writing any code.** This task was originally "the window reconciles on a
tree event, and the local focus belief's full lifecycle," depending on tasks 05, 06, 08, 09 and
10. Only 05 (in review) and 10 (done) existed; 06 and 08 had no branch, and 06 is what builds the
unanswered-focus-request field this task's own text assumed already existed; 09 (the capture
tool's mid-scenario call) also had no branch, and this task's own "Done when" needed it for a
still it could not yet take. The default here is to split: this task is now within-tab
reconciliation only - attach, detach and resize, and the fresh `current_pane`. Following the
session's own *current tab* when it changes is `30-follow-the-sessions-current-tab`, depending on
this task. The focus belief's own lifecycle (the unanswered-focus-request field, and clearing it
on reconciliation) moves into task 06's own text, which now follows this task rather than the
reverse. The visual proof moves to `31-reconciliation-stills`, waiting on task 09.

## What to build

Before writing any code, check this task's own text against `main` as it stands, and report any
prescription the code has made wrong, or any proof that cannot fail, rather than building around
it.

Plan step 9, the within-tab half. Depends on `29-client-call-and-stream-lifecycle` for the one
thing this task needs that the live window could not do before: make a `tab.show` call and get
its own reply, and attach or detach a pane's own stream after start-up, in step on both
connections.

In `crates/app/src/window.rs`: on any `ClientEvent::Tree` (task 10) whose `TreeEvent` is
`pane.created`, `pane.closed`, `tab.created` or `tab.closed`, re-fetch the shown tab's own
`TabRecord` (`tab.show` - its own reply, read directly: `id, label, title, position,
current_pane, layout, shown_status`, never a `TabTree`; a `TabTree`'s own nested pane list is
`event.watch`'s snapshot shape alone, confirmed by reading `crates/sdk/src/description/methods/
tab.rs:64-76`) and reconcile: diff `layout.leaves()` against `Attachment.streams`/`panes`; attach
a pane newly present (`pane.attach`, task 29 - open its own stream only once that reply is in
hand, the same order `startup.rs` already uses). Recompute every rectangle (task 01) and declared
size (task 04) for every pane this reconciliation touches, in task 04's own order - read the code,
not that task's own first draft: each pane's own `pane.declare-size` first, then the tab-wide
`tab.declare-size` once, which costs nothing extra on the wire when unchanged
(`declared_tab_size`'s own dedup) but keeps one fixed order for every attach and resize alike.

**Removing a closed pane: two facts, either order, remove on whichever arrives second.** A pane
is never removed from `panes` ahead of its own `Ended` frame - the hazard this task is named
for: a frame for a stream the server no longer knows ends the whole connection. But `Ended`
arriving first (as a natural program exit already does today) and the *fresh layout* dropping the
pane first (this task's own new case - the tree event and that pane's own `Ended` frame are sent
by two different code paths server-side, with no ordering promise between them) are equally
likely, and the rule has to hold for both: keep, per pane, whether its `Ended` has been seen and
whether the last-fetched layout still names it; remove from `panes` the moment *both* are true,
whichever became true second. Concretely: if `Ended` arrives first, the pane is marked ended and
kept exactly as today (its last screen, its own end reason) until a later reconciliation's own
fresh layout confirms it is gone, which then removes it at once. If the fresh layout drops the
pane first, do not remove it yet - mark it "layout says gone" and keep it drawn, ended or not;
the moment its own `Ended` frame then arrives (handled where `ClientEvent::Ended` already is,
`a-window-to-work-in/26`'s own arm), remove it immediately there, without waiting for a further
reconciliation cycle to notice.

A fresh layout dropping a pane whose `Ended` never arrives at all should not happen: the server
ends every attachment's own stream whenever a pane closes, confirmed by reading
`crates/server/src/runtime/close.rs:388-410` (`force_end`'s own pass 0, `PaneHandle::
mark_closing`, sent "before anything else... covers every caller of `force_end`... forced and
plain closes alike") and `crates/server/src/pane.rs`'s own `flush_ended` (~:1723-1740: "every
attachment that already has an `Outbound`... gets `Ended`'s own frame... and is removed") - every
attached client, not only the one that asked for the close. If it somehow did not, the pane
simply stays exactly as it is, drawn and marked "layout says gone" but never removed and never
redrawn as ended either - this task never closes a stream the server has not itself ended, and
never invents a reason the server never gave.

Also on `pane.focused`/`tab.focused` naming the tab already shown: re-fetch the same `TabRecord`
and take its `current_pane` as the one belief `current_pane_for_display` (task 05) reads - no
unanswered-request field here; that field, and its own clearing on this reconciliation, are task
06's text now, since task 06 follows this task rather than coming before it. (`tab.focused`
naming a *different* tab is `30-follow-the-sessions-current-tab`'s own case, not this one's -
this task's own reconciliation never switches which tab is shown.)

Never trust an event's own payload for layout or focus - always re-fetch: every `TreeEvent`
variant's own fields are too thin to rebuild a `Layout` from (no ratio, no orientation, no
sibling id), which is the real reason, ahead of the one named below. State plainly on the pull
request, not fixed here: `pane.split`'s own dispatch re-focuses the new pane but emits no focus
event for it (`emit_creation_events`/`emit_focus_event` fire only for `tab.focus`/`pane.focus` by
method name, checked directly against `crates/server/src/runtime/start.rs:326-394` and
`events.rs:61-98`) - this is why reconciliation costs an extra round trip rather than reading the
new focus straight off the event, and nothing in this task closes that gap in the kernel or
server.

**One reconciliation at a time.** If a qualifying event arrives while a reconciliation triggered
by an earlier one is still in flight, do not start a second cycle - set a flag and run exactly
one more cycle once the current one finishes, the same `in_flight`-style coalescing `Scrollback`'s
own `drive_fetch` already uses, never a cycle per event. This removes the need to guard against an
older cycle's own results overwriting a newer one's: with cycles never overlapping, there is only
ever one in-flight result to apply. A pane named by an event but already gone by the time its own
`pane.attach`/`pane.detach` reply arrives is a soft, per-pane skip, never a fatal error - a
different posture from `startup.rs`'s own attach loop, which this task does not change.

**Added 2026-12-21 (`a-window-to-work-in/26-one-connection-many-panes`, built before this task,
for a different reason - closing the gap task 03 found between one `Writer` per pane and the one
connection every pane actually shares).** The per-call `Writer` targets this task used to build
are already built, not this task's own work any more. Checked directly against that task's own
result, not assumed: `Writer::new` takes no `stream`/`tab_target`/`pane_target` at all;
`send_input`/`declare_size`/`page` each take their own `stream` (and, for the latter two, a
target string) per call; `AttachedState` carries its own `stream: u32` and `pane_target: String`
for exactly this purpose. What is still this task's own: *when* to call any of them for a pane
attached or detached after the window is already running - task 26 builds no reconciliation.
`streams: HashMap<u32, steg_sdk::PaneId>` needs an entry inserted for a newly attached pane and
removed for a detached one, alongside `Phase::Attached`'s own `panes` map, inserted synchronously
before this task's own reconciliation yields control back to the window's executor, so the one
receive task task 26 already built is never asked to route an event for a stream not yet in the
map.

## Design artifact

Not applicable - this task is mechanism, not appearance. The visible effect (a split or close
made elsewhere showing up with no restart) is proven by capture in `31-reconciliation-stills`,
once task 09 is on `main` - not by this pull request, which carries no image.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- A window-less test asserts a `pane.created` event attaches the new pane, with its own stream
  open on both connections, and redeclares every touched pane's own size, in task 04's own order.
- A window-less test asserts a `pane.closed` event, once its own `Ended` has already arrived,
  removes that pane from `panes` entirely - and a negative control: a pane still in the fresh
  layout is never removed, however its own `Ended` state reads.
- A second window-less test asserts the other order: a fresh layout already drops the pane while
  its own `Ended` has not yet arrived - the pane stays drawn, not removed - and then its `Ended`
  frame arrives on its own, with no further reconciliation triggered, and removes it immediately.
- A window-less test asserts `pane.focused`/`tab.focused` naming the tab already shown updates
  `current_pane_for_display`'s own belief from the fresh `TabRecord`, with no unanswered-request
  field involved.
- A window-less test asserts a second qualifying event arriving while a reconciliation is already
  in flight causes exactly one more cycle, never two overlapping ones - and that a pane named by
  an event but already gone by the time its own reply arrives is skipped, not treated as fatal.
- A functional/unit test asserts `Writer` sends to the right pane's own target after a
  reconciliation has added a pane that did not exist when the window attached.
- The visual proof (two stills, no restart) is `31-reconciliation-stills`'s own "Done when," once
  task 09 is on `main` - not repeated here.
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`),
  posted on the pull request.
