---
kind: spec
---
# Spec: Workers can record the app's look without a window

## Requirements

### R1: `just capture-scenario <name>` writes stills and a recording with nothing on screen

For a named scenario, one recipe writes still images and, when the scenario has motion, a
recording of the app's own terminal view, with no window shown on the screen, no keyboard or
mouse input injected into the operating system, no OS-level screen capture, and no clipboard
use, on the machine it runs on.

### R2: Two runs on the same machine give byte-identical images

Running `just capture-scenario <name>` twice on the same machine, against the same scenario,
writes the same stills and the same recording, byte for byte. Whether a second machine
reproduces the same bytes is not claimed here (see C7).

### R3: The recipe runs with nobody at it

`just capture-scenario <name>` needs no person to grant a permission, type a credential, or
watch it run. A scripted wait that cannot resolve (R6) makes the recipe exit non-zero within a
bound, rather than hang.

### R4: A scenario is data, and shows nothing personal

A scenario is a TOML file under `crates/app/scenarios/`. It names an explicit pane program and
its fixed arguments, never `$SHELL` or the person's login shell; a throwaway home directory and
local socket the tool creates for its own run and deletes afterwards; and a scripted timeline of
steps (a key sequence, a wait, a focus change) read against the tool's own clock, never the wall
clock. Because the program, the home and the socket are never the person's own, a still or a
recording never shows anything from a real session.

### R5: Frames are sampled on the tool's own clock, across every wait

While a scenario runs, the tool samples a frame at a fixed interval of its own clock (100 ms by
default, overridable per scenario), across every wait in the timeline, not only once at the end
of it. The still images are the frames at each scripted step's own boundary; the recording is the
full ordered sequence of every sampled frame across the whole scenario.

### R6: A frame is never sampled before the pane's real output has arrived

Before each sample, the tool waits on a bounded event tied to the pane's real output reaching the
app's own model - never a fixed sleep, and never a loop that polls. A wait that does not resolve
within its bound fails the scenario, loudly, rather than sampling a frame that doesn't yet
reflect what the pane sent.

### R7: The first two scenarios prove pull requests 99 and 101

The repository's first scenarios are: one in which a fixed pane program echoes input and the
scripted keys are arrow keys and backspace, so the cursor is seen to follow them (pull request
99); and one that runs the cursor dissolve through a full cycle, including a key press, a loss
and regain of focus, and the cursor resting over a character (pull request 101). Both run only
through `just capture-scenario`; neither comes from a live run of the app.

### R8: The cursor dissolve's phase reads from a clock the app owns

`CursorFadeState`'s phase stops being computed from `std::time::Instant` read directly, and is
computed instead from a clock the app owns. In the shipped app that clock reads the wall clock,
and the dissolve looks and behaves exactly as it does today. Under the scenario tool, the same
clock is set or held by the scenario, so the dissolve reaches the same phase at the same scripted
point on every run. This is the one product change the tool needs (Q1), and it is a seam in the
app's own code, not test-only code: the app ships with the same default it has today, through the
same code path a scenario drives.

### R9: GPUI comes from a pinned commit of Zed's own repository, not the published crate

The workspace's `gpui` dependency becomes a git dependency on `zed-industries/zed`, pinned by
commit to the commit tagged v1.29.3 (`d01b134cddf5e4f71964deb2d6f81cdb38fcf1e7`), in place of the
published `gpui = "=0.2.2"` from crates.io and never the `gpui-pre` republish. `gpui_platform`
becomes a workspace dependency alongside it, with its `font-kit` feature on. Every call site that
built the app by calling `gpui::Application::new()` calls `gpui_platform::application()` instead.

### R10: The licence and boundaries checks pass against the new dependency graph

`just deny` and `just check-boundaries` both pass against the workspace once GPUI moves, with
every new `boundaries.toml` entry carrying its own reason; nothing from any of Zed's GPL-licensed
crates enters the build.

### R11: The off-screen drawing capability reaches only a dev-dependency and an example target

GPUI's `test-support` feature, which carries the off-screen drawing the capture tool needs,
reaches `crates/app` only through a `[dev-dependencies]` edge and an `[[example]]` target; the
crate's `[dependencies]` and `[build-dependencies]` edges never name it. It is isolated this way
rather than by a second `[[bin]]` (a `[[bin]]` target only ever sees `[dependencies]`, so a
second one needing `test-support` would force the feature onto the edge the shipped binary shares)
or by a separate workspace crate (Cargo unifies features across every member `just build`'s
`cargo build --workspace` resolves in one invocation, so a sibling crate's own normal dependency
on `test-support` would still reach the `gpui_platform` instance `steg-app` links against). Beyond
that one feature edge, nothing the capture tool needs - the scenario runner, the scenario parsing,
the sampler - exists as code the shipped binary's own `[dependencies]` edge reaches: it lives in
the example target and in `crates/app/scenarios/`, and what `lib.rs` exposes for the example to
use is the same surface `main.rs` itself already calls, not a wider one opened for the tool's own
sake. Together with R12, this is what "the shipped app does not gain test-only code or features"
means, checkably: no feature edge (R11, R12) and no module or function whose only caller is the
example target.

### R12: A standing check, `just check-shipped-features`, refuses the shipped binary carrying `test-support`

`just check-shipped-features`, wired into `just check`, reads `steg-app`'s (and `steg-ui`'s) own
*declared* dependency edges - not the resolved build graph a `cargo build` invocation produces -
and fails if a `normal` or `build` edge names GPUI's `test-support` feature. It is a standing
check, not a one-off command: it runs every time `just check` runs, not only when the capture
tool is touched. Reading declared edges, rather than the resolved graph, is sufficient only
because of R11's own structure: `test-support` never sits on a normal dependency edge any package
shares with `steg-app`, so there is no resolver-unification leak for a resolved-graph check to
catch that a declared-edge one would miss.

### R13: Pull requests 99 and 101 gain the tool by merging `main`, not by being rebuilt

Pull requests 99 and 101 are open now, against commits before this tool exists. Neither is
rebuilt against an old commit to use it: each gains the tool, once this intent's work is on
`main`, the ordinary way any branch gains new work on `main` - by merging `main` into its own
branch.

## Design

### Ordering: the GPUI move lands first, alone

The GPUI move (R9-R12) is its own task, built and merged to `main` before the capture tool's own
harness (R1, R4-R7) or the dissolve's clock change (R8) start, and before the daily terminal's
own code touches `crates/app`. `.claude/rules/app.md` already says changing the GPUI pin is its
own change, never a side effect of another one; this ordering is that rule applied to two pieces
of work that would otherwise collide in the same files. See C6 for the risk this ordering doesn't
fully remove.

### Files this touches

Existing, read for this spec: the root `Cargo.toml` (the `gpui` workspace dependency),
`crates/app/Cargo.toml`, `crates/app/src/main.rs` (`Application::new()`),
`crates/app/src/terminal_element.rs` (`CursorFadeState`: `Instant::now()` at its `Default`
impl, at `show_whole()`, and at the focus-regain re-target in `paint_cursor`, plus the phase
read, `cycle_started_at.elapsed()`), `crates/ui/Cargo.toml`, `crates/ui/gallery/main.rs` (its
own `Application::new()` call), `boundaries.toml`, `deny.toml`, `justfile` (`capture-gallery`'s
own recipe and comment, read as context - see C5), and `tools/src/steg_tools/recipes.py`
(confirms `capture` is already an allowed recipe verb; no change needed there).

New, for the GPUI move: a second workspace dependency entry for `gpui_platform`;
`boundaries.toml` entries for `[steg-app]` and `[steg-ui]` allowing it, each with its own
reason; a Python tool backing R12's standing check, under `tools/src/steg_tools/`, reading
declared dependency edges off `cargo metadata`, with its own unit tests against hand-built
metadata, not a real cargo invocation; the recipe itself, `check-shipped-features`, folded into
`check:`'s own recipe list.

New, for the harness: `crates/app/src/lib.rs`, so an example target can reach `AppWindow` and the
rest of `main.rs`'s own machinery through the same public surface an external crate would see,
with `main.rs` becoming a thin wrapper over it; an `[[example]]` target in `crates/app` (exact
name is the plan's to choose) on the new `[dev-dependencies]` edge; `crates/app/scenarios/*.toml`
holding the scenario data (R4); a `justfile` recipe, `capture-scenario`, taking a scenario's name.

Any dependency the scenario format itself needs beyond `gpui_platform` - a TOML-parsing crate, for
instance - still needs its own `boundaries.toml` entry and reason as a dev-dependency, since
`steg-boundaries` reads declared dependencies and their features off every dependency kind alike,
and still goes through `just deny` like any other crate. This spec prices that cost; it does not
settle which crate.

### One scenario or two, for pull request 99

R7 asks for a scenario that proves pull request 99 (arrow keys and backspace, echoed) and R6's
own mechanism needs proving too, on a trivial scenario with motion and a real pane behind it.
Whether these are the same named scenario, or the harness carries its own small proof scenario
alongside pull request 99's, is a choice for the plan, not fixed here. Either way, a scenario
proving pull request 99's cursor movement exists in the repository once this work lands.

### What this does not change

The gallery (`just capture-gallery`, `crates/ui`) keeps capturing its own window through
OS-level `screencapture`. It shows every component in every state, not a running terminal
session, so it has no scenario, no scripted timeline and no pane to wait on; nothing in this
spec moves it to headless capture. See C4 and C5 for what its own documentation now says that no
longer holds.

## How each constraint in the intent is met

| Constraint | Met by |
|---|---|
| GPUI comes from Zed's own repository at one pinned commit. The `gpui-pre` republish is a fallback only Bruk can choose. | R9. |
| Nothing from Zed's GPL crates enters the build (`just deny` holds). | R10. |
| The spec documents (`docs/spec/`) and decision records (`docs/decisions/`) already accepted stay as they are; this intent's spec cites them and rewrites none. | This spec cites doc-10 R20, doc-17 R124, decision-10 and decision-11 without editing any of them; where one of them no longer holds, it is named under areas of concern (C1, C4) instead of fixed here. |
| Workers do not launch the app in a window, inject input, capture the screen or touch the clipboard on Bruk's machine. | R1. |
| The first cut of the daily terminal is being specified at the same time and changes the same app; this work must not block it. | The ordering decision (Design, "Ordering"): the GPUI move lands first and alone, so the daily terminal builds on the new GPUI rather than being rebased across it. See C6 for the risk that this only holds if the move itself lands quickly. |
| macOS only. | R9-R12 add nothing outside the macOS code paths `crates/app` and `crates/ui` already have; the capture tool draws through GPUI's own macOS renderer, headless, with no new platform branch. |

## Open questions from intent

### Q1: Is a change to the product wanted, so a scenario can drive the clock the cursor dissolve's phase is read from?
- answer: answered

Yes. The dissolve's phase takes its time from a clock the app owns and a scenario can drive; in
the shipped app that clock is the wall clock and behaviour is unchanged. R8 keeps the product
change as small as that: a seam in `CursorFadeState`, not test-only code reaching the shipped
app.

### Q2: Must the tool also run on GitHub's hosted runner, or is this machine enough for now?
- answer: answered

This machine is enough for now (R1-R3 are scoped to "the machine it runs on"). Nothing in the
design rules out GitHub's hosted runner later - the tool never asks for a screen-recording
permission or an interactive grant, which is exactly what stands in the way of running
`capture-gallery` there today. What is still unknown about the runner is carried to C7, not
settled here.

### Q3: Do pull requests 99 and 101 wait for this tool, or does Bruk record those two by hand meanwhile?
- answer: answered

They wait for the tool; their images are its first use (R7, R13).

## Areas of concern

### C1: Decision-11's own context is factually overtaken, and its own named reopening trigger is hit
- owner: Bruk

Decision-11's context says "steg pins the published `gpui` crate at 0.2.2"; after R9 that is no
longer true. Its own consequences name exactly the condition this intent responds to: "finding
that the published `gpui` crate is not kept up, which is a question about which GPUI to build on
and is separate from components. Whether the published crate is kept up was not checked when
this was decided." The decision itself (components built on GPUI directly, no `gpui-kit`,
`steg-ui` a package of its own) is untouched by this move - only that one sentence and that one
trigger. A decision record changes only by a pull request that contains nothing else, so this
spec names the gap rather than closing it. Bruk decides whether decision-11 gets a follow-up
record, or stands as accepted history with the current fact stated here instead.

### C2: `boundaries.toml`'s `[steg-ui]` reason goes stale the same way TASK-1.154's own plan found
- owner: Bruk

`[steg-ui]`'s reason reads "gpui is the one external dependency... (decision-11)"; adding
`gpui_platform` to that same package's allow list (R9, R10) makes the sentence inaccurate.
Rewording `boundaries.toml`'s own comment is a configuration edit the GPUI-move task can make as
part of its normal diligence - it is not a decision record. That a worker reworded a comment
citing decision-11 is not authority to amend decision-11 itself, which is the separate question
C1 raises. Bruk confirms the reworded reason and decides C1 on its own terms.

### C3: `.claude/rules/app.md` says GPUI is "pinned to an exact version"; after R9 it is pinned to an exact commit
- owner: Bruk

A git `rev` is exact, but it is not a version, so that rule's own wording goes stale in one word.
Its substance - "changing the pin is its own change, never a side effect of another one" - is
exactly the ordering decision this spec follows (Design, "Ordering"), so nothing about how the
rule is meant to be read changes, only its phrasing. This spec cannot rewrite a rule file; Bruk
decides whether the wording is worth a follow-up.

### C4: Doc-17 R124 calls the gallery "the source of the image a pull request that changes the interface must show"; for pull requests 99 and 101 that is no longer true
- owner: Bruk

Neither pull request's change appears in the gallery - the gallery shows component states, not a
running terminal session - and both now get their image from `just capture-scenario` (R1, R7).
The old plan (TASK-1.151) drafted rule wording for exactly this gap, as its own team-rule change
separate from the harness itself: "a UI pull request's image (and, for motion, its recording)
comes from `just capture-scenario <name>`, not a worker launching the app or capturing the
screen." This spec does not rewrite doc-17 or any rule; Bruk decides whether R124's wording, or a
line in the review policy, needs its own follow-up pull request, using that draft or another.

### C5: `capture-gallery`'s own comment, and `crates/ui/CLAUDE.md`, both state something R9 makes false
- owner: Bruk

Both say plainly that GPUI 0.2.2 has no way to read a window's pixels except through OS-level
screen capture, which is why CI only ever compiles the gallery and never runs it. Once GPUI
moves (R9), that is no longer true of the GPUI steg builds against: the pinned commit is the one
that added `HeadlessAppContext` for exactly this. This intent's own outcomes don't ask the
gallery to change - it answers a different need (every component state, not a running session) -
so this spec leaves `capture-gallery` on OS-level capture (Design, "What this does not change")
and does not rewrite the stale comment or the crate's `CLAUDE.md`. Bruk decides whether either is
worth correcting, and separately, whether the gallery should ever move to headless capture itself.

### C6: The ordering decision and the "must not block" constraint pull against each other if the move is slow
- owner: Bruk

The GPUI move landing first and alone (Design, "Ordering") is how this spec avoids rebasing the
daily terminal's own work across a GPUI change mid-flight. But if the move itself takes long to
build and merge, the daily terminal's own first task either waits on it (blocked, the outcome the
intent's constraint rules out) or starts anyway and risks exactly the rebase the ordering was
meant to avoid. This resolves only if the move is sized and sequenced to land fast; that sizing is
the plan's job, not this spec's, and Bruk is the one who can choose to let the daily terminal's
own planning start in parallel with the move if it turns out slow.

### C7: Reproducing the same bytes on another machine, and the hosted runner's own GPU support, are both unverified
- owner: Bruk

R2 is scoped to one machine on purpose: with `font-kit` newly turned on (R9), real system font
matching enters the picture, and nothing in the old plans checked whether that produces the same
bytes on a second machine. The same gap applies to Q2's own answer - nothing here rules out
GitHub's hosted macOS runner, but nothing confirms that its GPU and window server support GPUI's
headless renderer either; the old plan (TASK-1.151) named this as not established and still
needed, if and when Q2 is revisited. Bruk decides when that check is worth doing.

### C8: Several of the old plans' own findings were spot checks or probes, not the real thing, and are carried here as work the first tasks must check themselves
- owner: Bruk

- The audit of the pinned commit against upstream Zed was a spot check (a small number of files
  diffed byte-for-byte), not a full audit of the monorepo.
- The full-workspace `cargo deny check licenses` run (R10) was never actually executed by the old
  plans; they ran it only against a minimal two- or three-crate probe, not steg's real dependency
  graph.
- Whether `steg-boundaries` copes with a git dependency source (R10) was checked by reading the
  tool's own source plus a separate scratch probe project, not a run against the real workspace.
- Whether turning `font-kit` on (R9) changes how the app looks enough to matter was never
  confirmed by a live run of the app.
- Whether `steg-sdk` already exposes a bounded content-wait primitive the harness can reuse for
  R6, or the harness has to build its own against the model's own notification stream, was never
  confirmed.
- Whether the local-socket server's own autostart needs anything beyond the throwaway-home
  convention steg already uses elsewhere for live runs (R4) was never confirmed.

None of these were guessed at in this spec; each is named so the task that builds that piece
checks it for real, rather than treating the old plan's own account of it as already proven.
