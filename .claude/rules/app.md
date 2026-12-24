---
paths:
  - "crates/app/**"
---
# The app

Applies to code in crates/app.

- What this package is, what it may depend on and how to test it: `crates/app/CLAUDE.md`.
- `gpui` is pinned to an exact commit in the workspace's root `Cargo.toml`. Changing the pin
  is its own change, never a side effect of another one.
- How the app looks and behaves is the design artifact, and `docs/spec/doc-10 - Spec-app.md`
  says which page is the source for what. Do not invent a colour, a size or a motion.
- `crates/app/src/main.rs` cannot open a window in a test run, so what can be decided without a
  window is a plain function tested without one.
- A pull request that changes what the app draws shows one to five stills of the result, and a
  recording only when the change is motion. Run only the capture scenarios the change can affect
  (`.claude/skills/testing/SKILL.md`).
