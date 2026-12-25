---
kind: intent
author: Bruk Habtu
---
# Intent: A script or agent can wait for a program's bell

## Problem

An agent drafted this intent. Nobody has asked for it in their own words: it rests on a requirement already accepted, which the build does not meet.

doc-8 R38 (M1): "Clients can subscribe to events", and it lists the bell among them: "terminal working directory, title, bell, exit, and program status changed".

A program's bell is dropped. The API describes a `pane.bell` event, "A pane's program rang the bell", and nothing ever sends it. So `steg event watch --for pane.bell` is accepted and stays silent.

Read in the code on `main`, 2026-12-25, not run:

- The terminal engine reports the bell, and the kernel ignores it (`Event::Bell` in `crates/kernel/src/terminal.rs`).
- The sdk describes the event, with the pane it came from (`crates/sdk/src/description/methods/event.rs`).

The gap was found by a conformance audit of the build against its specs.

## Proposed outcome

- While `steg event watch --for pane.bell` is running, a program in a pane ringing its bell is reported, and the report says which pane rang.
- The bell is reported whether or not any window is showing that pane.
- A program that rings without stopping does not hold up typing.
- A program that rings without stopping does not get a watching client disconnected.

Not in this intent: showing the bell in the window. That is M2 (doc-11 R82, decision-7, and the release table in doc-10).

## Affected users and systems

- The coding agents and scripts that drive steg through the CLI (doc-1), and the person who runs them.
- Any other client of the API that subscribes to events.
- The kernel and the server, which today carry nothing about a bell. The sdk and the CLI, which already name the event.

## Constraints

- The other events, and a watch with no `--for`, keep working as they do now, apart from now including bells.
- Anything the app can do, the CLI can do, through one API (doc-1: "the server is the product").
- A byte 7 that only ends an escape sequence, such as one that sets the title, is not reported as a bell.
- The spec documents and decision records already accepted stay as they are, with their requirement numbers.

## Open questions

The recommendations are the drafter's, not Bruk's.

### Q1: Should drawing the bell in the window come forward to M1?

The component library already has a bell state (`crates/ui/src/atoms/status.rs`), and no status the server sends is a bell. Recommendation: no. doc-11 R82 and decision-7 put the bell as a status in the second release, and only the event is M1.

### Q2: How many events does a program that rings without stopping produce?

A client that falls too far behind on events is disconnected today (`crates/server/src/runtime/events.rs`), so one event for every bell could cut off a watcher. Recommendation: rings from one pane that come close together are reported once. The spec sets how close.

### Q3: Is a bell that rang before anyone was watching kept?

Recommendation: no. A script starts watching before it starts the work it is waiting on.

### Q4: Should `steg pane wait` be able to wait for a bell?

doc-2 says that in M1 `pane wait` has one condition, `exit`. Recommendation: no. `event watch` is enough for what R38 asks.
