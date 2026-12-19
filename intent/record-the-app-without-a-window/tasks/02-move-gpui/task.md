---
kind: task
step: 2
delivers: [R9, R10, R11]
size: 5
---
# Task: Move GPUI to a pinned commit of Zed's own repository

## What to build

Plan step 2, delivering R9, R10, R11. Sized 5: it swaps the whole project's GPUI dependency for a git source, touches every one of `steg-affected`'s `GLOBAL_FILES` at once (so `just test`'s own selection is `all`, not a narrower one), and carries three checks the old board's plans only ever spot-checked or probed (the pinned-commit audit, a full-workspace licence run, and whether `steg-boundaries` copes with a git dependency source) that this task must now run for real. It is not split: the dependency swap, the boundary and licence edits, and the proof that they all still pass are one indivisible change - splitting the Cargo.toml edit from the checks that validate it would leave an unreviewable half-state. It must land first and alone, before task 04 and task 05 touch `crates/app`, per the plan's own ordering ("the GPUI move lands first, alone").

Edit the root `Cargo.toml`: replace the `gpui = { version = "=0.2.2" }` workspace dependency with a git dependency on `zed-industries/zed`, `rev = "d01b134cddf5e4f71964deb2d6f81cdb38fcf1e7"` (comment it `# v1.29.3`), `default-features = false`. Add a second workspace dependency, `gpui_platform`, same `rev`, `default-features = false, features = ["font-kit"]`. Comment both: the provenance (a git dependency on Zed's own repository, never the `gpui-pre` registry republish - only Bruk may choose that fallback) and why `font-kit` is explicit (off by default at every level of the chain; turns on real system font matching, the thing in this move most likely to change how text looks - this task cannot confirm that visually, see below).

Edit `crates/app/Cargo.toml` and `crates/ui/Cargo.toml`: add `gpui_platform.workspace = true` to `[dependencies]`. Edit `crates/app/src/main.rs` and `crates/ui/gallery/main.rs`: their one `Application::new()` call each becomes `gpui_platform::application()` (`Application::new()` does not exist at the pinned commit; `gpui_platform::application()` is upstream's `Application::with_platform(current_platform(false))` wrapper). Before relying on it, confirm every other `gpui::` symbol either file imports is still present and public at this exact rev - do not assume it carries over unchanged from an earlier audit.

Edit `boundaries.toml`: add `gpui_platform` to `[steg-ui]`'s and `[steg-app]`'s own `allow` lists, each with its own reason. Reword `[steg-ui]`'s existing reason (today: "gpui is the one external dependency... decision-11") to name both dependencies - this reword is a configuration edit, not authority over decision-11 itself (that is task 01's job, and this task does not depend on it).

Edit `.claude/rules/app.md`: change "`gpui` is pinned to an exact version in the workspace's root `Cargo.toml`" to "...pinned to an exact commit..." - one word only; the rule's meaning (changing the pin is its own change, never a side effect of another one) does not change.

Edit `crates/ui/CLAUDE.md`'s gallery section and the `capture-gallery` recipe's own comment in `justfile`: both currently say GPUI 0.2.2 "has no way to read a window's pixels except through OS-level screen capture" - false the moment this task lands, since the pinned commit adds `HeadlessAppContext` for exactly that. Reword both to say the gallery stays on OS-level `screencapture` by design (it shows every component state, not a running session - unrelated to what this intent's capture tool needs), not because the GPUI it builds on cannot do otherwise.

Edit `deny.toml` only if the real check below finds a gap: the `CC0-1.0` entry's own comment ("hexf-parse, via gpui's renderer") must be re-checked against the real resolved graph and reworded or dropped if `hexf-parse` is no longer in it - never change the allow entry itself without that same confirmation.

Add, as a second, narrow proof of R11's isolation mechanism (carried from the old board's plan, not invented fresh): a `[dev-dependencies]` entry on `crates/app/Cargo.toml` naming the same `gpui_platform`, `features = ["test-support"]`, and one `[[example]] name = "headless_smoke" path = "examples/headless_smoke.rs"`. New `crates/app/examples/headless_smoke.rs`: opens an unshown (`show: false`) window through `gpui_platform`'s headless app context, paints a solid-coloured square, reads the pixels back with `capture_screenshot`, and asserts them against the known colour. Its only job is proving this one dependency-kind isolation (`test-support` reaches only `[dev-dependencies]` plus this one `[[example]]`, never `[dependencies]` or `[build-dependencies]`) works at all, before task 05's larger harness relies on the same mechanism. Run it once as `cargo run --example headless_smoke -p steg-app` - this is a deliberate, named exception to the "project commands only through `just`" standing limit below, because this one-off proves nothing a person or CI runs again (`just check`'s own `lint` step already compiles it every run; task 03's standing `just check-shipped-features` is the real, repeated proof). Do not make it a `just` recipe.

**Explicit checks this task must run for real - stop and report rather than improvise past a failure:**

- The pinned commit audit: diff `crates/gpui/src/app/headless_app_context.rs` byte-for-byte against the same file at the commit that introduced it, and confirm with `git fetch --shallow-since` that commit is a real ancestor of this rev. Redo this against the exact rev this task pins - do not treat an earlier audit against a different rev as still valid.
- `cargo deny check licenses`, run for real against steg's full workspace (not a two- or three-crate probe). If anything is rejected, resolve it by narrowing features first; never by widening `deny.toml`'s allow list without the same reasoning every existing entry carries. A rejection that does not resolve this way is reported, not worked around.
- `just check-boundaries`, run for real against the new git dependency (not a read of `steg_tools.affected.crates_from_metadata`'s source, and not a separate scratch probe). If `steg-boundaries` does not cope with a git dependency source, report it rather than loosen the tool.
- Negative control for R10: temporarily drop `"Apache-2.0"` from `deny.toml`'s `allow` list, rerun `cargo deny check licenses`, record the failure naming the `gpui*` packages directly, restore the list, record the passing run again.

Because this task touches the root `Cargo.toml`, `boundaries.toml` and `deny.toml` - all three in `steg-affected`'s own `GLOBAL_FILES` - `just test`'s own selection is `all`; say so plainly in this task's evidence rather than claim a narrower one.

**What this task does not, and cannot, prove:** whether turning `font-kit` on changes how text is shaped and rendered. Nobody building this task may open a window to look at it. This task's own proof is confined to: it compiles, it links, the licence and boundaries checks pass, and every existing test still passes. Say this plainly in the task's evidence; do not claim more.

Standing limits on this task, as on every task in this intent: do not launch the app in a window; do not inject keyboard or mouse input; do not capture the screen or touch the clipboard; run project commands only through `just`, never cargo directly - except the one named exception above (`cargo run --example headless_smoke -p steg-app`, a one-off, never a recipe); never run Zig by hand or edit `third_party/`; never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- The root `Cargo.toml`, `crates/app/Cargo.toml`, `crates/ui/Cargo.toml`, `crates/app/src/main.rs`, `crates/ui/gallery/main.rs`, `boundaries.toml`, `.claude/rules/app.md`, `crates/ui/CLAUDE.md` and `justfile` carry the edits above, reviewable directly in the diff.
- `cargo run --example headless_smoke -p steg-app` captures the known colour; `crates/app/Cargo.toml` shows `gpui_platform` on `[dependencies]` with no `test-support` feature and on `[dev-dependencies]` with it.
- The pinned-commit audit, the full-workspace `cargo deny check licenses` run, and the real `just check-boundaries` run against the git dependency each complete and are recorded, or this task stops and reports exactly which one did not resolve.
- The R10 negative control is recorded: the failing run naming the `gpui*` packages, then the passing run after restoring `deny.toml`.
- `just deny` and `just check-boundaries` both pass at this task's final head.
- `just check` passes, with the evidence noting that `just test`'s selection was `all` because of the global files touched.
- `asdlc document check --root <worktree>` and `asdlc branch check --root <worktree>` print nothing on this task's branch.
