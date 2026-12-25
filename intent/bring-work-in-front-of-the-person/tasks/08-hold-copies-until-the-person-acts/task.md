---
kind: task
step: 6
delivers: [R9]
depends: [05-obey-a-request-to-show-a-session]
size: 2
---
# Task: A session a command put in the window cannot copy until the person acts

## What to build

Step 6 of `intent/bring-work-in-front-of-the-person/plan.md` (R9, which replaces `a-program-copies-to-clipboard.R3`), on the commit made by task `05-obey-a-request-to-show-a-session`.

It also waits for work of another intent, which `depends` cannot name: `a-program-copies-to-clipboard` steps 1 to 3 (the `pane.copied` event and the window writing it to the clipboard). When these tasks were cut none of that was on `main`. Do not start until it is, and do not build it here.

In `crates/app/src/window.rs`:

- A commit that came from a command marks the shown session. Keep "may this session copy" in one function: later intents change it.
- A key, paste or click that is not dropped in the second after the draw clears the mark; so does the person choosing a session.
- Where the app handles `pane.copied`, it writes nothing while the mark is set. The text is dropped, not kept. The handler must still let any pane of the shown session copy, in any tab, and leave a session the window does not show alone.

## Done when

- App test: a copy after a command's change leaves the test clipboard alone, and the dropped text is not written later.
- App tests: after a click, and after a key, a copy is written.
- App test: after the person's own choice of session, a copy is written.
- A key dropped in the second after the draw does not clear the mark.
- A copy from a pane in a tab of the shown session that is not current is still written once the mark is clear.
- `just check` passes.
