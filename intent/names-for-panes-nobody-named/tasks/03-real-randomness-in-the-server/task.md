---
kind: task
step: 3
delivers: []
depends: [02-generated-names]
size: 3
---
# Task: server: wire a real randomness source into Runtime

## What to build

This is plan step 3: groundwork with no requirement number of its own. `name::mint` is already
fully proven by the previous task's kernel-only tests with `FixedRandom`/`DefaultRandom`; R4 is
already delivered by that task. This task only wires a *real* source into the running server so
it gets varied names in production rather than `DefaultRandom`'s own deterministic sequence.

**No new dependency anywhere.** Before writing anything, run the licence and dependency checks
`just check` runs, and prefer what is already in the tree - this task builds entirely from
`std`, and should need no `Cargo.toml` or `boundaries.toml` edit at all.

New `crates/server/src/random.rs`:

```
pub struct RealRandom { seed: std::collections::hash_map::RandomState, counter: std::sync::atomic::AtomicU64 }
```

`Default for RealRandom` builds a fresh `RandomState::new()` (seeded from the OS once - the one
place in this whole intent that touches real entropy) and a zero counter.
`impl steg_kernel::RandomIndex for RealRandom`: `below` does `let i =
self.counter.fetch_add(1, Ordering::Relaxed); let mut hasher = self.seed.build_hasher();
i.hash(&mut hasher); (hasher.finish() as usize) % n`.

`crates/server/src/config.rs::ServerConfig` gains `pub random: Arc<dyn steg_kernel::RandomIndex>`,
defaulted in `Default for ServerConfig` to `Arc::new(crate::random::RealRandom::default())` (the
same shape `launcher` already has), and a placeholder line in the hand-written `Debug` impl
(`"<dyn RandomIndex>"`, mirroring `launcher`'s own placeholder).

`crates/server/src/runtime/mod.rs::Runtime::new` gains a fifth parameter, `random: Arc<dyn
steg_kernel::RandomIndex>`, used to build `State.tree` with `Tree::new_with_random(random)`
instead of `Tree::new()`.

Every existing `Runtime::new(...)` call site gains this argument: the one production call site
(`crates/server/src/listen.rs`'s `run`, passing `config.random.clone()`, beside
`config.launcher`) and the test call sites across `crates/server/src/connection.rs`,
`runtime/events.rs`, `runtime/start.rs`, `runtime/mod.rs`'s own tests, `runtime/attach.rs`,
`runtime/input.rs`, `runtime/lifecycle.rs` (including its own separately-duplicated
`stop_tests` module, per this crate's existing style) and `runtime/close.rs`. Add one shared
test default, `TEST_RANDOM`, to `crates/server/src/runtime/testing.rs` beside `TEST_GRACE`/
`TEST_TICK` - a tiny `Arc<dyn RandomIndex>` test double with the same `AtomicUsize`-counter
shape `name::DefaultRandom` uses (the kernel's own `FixedRandom`/`DefaultRandom` fakes are
`#[cfg(test)]`-private to `steg-kernel` and cannot cross the crate boundary). Give
`lifecycle.rs`'s own `stop_tests` module its own identical copy, matching this crate's existing
duplication style for `login`/`TEST_GRACE`/`TEST_TICK` there.

**This is the single largest mechanical-churn task in this intent by call-site count (around
three dozen), none of it behaviourally interesting** - every test call site is a one-line
addition of `TEST_RANDOM.clone()` (or `stop_tests`'s own copy). This is why it is sized 3, not
5 or 8: there is no unknown here and nothing to split, only a repetitive, low-risk edit repeated
many times. `ServerConfig.launcher` already established that a new "outside world" dependency
`Runtime::new` needs is threaded this way in this codebase, not hidden behind a global.

No product-spec passage describes `Runtime::new`'s own parameters, so there is no spec edit for
this task.

Needs a server restart (new binary). No app change, no CLI change, no wire change.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `crates/server/src/random.rs::RealRandom` is built entirely from `std`
  (`std::collections::hash_map::RandomState` plus an `AtomicU64` counter) - no new dependency
  added to `steg-server` or `steg-kernel`, confirmed by running `just check`'s licence and
  dependency checks before and after.
- `random.rs`'s own unit test proves `below(n)` always returns a value `< n` across many calls
  and is not the same value every time (a statistical check: a handful of calls with `n` in the
  thousands, asserting at least two distinct values).
- `ServerConfig.random` exists, defaulted via `Default` to `RealRandom`, with a `Debug`
  placeholder matching `launcher`'s own.
- `Runtime::new` takes `random` as its fifth parameter and builds `State.tree` with
  `Tree::new_with_random(random)`; every call site - production and test - is updated,
  including `lifecycle.rs`'s separate `stop_tests` module copy.
- A shared `TEST_RANDOM` test double exists in `runtime/testing.rs` and is used by every test
  call site outside `stop_tests`, which has its own identical copy.
- `just check-packages` (or the `just check` step that builds and tests `steg-server` alone)
  passes with `RealRandom` wired through `ServerConfig::default()`.
- No negative control is owed for `below(n) < n`: it is an ordinary unit test of near-pure
  computation (a statistical check over many calls), which the testing skill exempts - say so
  on the pull request rather than leaving the omission unexplained.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
