---
kind: plan
---
# Plan: Workers can record the app's look without a window

## Files that change

- Cargo.toml
- crates/app/Cargo.toml
- crates/app/src/main.rs
- crates/app/src/terminal_element.rs
- crates/app/src/client.rs
- crates/app/src/startup.rs
- crates/app/src/keys.rs
- crates/app/src/model.rs
- crates/app/src/lib.rs (new)
- crates/app/src/clock.rs (new)
- crates/app/examples/headless_smoke.rs (new)
- crates/app/examples/capture_scenario/main.rs (new)
- crates/app/examples/capture_scenario/scenario.rs (new)
- crates/app/examples/capture_scenario/sampler.rs (new)
- crates/app/examples/capture_scenario/wait.rs (new)
- crates/app/scenarios/echoed-keys.toml (new)
- crates/app/scenarios/cursor-dissolve.toml (new)
- crates/ui/Cargo.toml
- crates/ui/gallery/main.rs
- boundaries.toml
- deny.toml
- justfile
- tools/src/steg_tools/recipes.py
- tools/src/steg_tools/shipped_features.py (new)
- tools/src/steg_tools/workspace.py
- tools/pyproject.toml
- tools/tests/unit/test_shipped_features.py (new)
- .claude/rules/app.md
- .claude/skills/testing/SKILL.md
- crates/ui/CLAUDE.md
- docs/decisions/decision-11 - The-apps-components-are-built-on-GPUI-directly-in-a-package-of-their-own.md

## Order of work

### Step 1: Amend decision-11

Its own pull request, containing nothing else - the repository's rule for decision records
(C1). Two sentences change, word for word:

- Context, the `gpui-kit` paragraph's last sentence, "steg pins the published `gpui` crate at
  0.2.2." becomes "steg pinned the published `gpui` crate at 0.2.2 when this was decided; it
  now pins a commit of Zed's own repository instead, never the published crate
  (`intent/record-the-app-without-a-window`'s spec, R9)."
- Consequences, the last bullet's second clause, "or finding that the published `gpui` crate
  is not kept up, which is a question about which GPUI to build on and is separate from
  components. Whether the published crate is kept up was not checked when this was decided."
  becomes "or finding that the published `gpui` crate is not kept up, which is a question
  about which GPUI to build on and is separate from components - this trigger was hit:
  `intent/record-the-app-without-a-window`'s spec (R9) found the published crate did not carry
  the off-screen drawing a capture tool needs, and the workspace now pins a commit of Zed's own
  repository instead, not the published crate."

Nothing else in the decision changes: the decision itself (components built on GPUI directly,
no `gpui-kit`, `steg-ui` a package of its own) is untouched. Lands before or with Step 2 (C1);
nothing in Step 2 depends on it landing first, since `boundaries.toml` and `.claude/rules/app.md`
are edited directly in Step 2 regardless of this record's own wording.

### Step 2: Move GPUI to a pinned commit of Zed's own repository
- delivers: R9, R10, R11

Root `Cargo.toml`: replace `gpui = { version = "=0.2.2" }` with a git dependency on
`zed-industries/zed`, `rev = "d01b134cddf5e4f71964deb2d6f81cdb38fcf1e7"` (commented `# v1.29.3`),
`default-features = false` (drops `wayland`/`x11`/`windows-manifest`, no-ops on macOS). Add a
second workspace dependency, `gpui_platform`, same `rev`, `default-features = false, features =
["font-kit"]` - a real crate in the same monorepo (TASK-1.154's own finding: `gpui`'s own
`Cargo.toml` names it as a `[dev-dependencies]` member), holding `current_platform`/
`current_headless_renderer`/`application()`, none of which `gpui` re-exports itself. Comment
states the provenance (a git dependency on Zed's own repository, never the `gpui-pre` registry
republish) and why `font-kit` is explicit (off by default at every level of the chain; turns on
real system font matching, the one thing in this move most likely to change how text looks -
carried to this step's own proof below, since nobody here can look at a window to confirm it).

`crates/app/Cargo.toml`, `crates/ui/Cargo.toml`: add `gpui_platform.workspace = true` to
`[dependencies]`. `crates/app/src/main.rs`, `crates/ui/gallery/main.rs`: their one
`Application::new()` call each becomes `gpui_platform::application()` - `Application::new()`
does not exist at the pinned commit; `gpui_platform::application()` is upstream's own
`Application::with_platform(current_platform(false))` wrapper. Every other `gpui::` symbol
either file imports needs confirming present and public at the pinned commit before relying on
it (TASK-1.154's plan already did this for the exact symbol list both files import; re-confirm
against this rev, not assumed carried over unchanged).

`boundaries.toml`: `[steg-ui]` and `[steg-app]` each add `gpui_platform` to `allow`, with their
own reason. `[steg-ui]`'s existing reason ("gpui is the one external dependency... decision-11")
is reworded in this same step (C2) to name both dependencies, since adding a second one makes
the old sentence inaccurate the moment this step lands - the reword is a configuration edit, not
authority over decision-11 itself (Step 1 is that). `.claude/rules/app.md`'s line "`gpui` is
pinned to an exact version in the workspace's root `Cargo.toml`" becomes "...pinned to an exact
commit..." (C3) - one word, no change to what the rule means (changing the pin is still its own
change, never a side effect of another one). `crates/ui/CLAUDE.md`'s gallery section and the
`capture-gallery` recipe's own comment in `justfile` both currently say GPUI 0.2.2 "has no way to
read a window's pixels except through OS-level screen capture" - false the moment this step
lands, since the pinned commit is the one that added `HeadlessAppContext` for exactly that (C5).
Reword both to say plainly that the gallery stays on OS-level `screencapture` by design (it shows
every component state, not a running session - unrelated to what this intent's capture tool
needs), not because the GPUI it builds on cannot do otherwise.

`deny.toml`: no entry is added without running the real check first (below) and finding a gap;
the `CC0-1.0` entry's own comment ("hexf-parse, via gpui's renderer") is re-checked against the
real resolved graph and reworded or dropped if `hexf-parse` is no longer in it, never the allow
entry itself changed without the same confirmation.

This step touches the root `Cargo.toml`, `boundaries.toml` and `deny.toml` - all three are in
`steg-affected`'s own `GLOBAL_FILES` - so `just test`'s own selection is `all`; say so plainly in
this step's own evidence rather than claim a narrower one.

`crates/app/Cargo.toml` also gains a second, narrow proof of R11's own isolation mechanism,
carried over from the old plan rather than invented fresh: a `[dev-dependencies]` entry naming
the same `gpui_platform`, `features = ["test-support"]`, and one `[[example]] name =
"headless_smoke" path = "examples/headless_smoke.rs"`. `crates/app/examples/headless_smoke.rs`
(new): opens an unshown (`show: false`) window through `gpui_platform`'s headless app context,
paints a solid-coloured square, reads the pixels back with `capture_screenshot`, and asserts
them against the known colour - its only job is proving the dependency-kind isolation
(`test-support` reaches only `[dev-dependencies]` plus this one `[[example]]`, never
`[dependencies]` or `[build-dependencies]`) works at all, before Step 5's much larger harness
relies on the same mechanism. Run once as `cargo run --example headless_smoke -p steg-app`, a
one-off command outside `just` - not its own recipe, since it proves nothing a person or CI runs
again: `just check`'s own `lint` step already compiles it on every run, and Step 3's standing
`just check-shipped-features` is the real, repeated proof of the mechanism it demonstrates here
once.

**Explicit checks this step runs for real, each named in the spec as previously only a spot
check or a probe (C8) - stop and report rather than improvise past a failure:**

- The pinned commit audit: `crates/gpui/src/app/headless_app_context.rs` diffed byte-for-byte
  against the same file at the commit that introduced it, and `git fetch --shallow-since`
  confirming that commit is a real ancestor of this rev - both already done once (TASK-1.154);
  redo them against the exact rev this step pins, since that is what actually lands, not assumed
  carried over.
- `cargo deny check licenses` run for real against steg's own full workspace (the old plan's own
  run was a two-crate probe). If anything is rejected, resolve it by narrowing features first;
  never by widening `deny.toml`'s allow list without the same reasoning every existing entry
  carries. A rejection that doesn't resolve this way is reported, not worked around.
- `just check-boundaries` run for real against the new git dependency (the old plan only read
  `steg_tools.affected.crates_from_metadata`'s own source and a separate scratch probe, finding
  it keys on `cargo metadata`'s `d["name"]` and never reads `d.get("path")`, so a git source
  looks like a registry one to it - confirm this holds against the real resolve, not the probe).
  If `steg-boundaries` does not cope, report it rather than loosen the tool.
- Negative control for R10: temporarily drop `"Apache-2.0"` from `deny.toml`'s `allow` list,
  rerun `cargo deny check licenses`, record the failure naming the `gpui*` packages directly,
  restore the list, record the passing run again.

R11's own first half has no recorded negative control yet in this step - `just
check-shipped-features`, the tool a control needs, is Step 3's own deliverable. This step's
proof is narrower: `cargo run --example headless_smoke -p steg-app` captures the known colour,
and `crates/app/Cargo.toml`'s two new edges (`[dependencies]` with no `test-support`,
`[dev-dependencies]` with it) are reviewable directly in the diff. Step 3's recorded control is
what turns this into a standing, automated proof.

**What this step does not, and cannot, prove:** turning `font-kit` on changes how text is
shaped and rendered - real system font matching, off by default today - and nobody building
this step can open a window to look at it (rule 6 of this brief; `.claude/rules/app.md`). This
step's own proof is confined to: it compiles, it links, the licence and boundaries checks pass,
and every existing test still passes. The first time anyone sees the app's own look after this
move is Step 5's images, once pull requests 99 and 101 carry them (Step 7) - and even those
images are of the scenario tool's own headless renderer, not a person looking at a real window.
Whether `font-kit` changed anything enough to matter stays genuinely unconfirmed by this plan;
it is Bruk's to look at whenever he next runs the app by hand.

### Step 3: `just check-shipped-features`
- delivers: R12

New `tools/src/steg_tools/shipped_features.py`: reads `cargo metadata --no-deps` (through
`tools/src/steg_tools/workspace.py`'s existing `cargo_metadata` helper), finds `steg-app`'s and
`steg-ui`'s own package entries, and fails if any *declared* dependency edge whose `kind` is
`None` (normal) or `"build"` - never `"dev"` - names `test-support` in that edge's own
`features` list. A plain function over the metadata dict, no `cargo` call inside it, unit-tested
the same way `steg_tools.boundaries`'s own `feature_violations` already is. New
`tools/tests/unit/test_shipped_features.py`: hand-built `cargo metadata` package dicts - a
normal edge with the feature fails, the same edge moved to `kind: "dev"` passes, no edge at all
passes. `tools/pyproject.toml` gains `steg-shipped-features =
"steg_tools.shipped_features:main"` under `[project.scripts]`. `justfile` gains
`check-shipped-features` (verb `check`, already on `steg-recipes`' allowed list), run through
`{{quiet}}` the same way `check-boundaries` is, and added to `check:`'s own recipe list.

Negative control, at the final head, with Step 2's own `headless_smoke` example as the only
thing on the dev-dependency edge so far: temporarily move `test-support` from
`crates/app`'s `[dev-dependencies]` edge onto its `[dependencies]` edge, rerun `just
check-shipped-features`, record the failure naming `gpui_platform` and the edge kind, revert,
record the passing run again.

### Step 4: The cursor dissolve reads its phase from a clock the app owns
- delivers: R8

New `crates/app/src/clock.rs`: a `pub trait Clock { fn now(&self) -> std::time::Instant; }` and
a `pub struct SystemClock;` whose one `impl Clock for SystemClock` calls `std::time::
Instant::now()` - nothing else. `crates/app/src/terminal_element.rs`: `CursorFadeState` gains a
`clock: Rc<dyn Clock>` field; its four `Instant`-reading sites (the spec's own list) change:
`Default`'s `Instant::now()` and `show_whole`'s `Instant::now()` become `self.clock.now()`;
`paint_cursor`'s focus-regain re-target (`fade_state.cycle_started_at = Instant::now()`)
becomes `fade_state.clock.now()`. The phase read in `paint_cursor_fade`,
`cycle_started_at.elapsed()`, needs its own change, not a drop-in replacement: `Instant::
elapsed()` always calls the real `Instant::now()` internally, no matter what `cycle_started_at`
holds, so it can never be made to read a controlled clock. It is replaced with a plain
subtraction instead, `fade.clock.now().saturating_duration_since(cycle_started_at)`, pulled out
as a small pure function, `fraction_through_cycle(now, cycle_started_at, cycle) -> f32`,
replacing the inline `.elapsed().as_secs_f32()` and the cycle-seconds division together. This
function is unit-testable with two plain `Instant` values a known `Duration` apart - no `Clock`
and no window involved. `cursor_fade_state()`
gains a `clock: Rc<dyn Clock>` parameter threaded through from its one caller.
`crates/app/src/main.rs`'s one call site becomes `terminal_element::cursor_fade_state(Rc::new
(clock::SystemClock))` - the shipped app's own behaviour: `SystemClock::now()` always returns
the real `Instant::now()`, so the dissolve reads exactly the same wall clock it does today,
through one more trait call. `CursorFadeState`'s existing `Default` impl (used by this file's
own unit tests) keeps working by defaulting to `Rc::new(SystemClock)`.

Tests: the new `fraction_through_cycle` function against known `(now, cycle_started_at, cycle)`
triples (a pure function, no window, no `Clock`). A second test gives `CursorFadeState` a small
fake `Clock` (a `Cell<Instant>` the test sets directly) and shows `show_whole`/the focus-regain
branch read that fake's value rather than drifting with real time - the point a test against
`SystemClock` alone could never pin down, since it would need the test itself to control real
elapsed time.

**What this step does not, and cannot, prove:** that the dissolve looks and behaves exactly as
it does today (R8's own claim for the shipped path) is shown by the arithmetic being unchanged
- the same subtraction, now reached through one trait call that still only ever returns
`Instant::now()` - and by the tests above, not by any image: nothing in this plan's own proof,
including Step 7's images, ever exercises the wall-clock `SystemClock` path, since every
scenario in Steps 5 and 6 drives the dissolve through a scenario-controlled clock on purpose. A
live run by a person is the only way to see this path, and this plan does not schedule one.

### Step 5: The harness, `just capture-scenario`, and the echoed-keys scenario
- delivers: R1, R2, R3, R4, R5, R6, R7, R11

New `crates/app/src/lib.rs`: the module declarations and the `AppWindow` struct/impls that
`main.rs` holds today move here, `AppWindow` becomes `pub`, and `main.rs` becomes a thin
wrapper - a `pub fn run()` in `lib.rs` holds today's `fn main()` body (the `gpui_platform::
application()` call, opening the window, `cx.activate(true)`), and `main.rs` itself becomes
`fn main() { steg_app::run(); }`. `pub mod clock;` is added alongside the rest. This is the one
surface an example target can reach, and it must stay exactly that - the same surface `main.rs`
itself already calls - not a wider one opened for the tool's own sake (R11's own second half,
re-proved by this step once the harness is real, not just Step 2's narrow `headless_smoke`).

The harness needs one capability `main.rs` does not: a scenario-chosen pane program (R4), never
`$SHELL`. Confirmed directly, not guessed: the public API already carries this as a plain
`"program"` argv parameter on `session.new` (`crates/server/src/program_param.rs`'s
`program_from_request` - present names `Program::Command`, absent falls back to `Program::
Shell`, "the login shell"). Recommended default: widen, not add. `AppWindow::new` and
`startup::spawn`/`startup::run` each gain one more plain parameter, `program: Vec<String>`
(empty keeps today's behaviour, the login shell, unchanged), threaded through to the one
`session.new` call inside `startup::run`. `AppWindow::new` also gains the `clock: Rc<dyn Clock>`
parameter Step 4 calls for, so `apply_startup_result`'s own `cursor_fade_state(...)` call can
pass it on. `main.rs`'s `run()` passes `(Vec::new(), Rc::new(clock::SystemClock))` - its own
call site, unchanged in effect. Because both functions keep `main.rs` as a real caller, with the
scenario's own values supplied only from the example, this does not open "a module or function
whose only caller is the example target" (R11's own wording); it widens two functions `main.rs`
already calls.

**Explicit check this step must settle before writing the harness around it - stop and report
if it cannot be met, rather than add a new accessor "for the tool's own sake" (R11):** R6's
bounded wait needs the harness to tell when the pane's own echoed output has actually reached
the model, not merely that *some* repaint notification fired - `on_key_down`'s own `cx.notify()`
fires immediately on every key, before any echo arrives, so counting notifications alone is not
enough to avoid capturing a stale frame. One candidate that would need no new accessor on `AppWindow` at all: the harness opens its own,
second `steg_sdk::Connection` attached to the same pane, and waits on that connection's own
`ScreenUpdate` stream directly - the same public sdk API `startup.rs` already calls, nothing new
in `crates/app/src`. This depends on whether the server permits a second attachment to the same
pane at all (`crates/server/tests/attach.rs` is where that would show, not confirmed by this
plan); verify it before relying on it, rather than reading `Model`'s own already-`pub` `rows()`/
`cursor()` through a new accessor on `AppWindow` whose only caller would be the example. Carried
from the old plan, still unconfirmed (C8):
whether `steg-sdk` already exposes a bounded content-wait primitive, or the harness waits on
`AppWindow`'s own notification stream directly (`Entity::next_notification`/`cx.
background_executor().timer(...)` raced against it, the same shape `schedule_fade_wake` already
uses) - read the real sdk surface before building either.

New `crates/app/scenarios/echoed-keys.toml`: an explicit pane program that echoes each line it
receives (never `$SHELL`), a scripted timeline that sends arrow keys (left, right, up, down) and
backspace as key sequences, each followed by a wait on the model holding that key's own effect,
with a quiet wait (nothing sent) somewhere in the middle to prove the sampler still produces more
than one frame across it (R5). This one scenario does double duty: it is the harness's own proof
(a real pane behind a real pty, real motion, nothing timed by the pane program itself) and it
proves pull request 99 (R7's first half - the dissolve is R7's second half, Step 6).

New `crates/app/examples/capture_scenario/` (`main.rs`, `scenario.rs`, `sampler.rs`, `wait.rs`):
`scenario.rs` parses a scenario's `.toml` into the program/argv, the sampling interval (default
100ms, overridable per scenario) and the scripted timeline - a new dev-dependency on a
TOML-parsing crate (`toml`, with `serde`'s `derive` feature) in `crates/app/Cargo.toml`, each
with its own `boundaries.toml` reason as a dev-dependency (`steg-boundaries` reads every
dependency kind alike, dev included - TASK-1.154's own finding). `sampler.rs` advances the
scenario's own clock (Step 4's `Clock`, held by a scenario-only implementation that lives here,
in the example, never in `src/`), samples a frame at the fixed interval across every wait (not
only at each step's own boundary), writes the step-boundary stills to
`target/scenarios/<name>/<step>.png` and the full ordered sequence to `target/scenarios/<name>/
recording.gif` - via the `image` crate's own GIF encoder. Confirm, before declaring a direct
dev-dependency on `image` for this: which version is already resolved transitively through
`gpui_platform`'s `test-support` chain (the old plan found `HeadlessAppContext`'s own
`RgbaImage` already pulls it in), and declare that exact version so nothing new enters the
licence graph - if it does not resolve to an already-allowed one, stop and report rather than
widen `deny.toml`. `wait.rs` is the bounded wait itself (above), with its own fixed bound so a
stuck scenario fails loudly within it (R3) rather than hanging. The scenario's own throwaway
home directory and socket follow the existing convention this repository already uses for an
isolated server in a test (`crates/steg/tests/support/mod.rs`'s `ScopedTempDir`/
`scoped_socket_path`, reused by `server_start.rs`'s own autostart tests) - confirmed as the
right shape to reuse, not invented fresh (C8); deleted on drop, same as there.

`justfile`: a new recipe, `capture-scenario name:` (verb `capture`, already on `steg-recipes`'
allowed list since TASK-1.91 - no change needed there, nor in `tools/src/steg_tools/recipes.py`
itself), running `cargo run --example capture_scenario -p steg-app -- "{{name}}"` through
`{{quiet}}`. Never part of `just check`, the same reason `capture-gallery` isn't - `just check`'s
own `lint` step (`--all-targets --all-features`) already compiles and lints the example, proving
it builds, not that it runs correctly.

`.claude/skills/testing/SKILL.md`: the general rule on where a UI pull request's image comes
from ("taken from the built app and not from a design or a mock-up") is the rule C4 names as
going stale the moment this tool exists for `crates/app`'s own terminal view - reworded, using
the old plan's own drafted wording, to: a UI pull request's image (and, for motion, its
recording) comes from `just capture-gallery` for a component shown in the gallery, or from
`just capture-scenario <name>` for the app's own running terminal view, never from a worker
launching the app or capturing the screen. (This rule lives in a skill file, not an accepted
spec document, so C4's stop condition does not apply; doc-17 R124 itself is left exactly as
written, per C4 and per "change nothing outside this plan" - Bruk still decides separately
whether R124's own wording wants its own follow-up.)

Negative controls recorded at the final head, each traced to its own mechanism (not merely
described):

(a) Remove the bounded wait (R6): capture with no yield point at all between sending a key and
capturing, so the executor never runs the task that would apply the echo to the model - a
deterministic pre-key frame every time, by construction, not by timing luck (a version that
still yields once, even through `run_until_parked`, can pass by accident and proves nothing -
avoid that shape).
(b) Remove the fixed-interval sampling (R5): revert to one frame per scripted step only; the
quiet wait step then yields exactly one frame instead of several.
(c) Re-run `just check-shipped-features` (R11, reaffirmed) now that the real runner exists
alongside Step 2's `headless_smoke`, not only that narrow example - still passing, named here so
a reviewer does not look for Step 2's own control a second time believing nothing changed.

Two-run byte-identical check (R2): run `just capture-scenario echoed-keys` twice, diff every
still and the recording byte-for-byte - same bytes both times. Code review, alongside (a)-(c):
grep the new example code for `NSWindow`/`CGWindowID`/`screencapture`/`NSPasteboard`/`CGEvent` -
none should appear (R1).

### Step 6: The cursor dissolve as a capture scenario
- delivers: R2, R7

New `crates/app/scenarios/cursor-dissolve.toml`: a scripted timeline through a full dissolve
cycle - idle cycles with nothing sent, a key press, a loss and regain of focus, and the cursor
resting over a character - driven by Step 4's own clock seam and Step 5's own harness; no new
code in `crates/app/src` or the example beyond what Step 5 already built, since the clock is
already a seam and the harness already parses a scenario, waits on real pane output, and samples
on a fixed interval. This completes R7 (the first scenario, Step 5, proved pull request 99; this
one proves pull request 101).

Proof: the two-run byte-identical check (R2), for this scenario specifically, the same way Step
5 ran it for `echoed-keys`. The reviewer's own side-by-side judgement against the engineer's hand
recording of pull request 95 (the old plan's own AC#3 for this scenario) is not this step's own
proof - it is the review of pull request 101 itself, once Step 7 attaches this scenario's
recording to it.

### Step 7: Pull requests 99 and 101 merge `main` and carry their images
- delivers: R13

No file in this repository's own tree changes for this step; it is operational, against the two
already-open pull requests elsewhere. Each merges `main` (now carrying every step above) into
its own branch, the ordinary way any branch gains new work, never rebuilt against an old commit.
Pull request 99 then runs `just capture-scenario echoed-keys` and attaches the stills and
recording to its own description, per `.claude/skills/testing/SKILL.md`'s reworded rule (Step
5); pull request 101 does the same with `just capture-scenario cursor-dissolve`. Neither comes
from a live run of the app.

## Risks

- **C6, restated against this ordering:** Step 2 is kept to the smallest cut that lands R9-R11's
  first half, exactly so it can merge before the daily terminal's own first task starts touching
  `crates/app`. If it still runs long - the first real clone of `zed-industries/zed` alone is
  roughly 546 MiB and 210 seconds on a cold cache, the old plan's own finding - the daily
  terminal's planning is Bruk's to start in parallel rather than block on this landing, per the
  intent's own constraint that this work must not block it.
- **Step 5 is the largest step by far, essentially all of the old TASK-1.151's own scope** (the
  harness, the scenario format, the recipe, and the proof scenario) plus part of R7. If, once a
  task is cut from it, the harness and the echoed-keys scenario read as two separable pieces of
  work, split them rather than force one task to cover both - the plan's own ordering does not
  require them to be one task, only that the scenario format and the recipe exist before Step 6
  can start.
- **The R6/R11 tension, named above, is the step's own real open design risk**, not a detail:
  the bounded wait needs to read the attached model's real content, and R11 (as the spec states
  it, not only as `check-shipped-features` mechanically checks it) asks for no accessor whose
  only caller is the example target. Step 5 names this as a check to settle, not a decision made
  here; if it cannot be settled without a new accessor, that is reported, not quietly built.
- **Nothing in this plan ever visually confirms either R8's "looks exactly as it does today" for
  the shipped wall-clock path, or whether turning on `font-kit` (R9) changed how the app's text
  renders.** Both are stated as unproved by this plan's own steps (Steps 2 and 4), not glossed
  over; a person's own live run is the only way either is actually seen, and none is scheduled.
- **C8's remaining unverified items**, each now an explicit check inside the step that depends on
  it rather than an assumption: the pinned-commit audit and the full-workspace licence run (Step
  2); whether `steg-sdk` already exposes a bounded content-wait primitive, and whether the
  throwaway-home/socket convention already in `crates/steg/tests/support/mod.rs` is enough as it
  stands (Step 5).
- A new TOML-parsing dev-dependency and a direct dev-dependency on `image` (Step 5) each need
  their own `boundaries.toml` reason and must resolve to versions already inside the allowed
  licence graph; if either does not, that is reported rather than `deny.toml` widened to fit it.
- Renaming or rewording anything in `docs/decisions/decision-11` beyond the two named sentences
  (Step 1) would be a second, undeclared change to an accepted decision record on a branch meant
  to carry only that one amendment; `asdlc branch check` on that branch, and a reviewer reading
  the diff against the two quoted sentences, are both what catches it.

## Proof

- R1: `just capture-scenario echoed-keys` (Step 5) writes stills and a recording with nothing on
  screen; a grep of the new example code for `NSWindow`/`CGWindowID`/`screencapture`/
  `NSPasteboard`/`CGEvent` finds nothing.
- R2: the same recipe run twice (Step 5) and `just capture-scenario cursor-dissolve` run twice
  (Step 6), each diffed byte-for-byte across every still and the recording.
- R3: negative control (a) (Step 5) shows the bounded wait fails loudly within its bound rather
  than hanging; the recipe itself needs no person watching it (code review: no prompt, no
  permission grant requested anywhere in the new example).
- R4: `crates/app/scenarios/echoed-keys.toml` (Step 5) itself, reviewable directly - an explicit
  program and argv, never `$SHELL`; the throwaway home/socket construction in
  `crates/app/examples/capture_scenario/` reviewed against `crates/steg/tests/support/mod.rs`'s
  own convention.
- R5: negative control (b) (Step 5) - removing the fixed-interval sampler drops the quiet wait's
  own step from several sampled frames to one.
- R6: negative control (a) (Step 5).
- R7: `echoed-keys.toml`'s own scripted keys (left, right, up, down, backspace) and its recording
  (Step 5) prove pull request 99; `cursor-dissolve.toml`'s own timeline and its recording (Step
  6) prove pull request 101 - both scenarios exist and run only through `just capture-scenario`,
  never a live run.
- R8: `fraction_through_cycle`'s own unit tests and the fake-`Clock` test (Step 4), both run
  through `just test` (this step's own change to `crates/app` selects `steg-app`); the sentence
  in this plan's own Step 4 and Risks naming what is not visually proved.
- R9: the root `Cargo.toml`'s own `gpui`/`gpui_platform` entries and their comment (Step 2),
  reviewable directly; `just check-packages` builds and tests `steg-app` and `steg-ui` alone,
  against the pinned rev - the same step that also compiles the gallery binary.
- R10: `just deny` and `just check-boundaries` both passing at the final head (Step 2), each with
  its own new `boundaries.toml` entry's reason reviewable; the recorded negative control for R10
  (Step 2) naming the `gpui*` packages by name on the failing run.
- R11: `cargo run --example headless_smoke -p steg-app` (Step 2) captures the known colour, with
  `test-support` only on `crates/app`'s `[dev-dependencies]` edge, reviewed by eye against this
  step's own negative control; `just check-shipped-features` (Step 3) passing once it exists, and
  passing again (Step 5, control (c)) once the real harness exists alongside it; no module or
  function added whose only caller is the example target, per Step 5's own explicit check.
- R12: `tools/tests/unit/test_shipped_features.py` (Step 3) passing under `just test-tools`;
  the recorded negative control (Step 3) naming `gpui_platform` and the edge kind on the failing
  run; `just check`'s own recipe list naming `check-shipped-features` (`grep -n
  check-shipped-features justfile`).
- R13: pull requests 99 and 101 (Step 7) each merging `main` and each carrying an image (and,
  for 101, a recording) from `just capture-scenario`, attached to its own description per
  `.claude/skills/testing/SKILL.md`'s reworded rule (Step 5).

All requirements together: `asdlc document check` and `asdlc branch check` print nothing on this
branch; `just check` passes at the final head of Step 2 onward (Step 2's own note above on what
it does, and does not, prove still holds).
