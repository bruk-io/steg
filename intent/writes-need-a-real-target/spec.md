---
kind: spec
---
# Spec: Writes need a real target

## Requirements

### R1: A default worked out from the live tree is used only by a method that reads
- replaces: a-command-line-a-person-can-read.R8

Outside a pane, on a request with no `target` string at all and a connection whose `Context`
has no default of that kind, the server still attempts exactly the mechanism R8 described:
(1) if `tree.sessions().len() == 1`, that session; else (2) if exactly one connected
`ClientKind::App` client's own `sessions_viewed` answers exactly one session, that session;
once a session is found either way, `Session::current_tab()` and `Tab::current()` give its
tab and pane, never ambiguous. What changes is when this attempt runs at all: only when the
method being called reads - one that changes nothing the server holds, the tree, a setting, a
client's own registration, or anything outside it. A method that changes anything - closes,
sends input, splits, creates, moves, swaps, sets or clears a property, resizes, focuses, or
declares a size - given no target from such a connection, is refused exactly as it was before
R8 existed: `missing_context`, the same status as today, with the server's own sessions as
candidates (R9, unaffected). Inside a pane, nothing changes for either kind of method:
`context.default_session`/`default_tab`/`default_pane`, set from the pane's own environment,
are tried first, unconditionally, before this requirement's own gate is ever consulted -
exactly as today, and exactly as R8 already stated.

This replaces R8 rather than narrowing it beside it because R8's own words carried no limit by
verb ("on a request with no `target` string at all and a connection whose `Context` has no
default of that kind... adds exactly one new attempt") and the three functions it names
(`target_session`/`target_tab`/`target_pane`) are the one shared resolution path for every
method that takes a target, not only a read - confirmed live on pull request 252 (`steg pane
close` with no target, outside any pane, against a one-session server, closing the only pane,
exit 0). One requirement, restating the whole mechanism that survives plus the new limit, is
in force in R8's place, rather than a narrowing note beside words that are no longer entirely
true.

## Design

### Which methods this requirement can even reach

A method's `target` param reaches `target_session`/`target_tab`/`target_pane` - and so this
requirement's own gate - only when `Method::target()` (`crates/sdk/src/description/
shapes.rs:123-125`) answers a parameter whose `value` is `ValueKind::Target` and whose
`required` is `false` (`crates/sdk/src/description/methods/shared.rs::target`, as opposed to
`required_target`, or `target_of_kind` with a different `ValueKind`). This is a property of
the description itself, not a hand-kept list, and it already excludes, each confirmed by
reading the call: `client.show` (`required_target` - always given, never falls back to a
default); `setting.show`/`set`/`unset` and `api.show`/`api.call` (`target_of_kind(ValueKind::
Text, ...)` - a setting's name or a method's dotted name, never a session/tab/pane path, and
`setting::dispatch`/`api::dispatch` never touch `target_session`/`target_tab`/`target_pane` at
all); `server.show`/`start`/`stop`, `session.list`, `session.new`, and `client.list` (no
`target` param at all).

`api.call` is excluded from this table for a different reason, not this one: its own `target`
param (`method_target`) is `Role::Target` but `ValueKind::Text` (a dotted method name, not a
session/tab/pane path) and `required: true`, so it is excluded the same way `api.show`/
`setting.*` are. It is named separately because the method it calls might not be: `dispatch_
raw` is never invoked with `request.method == "api.call"` at all (`crates/server/src/dispatch/
mod.rs`'s own doc on `dispatch_raw`, confirmed by reading it) - `Runtime::handle` resolves
`api.call` first, into a request that carries the *called* method's own dotted name, before
anything reaches `target_session`/`target_tab`/`target_pane`. So `steg api call --method
pane.close` reaches this gate as `"pane.close"`, classified below, never as `"api.call"`
itself - not a hole in a rule keyed on `request.method`, because the request that rule reads
is always the resolved, inner one.

What is left - confirmed by reading every call site in `crates/server/src/dispatch/{session,
tab,pane,event}.rs` and `crates/server/src/runtime/{attach,tree,wait,input}.rs` (`input.rs`'s
own three calls, at `:57`, `:143` and `:210`, are `pane.send`'s, `pane.capture`'s and
`pane.page`'s own runtime-level re-resolution of the same target `dispatch_raw` already
validated, not a fourth method) and `crates/server/src/dispatch/mod.rs`'s own `INTERCEPTED_
BEFORE_DISPATCH` list - is exactly the set this requirement classifies:

| Method | Calls | Reads or writes | Why |
|---|---|---|---|
| `session.show` | `target_session` (`session.rs:72`) | Reads | Shows a session; changes nothing |
| `session.close` | `target_session` (`session.rs:98`) | Writes | Closes |
| `session.move` | `target_session` (`session.rs:104`) | Writes | Moves |
| `session.set` | `target_session` (`session.rs:112`) | Writes | Sets a property |
| `session.unset` | `target_session` (`session.rs:123`) | Writes | Clears a property - the direct mirror of `set`; the decision's own list names "sets," and clearing one is changing it exactly as setting one is |
| `session.focus` | would call `target_session`, but does not reach it: unbuilt, returns `NotImplementedYet` unconditionally (`session.rs:39-43`, TASK-1.109) | Writes, once built | Focuses - the decision's own word, naming exactly this verb. Out of this requirement's reach today only because the method itself is not reached yet; classified now so the gate has an arm the day it is |
| `tab.list` | `target_session` (`tab.rs:80`) | Reads | Lists a session's tabs |
| `tab.show` | `target_tab` (`tab.rs:101`) | Reads | Shows a tab |
| `tab.new` | `target_session` (`tab.rs:110`) | Writes | Creates |
| `tab.close` | `target_tab` (`tab.rs:168`) | Writes | Closes |
| `tab.move` | `target_tab` (`tab.rs:174`) | Writes | Moves |
| `tab.set` | `target_tab` (`tab.rs:197`) | Writes | Sets |
| `tab.unset` | `target_tab` (`tab.rs:207`) | Writes | Clears, the mirror of `set` |
| `tab.focus` | `target_tab` (`tab.rs:217`) | Writes | Focuses |
| `tab.declare-size` | `target_tab`, via `Runtime::declare_size` (`crates/server/src/runtime/input.rs:434`) | Writes | Declares |
| `pane.list` | `target_tab` (`pane.rs:150`) | Reads | Lists a tab's panes |
| `pane.show` | `target_pane` (`pane.rs:131`) | Reads | Shows a pane |
| `pane.split` | `target_pane` (`pane.rs:184`) | Writes | Splits |
| `pane.close` | `target_pane` (`pane.rs:249`) | Writes | Closes |
| `pane.move` | `target_pane` (`pane.rs:264`) | Writes | Moves |
| `pane.set` | `target_pane` (`pane.rs:280`) | Writes | Sets |
| `pane.unset` | `target_pane` (`pane.rs:296`) | Writes | Clears, the mirror of `set` |
| `pane.focus` | `target_pane` (`pane.rs:318`) | Writes | Focuses |
| `pane.resize` | would call `target_pane`, but does not reach it: unbuilt, returns `NotImplementedYet` unconditionally (`pane.rs:46-49`, TASK-1.110) | Writes, once built | Resizes - classified now for the same reason as `session.focus` |
| `pane.swap` | `target_pane` (`pane.rs:337`) | Writes | Swaps |
| `pane.send` | `target_pane` (`pane.rs:357`) | Writes | Sends input - the decision's own words, even though the dispatch arm itself only borrows `&Tree` (the effect is on the program inside the pane, not the kernel's own struct - `&mut`/`&` is not this requirement's test; the decision's own list of verbs is) |
| `pane.capture` | `target_pane` (`pane.rs:385`, inside `capture`) | Reads | Prints a pane's screen; changes nothing |
| `pane.page` | `target_pane` (`pane.rs:396`, inside `page`) | Reads | Fetches scrollback rows; changes nothing |
| `event.watch` | `target_session` (`crates/server/src/dispatch/event.rs:98`) | Reads, flagged | Subscribes to events already firing, at the connection level (`connection.rs`'s own stream bookkeeping) - touches no `Client` the kernel holds, no setting, no tree; see area of concern C1 |
| `pane.wait` | `target_pane` (`crates/server/src/runtime/wait.rs:277`) | Reads, flagged | Blocks and reads an exit code, tracked in the server's own pending-wait state, not the kernel's `Tree` - C1 |
| `pane.attach` | `target_pane`, via `Tree::view_pane` (`crates/server/src/runtime/attach.rs:76`) | Writes | Registers this client as viewing the pane in the kernel's own `Client` - the exact fact `default_session`'s own step (2) reads back through `sessions_viewed`. Not in the decision's own list of verbs, but a tree-held registration this requirement's general rule ("changes nothing the server holds... a client's own registration") already covers |
| `pane.detach` | `target_pane`, via `Runtime::resolve_pane_target` and `Tree::stop_viewing` (`crates/server/src/runtime/tree.rs:29`, `attach.rs:171`) | Writes | Ends that same registration - the mirror of `attach`. From a connection with no target and no context, this method already has no attachment to end (`connection.rs:773`, a plain `bad_request`), so classifying it a write changes no real behaviour; it only moves which refusal fires first |

`pane.declare-size` (`a-window-to-work-in` task `28-pane-declare-size`, `claimed`, not yet on
`main`) is not in this table because it is not yet in the description at all - named here so
its own classification is not guessed at in advance. Its own task document states it mirrors
`tab.declare-size` exactly, including resolving its `target` as a pane via `dispatch::
target_pane` (task `28`'s own "What to build," citing `lookup.rs:122-131`), so once it lands
it is the same structural shape as every row above and must be classified the same way the
drift test below forces: Writes - "declares," the decision's own word, exactly matching
`tab.declare-size`'s own entry.

### The classification itself: a gate inside `target_session`/`target_tab`/`target_pane`

`crates/server/src/dispatch/lookup.rs` gains one table and one function. `DEFAULTABLE_
METHODS: &[(&str, bool)]` lists every dotted method name the table above classifies, paired
with `true` for a read and `false` for a write - the one place this spec's own classification
is written down. `may_default_target(method: &str) -> bool` looks `method` up in it and
answers `false` - refuse the new attempt, the conservative direction the decision itself
argues for - when it is not there at all:

```rust
fn may_default_target(method: &str) -> bool {
    DEFAULTABLE_METHODS
        .iter()
        .find(|(name, _)| *name == method)
        .is_some_and(|(_, reads)| *reads)
}
```

No `unreachable!` and no panic reaches a live connection over a missing classification
(`.claude/rules/rust.md`: a panic is for a bug, not for "someone forgot to update a table") -
the drift test below, not this function, is what actually enforces that nothing is ever
unclassified. `target_session`/`target_tab`/`target_pane` consult `may_default_target` only
for the new, tree-worked-out attempt this requirement gates - never for `context.default_
session`/`default_tab`/`default_pane`, the pane-environment default that already applies to
every verb, unconditionally, both before and after this requirement (the constraint "no
change to what happens inside steg"):

```rust
match target_str(request) {
    Some(part) => resolve_session_str(tree, part),
    None => context
        .default_session
        .or_else(|| may_default_target(&request.method).then(|| default_session(tree)).flatten())
        .ok_or_else(|| missing_context("session")),
}
```

`target_tab`/`target_pane` gain the identical shape, gating only the attempt that falls
through to a tree-worked-out session's own current tab/pane.

### Kept from drifting: a test that walks the description itself

A new test beside `DEFAULTABLE_METHODS`, `every_defaultable_method_is_classified`, iterates
`steg_sdk::description().methods` (`crates/sdk/src/description/methods/mod.rs::description`,
`:52`) and, for every method whose own `target()` (`Method::target`) is `Some` with `value ==
ValueKind::Target` and `required == false` - the same property that decides which methods
reach this gate at all - asserts its dotted name is one of `DEFAULTABLE_METHODS`'s own keys.
A method added to that set with no entry in `DEFAULTABLE_METHODS` fails this assertion, not
the server: `just check` fails, loudly, rather than the method silently refusing the default
forever because `may_default_target`'s own fallback is conservative. This is what classifies
`pane.declare-size` the day task `28` lands it: the test starts failing the moment `crates/
sdk/src/description/methods/pane.rs` gains the method, and stays failing until `DEFAULTABLE_
METHODS` gains its own entry for it (`false`, Writes, per the table above) - the same
drift-prevention shape `a-command-line-a-person-can-read.R7`'s own `noun_summary` test already
uses for nouns, here for which methods this requirement reaches.

### What pull request 252 already proves, and what this requirement still needs there

Pull request 252 (task `06-default-target-when-none-given`), at its current head
(`099e1381`, unchanged since the review that raised this), builds and proves `default_session`
itself (the one-session case; two sessions with no connected app client; a connected client
that is not an app; the one app client's own `sessions_viewed` naming exactly one session;
that same client viewing zero or two sessions, C2; two app clients, C1) and `target_session`/
`target_tab`/`target_pane` reading that default end to end, plus `missing_context`'s own
candidates. That is real, standing proof of everything this requirement's own restated
mechanism still does for a read - none of it needs to change.

It proves nothing about the limit this requirement adds, which is not yet built: no
`may_default_target`, no drift test, and no automated version of the review's own live
demonstration (`pane.close` with no target, outside any pane, against a one-session server,
now refusing instead of succeeding). Checked directly against the branch: the three unit
tests that call `target_session`/`target_tab`/`target_pane` through `Context::none()`
(`default_session_answers_the_one_session_when_the_tree_holds_exactly_one` and its siblings,
`target_session_tab_and_pane_all_read_the_one_session_default_end_to_end`,
`target_session_tab_and_pane_all_read_the_one_app_clients_session_end_to_end`) build their own
`Request` through `request_with_target`/`request_with_no_target`, both of which set `method:
"irrelevant.for.this.test"` - once the gate reads `request.method`, these placeholder requests
need a real, classified read method name (such as `"pane.show"`) instead, or the attempt this
requirement still allows for a read never fires in those tests at all. A mechanical fix, not a
weakening, and not yet made.

So: the code for this requirement lands in pull request 252, which already has the task and
the worktree for it; no further task is needed. The gap is named precisely rather than left
to be discovered: `may_default_target` and its drift test (new), a functional regression test
for the review's own `pane.close` demonstration (new, the mirror of the existing `pane.list`/
`pane.show` success test for a write instead of a read), and the placeholder method name in
`lookup.rs`'s own existing unit tests (fixed, not weakened).

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| No change to what happens inside steg: a method given no target from a connection with its own context behaves exactly as it does today, whether it reads or writes. | R1's gate wraps only the new, tree-worked-out attempt. `context.default_session`/`default_tab`/`default_pane` - set from a pane's own environment - are tried first, unconditionally, exactly as before this requirement, for every verb. |
| No prompt, ever, even when a target is missing and candidates exist: the CLI's own rule. | R1 adds no prompt. A write given no target and no context is refused exactly as before R8 existed (`missing_context`, status 2, candidates listed) - never asked for interactively. |
| The candidates' listing stays for every verb: an unresolved target still names the server's own sessions, or whatever else is missing, for every method, read or write alike. | R9 (`a-command-line-a-person-can-read`) is untouched: `missing_context`'s own candidate population runs exactly the same way whichever requirement sent a request there - R1's own refusal for a write, or R8's refusal for a read whose own default-finding attempt also failed. |

## Open questions from intent

## Areas of concern

### C1: Two methods open a subscription or a wait, not named in the decision's own verb list
- owner: Bruk

`pane.wait` and `event.watch` each reach `target_pane`/`target_session` (table above), and
neither appears in the decision's own list of verbs that change something ("closes, sends
input, splits, creates, moves, swaps, renames, resizes, focuses, sets, declares"). Checked
directly, unlike `pane.attach`/`pane.detach` (classified Writes above, for calling `Tree::
view_pane`/`stop_viewing`), neither touches the kernel's `Tree` at all: `event.watch`'s own
subscription is connection-level bookkeeping (`connection.rs`'s stream handling), and
`pane.wait`'s own pending state is the server's `Runtime`, not a `Client` or anything
`sessions_viewed` reads - so this spec classifies both as reads, under R1's own general rule
("changes nothing the server holds... or anything outside it") rather than the decision's
illustrative list, which the intent itself does not claim is exhaustive. The cost of a wrong
default still differs in kind from `pane.list`'s: a wrong `event.watch` ties up a stream on
the wrong session until someone notices and disconnects, and a wrong `pane.wait` blocks on the
wrong exit code until interrupted - milder than a `pane.close` acted on the wrong pane (nothing
is destroyed, and nothing a sibling pane holds is touched), but not as inert as `pane.list`
either. Classified as reads here because nothing the server holds changes, not because the cost
of guessing wrong is zero; overturnable the day Bruk judges that cost too high for either.
