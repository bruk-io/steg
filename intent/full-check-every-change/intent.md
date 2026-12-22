---
kind: intent
author: Bruk Habtu
---
# Intent: A much better way to run targetted tests

## Problem

The requester's own words: "We need a much better way to run targetted tests."

The headline number behind that, in plain words: inside the one `just check` run every change pays for, four test invocations of the `steg-server` crate - run regardless of what changed, as part of the per-package step - take eight to nine minutes of an eleven-to-thirteen-minute run, on every run, whatever changed, including a change that touches no code at all.

The orchestrator's own context, given to the requester before he said this: a day of work is expensive partly because each builder runs the full `just check` (about fifteen minutes) two or three times per task, since a formatting fix, a merge of `main`, or a one-line change invalidates the last run; with three builders, the runs queue for two check slots and load-sensitive tests fail falsely, causing more re-runs; and every reviewer and negative control pays a build as well. The requester has also decided that local checks, not CI, are the merge gate, because GitHub's macOS runners have been cancelling jobs before they start.

What I read and measured against that, to put numbers on it rather than my own impression:

- `just check` runs fifteen steps (`justfile`): a format check, a lint, five fast Python checks (boundaries, shipped features, foundations, foundations' public surface, design pages), a licence check, `test`, `check-packages`, the tools' own tests, the architecture model, and three more fast Python checks (recipe names, UI levels, UI colours). `test` is the only one of those fifteen that is scoped to the diff: `tools/src/steg_tools/affected.py` diffs against `origin/main` and prints `all`, `none`, or the `-p` flags for the crates that changed and whatever depends on them. `check-packages` is not scoped at all - it always builds and tests all six workspace crates one at a time, plus six more feature-gated test runs that exist only inside it (`steg-sdk --features local-socket`; `steg-server --features race-fixture`, `--features pty-race-fixture`, `--features accept-backoff-fixture`; `steg --features fixtures`), regardless of what changed. `lint` is also unscoped: `cargo clippy --workspace --all-targets --all-features`. A heavy cargo step (build, test, or clippy) first takes one of a small number of machine-wide slots (`STEG_CHECK_SLOTS`, default 2), so several builders' heavy steps queue behind each other - this is the queuing the requester described.
- Five of the last green CI runs (all within the last two days) show `just check` itself taking eleven to thirteen minutes on a warm cache; on a push to main, `just test-all` adds roughly two and a half more minutes on top of that. Reading the per-step timings out of two of those runs' own logs (one pull-request run, one push-to-main run), the same four steps dominate both times: `check-packages`'s unconditional tests of `steg-server` (its own suite, plus the three feature-gated reruns) together take about eight to nine minutes - a bit over three quarters of the whole `just check` run - on every single run, whatever changed. Every other step, including every other package's own build and test, finishes in well under a minute.
- I ran `just check` once myself, in my own worktree, from a completely cold `target/` directory. It took about ten minutes wall-clock, and it had to wait for a free check slot first, because two other agents' builds already held both of this machine's slots at that moment (the machine's one-minute load average was in the low teens while I measured). Once it got a slot, most individual steps were comparable to or faster than the CI numbers above, including the four dominant `steg-server` runs (about seventy to seventy-five seconds each this time) - this machine's own pre-seeded cache of the vendored Zig engine's packages, not a true from-scratch Zig build, is almost certainly why: a comment already in `tools/src/steg_tools/quiet.py`, written for an earlier task, records that no CI run it sampled ever saw that Zig/`ghostty-vt` build step take more than about six seconds.
- `just show-affected` (read, then confirmed by making each change in my own worktree and reading its real answer, not guessed): a change confined to `crates/kernel` selects the three crates that depend on it (`steg-kernel`, `steg-server`, `steg`); a change confined to `crates/steg` selects only itself; a change confined to `crates/app` selects only itself; a change to a document under `intent/` selects `none`. None of this reaches `check-packages` or `lint`, so even the smallest of these diffs still pays for the full, unscoped three-quarters of the run measured above.
- There is no `just` recipe for running one named test in one crate - only two recipes name a specific test, and both exist for a named load-sensitive test's own control run, not as a general tool. To run one test today, a builder has to go around `just` entirely, straight to `cargo test -p <crate> <test name>`, which skips `steg-quiet`'s slot limit, timeout, and log capture. Measured on my own worktree, warm, right after the cold run above finished: re-running one already-passing `steg-kernel` test with nothing changed took under a second once the tree was truly warm; touching one file in that crate and re-running that same one test took about a second, recompiling only `steg-kernel` itself. One wrinkle found while measuring this: the very first such run, immediately after `just check` finished with nothing changed since, still took thirty-two seconds and recompiled `steg-kernel` and the vendored `ghostty-vt`/`ghostty-vt-sys` crates it links - `check`'s own `lint` step builds with `--all-features` and a plain `cargo test` does not, and cargo's own build fingerprinting treats those as different builds, so finishing `just check` does not leave the tree warm for every way of touching it afterwards.
- Disk: across the five worktrees on this machine right now, each one's own `target/` directory is independently between about five and nine gigabytes, built from the same `Cargo.lock`. What is actually shared already - the downloaded crate registry outside any worktree (about 1.8 gigabytes), and the vendored Zig package tarballs `justfile` seeds into each worktree's own cache - is not what is duplicated; it is specifically the compiled object code in each worktree's own `target/` that a new agent's first build has to produce again from nothing.
- The existing intent `load-sensitive-tests`, already on `origin/main` (confirmed there, not assumed from the file merely being present in a fresh worktree), already names twelve tests that fail only because of what else is running alongside them (real sockets, ptys, and timing bounds raced against machine load), not because of how much a check costs or how finely it can be scoped - a different problem from this one, though the two interact: anything that changes how much runs at once, or how often a given test actually runs, changes the odds that one of those twelve gets unlucky. Of the two tests the orchestrator was told were seen on 2026-12-21, one (`steg-sdk`'s `connects_without_spawning_when_a_listener_is_already_bound`) is already one of that intent's twelve, with its own reading that, read at its source, it does not actually wait on anything. Only the other (`steg-server`'s `attach_reports_a_cursor_only_delta_when_only_the_blink_request_changed`, confirmed at `crates/server/tests/attach.rs`, the same file two of that intent's twelve already come from) is not yet named there. Both belong with that intent's twelve, not with this one. That intent's own "out of scope" line already draws the boundary that matters here, in the requester's words: "GitHub's own runner shortages (jobs that never start), and making the checks faster (a shared build cache is a separate idea)." The shared-build-cache idea is recorded there, as something that intent declined to cover itself - not a new finding of mine, and not yet its own intent anywhere in this repository.

## Proposed outcome

The orchestrator gave four of these to me as examples of the shape of outcome wanted, and asked me to propose outcomes from what I measured - so every line below except the last is mine, following that example, not his own proposal.

- A builder can run exactly the tests a change can affect, and trust the answer. (my proposal, following the orchestrator's example)
- A document-only change runs no crate's build or test step at all, not only the `test` step that already skips it today. (my proposal, following the orchestrator's example, sharpened against what I measured: `just show-affected` already answers `none` for a document-only change, but `check-packages` and `lint` run their full, unscoped work regardless, so the change still costs the same `just check` as any other does today)
- The loop of changing one line and re-running the one test it affects costs about a second on a warm tree, not minutes - measured today at under a second with nothing changed and about a second with one file touched, both in a single crate (`steg-kernel`). (my proposal, from what I measured; see Q3 - the requester should say whether that is the number to hold the work to, since a cold tree or a different crate could measure differently, and since "warm" itself needs a clearer definition - see Q3)
- A second agent's first build on this machine does not start from nothing. (my proposal, following the orchestrator's example)
- Nothing merges without the full set of checks having passed at the head at least once. (the orchestrator's own words, stated as what must stay true, not offered as an example - also carried below as a constraint)

## Affected users and systems

- Every builder and reviewer agent working in this repository.
- The orchestrator, who waits on each of them.
- The requester, whose day of work this costs.
- The checks themselves: `justfile`'s `check` and `test` recipes, `tools/src/steg_tools/affected.py` and `quiet.py`, the five worktrees' own `target/` directories, and the CI workflow that currently mirrors `just check` on every pull request.

## Constraints

- No check the gate runs today is weakened, skipped for a diff it could in fact affect, or made to check less than it does now.
- Nothing merges without the full set of checks having passed at the head at least once.
- No number in the proposed outcome above is held as a requirement until the requester has confirmed or changed it (see Q3).

## Open questions

### Q1: Is a shared build cache across the worktrees on this machine acceptable, given the disk it would need?

Each worktree's own `target/` is already five to nine gigabytes; a cache meant to be reused across worktrees would need to hold at least that much, shared, on top of whatever each worktree still needs of its own. The requester's choice.

The orchestrator's own lean, not the requester's answer: a shared cache for compiled output across worktrees is worth its disk, provided one agent's build cannot corrupt or invalidate another's.

### Q2: May the gate skip a step that a given diff cannot affect, or does "no weakening" rule that out too?

`check-packages` and `lint` are the two steps measured above as unscoped - together, the large majority of a run's cost - while `test` already is scoped. Narrowing `check-packages` and `lint` to what a diff can affect, the same way `test` already is, would look to a builder exactly like the weakening the requester has ruled out even though it changes nothing about what gets checked for a change that reaches it. The requester's choice, for the spec to carry forward if still open.

The orchestrator's own lean, not the requester's answer: scoping `check-packages` (its per-package builds and its feature-gated reruns) and `lint` to what a diff can affect is not the weakening the requester ruled out, provided the full, unscoped set has passed once at the exact head before a merge. The constraint as the requester stated it is about what the merge gate checks before it lets a merge through, not about what every intermediate run along the way checks.

### Q3: Is "about a second" on a warm tree the number to hold this to, or does the requester want something looser or tighter?

I measured one case, in one crate, on one machine, under today's load. A cold tree, a different crate, or a heavier test could measure differently, and the mismatch found above - where finishing `just check` does not leave the tree warm for a plain `cargo test` afterwards - means "warm" itself needs a clearer definition before a number can be held as a requirement.

The orchestrator's own lean, not the requester's answer: the number to hold to is one named test, after a one-file change, on a tree that has already been built once by any recipe - seconds. On that reading, the fingerprint mismatch found above, where a `lint` build made with all features does not warm the tree for a plain `cargo test` build, is itself part of the problem this intent should fix, not only a wrinkle found while measuring it.
