---
kind: spec
---
# Spec: Writes need a real target

## Requirements

### R1: A default worked out from the live tree is refused for anything but the calling client's own state
- replaces: a-command-line-a-person-can-read.R8

Outside a pane, on a request with no `target` string at all and a connection whose `Context`
has no default of that kind, the server still attempts exactly the mechanism R8 described:
(1) if `tree.sessions().len() == 1`, that session; else (2) if exactly one connected
`ClientKind::App` client's own `sessions_viewed` answers exactly one session, that session;
once a session is found either way, `Session::current_tab()` and `Tab::current()` give its
tab and pane, never ambiguous. What changes is when this attempt runs at all: only when the
method being called, by its own declared effect on the target it is given, changes nothing but
the calling client's own state - its own view of a pane, its own subscription, its own wait.
This judges the method's own effect on its own target, not a target-independent mechanism that
already runs on every call of that method regardless of how the target was resolved - decision-
6's own latest-client recomputation, which `pane.detach` triggers unconditionally today, with
an explicit target exactly as with this attempt's own, is that kind of mechanism, checked at
the source in Design below rather than folded into this test. A method whose own effect
changes the tree, a program's input, a setting, or another client, given no target from such a
connection, is refused exactly as it was before R8 existed: `missing_context`, the same status
as today, with the server's own sessions as candidates (R9, unaffected). Inside a pane, nothing
changes for either kind of method: `context.default_session`/`default_tab`/`default_pane`, set
from the pane's own environment, are tried first, unconditionally, before this requirement's
own gate is ever consulted - exactly as today, and exactly as R8 already stated.

The rule's purpose is that a guess must not change something the person cannot get back by
asking again. Closing, sending input, splitting, creating, moving, swapping, setting or
clearing a property, resizing, and declaring a size all act on the tree, a program, or a
setting - undoing a wrong guess there, if it is even noticed, is a second, different act, not
the same one repeated. Viewing a pane, ending that view, subscribing to events, or waiting on
an exit code acts on nothing but the calling connection's own relationship to the server: a
wrong guess there is undone exactly as it was made - detach and attach again, stop watching
and watch again, stop waiting and wait again. Design, below, checks this at the source for
`pane.attach`/`pane.detach` specifically, since the two do change what the tree reports a
client is doing - and finds that attaching touches nothing else at all, while detaching, in
one narrow case that is not new here, can resize a tab through the session's own existing
latest-client rule, which this spec states plainly rather than leaving to be found later.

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

| Method | Calls | Permitted or refused | Why |
|---|---|---|---|
| `session.show` | `target_session` (`session.rs:72`) | Permitted | Shows a session; changes nothing |
| `session.close` | `target_session` (`session.rs:98`) | Refused | Closes |
| `session.move` | `target_session` (`session.rs:104`) | Refused | Moves |
| `session.set` | `target_session` (`session.rs:112`) | Refused | Sets a property |
| `session.unset` | `target_session` (`session.rs:123`) | Refused | Clears a property - the direct mirror of `set`; the decision's own list names "sets," and clearing one is changing it exactly as setting one is |
| `session.focus` | would call `target_session`, but does not reach it: unbuilt, returns `NotImplementedYet` unconditionally (`session.rs:39-43`, TASK-1.109) | Refused, once built | Focuses - changes what another client, the app, shows (the decision's own word for the verb names exactly this). Out of this requirement's reach today only because the method itself is not reached yet; classified now so the gate has an arm the day it is |
| `tab.list` | `target_session` (`tab.rs:80`) | Permitted | Lists a session's tabs |
| `tab.show` | `target_tab` (`tab.rs:101`) | Permitted | Shows a tab |
| `tab.new` | `target_session` (`tab.rs:110`) | Refused | Creates |
| `tab.close` | `target_tab` (`tab.rs:168`) | Refused | Closes |
| `tab.move` | `target_tab` (`tab.rs:174`) | Refused | Moves |
| `tab.set` | `target_tab` (`tab.rs:197`) | Refused | Sets |
| `tab.unset` | `target_tab` (`tab.rs:207`) | Refused | Clears, the mirror of `set` |
| `tab.focus` | `target_tab` (`tab.rs:217`) | Refused | Focuses |
| `tab.declare-size` | `target_tab`, via `Runtime::declare_size` (`crates/server/src/runtime/input.rs:434`) | Refused | Declares - resizes the program in every leaf of the tab, and is visible to every other client viewing it |
| `pane.list` | `target_tab` (`pane.rs:150`) | Permitted | Lists a tab's panes |
| `pane.show` | `target_pane` (`pane.rs:131`) | Permitted | Shows a pane |
| `pane.split` | `target_pane` (`pane.rs:184`) | Refused | Splits |
| `pane.close` | `target_pane` (`pane.rs:249`) | Refused | Closes |
| `pane.move` | `target_pane` (`pane.rs:264`) | Refused | Moves |
| `pane.set` | `target_pane` (`pane.rs:280`) | Refused | Sets |
| `pane.unset` | `target_pane` (`pane.rs:296`) | Refused | Clears, the mirror of `set` |
| `pane.focus` | `target_pane` (`pane.rs:318`) | Refused | Focuses |
| `pane.resize` | would call `target_pane`, but does not reach it: unbuilt, returns `NotImplementedYet` unconditionally (`pane.rs:46-49`, TASK-1.110) | Refused, once built | Resizes a program directly. Classified now for the same reason as `session.focus` |
| `pane.swap` | `target_pane` (`pane.rs:337`) | Refused | Swaps |
| `pane.send` | `target_pane` (`pane.rs:357`) | Refused | Sends input - the decision's own words, even though the dispatch arm itself only borrows `&Tree` (the effect is on the program inside the pane, not the kernel's own struct - `&mut`/`&` is not this requirement's test; the decision's own list of verbs is) |
| `pane.capture` | `target_pane` (`pane.rs:385`, inside `capture`) | Permitted | Prints a pane's screen; changes nothing |
| `pane.page` | `target_pane` (`pane.rs:396`, inside `page`) | Permitted | Fetches scrollback rows; changes nothing |
| `event.watch` | `target_session` (`crates/server/src/dispatch/event.rs:98`) | Permitted | Subscribes to events already firing, at the connection level (`connection.rs`'s own stream bookkeeping) - this connection's own relationship to the server, undone by disconnecting or re-watching; see area of concern C1 |
| `pane.wait` | `target_pane` (`crates/server/src/runtime/wait.rs:277`) | Permitted | Blocks and reads an exit code, tracked in the server's own pending-wait state - this connection's own wait, undone by interrupting it and waiting again; C1 |
| `pane.attach` | `target_pane`, via `Tree::view_pane` (`crates/server/src/runtime/attach.rs:76`) | Permitted | Registers this client as viewing the pane - the calling client's own state, undone by detaching or attaching again. Checked at the source (below): `view_pane` is explicitly not activity under decision-6/R91 and never changes who is the session's latest client, so attaching causes no resize and nothing a second client or the program can observe |
| `pane.detach` | `target_pane`, via `Runtime::resolve_pane_target` and `Tree::stop_viewing` (`crates/server/src/runtime/tree.rs:29`, `attach.rs:171`) | Permitted | Ends that same registration - the mirror of `attach`, undone by attaching again. `stop_viewing` does unconditionally recompute the session's latest client afterward and can, in one narrow case, resize a tab the detaching client never viewed (below) - a fact about `pane.detach` itself, true for an explicit target exactly as for this requirement's own default, so allowing the default here adds no risk beyond what every `pane.detach` call already carries |

`pane.declare-size` (`a-window-to-work-in` task `28-pane-declare-size`, `claimed`, not yet on
`main`) is not in this table because it is not yet in the description at all - named here so
its own classification is not guessed at in advance. Its own task document states it mirrors
`tab.declare-size` exactly, including resolving its `target` as a pane via `dispatch::
target_pane` (task `28`'s own "What to build," citing `lookup.rs:122-131`), so once it lands
it is the same structural shape as every row above and must be classified the same way the
drift test below forces: Refused - "declares," the decision's own word, exactly matching
`tab.declare-size`'s own entry.

### Checked at the source: does attaching, or detaching, resize anything?

`pane.attach` is permitted above on the strength of one fact checked directly, not assumed:
`Tree::view_pane`'s own doc comment (`crates/kernel/src/tree.rs:1495-1498`) states plainly
that viewing a pane is "not itself activity (R91's 'input or resize' - viewing alone is
neither), so this never changes who is latest." Decision-6/R91's own rule is that a tab's
effective size follows whichever client was last active in its session; since attaching is
declared, in the kernel's own words, not a form of activity, it cannot make the attaching
client latest, and so cannot trigger `reapply_latest` or resize anything - confirmed by
reading `view_pane` itself (`tree.rs:1504-1513`), which calls only `client_mut.start_viewing
(pane)` and nothing that touches a tab's size. Attaching changes nothing a second client or
the program in the pane can observe beyond the server now counting one more viewer.

Detaching is not quite as clean, and this spec says so rather than leaving it to be found
later. `Tree::stop_viewing` (`tree.rs:1532-1547`) does call `self.reapply_latest(session)`
unconditionally on every detach - recomputing the session's latest client and, for every tab
that client views, reapplying its own last-declared size if that differs from the tab's
current one (`tree.rs:618-658`). `latest_client` is scoped to clients still viewing *something*
in the session (`clients_viewing`, `tree.rs:1729-1739`), not to the one pane just detached
from, so this is a true no-op whenever the detaching client still views another pane there, or
whenever the newly-recomputed latest client's own declared size already matches. But when the
detaching client was the session's latest and this was its last pane there, a different client
can become latest, and if that client's own previously-declared size for a tab it views differs
from that tab's current size, `stop_viewing` resizes it - a real effect on a program, and on
whatever that other client sees, that the detaching person did not ask for and may not even
know is possible. This is not new risk from this requirement: it is `stop_viewing`'s own
existing behaviour, exactly as true of `pane.detach` given an explicit target today as of one
resolved by this requirement's own default - permitting the default here adds no exposure
`pane.detach` does not already carry for every caller. Named here so it is stated, not
discovered later; not an area of concern of its own, since nothing about this requirement
changes it either way.

### The classification itself: a gate inside `target_session`/`target_tab`/`target_pane`

`crates/server/src/dispatch/lookup.rs` gains one table and one function. `DEFAULTABLE_
METHODS: &[(&str, bool)]` lists every dotted method name the table above classifies, paired
with `true` when it is permitted and `false` when it is refused - the one place this spec's
own classification is written down. `may_default_target(method: &str) -> bool` looks `method`
up in it and answers `false` - refuse the new attempt, the conservative direction the decision
itself argues for - when it is not there at all:

```rust
fn may_default_target(method: &str) -> bool {
    DEFAULTABLE_METHODS
        .iter()
        .find(|(name, _)| *name == method)
        .is_some_and(|(_, permitted)| *permitted)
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
METHODS` gains its own entry for it (`false`, Refused, per the table above) - the same
drift-prevention shape `a-command-line-a-person-can-read.R7`'s own `noun_summary` test already
uses for nouns, here for which methods this requirement reaches.

### What pull request 252 already proves, and what this requirement still needs there

Pull request 252 (task `06-default-target-when-none-given`), at its current head
(`099e1381`, unchanged since the review that raised this), builds and proves `default_session`
itself (the one-session case; two sessions with no connected app client; a connected client
that is not an app; the one app client's own `sessions_viewed` naming exactly one session;
that same client viewing zero or two sessions, and two app clients connected - the parent
spec's own areas of concern C1 and C2, not this one's) and `target_session`/`target_tab`/
`target_pane` reading that default end to end, plus `missing_context`'s own
candidates. That is real, standing proof of everything this requirement's own restated
mechanism still does for a permitted method - none of it needs to change. (`default_session_
answers_the_one_session_when_the_tree_holds_exactly_one` and its siblings are unit tests of
`default_session(tree)` itself, which takes no `Request` at all - they are unaffected by
anything below, named here only to be precise about which tests prove what.)

It proves nothing about the limit this requirement adds, which is not yet built: no
`may_default_target`, no drift test, and no automated version of the review's own live
demonstration (`pane.close` with no target, outside any pane, against a one-session server,
now refusing instead of succeeding). Checked directly against the branch: the two tests that
call `target_session`/`target_tab`/`target_pane` through `Context::none()` with a real
`Request` - `target_session_tab_and_pane_all_read_the_one_session_default_end_to_end` and
`target_session_tab_and_pane_all_read_the_one_app_clients_session_end_to_end` - build it
through `request_with_target`/`request_with_no_target`, both of which set `method:
"irrelevant.for.this.test"` - once the gate reads `request.method`, these placeholder requests
need a real, permitted method name (such as `"pane.show"`) instead, or the attempt this
requirement still allows never fires in those tests at all. A mechanical fix, not a weakening,
and not yet made. (`a_target_less_request_from_context_none_is_bad_request_for_every_part`
asserts a refusal, so the same placeholder name may not need changing there - worth checking
when this lands, not asserted here either way.)

So: the code for this requirement lands in pull request 252, which already has the task and
the worktree for it; no further task is needed. The gap is named precisely rather than left
to be discovered: `may_default_target` and its drift test (new), a functional regression test
for the review's own `pane.close` demonstration (new, the mirror of the existing `pane.list`/
`pane.show` success test for a refused method instead of a permitted one), and the placeholder
method name in `lookup.rs`'s own existing unit tests (fixed, not weakened).

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| No change to what happens inside steg: a method given no target from a connection with its own context behaves exactly as it does today, whether it reads or writes. | R1's gate wraps only the new, tree-worked-out attempt. `context.default_session`/`default_tab`/`default_pane` - set from a pane's own environment - are tried first, unconditionally, exactly as before this requirement, for every verb. |
| No prompt, ever, even when a target is missing and candidates exist: the CLI's own rule. | R1 adds no prompt. A write given no target and no context is refused exactly as before R8 existed (`missing_context`, status 2, candidates listed) - never asked for interactively. |
| The candidates' listing stays for every verb: an unresolved target still names the server's own sessions, or whatever else is missing, for every method, read or write alike. | R9 (`a-command-line-a-person-can-read`) is untouched: `missing_context`'s own candidate population runs exactly the same way whichever of R1's own two paths sent a request there - the refusal for a method R1 refuses outright, or the refusal for a permitted method whose own default-finding attempt still found nothing. R1 replaces R8 (above), so both paths are R1's own, not R8's. |

## Open questions from intent

## Areas of concern

### C1: Four methods were weighed individually against R1's rule, not only matched against the decision's own list of verbs
- owner: Bruk

`pane.attach`, `pane.detach`, `pane.wait` and `event.watch` each reach `target_pane`/
`target_session` (table above), and none appears in the decision's own list of verbs that
change something ("closes, sends input, splits, creates, moves, swaps, renames, resizes,
focuses, sets, declares") - that list is illustrative, not exhaustive, so each of the four was
checked against R1's own general rule instead. All four are permitted: each changes only the
calling connection's own relationship to the server (its view of a pane, its subscription, its
wait), and each is undone exactly as it was made (detach and attach again, stop watching and
watch again, interrupt and wait again). `pane.attach` specifically was checked at the source
for the one way it could have failed this test - a resize via decision-6's latest-client rule
- and does not (Design, "Checked at the source," above): `Tree::view_pane` is explicitly not
activity, so attaching never changes who is latest, and so touches no setting, no program and
no other client. `pane.detach` is the one exception checked and still permitted anyway: it
calls `Tree::stop_viewing`, which does unconditionally recompute the session's latest client
and can, in one narrow case, resize a tab the detaching client never viewed - named plainly in
the same Design section, and not treated as a reason to refuse the default, since it is
`pane.detach`'s own existing behaviour for an explicit target too, not something this
requirement's own default newly creates. `steg
pane attach` with no target, from a plain terminal with one session, is also the most natural
thing a person types to look at their own work - named here as part of why this spec permits
it, not only that it is safe to. All four, and the reasoning for each, are overturnable the day
Bruk judges differently.
