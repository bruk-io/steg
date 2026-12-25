---
kind: task
step: 7
delivers: [R12, R13, R23]
depends: [08-plugin-connection]
size: 5
---
# Task: A plugin registers an action and action list shows it

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

**Must be on `main`, built, first** (another intent's work; if it is not, stop and say so): `bind-your-own-keys`, built (`action.rs`, `action.list`, its record and `action.changed`).

Plan step 7: R12, R23 and R13's number of actions. Size 5: several parts across sdk, server and library. It is not split, since none of them can be tried without the others.

- **Names.** Pure rules in `crates/sdk/src/action.rs`: `<plugin>:<name>`, both parts lower-case letters, digits and hyphens; a title of one line, at most 80 characters, no control characters. No built-in name holds ":".
- **Registry.** `crates/server/src/plugins.rs` holds which connection registered which action. A second registration of a name replaces the first. Dropping the connection, or the process ending, removes them and sends `action.changed`.
- **Methods**, in `crates/sdk/src/description/methods/action.rs`: `action.register`, `action.unregister`; `action.list`'s record gains `plugin`, empty for a built-in one. Both new methods are answered in `connection.rs` with `crates/server/src/runtime/actions.rs` (new), outside `dispatch`, since they need the calling connection. Add them to `INTERCEPTED_BEFORE_DISPATCH` in `dispatch/mod.rs` and route them the same through `api.call`. Both fail with status 1 from a connection that is not a proven plugin, saying so.
- **Library.** `@server.action(name, title, key=None)` registers; `key` is stored but does nothing until task `14-suggested-keys`. It never reconnects or registers again.
- `plugin.list` gains the number of actions; `plugin show` gains the refused keys, empty for now.
- doc-2 sections 3 and 8: `action register` and `unregister`. doc-14: `action.changed` as it now applies.

If `read-reference-docs-for-the-cli-and-api` is built on `main` when this is built: run `just generate-reference` and commit the pages and, if `crates/steg/tests/reference_marks.rs` is there, give each new method parameter an entry in its table (a case that shows its effect, or a pointer to its mark). `action.register` and `action.unregister` work only from a proven plugin's connection, so their parameter cases run from a plugin that the test server's config lists (only a process the server started holds a token). None of the mark reasons fits "a plugin only": do not mark them; if a case cannot be made this way, stop and tell the owner.

Try it: list a plugin that registers `hello`, reload, run `steg action list`.

## Done when

- `crates/server/tests/plugin_actions.rs` (new): register, replace, bad names and titles, a wrong token.
- Actions go on exit, crash and lost connection, `action.changed` is sent, and sessions are unchanged.
- No registration changes a built-in record.
- A script calling `action register`, directly or through `api.call`, is refused with status 1.
- `plugin list` shows the number of actions.
- doc-2 is updated.
- `just check` passes.
