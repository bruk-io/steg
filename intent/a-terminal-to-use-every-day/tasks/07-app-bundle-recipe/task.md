---
kind: task
step: 7
delivers: [R1]
size: 2
---
# Task: the app bundle recipe (build-app)

## What to build

No dependency on any other task.

Add `build-app` to the `justfile` (`build` is already on `tools/src/steg_tools/recipes.py`'s
`ALLOWED_VERBS`, so `check-recipes` passes with no change there): `cargo build --release` for
both `steg-app` and `steg`; assemble `target/release/steg-app.app/Contents/MacOS/
{steg-app,steg}` and a minimal `Info.plist` (`CFBundleExecutable: steg-app`, a bundle
identifier, `CFBundleName: steg`) written inline via a heredoc, the same shape
`capture-gallery`'s own inline bash already uses (lines 255-...); no icon (doc-10 already puts
one out of scope); no signing (Q2, answered: built locally, unsigned, for this machine only).
Copy the finished bundle to `~/Applications/steg.app`, making that folder first if it does not
exist (`mkdir -p`). `crates/app/src/startup.rs`'s own `resolve_binary` (lines 117-131) already
finds `steg` beside its own binary with no new environment variable - this recipe only has to
place both binaries side by side for that to work; do not change `resolve_binary`. Send the
recipe's own output through `steg-quiet`, the same as every other check recipe.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `just build-app` runs with no error.
- `ls target/release/steg-app.app/Contents/MacOS/` shows `steg-app` and `steg` side by side, and
  the same bundle has been copied to `~/Applications/steg.app` (the worker's own check, run
  without opening the bundle).
- `just check` passes on this task's own branch.
- Bruk opens the copy in `~/Applications` from the Dock or by name from Spotlight and a window
  opens - his own check, not run by the worker.
