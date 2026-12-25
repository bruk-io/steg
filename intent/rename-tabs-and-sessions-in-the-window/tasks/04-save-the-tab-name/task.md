---
kind: task
step: 3
delivers: [R3, R5, R7, R8, R9, R10, R11, R13]
depends: [03-rename-field-from-palette]
size: 3
---
# Task: Return saves a tab's new name

## What to build

The second of two parts of step 3 of the plan: saving what was typed (spec R6's Return half, R8, R9, R11, R13). Task 03 built the field, the routing of every input to it, Escape and the held keyboard. Read the spec (`intent/rename-tabs-and-sessions-in-the-window/spec.md`) before building. It is a 3: the approach is clear, with an asynchronous reply to wait for and a test against a real server.

- `crates/app/src/window.rs`: Return sends what `rename.rs` decides, `tab.set` or `tab.unset` with `tab_target(session, tab)` of the tab the field opened on, never whatever is current, and waits for the reply. Until it comes the field takes nothing more and nothing typed reaches a program (R5). Success closes the field; a refusal puts it back to editing with what was typed. An unchanged field sends nothing and closes; an emptied one unsets.
- Each refusal's reason is kept in the state; drawing it is step 6 of the plan, which is not cut.
- If the tab goes away or the connection drops while the reply is awaited, task 03's held keyboard applies.
- A field already open keeps what is typed in it when `tab.changed` arrives (R13).
- Escape still sends nothing, on a refused field too, and puts the old name back. A press outside the field still sends nothing (task 05 makes it save).
- Window tests go in `crates/app/src/window/attachment_tests/rename.rs`. The test against one real server goes in `crates/app/src/startup.rs`.

## Done when

- Window tests show Return sends the identifier the field opened on, an unchanged field sends nothing, an emptied field unsets, and a name holding `.` stays in its field.
- A window test with a silent server shows that after Return a key, committed text, a paste and Return held write no byte to any pane.
- A window test shows `tab.changed` leaving an open field's text alone.
- A test against one real server sends what `rename.rs` decides for a set and an unset of a tab and reads them back with `tab.list`.
- `just check` passes and the owner's app is rebuilt, or the pull request says why not.
