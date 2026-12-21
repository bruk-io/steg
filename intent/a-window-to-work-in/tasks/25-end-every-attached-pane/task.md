---
kind: task
step: 3
delivers: []
depends: [02-attached-state-map]
size: 2
---
# Task: End every attached pane's own thread and socket, not only one

Cut from task 03's own review (02-attached-state-map, pull request 206, review verdict
`https://github.com/bruk-io/steg/pull/206#issuecomment-7902812570`) and from task
03-attach-and-draw-every-pane's own drafted amendment, split out before task 03 is built - the
owner's standing rule: two changes are two tasks. Builds directly on task 02's map; written and
proven against it exactly as task 02 left it, still holding one entry, so this task changes no
behaviour today - the same proof shape task 02 itself used.

## What to build

`AttachedState` (`crates/app/src/window.rs:41-80`) owns two things that need ending, not merely
dropping eventually: `client: Client` and `writer: Writer`. Read directly (`crates/app/src/
client.rs`): `Client` (`:74-77`) owns a reader `JoinHandle<()>` and a cloned socket handle kept
only to unblock that thread's own blocking `read()`; `Writer` (`:162-176`) owns a writer
`JoinHandle<()>` and the same shape of cloned handle for its own blocking `write_all`. Both
already implement `Drop` (`:113-117`, `:308-312`) by calling their own `stop()`, so dropping an
`AttachedState` by any means - including the whole map going away when `self.phase` is
reassigned - already ends its thread and its socket eventually. The defect is narrower than an
unconditional leak: `teardown` (`:487-494`) explicitly calls `state.client.stop();
state.writer.stop();` on only the one entry its own accessor (`Phase::attached_mut`, today
finding the map's one entry with no key) returns, and its own doc comment's promise - "no thread
and no socket outlive the window" - is about the moment `teardown` itself returns, not about
whenever the map happens to be dropped by some other means later. Today, with the map holding
exactly one entry, the two are indistinguishable; task 03 is what would have made them diverge,
which is exactly why this is cut ahead of it.

Extract the ending itself as a plain function over real `Client`/`Writer` pairs, not over
`AttachedState` (which owns two GPUI types, `Task<()>` and `Subscription`, neither constructible
outside a real window - `crates/app/CLAUDE.md`'s own rule: `main.rs` cannot open a window in a
test run, so what can be decided without one is a plain function tested without one). For
example `fn end_every_attachment<'a>(entries: impl Iterator<Item = (&'a mut Client, &'a mut
Writer)>)`, calling `.stop()` on each of a pair; `teardown` calls it against the map's own
`.values_mut()`, mapped to `(&mut state.client, &mut state.writer)` - every entry, not one.

**Every other path that drops attached state, checked rather than assumed to need the same fix:**

- **The window closing** (`teardown`) - the fix above.
- **The server going away** (`ClientEvent::Disconnected`, `window.rs:383`, `self.phase =
  Phase::Disconnected(...)`) - already correct for any number of panes, by ordinary ownership:
  assigning over `Phase::Attached(map)` drops the whole map at once, which drops every
  `AttachedState` in it, which drops every `Client`/`Writer` in each, each of whose `Drop`
  already calls `stop()`. No change needed here; this task's pull request says so rather than
  leaving it to be assumed either way.
- **A pane ending** (`ClientEvent::Ended`) - does not drop the entry at all (`AttachedState.
  ended` is set, kept, drawn as the "ended" banner); nothing to end here, by design.
- **A pane leaving the layout** - no code path removes one entry from the map without ending the
  whole attachment, today or in any task before task 11 (plan step 9's own reconciliation). This
  task's pull request says so plainly rather than building against a path that does not exist
  yet. `end_every_attachment`, generalised to accept any subset of the map's entries (not only
  "every" one), is what task 11's own reconciliation calls when a pane it is removing needs its
  client and writer stopped - named here so that task is cut depending on this one's function,
  not rebuilding its own.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `teardown` ends every attached pane's reader thread, writer thread and socket, not only one an
  accessor happens to find - via the extracted plain function, called against every entry of the
  map.
- A window-less test builds three real `(Client, Writer)` pairs (the same real-socket-pair
  construction `crates/app/src/client.rs`'s own existing tests already use, for example
  `start_client`/`start_writer`, `UnixStream::pair()`, no double) and calls the extracted
  function against all three, asserting - the same bounded-join technique those existing tests
  use (`client.rs:572-587`'s own `bounded`/`bounded_within`, proven there at `:682` and `:1079`
  for one reader and one writer respectively) - that all three readers' and all three writers'
  own threads have joined within the bound.
- Negative control, in the same test: call the extracted function against only one of the three
  pairs (the shape today's one-entry-only `teardown` actually has), and show the other two
  threads are *not* joined within the same bound - deterministic, since it is about which pairs
  the function was actually called against, not about timing or a hash seed.
- The three other paths above (the server going away, a pane ending, a pane leaving the layout)
  are each checked against the code as it stands when this task is built, and the pull request
  states plainly, for each, whether it already ends every entry correctly (as found here for "the
  server going away," needing no change) or has no code path to check yet (as found here for "a
  pane leaving the layout").
- No behaviour changes: every existing app-crate test continues to pass unchanged, and a
  capture-scenario still from before this task is re-run and compared byte-identical to after,
  on each of the four scenarios task 02's own review captured for the same proof -
  `echoed-keys.toml`, `scrollback.toml`, `mouse-report.toml` and `focus-change-dissolve.toml` (or
  their current equivalents, confirmed by name when this task is built).
- `just test` passes (it selects the affected crates itself; this change must select
  `steg-app`), posted on the pull request.

## Why this is not split further, and why it delivers nothing of its own

Sized 2, not split further. Narrower than task 02 (which restructured `Phase` itself and every
call site touching it): this task touches one function (`teardown`), extracts one small,
already-understood plain function, and adds one test module exercising it directly with real
sockets and threads already proven safe by `client.rs`'s own existing tests of the same
mechanism for a single pair. The remaining size is almost entirely the window-less test's own
care (three real pairs, a bounded join, a deterministic negative control) and re-running the
capture scenarios for the no-change proof, not any remaining design uncertainty.

Delivers no requirement of its own: checked against `spec.md`, no R-number names teardown,
thread or socket lifecycle directly - R4 ("Each drawn pane is independently attached to its own
live stream and screen model...") is about attachment, not its ending. Task 03, built on top of
this one, is still what delivers R2-R4; this task's own proof is that nothing visible changes at
all.
