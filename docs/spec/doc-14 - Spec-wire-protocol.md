---
id: doc-14
title: 'Spec: wire protocol'
type: specification
created_date: '2026-11-15T01:13:00Z'
updated_date: '2027-01-01T00:00:00Z'
---
- Intent: TASK-1, "A terminal like Rex, built in Rust and GPUI and extendable through Python".
- One of steg's specs. doc-1 is the overview: it has the vocabulary, the release table and the list of specs. Requirement numbers are steg-wide and never reused, so R19 means the same thing in every document.
- Rests on: decision-2 (framing, streams, snapshots and updates, the version handshake), decision-5 (focus and clients), decision-6 (terminal size), decision-7 (status).
- Status: draft. Reorganised from the single spec on 2026-11-15; every requirement here was moved without rewording, except that references to documents since retired now point at the decision records and at doc-10.

## Scope

What travels between the server and a client. The frame format, the streams, the attach sequence, the snapshot and the updates that follow it, back-pressure and the version handshake are decided and measured in decision-2 and are not restated here. This spec adds what the protocol carries beyond terminals: the tree, focus, clients, sizes, status and layout. Nothing in it was measured, and it adds no kind of frame. Method and event names are placeholders; the real ones come from the API description (decision-1, R38).

## Requirements

The requirements the protocol serves are R1, R2, R36 and R39 in doc-8, and R83 to R91.
### Two ways a client relates to a session

doc-1 R86 says a client knows about every session on its server and views zero or more of them.
On the wire those are two different things, and the attachments of decision-2 are the second.

- **Knowing about sessions** is a subscription on stream 0. A client asks for the tree and then
  receives events as it changes. This is what the app's bar and palette are drawn from, and it
  costs no terminal traffic.
- **Viewing** is holding attachments (decision-2, section 3) to panes. A client views a session when it is
  attached to at least one of that session's panes. In M1 the app attaches to the panes of the tab
  it is showing and to nothing else, so a tab that is not on screen streams nothing.

So "which sessions does this client view" is never sent by the client; the server reads it off
the attachments.

### The tree, and the focus path in it

The tree snapshot, returned by one request and kept current by events:

```
session  id, label, position, colour, current_tab
tab      id, label, title, position, current_pane, layout, shown_status, zoomed
pane     id, label, title, kind, cwd, program, exit_code, program_status, status, size,
         name, blocks_close
```

`kind` is what the pane holds, a terminal in M1. `program_status` is `running` or `ended`, a
plain fact beside `status`, which can end sooner. `size` is the terminal's, in cells, or
nothing while no client has declared one. `blocks_close` says whether closing the pane without
force would be refused; a server that does not say leaves it out.

A field added to an already-shipped record, such as `name` above, tolerates a missing key when
a typed consumer decodes it, the same promise doc-2 section 6's "fields only ever added" already
makes for the wire's own JSON shape, now stated for a Rust consumer's own typed decode too.

- **Focus is two fields:** a session's `current_tab` and a tab's `current_pane` (R85). Nothing
  else on the wire says "focused".
- A request to focus a pane sets the pane's tab's `current_pane` and, if that tab was not
  current, its session's `current_tab`, in one step on the server. One event reports the whole
  path, `{session, tab, pane}`, so no client ever sees the two halves apart.
- Focusing never touches attachments (R88).
- No event says a session was focused: a session has no such state on the server (decision-5).

Names, places and shown statuses have events of their own (R38, R52):

| Event | Sent when | Carries |
|---|---|---|
| `session.changed` | Its label, colour or position changed | `id`, `label`, `colour`, `position` |
| `tab.changed` | Its label or position changed | `id`, `label`, `position` |
| `tab.status_changed` | Its `shown_status` changed | `tab`, and `shown_status`, a pane or nothing |
| `pane.changed` | Its label changed | `id`, `label`, and `name`, the one it goes by now |

A move sends one for each session or tab whose position it changed.

### Clients

- The hello (decision-2, section 7) gains two keys, which is allowed because unknown keys are ignored: `kind`,
  one of `app`, `cli` or `plugin`, and an optional `label`. The server's reply gains `client`, the
  identifier it has given this connection.
- `client.list` returns each client's identifier, kind, label, the sessions it views (from its
  attachments), and when it was last active. Events report a client connecting, leaving, and
  starting or stopping viewing a session.
- **Asking a client to show a session** (doc-2, `session focus`) is the one message addressed to a
  single client. It is an event on stream 0 delivered only to that client, carrying the session.
  The server does not wait for it to be obeyed: which session a window shows is the app's (R87).
  The caller's request succeeds once the event is queued.

### The size of a terminal

The spike left this open: sizes are carried per attachment, and which wins was undecided. R91
decides it.

- Attaching declares no size. A client that is attached declares its sizes with requests of their
  own, and again whenever they change: `tab.declare-size` for a whole tab, which its panes divide
  by their ratios, or `pane.declare-size` for one pane, which then counts instead of the tab's
  share. That is the size the terminal would have in that client.
- A client that shows a session also says whether its window has the keyboard, with
  `session.declare-keyboard`, and again whenever that changes. It is not input and changes nobody's
  latest. It holds until the client disconnects or is attached to no pane of the session, and a
  client declares it again after attaching.
- It says the text and background colours it draws a terminal with, by
  `session.declare-theme-colours`, and again whenever they change. It is not input and changes
  nobody's latest. A program that asks is told those of the latest client to have said; the
  server keeps the last ones after that client has gone.
- The server remembers, per session, the **latest client**: the last one to send input on an
  attachment in that session, or to declare a new size in it.
- A terminal takes the size the latest client has declared for it. If the latest client has no
  attachment to that pane, its size does not change.
- When a terminal's size changes, every attachment to it is told. Every screen carries its size,
  the snapshot's included (decision-2, section 3). An attachment whose last-told size differs from
  the terminal's is sent a full screen at the new size on its next update, even when nothing else
  changed; a delta never carries a size. The server tracks this per attachment, so one that arms
  just after a resize is still told. A client draws at that size, top left, padded or cropped (R91).

### The keyboard protocol, on a screen

- A screen, and each update that carries changed rows, says `disambiguate_keys`: whether the
  kitty keyboard protocol is in force in the pane, which is when the program in front has asked
  for its level 1, "disambiguate escape codes"
  (`press-shift-return-and-other-exact-keys` R3 to R7 and R9). A client sends the pane's keys
  by it.
- A change in it alone makes an update, with no rows.
- A screen or update without the field reads as false, so the protocol's version does not
  change. A client that does not know the field ignores it.

### Which rows wrap

- A row wraps when its text ran on into the next row at the right edge. A screen, a `Delta` and a
  `pane.page` reply each have a field `wraps`, listing only the rows that wrap, each with the number
  of columns its line runs to: the pane's width, or one column short of it before a wide character
  that did not fit. Every cell up to there that the row's runs do not reach is one space of the
  line. `Row` itself does not say.
- A screen and a `Delta` name a row by its position from the top: `[[0, 80]]`. A page names it by
  its `RowId`: `[[{"epoch":0,"offset":7}, 80]]`.
- A `Delta` lists every wrapping row of the screen, not only the rows it carries, and replaces the
  client's list. A change to the list alone is sent.
- A page lists only its own rows. The entry of its last row says that it runs on into the row after
  the page. A page trimmed to fit a reply drops the entries of the rows it drops.
- An empty list is not sent, and a server too old to say sends none: no row is then joined. The
  protocol's version does not change.

### A screen too large for one frame

- One frame holds 8 MiB (decision-2, section 3), and a large window full of differently coloured
  cells needs more. The server sends such an update in parts, in order on the attachment's stream
  and under one `seq`: a full screen whose later rows are blank, then deltas that fill them in, or
  deltas alone when the client already has a screen of that size. A client applies each part as it
  comes and needs to know nothing about it.
- The snapshot in an attach reply is cut the same way, and the rest follows once the attachment is
  armed, without waiting for anything to change.
- A row too large for a frame of its own is sent blank.
- A part's `wraps` leaves out the entry of row `i` while row `i` or row `i + 1` is blank because
  it is still to come in a later part, or because it was too large for any frame. This holds for a
  client that already has the size, whose rows not yet sent are old ones, and for the snapshot in
  an attach reply. The last part has every entry except those touching a row too large to send.
- A reply that would be too large, such as a capture of a very wide pane's whole scrollback, is an
  error that says so.

### The end of a pane, on its stream

- An update's third form is `Ended`: the pane has ended and nothing more will ever follow on this
  stream. It carries one of two reasons: `ProgramExited`, with the program's own exit code, when
  nothing closed the pane; or `Closed`, with no exit code, whenever the pane itself was closed.
  `Ended` is sent once, after any update still owed, and the stream is then closed on both sides;
  no frame ever arrives on it afterward. On the wire:
  `{"Ended":{"reason":{"ProgramExited":{"exit_code":3}}}}` and `{"Ended":{"reason":"Closed"}}`.
- Attaching to a pane whose program has already ended answers with a snapshot; on arming, the
  stream carries one full screen read from the terminal at that moment (the program may have
  finished between the attach and the arm, so the snapshot can be behind) and then `Ended`, and
  nothing else. A pane that closes between attach and arm is told with `Ended` and `Closed` alone.
- The server queues the last frame before it tears the stream down, never the reverse
  (decision-2, section 3).
- When the server itself stops, connections are already closing; `Ended` is best effort there and
  a client may see only the disconnect.
- The protocol version does not change for this (decision-2, section 7): a client that does not
  know `Ended` fails to decode that one update and must treat it as an error, not crash.

### Status

- A pane's `status` is one record or nothing: its kind, and what that kind
  carries. In M1 the kinds are `running`, `finished`, and `failed` with its `exit_code`, set by
  the server from the program's exit status (R82). It says nothing of when it began or will end:
  no client needs that, since the server ends it (R83). M2 adds what the status protocol
  reports.
- **The server owns the lifetimes.** It clears a finished status after 10 minutes and a bell after
  30 seconds, and it clears finished, failed and the bell when input arrives for that pane,
  by an attachment or by `pane.send`. A click is not input, nor is a key in a pane whose program
  has ended, so for those the app sends `pane.unset` with `status`: the person has dealt with
  that pane. It clears finished and failed, and leaves running as it is. Opening a tab sends nothing and clears nothing.
- **The server chooses what a tab shows.** A tab's `shown_status` names the pane whose status the
  tab's ring stands for, by the order in the design artifact (doc-10). It is computed once, on the server, so the
  app, the CLI and a plugin cannot disagree. Promotion (R84, M2) is the server choosing
  differently; no client needs to know why.
- Status changes are events, each carrying the pane and its new record or nothing.

### Pane layout

- A tab's `layout` is a tree: a node is either a pane, or a split with an `orientation`, a ratio
  between 0 and 1, and two children. A tab also has `zoomed`, a pane or nothing, for fill.
- Ratios, not sizes, are what the server holds, which is why every client shares the proportions
  (R89) while each has its own pixels.
- Splitting, closing, resizing, swapping and filling are requests that change this tree, and each
  is reported as one event carrying the tab's new layout whole. A layout is small, and sending it
  whole means a client never has to apply a change to a tree it might have wrong.

## Open questions

- [ ] The smallest pane in rows and columns, so the CLI cannot split a pane to nothing (also in doc-8).
- [x] Whether telling the server a person has dealt with a pane is its own request or a flag on focusing it. Settled on 2026-12-24: neither. A status is a property of the pane, so it is `pane.unset` with `status`.
- [ ] An event addressed to one client is new. Every other event goes to every subscriber.
- [ ] A real SSH channel has not been tested, only a relay over two pipes.

## Out of scope

- Raw terminal bytes replayed by an emulator in the client. Measured and set aside in decision-2.
- A second data connection per pane. Not needed on the evidence in decision-2.
