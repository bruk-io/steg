---
kind: task
step: 3
delivers: []
size: 3
---
# Task: Capture tool: run set-up calls against the server before the scenario's timeline starts

## What to build

Cut from task `03-attach-and-draw-every-pane`'s own review (pull request 220, verdict
`https://github.com/bruk-io/steg/pull/220#issuecomment-7929557902`, finding 3) before task 03 is
built - the owner's standing rule: a new capability of a shared tool is its own task, with tests
of its own. Task 03's text licenses only three narrow capture-tool accessor changes
(`last_applied_seq`/`scrollback_request_in_flight` becoming an all-panes aggregate, and
`pixel_for_cell` gaining an explicit `pane_id` parameter); it never asks for a new scenario-file
mechanism, and the one task 03's own draft pull request built has no test of its own (confirmed:
`scenario.rs`'s 17 existing tests are all for `Step`, none for `setup`). This task is that
mechanism, built properly, depending on nothing above except what is already on `main`.

**The mechanism, taken from pull request 220's branch
(`task/a-window-to-work-in/03-attach-and-draw-every-pane`, commit `ae0de870`), adapted onto
`main` as it stands today, not copied wholesale** - that branch's diff to
`crates/app/examples/capture_scenario/{scenario,main}.rs` mixes this capability in with an
unrelated grammar change (below); this task takes only the former.

- **`crates/app/examples/capture_scenario/scenario.rs`:** `Scenario` gains a new field,
  `pub setup: Vec<SetupCall>` - calls made, in order, after the session and its one tab exist but
  before the scripted timeline (and the window) ever starts, generalising the driver's own
  one-time setup calls (`session.new`/`tab.list`, already hardcoded in `main.rs`) into something a
  scenario file can add to, with no new wire capability. A new public type,
  `pub struct SetupCall { pub method: String, pub params: serde_json::Map<String, serde_json::Value> }`
  - the same shape `main.rs`'s own `call()` helper already takes. `RawFile` gains
  `#[serde(default)] setup: Vec<RawSetupCall>`, and a new raw type,
  `struct RawSetupCall { call: String, #[serde(flatten)] params: toml::Table }` - one `[[setup]]`
  table names `call = "<api method>"` plus that method's own parameters, flattened alongside it,
  the same `call = "..."` convention task 09 (`capture-mid-scenario-mutation`, not yet built) is
  expected to use for its own, separate mid-scenario step (see "Not R11," below). `Scenario::load`
  gains the block converting `raw.setup` into `Vec<SetupCall>`: each `RawSetupCall`'s `params`
  (a `toml::Table`) converts to a `serde_json::Value` via `serde_json::to_value(toml::Value::
  Table(...))`, infallibly - a `toml::Table` always serialises as a map, never anything else, so
  this conversion step carries no `Value::Object` assertion and no panic of its own kind (Amended
  2026-12-21, point 1: pull request 220's branch drafted two panics here, and both are
  unreachable; neither is carried over). What this step does check, in the same pass, is each
  call's own params for a value the wire can't carry faithfully (Amended 2026-12-21, point 2).
- **`crates/app/examples/capture_scenario/main.rs`:** after `tab_target` is resolved
  (`format!("{session_id}:{tab_id}")`, `main.rs`'s existing code, unchanged by this task) and
  before `verify_pane_running_the_scenario`/the single `pane.attach` call that follows it, insert:
  one `pane.list` call against `tab_target` to seed `last_pane_id` with the tab's one pane's own
  id (the tab has exactly one pane at this point, since no setup call has run yet - the same
  assumption `verify_pane_running_the_scenario`'s own first-pane read a few lines below already
  makes); then a loop over `&scenario.setup`, each iteration substituting any `params["target"]`
  of exactly `"$tab"` for `tab_target.clone()` and exactly `"$last_pane"` for
  `format!("{tab_target}.{last_pane_id}")`, issuing the call through the existing `call()` helper,
  and updating `last_pane_id` from the reply's own `"id"` field when present (a `pane.split`-shaped
  reply, `Returns::Identifier`'s wire form, confirmed directly against the server, never assumed).

  **A real difference from pull request 220's own branch, found by reading `main` directly, not
  copied blind:** that branch's `tab_target` is slash-joined (`{session_id}/{tab_id}`), because
  that branch's own, much larger diff to this same file also changes how `pane_target` is derived
  further down (from `tab_target` rather than built fresh) - a change that belongs to task 03's
  own attach-every-leaf rewrite, not to this capability - so that branch needs a *second*,
  colon-joined `tab_target_new_grammar` variable just for `$tab`/`$last_pane` substitution.
  `main` today still has the original, colon-joined `tab_target` (`main.rs:187`, confirmed by
  reading it directly) - exactly the new-grammar form `pane.split` needs - so this task needs no
  second variable at all: substitute `tab_target` itself. Do not port the slash/colon swap or the
  `pane_target` derivation change; both are task 03's, not this task's, and this task touches
  nothing else in `main.rs`.

**The shape in a scenario file, taken from pull request 220's branch as written** (one table per
call, repeated for a chain):

```toml
[[setup]]
call = "pane.split"
target = "$last_pane"
direction = "right"
program = ["sh", "-c", "printf PANE-B; exec sleep 1000"]
```

`call` names the API method; every other key is that method's own flat parameter, passed through
unchanged except for `target`'s two substitution forms (below). This shape is taken as found, not
changed - it already matches `main.rs`'s own `call()` helper one for one, and the same `call = "..."`
convention task 09's own (not yet built) mid-scenario step is expected to use, so a scenario author
learns one shape for both.

**What a `[[setup]]` call may name: any API method through the existing `call()` helper, with no
allow-list of its own.** Read from what the code already does - `SetupCall`/`RawSetupCall` carry
a method name as a plain string and pass it straight to `call()`, the same helper `main.rs` already
uses for `session.new`/`tab.list`/`pane.attach` with no method restriction of its own - and from
the least-surprise reading of task 09's own convention, which this task's `call = "..."` shape is
deliberately the same as: a tool author picks any API method this way, mid-scenario or in set-up,
with the server, not this tool, as the one authority on whether a given method and its parameters
are valid. An allow-list here would duplicate the server's own validation for no real safety gain
and would need updating every time a new method is added - not built.

**Order, stated precisely:** the server is already running and reachable (the `capture-scenario`
recipe's own job, unaffected); `main.rs`'s existing `session.new`/`tab.list` calls have already
created the session and its one tab. Every `[[setup]]` call runs, in the scenario's own file
order, after that point and before the tool's single `pane.attach` call, before the headless
window (`HeadlessAppContext::open_window`) is ever created, and before the scripted timeline's
clock starts. This is also what tells this mechanism apart from task 09's own, separate,
not-yet-built mid-scenario step: that one runs *after* the window and the timeline have started,
over the harness's own second, "wait" connection; this one only ever runs *before* either exists,
over the tool's first, control connection - see "Not R11," below.

**A failing call fails the scenario, naming the call and the server's own error - never a hang,
never a silent continue.** `call()`'s own bounded `block_until` (`CALL_DEADLINE`, 20s) already
rules out a hang, inherited here with no new code. A failing reply is not: `ok_value`'s own panic
message today is generic ("the server refused a call: {error:?}"), naming neither the method nor
which call in the scenario's own order failed. This task's own setup-call loop reports a failing
reply (`Response::Error`) with a panic naming the setup call's own index, its method, and the
server's own error verbatim - for example
`panic!("scenario {name:?}: setup call {index} ({method:?}) was refused by the server: {error:?}")`
- rather than calling the bare `ok_value` helper unchanged for this one case. `main.rs`'s existing
calls (`session.new`, `tab.list`, the eventual `pane.attach`) are untouched; this is a setup-call-
specific wrapper, not a change to `ok_value` or `call()` themselves.

**Parsing tests owed (`scenario.rs`'s own `#[cfg(test)] mod tests`, no file, no server, the same
shape its 17 existing `RawStep` tests already use):**

- A valid `[[setup]]` table (`call = "pane.split"` plus a `target` and other flat parameters)
  parses to the right `SetupCall { method, params }`, params included.
- A `[[setup]]` table naming no `call` key at all is refused at load time (a missing required
  field), not silently accepted as a no-op or as a call to an empty method name - the one concrete
  case this format actually has a fixed, checkable key for; an unrecognised key *among the API
  method's own parameters* is deliberately not refused at this layer (see the paragraph above: the
  server, not this parser, is the authority on a method's own parameters) - stated here as a
  decision, not an oversight, so the task that reviews this one does not expect a second kind of
  "unknown key" test that would just re-implement the server's own validation. `RawStep`, next
  door in the same file, does refuse an unrecognised or misplaced field, with
  `#[serde(deny_unknown_fields)]` on its own `untagged` enum - not available here: serde does not
  support `deny_unknown_fields` together with `#[serde(flatten)]`, and `RawSetupCall.params` is a
  flatten
  field by design, since a call's own parameters are open-ended, not a fixed, named set the way
  `RawStep`'s own eight variants are.
- **Withdrawn (Amended 2026-12-21, point 1):** the draft's "params do not convert to a flat JSON
  object" test, and the negative control it would have had, are gone - the branch both tested is
  unreachable (`RawSetupCall.params: toml::Table` guarantees a table before conversion ever runs,
  and a table always serialises as a map); no test under that name is written, and none under
  another name is written to pass by a different route to the same claim.
- **Added in its place (Amended 2026-12-21, point 2):** a `[[setup]]` table whose params carry a
  non-finite float (`NaN`, `+inf`, `-inf`) is refused at load time, naming the scenario's own path,
  the call's own method, the value's own key path, and that it is a non-finite float - not
  silently converted to JSON `null`. A table whose params carry a TOML datetime is refused the
  same way, naming the kind as a datetime - not silently converted to an object keyed on the
  `toml_datetime` crate's own private marker field. A table whose params carry an infinity nested
  inside an array inside a table is refused the same way, naming that nested key path (for
  instance `args.1` for the second element of an `args` array). An ordinary value of each kind
  this format must still carry - a string, an integer, a finite float, a boolean, an array of
  strings, a nested table - loads without refusal, converting to the exact JSON
  `serde_json::to_value` already gives it today, the same shape that reaches `main.rs`'s `call()`
  helper unchanged - this is the positive case the refusals above are checked against, so a walk
  that refuses too eagerly is caught here too, not only a walk that refuses too little. What a
  64-bit integer at its own extremes (`i64::MIN`, `i64::MAX`) does is stated, not merely tested:
  `serde_json::to_value` carries any `i64` through as the same integer with no loss, so neither
  extreme is refused - recorded here so a later reader does not wonder whether it was missed;
  this one needs no negative control, having no refusal to prove.
- Each refusal test above (the no-`call`-key test kept from the draft, and the three new non-
  finite-float/datetime/nested-infinity refusals) gets its own negative control, in the same test
  module, watched for the failure mode pull request 220's own review (finding 4) found - a control
  that passes by a route unrelated to the mechanism it claims to prove, not only "does it fail":
  with the required `call` field in `RawSetupCall` made optional by a scratch edit, the "no `call`
  key" test then wrongly passes; with the new walk's own non-finite-float/datetime check removed
  by a scratch edit, the three new refusal tests wrongly pass - each posted, then reverted. The
  ordinary-value test gets the opposite control: with the walk widened by a scratch edit to also
  refuse an ordinary value (for instance, any float at all, finite or not), that test wrongly fails
  - posted, then reverted - proving it depends on the walk permitting ordinary values, not on
  something already true regardless of the walk.

**Execution tests owed, against a real server of the tool's own (the same proof shape task 09's
own fixture uses - `just capture-scenario`, this tool's only real entry point; `crates/app/
CLAUDE.md`'s own note that neither `cargo test` nor `cargo build` executes the example, so there
is no way to prove this except by actually running it):**

- A new scenario fixture (for example `crates/app/scenarios/setup-calls-split.toml`, distinct from
  `split-three-panes.toml`, which stays with task 03) whose `[[setup]]` splits the tab's one pane
  once or twice before the timeline. `main.rs` gains one assertion, run immediately after the
  setup loop and before `pane.attach`, reading `pane.list` against `tab_target` and asserting the
  pane count matches what the fixture's own setup calls should have produced - proving the calls
  ran, in order, before the window or the first frame exist, not merely before the first *sampled*
  frame.
- A negative control for that assertion: with the setup loop itself disabled by a scratch edit
  (for instance, iterating an empty slice instead of `&scenario.setup`), the same fixture's pane
  count assertion fails, naming the mismatch - proving the assertion really depends on the
  mechanism having run, not on something else already true of a fresh session. Restore, re-run,
  passing again - both runs posted on the pull request per `.claude/skills/testing/SKILL.md`.
- A second new scenario fixture (for example `crates/app/scenarios/setup-call-fails.toml`) naming
  a `[[setup]]` call the server is certain to refuse (for instance `pane.split` against a target
  that does not exist). Running it fails loudly with the panic message specified above, naming the
  call and the server's own error - posted on the pull request.
- A negative control for that one: the same fixture with the bad call's target corrected to a real
  one (a scratch edit to the TOML file, not the Rust code) completes without panicking - showing
  the failure above was really about that call being invalid, not a bug in the loop itself that
  would panic regardless of what the call named. Restore the bad target, re-run, confirm it fails
  again the same way; both runs posted.

**Byte-for-byte proof that a scenario naming no `[[setup]]` table is unaffected - read the
methodology mistake pull request 220's own review found before repeating it.** That review found
the pull request's own "existing scenarios unaffected" claim false, not because anything had
actually changed for a one-pane scenario on that branch, but because its own comparison
(`PIL.ImageChops.difference(a, b).getbbox() is None` on a decoded RGBA image) only ever compared
the alpha channel - uniformly 255 in every still - making the check vacuous. This task touches
nothing in `crates/app/src` at all, so there is no mechanism by which an existing scenario's own
output could move; the proof is still owed properly, not skipped because the risk looks low:
decode every existing scenario's still, both before and after this task's own final commit, as
full RGBA buffers (`Image.convert("RGBA").tobytes()` or equivalent, compared for exact equality -
never `getbbox()` alone, and never alpha-only), and post the result. A SHA-256 match of the raw
PNG files is a stronger and simpler form of the same proof, if it holds; if it does not (a
content-preserving encoder choice, the same benign gap that review found elsewhere), fall back to
the decoded-pixel comparison and say so.

**Not R11, and not task 09 (`capture-mid-scenario-mutation`).** Spec `R11` is, by its own words,
"a new step kind... that issues one such call against the server *mid-scenario* and resumes the
existing wait/sample machinery afterward" - reachable only once the timeline has started, already
cut as its own task (09, plan step 8, not yet built) with its own, separate proof. This task's own
mechanism never runs after the timeline starts, has no step kind of its own at all (a `[[setup]]`
table, not a `[[step]]` one), and uses the tool's first, control connection, never the harness's
own second "wait" connection task 09's mid-scenario step blocks on. Checked against `spec.md`
directly: no requirement names a pre-timeline setup mechanism as its own checkable thing - `R2`'s
own "Checked by" text assumes one already existed ("already possible today through the driver's
own one-time setup calls"), found false by task 03's own builder, which is why this task exists -
so this task delivers no requirement of its own (`delivers: []`, above), the same as tasks 25 and
26, split from the same step for the same reason. Task 03, built on top of this one, is still what
delivers R2-R4.

## Amended 2026-12-21 (orchestrator, standing in for the owner)

**(1) The two conversion panics this task asked for are unreachable, and are not carried over.**
Verified two ways, before this task is built: a throwaway test in `scenario.rs`, run under
`just test -p steg-app` and reverted before this amendment's own commit, converted a
`toml::Table`, a `NaN`, a positive and a negative infinity, and a parsed `toml::value::Datetime`
through `serde_json::to_value`; and reading the pinned crate itself. `crates/app/Cargo.toml`
pins `toml = "=0.8.23"`; `Cargo.lock` resolves that `toml`'s own `toml_datetime` dependency to
`0.6.11`. `toml::Table` is `pub type Table = Map<String, Value>` (`toml` 0.8.23's own
`src/table.rs`), and `Map<String, Value>`'s own `Serialize` (`src/map.rs`) always opens
`serializer.serialize_map(...)` - a `toml::Table` always serialises as a map, never anything
else, so `serde_json::to_value(toml::Value::Table(...))` is always `Value::Object`, and the
draft's "conversion fails" and "params are not a table" panics are both unreachable from any
scenario file: `RawSetupCall.params: toml::Table` already guarantees a table before conversion
ever runs. No test is written for either branch, under this name or another, and neither panic
is carried over.

The conversion is written with no dead branch for this case: a small function matching every
`toml::Value` variant - the workspace's own `wildcard_enum_match_arm = "deny"` (root
`Cargo.toml`) refuses a `_` arm here regardless - with the table/map arm's own invariant stated
once, in one comment: the field's type (`toml::Table`) guarantees it, and a table serialises as
a map. Its `Result` is handled the way this example's own existing code, and the workspace's own
`unwrap_used = "deny"`, already treat a case the type system rules out elsewhere in this file: an
`.expect("...")` naming the invariant, never a new `#[allow]` and never a bare `unwrap`.

**(2) The real gap: a set-up call must send what the file says, or the scenario refuses to
load.** Observed directly, with the same throwaway test: a non-finite float (`NaN`, `+inf`,
`-inf`) converts through `serde_json::to_value` to `Null` - silently, with nothing in the JSON
saying a value was ever dropped. A `toml::value::Datetime` converts to a JSON object carrying
the crate's own private marker key, observed as
`{"$__toml_private_datetime": "1979-05-27T07:32:00Z"}` - that key, `pub const FIELD: &str =
"$__toml_private_datetime"`, is `toml_datetime` 0.6.11's own `src/datetime.rs`, `#[doc(hidden)]`,
meant for the `toml` crate's own round trip through its own `Serializer`, never for a caller's
JSON. Neither failure is loud; both would reach `main.rs`'s `call()` helper as a value the
scenario's own file never named.

`Scenario::load` walks each `SetupCall`'s own params, before conversion, depth-first through
every nested table and array, and fails - naming the scenario's own path, the setup call's own
method, the failing value's own key path (dot/index-joined, for instance `program.1` or
`env.TERM`), and the kind of value found - on a `toml::Value::Float` that is not finite or a
`toml::Value::Datetime`, at any depth. Every other `toml::Value` variant (string, integer,
boolean, finite float, array, table) converts exactly as `serde_json::to_value` already gives it,
unchanged - the walk and the conversion are naturally one pass, not two, over the same recursive
match the no-dead-branch rule in point 1 already asks for.

**(3) Why.** The same reason the task already gives for a failing set-up call reaching the
server: a capture that silently sends something other than what its scenario says - a `null`
where the file named `NaN`, a marker-keyed object where it named a date - produces evidence
nobody can trust.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Why this is not split further, and why it is sized 3

Sized 3: a typical task, not a trivial one - a new TOML-parseable type, a load-time conversion
with its own failure modes, a call loop with substitution logic, and a failure-reporting wrapper,
each needing its own test, against a real server for the execution half. Not a 5: the shape is
already drafted and working on pull request 220's own branch (adapted, not invented), the
decisions this task's own text had to make (what a call may name, where it runs, how a failure is
reported, what "unknown key" and "wrong type" mean for this format) are each made above, and the
only real unknown - whether `main`'s own `tab_target` already suits the substitution without a
second variable - was checked directly while writing this task, not left open. One task, not
split further: the parser, the loop and the failure-reporting wrapper are three faces of one
small capability, none of which proves anything reviewable on its own (a parser for a field
nothing calls; a loop with no parser behind it) - the same shape task 09's own single-task sizing
already took for the sibling, mid-scenario capability.

## Done when

- `scenario.rs`'s `Scenario` carries a `setup: Vec<SetupCall>` field, built from a scenario
  file's `[[setup]]` tables, each naming an API method and its own flat parameters.
- `main.rs` issues every one of a loaded scenario's `setup` calls, in the scenario's own file
  order, after the session and its one tab exist and before the tool's own `pane.attach` call and
  before the headless window is created - confirmed by reading the diff, not assumed.
- `"$tab"` and `"$last_pane"` each substitute correctly in a call's own `target` parameter -
  `"$tab"` to the current tab, `"$last_pane"` to the pane the most recent setup call resolved or
  created (or the tab's one original pane, before any setup call has run).
- A setup call's own failing reply fails the scenario with a panic naming that call's own index,
  its method, and the server's own error - never a hang (bounded by the existing `CALL_DEADLINE`)
  and never a silent continue.
- `Scenario::load`'s conversion of a `[[setup]]` table's params to JSON has no unreachable branch
  and panics for no case of its own kind (Amended 2026-12-21, point 1) - confirmed by reading the
  diff, not assumed.
- Every parsing test named above exists and passes (Amended 2026-12-21, points 1-2): a valid
  section; a section naming no `call` key, refused at load time; a section whose params carry a
  non-finite float, refused at load time, naming the scenario's path, the call's own method, the
  key's own path and that it is a non-finite float; a section whose params carry a datetime,
  refused the same way, naming the kind as a datetime; a section whose params carry an infinity
  nested inside an array inside a table, refused the same way, naming that nested key path; a
  section of only ordinary values (string, integer, finite float, boolean, array of strings,
  nested table) loading and reaching `SetupCall.params` as the same JSON `call()` would send -
  each run under `just test -p steg-app` (the example's own `test = true` already makes this run
  its `#[cfg(test)]` modules). No test exists under the withdrawn "params do not convert to a
  flat JSON object" name, and none under another name passes by that route. What a 64-bit integer
  at its own extremes does is stated in the task's own text and confirmed in the pull request,
  not merely tested.
- Each refusal test above has its own negative control, and the ordinary-value test has the
  opposite control, posted the same way, watched for the failure mode pull request 220's review
  (finding 4) found - a control that passes by a route unrelated to the mechanism it claims to
  prove, not only "does it fail."
- Every execution test named above exists, is run against this task's own real throwaway server
  via `just capture-scenario`, and is posted on the pull request with its own negative control:
  the pane-count assertion proving the calls ran before the window/first frame, and the
  failing-call assertion proving a bad call fails loudly and names itself.
- Every existing capture scenario's own still is captured before and after this task's final
  commit and compared by decoded RGBA pixels (or a SHA-256 match of the PNG files, falling back to
  decoded pixels if that does not hold), never by an alpha-only check - and found identical, posted
  on the pull request. `echoed-keys.toml` is named explicitly among them.
- The pull request states plainly that this mechanism is not R11 and not task 09's own
  mid-scenario step, and why (the paragraph above, restated in the pull request's own words).
- `just test` passes (it selects the affected crates itself; this change must select `steg-app`),
  posted on the pull request.
