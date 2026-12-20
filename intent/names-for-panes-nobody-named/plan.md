---
kind: plan
---
# Plan: Names for panes nobody named, and matching part of an id

## Decisions on the spec's own areas of concern

Made by the orchestrator standing in for Bruk (he delegated deciding these), recorded here
rather than left for a worker to guess:

- **C1, C2, C3, C5, C6: accepted as the spec resolved them.** No step below revisits any of
  these.
- **C4 (word lists):** two curated lists, about 100 words each (adjectives, nouns), plain
  lowercase ASCII, 3 to 8 letters, shipped as source in `crates/kernel`. On a collision the
  mint retries with a fresh pair up to 20 times (100×100 = 10,000 pairs; a single machine's
  open panes never approach a run of 20 consecutive collisions), then falls back to appending
  `-2`, `-3`, ... to the last pair tried until one is free - unbounded in principle, bounded in
  practice by the tree's own finite pane count. The lists are reviewed by eye on the pull
  request, not unit-tested word by word.
- **C7 (randomness):** the kernel gets a new, small trait, `RandomIndex`, with one method,
  `below(&self, n: usize) -> usize` (`&self`, not `&mut self` - the real implementation holds
  its state behind atomics so an `Arc<dyn RandomIndex>` stays trivially `Clone`, the same shape
  `ServerConfig::launcher: Arc<dyn ProgramLauncher>` already has). No new dependency anywhere:
  the server's real implementation is built entirely from `std` (`std::collections::hash_map::
  RandomState`, itself seeded from the OS once per process, plus an `AtomicU64` counter hashed
  through it) - `rand`/`getrandom` are already in `Cargo.lock` transitively, but never as a
  direct dependency of any steg crate, and adding one would need a `boundaries.toml` edit this
  plan has no reason to ask for when `std` already does the job.
- **C8 (fish):** the sigil is `@`. The step that lands it (Step 4) includes the bash/zsh test
  the spec's own Design section already ran by hand, as an automated kernel-level shell-safety
  note (it cannot literally invoke a shell from the kernel, which does no I/O - see Step 4), and
  records fish as checked from its documentation only. Not a blocker.
- **C9 (`STEG_PANE_NAME`):** not in this intent. No step touches `crates/server/src/env.rs`.
- **C10 (slices):** followed in the stated order, as Steps 1-8 below.

## Files that change

- crates/kernel/src/lib.rs
- crates/kernel/src/label.rs
- crates/kernel/src/error.rs
- crates/kernel/src/tree.rs
- crates/kernel/src/pane.rs
- crates/kernel/src/target.rs
- crates/kernel/src/name.rs (new)
- crates/server/src/dispatch/pane.rs
- crates/server/src/dispatch/lookup.rs
- crates/server/src/dispatch/kernel_error.rs
- crates/server/src/config.rs
- crates/server/src/random.rs (new)
- crates/server/src/runtime/mod.rs
- crates/server/src/runtime/testing.rs
- crates/server/src/runtime/lifecycle.rs
- crates/server/src/runtime/start.rs
- crates/server/src/runtime/events.rs
- crates/server/src/runtime/attach.rs
- crates/server/src/runtime/input.rs
- crates/server/src/runtime/close.rs
- crates/server/src/listen.rs
- crates/server/src/connection.rs
- crates/server/tests/dispatch/client.rs
- crates/server/tests/dispatch/tab.rs
- crates/server/tests/attach.rs
- crates/server/tests/pane_environment.rs
- crates/server/tests/events.rs
- crates/server/tests/pane_page.rs
- crates/server/tests/pane_send.rs
- crates/server/tests/pane_wait.rs
- crates/server/tests/pane_capture.rs
- crates/server/tests/routing.rs
- crates/sdk/src/description/methods/pane.rs
- crates/steg/src/cli/tree.rs
- crates/steg/src/cli/connect.rs
- crates/steg/tests/cli_output_formats.rs
- crates/steg/tests/cli_api_call.rs
- crates/steg/tests/cli_terminal_context.rs
- crates/app/src/startup.rs
- docs/spec/doc-2 - Spec-CLI.md
- docs/spec/doc-15 - Spec-domain.md
- docs/spec/doc-14 - Spec-wire-protocol.md
- docs/decisions/decision-12 - Pane-targets-an-at-sign-sigil-generated-names-and-a-steg-uri-scheme.md (new)

## Order of work

### Step 1: kernel - label rules and the new pane-name uniqueness check (R7)
- delivers: R7

`crates/kernel/src/label.rs::validate` - widen the refusal from "contains `/`, or is made only
of digits" to also refuse: contains `:` or `.` (R1's own separators, not yet accepted anywhere
else in this step, but reserved now so no label set under the old grammar needs migrating when
Step 4 lands); begins with `@` (R3's sigil); or is eight or more characters of nothing but
hexadecimal digits (the same guard R2 will give an unmarked part in Step 4, C6). These four
checks join the two that exist today in one `if`; update `validate`'s own doc comment and its
`#[cfg(test)]` module with one new test per added ban, plus one proving an all-digit label
under eight characters is still refused by the existing rule (so the new eight-or-more-hex-digit
check is proven not to have replaced it).

`crates/kernel/src/error.rs` - new variant `LabelCollidesWithPaneName { label: String, holder:
PaneId }` (`rust.md`: "one variant per thing a caller can tell apart" - this is new information,
not a reuse of `InvalidLabel`, which is about shape). Add its `Display` arm (naming `holder` and
quoting `label`) and its `source()` arm (`None`, same as every other data-only variant).

`crates/kernel/src/tree.rs` - new method `Tree::set_pane_label(&mut self, pane: PaneId, label:
Option<String>) -> Result<(), Error>`: when `label` is `Some`, check it first against every
pane's current `label()` in the tree (there is no `Pane::name()` yet - that is Step 2's own
addition, and Step 2 updates this same check to read `name()` instead once it exists, which
also means a collision against a *generated* name is not caught until Step 2 lands; call this
out again in Step 2's own text so it is not missed), and if any other pane's label already
equals it, return `Error::LabelCollidesWithPaneName` naming that pane - before calling
`label::validate` and before touching `pane_mut`, so a refused call changes nothing. When
`label` is `None` (clearing), skip the check entirely and clear as today. Needs a private
iterator helper, `fn all_panes(&self) -> impl Iterator<Item = &Pane>` (`self.sessions().iter()
.flat_map(Session::tabs).flat_map(Tab::panes)`), the same shape `session_owning_tab_mut`/
`tab_owning_pane_mut` already give "search the whole tree" in this file - used again by Steps 2
and 4.

`crates/server/src/dispatch/pane.rs` - `set`'s and `unset`'s own label arms change from
`pane_mut(tree, id)?.set_label(Some(label.to_string()))`/`pane_mut(tree, id)?.set_label(None)`
to `tree.set_pane_label(id, Some(label.to_string()))`/`tree.set_pane_label(id, None)`, each
still `.map_err(map_kernel_error)?`.

`crates/server/src/dispatch/kernel_error.rs` - new arm, `Error::LabelCollidesWithPaneName { .. }
=> ApiError::new(ErrorCode::BadRequest, error.to_string())` (this file's own established bucket
for "doesn't fit the described shape given what's known," the same reasoning `InvalidLabel`/
`InvalidTargetPath` already rest on - no new wire error code, no protocol version bump). One
new test proving the mapping.

`docs/spec/doc-2 - Spec-CLI.md` section 4's own label-ban bullet ("A label may not contain `/`,
and may not be all digits") is widened in this step to name the new bans too - a narrow, one-
bullet edit now, ahead of section 4's wholesale reword in Step 4, since this step's own
behaviour is exactly what that bullet states.

Tests: unit tests in `label.rs` (new bans) and `tree.rs` (`set_pane_label` refuses a collision,
naming the right pane; clearing still works with no check; setting a fresh, non-colliding label
still works). Functional test in `crates/server/tests/dispatch/pane.rs` (new or extended) over
`pane.set --label`, proving the refusal reaches the wire as `BadRequest`.

No app change, no app rebuild needed to observe this: it is a server/CLI-only behaviour change.
**Needs a server restart** to take effect - this (and every step below through Step 5) is a
server-side behaviour change, and an already-running server process keeps running its old
binary's code until it is stopped and a new one started (on demand, from the next CLI call, or
explicitly). The app is unaffected by this step.

### Step 2: kernel - generated names (R4, R5)
- delivers: R4, R5

New `crates/kernel/src/name.rs`:
- Two `const` word lists, `ADJECTIVES: &[&str]` and `NOUNS: &[&str]` (C4: about 100 each, plain
  lowercase ASCII, 3-8 letters; no word that is rude, a CLI verb or noun from doc-2 section 3's
  closed set, a hex-looking string, or a colour name `steg_ui`'s design tokens use - checked by
  eye on the pull request, per C4).
- `pub trait RandomIndex: Send + Sync { fn below(&self, n: usize) -> usize; }` - documented
  `# Panics` note: implementations may assume `n > 0` (both word lists are non-empty) and should
  answer a value strictly less than `n`.
- `pub(crate) fn mint(existing: &HashSet<&str>, random: &dyn RandomIndex) -> String`: picks
  `ADJECTIVES[random.below(ADJECTIVES.len())]` and `NOUNS[random.below(NOUNS.len())]`, joins with
  `-`, retries (fresh pair each time) up to 20 times while the candidate is in `existing`, then
  falls back to appending `-2`, `-3`, ... to the last candidate tried until one is free (C4).
- A private, deterministic default implementor, `DefaultRandom` (an `AtomicUsize` counter,
  `below` returns `counter.fetch_add(1, Relaxed) % n`) - pure computation, no real entropy, used
  only by `Tree::new()`'s own zero-argument default (below) so none of the kernel's ~140
  existing `Tree::new()` call sites need to change.
- A tiny test-only fake, `FixedRandom` (`#[cfg(test)]`, holds a `Vec<usize>` and an index,
  cycling through it) - the deterministic fake `mint`'s own tests drive collisions with
  (`testing-rust.md`: "a fake implementing the same trait... holding its state in plain fields").

`crates/kernel/src/lib.rs` - `mod name;` and `pub use name::RandomIndex;` (the real
implementation lives in the server, Step 3).

`crates/kernel/src/pane.rs` - `Pane` gains `generated_name: String`, defaulted to `String::new()`
in `Pane::new` (never observed empty outside one atomic `Tree`-level operation - see below) and
a new `pub(crate) fn set_generated_name(&mut self, name: String)` setter. New `pub fn name(&self)
-> &str`: `self.label().unwrap_or(&self.generated_name)`. `Pane::new`'s own signature is
unchanged, so none of its ~50 existing call sites (almost all `pane.rs`'s own unit tests, which
have nothing to do with names) need to change.

`crates/kernel/src/tree.rs` - new private method, `fn mint_and_assign_pane_name(&mut self, pane:
PaneId)`: collects `self.all_panes().map(Pane::name).collect::<HashSet<_>>()` (Step 1's
`all_panes` helper), calls `name::mint(&existing, self.random.as_ref())`, then looks the pane up
again (by id, through the same path `pane_mut` uses) and calls `set_generated_name`. Called once
more in each of the three places a pane is actually minted - **the spec's own "where the code
changes" section names two, `Tree::new_session`'s first pane and `Tree::split_pane`'s new one,
but `Tree::new_tab` mints a first pane the exact same way (`Session::add_tab` → `Tab::new` →
`Pane::new`, the identical constructor `new_session`'s first tab already goes through via
`Session::new`) and R4's own words ("every pane with no person-given label has a generated
name") make no exception for one created by `tab new`. This plan corrects the omission rather
than repeating it**: `new_session` (after `self.sessions.push(session)`, naming `first_pane`),
`new_tab` (after `tab.set_label(...)`, naming `pane_id`), and `split_pane` (after `tab.split_pane
(...)?`, naming `new_id`) each gain one call. Each insertion point is chosen so the mint runs
after the pane already exists in the tree (so `all_panes` sees every *other* pane, and the new
one's own transient empty name, which can never equal a real `word-word` candidate, is harmless
either way) and before the method returns, so no caller ever observes a pane with an empty name.

`Tree` gains a `random: Arc<dyn RandomIndex>` field. `Tree::new()` keeps its exact existing
signature, defaulting to `Arc::new(name::DefaultRandom::default())`. New `Tree::new_with_random
(random: Arc<dyn RandomIndex>) -> Self`, otherwise identical to `new()` - the one the server's
real `Runtime` uses (Step 3).

`docs/spec/doc-15 - Spec-domain.md` gains one new requirement, numbered when this step's own
task edits the document (not guessed at here, per the spec's own instruction), stating a pane
carries a generated name when it has no label, minted once and never reminted for its life,
unique at the moment it is minted among every pane's current name on the whole server.

Tests: `name.rs`'s own unit tests (a mint avoids every name in `existing`; the 20-retry-then-
suffix fallback, driven with `FixedRandom` returning the same pair repeatedly; `DefaultRandom`
produces a value under `n` and varies across calls). `pane.rs`'s own tests for `name()` (falls
back to the generated name with no label; prefers the label once one is set; the generated name
is unchanged by setting *and clearing* a label - R5's own "restored when cleared, with no new
word chosen," proven by asserting the *same* generated-name string before and after). `tree.rs`
tests: `new_session`, `new_tab` and `split_pane` each mint a non-empty name for their new pane
(the `new_tab` case is this step's own correction - a regression test against the spec's own
omission); two panes minted back to back with a `FixedRandom` forced to collide once still end
up with two distinct names.

Needs a server restart, same reasoning as Step 1. No app change.

### Step 3: server - the real randomness source, and `Runtime`'s own new dependency

Groundwork, no `- delivers:` line: `name::mint` is already fully proven by Step 2's kernel-only
tests with `FixedRandom`/`DefaultRandom`. This step only wires a *real* source into the running
server, so it actually gets varied names rather than `DefaultRandom`'s own deterministic
sequence - R4 is already delivered by Step 2; this step just makes it true in production.

New `crates/server/src/random.rs`: `pub struct RealRandom { seed: std::collections::hash_map::
RandomState, counter: std::sync::atomic::AtomicU64 }`; `Default for RealRandom` builds a fresh
`RandomState::new()` (itself seeded from the OS once, the one place in this whole intent that
touches real entropy) and a zero counter; `impl steg_kernel::RandomIndex for RealRandom { fn
below(&self, n: usize) -> usize { use std::hash::{BuildHasher, Hash, Hasher}; let i = self.
counter.fetch_add(1, Ordering::Relaxed); let mut hasher = self.seed.build_hasher(); i.hash(&mut
hasher); (hasher.finish() as usize) % n } }`. No new dependency (`boundaries.toml` is untouched):
everything here is `std`.

`crates/server/src/config.rs::ServerConfig` gains `pub random: Arc<dyn steg_kernel::RandomIndex>`
, defaulted in `Default for ServerConfig` to `Arc::new(crate::random::RealRandom::default())`
(the same shape `launcher` already has), and a placeholder line in the hand-written `Debug` impl
(`"<dyn RandomIndex>"`, mirroring `launcher`'s own placeholder).

`crates/server/src/runtime/mod.rs::Runtime::new` gains a fifth parameter, `random: Arc<dyn
steg_kernel::RandomIndex>`, used to build `State.tree` with `Tree::new_with_random(random)`
instead of `Tree::new()`.

Every existing `Runtime::new(...)` call site gains this argument - one production call site
(`crates/server/src/listen.rs`'s `run`, passing `config.random.clone()`, beside `config.launcher`
) and roughly three dozen test call sites across `crates/server/src/connection.rs`, `runtime/
events.rs`, `runtime/start.rs`, `runtime/mod.rs`'s own tests, `runtime/attach.rs`, `runtime/
input.rs`, `runtime/lifecycle.rs` (including its own separately-duplicated `stop_tests` module,
per this crate's existing style) and `runtime/close.rs`. A single shared test default,
`TEST_RANDOM`, added to `crates/server/src/runtime/testing.rs` beside `TEST_GRACE`/`TEST_TICK`
(an `Arc<kernel's FixedRandom>`-shaped test double is not reachable from outside the kernel
crate, since that fake is `#[cfg(test)]`-private to `steg-kernel`; this file instead defines its
own tiny `Arc<dyn RandomIndex>` test double, the same `AtomicUsize`-counter shape `name::
DefaultRandom` uses, duplicated here because the kernel's own test fake cannot cross the crate
boundary), with `lifecycle.rs`'s own `stop_tests` module getting its own identical copy (this
crate's own existing duplication style for `login`/`TEST_GRACE`/`TEST_TICK` there, per `runtime/
testing.rs`'s own module doc).

Risk, named plainly: this is the single largest mechanical-churn step in this plan by call-site
count (~36), none of it behaviourally interesting - every test call site is a one-line addition
of `TEST_RANDOM.clone()` (or the `stop_tests` module's own copy). No step is skipped to avoid it:
`ServerConfig.launcher` already established that a new "outside world" dependency `Runtime::new`
needs is threaded this way in this codebase, not hidden behind a global.

Tests: `random.rs`'s own unit test proves `below(n)` always returns a value `< n` across many
calls and is not the same value every time (a statistical, not cryptographic, check - a handful
of calls with `n` in the thousands, asserting at least two distinct values, which only a
constant-returning implementation could fail). No functional test needed beyond `just check-
packages` building and testing `steg-server` alone with the real `RealRandom` wired through
`ServerConfig::default()` - the existing `server.start`-shaped tests already exercise `Runtime::
new` end to end.

Needs a server restart (new binary). No app change, no CLI change, no wire change.

### Step 4: decision record - retiring the `/` form, the sigil, generated names and `steg://`

Groundwork, no `- delivers:` line: CLAUDE.md's own rule ("a decision record changes only by a
pull request that contains nothing else") means this step carries no code and no spec edit of
its own - nothing here is a requirement's proof, only a record of why the requirements Steps 1-3
already deliver, and Step 5 is about to, were decided this way.

New `docs/decisions/decision-12 - Pane-targets-an-at-sign-sigil-generated-names-and-a-steg-uri-
scheme.md`, the shape `decision-1` through `decision-11` already use (Context, Decision,
Consequences). States: the `/`-path form (doc-2 section 4) and the identifier-suffix kind
(doc-15 R10) are retired outright, with no transition period, because of the exact collision
this spec's own R2/C1 found (an eight-digit, all-decimal id is unreadable as both a full id and
a position at once); `@` is the new sigil for a full identifier typed with its leading zeros
dropped, chosen over `%` for round-tripping through `steg://` unescaped and for being
shell-safe in bash and zsh (checked directly) with fish read from documentation only; every pane
with no person-given label gets a generated, two-word name, unique across the server, which is
what makes addressing a pane by name alone (with no session or tab) sound; and `steg://local/
<target>` is accepted wherever a target is read, `local` chosen over an empty authority so the
same grammar serves a future real host's label with no second shape to carry. Cites this
spec's R1, R2, R3, R4, R6 and R8 by number, and this plan's own Step 1-8 numbering is deliberately
*not* cited (a decision record outlives any one plan's own step numbers).

Lands after Steps 1-3 (so the record can state, truthfully, that label rules and generated
names are already real, not merely proposed) and strictly before Step 5, the grammar change
(CLAUDE.md's own ordering: a decision record is never bundled with the behaviour it records).

No files outside this one new document; `asdlc branch check` on this step's own branch is what
proves that.

### Step 5: kernel, server, CLI tests and the app - the tmux-style grammar (R1, R2, R3, R6, R11)
- delivers: R1, R2, R3, R6, R11

The single largest step in this plan, built as one change because `main` must never be able to
parse `/` in one package and not another, and the app must never be left emitting a form the
kernel has already stopped accepting (Design's own "order the pieces land in"; C10). Depends on
Steps 1-2 (label bans and `Pane::name()` already exist - R2's own length guard and R6-adjacent
reasoning read `name()`, and R7's bans already forbid `:`/`.`/`@`/8-hex-digit labels, so no real
label can ever be misread as a separator or a sigil once this step's parser is live).

**`crates/kernel/src/target.rs` - the parser.** Replace `split_path`/`resolve_tab_path`/
`resolve_pane_path` wholesale:
- A session target never splits at all: `:`or `.` anywhere in it is `Error::InvalidTargetPath`
  (the table's own "a lone `.2` on a session command is bad usage").
- A tab target splits on the *first* `:` if present: `(Some(before), after)` or `(None, whole)`.
  `before == ""` (a bare leading `:`) normalises to "no session part given," identical to no
  `:` at all (the table's "`:2` is the same as `2`"). The tab part itself must contain neither
  `:` nor `.`, or it is `InvalidTargetPath`.
- A pane target splits on the first `:` the same way, then splits what follows on the first
  `.`: `(Some(before), after)` or `(None, whole)`, with the same empty-leading-separator
  normalisation. The final pane part must contain neither `:` nor `.`.
- Any part that would be empty where one is actually required (a trailing separator with
  nothing after it: `"work:"`, `"2."`, `"."`) is `InvalidTargetPath`, never a match attempt.

`resolve`'s own per-part matching (unchanged structurally - still `items`/`id_of`/`label_of`,
still "stop at the first kind that matches"):
- Kind 1 (full id) and kind 2 (name, case-insensitive) are unchanged in logic, but kind 2 now
  reads `Pane::name()` rather than `Pane::label()` wherever the candidates are panes (sessions
  and tabs have no generated name, Q6 - their own `resolve_session`/`Session::resolve_tab`
  callers keep reading `label()`).
- Kind 3 (position) gains R2's own guard: tried only when the whole part is ASCII digits *and*
  fewer than eight characters long. A part of eight or more characters, whatever its content,
  never reaches kind 3 - if kind 1 and kind 2 both miss, it is `NotFound`, full stop.
- Kind 4 (identifier suffix) is deleted outright, along with its own three tests named in the
  spec's "Tools, `just` recipes, scenario files, tests" section (retired, not edited to pass -
  the behaviour they proved no longer exists).

**A part beginning with `@` (R3) never reaches `resolve` at all.** Checked before `resolve` is
called, at each of the four top-level entry points that currently exist or are added here -
`Tree::resolve_session`, `Tree::resolve_client`, and the per-part checks inside the rewritten
`Tree::resolve_tab_path`/`Tree::resolve_pane_path` for whichever of their own parts carries the
sigil (the session part, the tab part, or the final pane part, independently - a target may mix
a plain session label with a sigil-marked pane, or the reverse). Each of the four gets its own
new, scope-free, whole-tree lookup, named by kind (`Tree::resolve_session_by_id`, `Tree::
resolve_client_by_id`, a new `fn tab_by_id`/`fn pane_by_id` used by the tab/pane paths) - parse
the hex after `@` with `s.parse::<u64>()`... no: with the *hex* parser already in `steg_sdk::ids`
(each id type's own `FromStr` already parses hex of any width, "any number of digits is accepted
on the way in" per `crates/sdk/src/ids.rs`'s own doc) - so `@1a2b".strip_prefix('@')` then
`"1a2b".parse::<SessionId>()` (or `TabId`/`PaneId`/`ClientId`), mapped to `NotFound` on a parse
error (never `InvalidTargetPath` - a bad hex string after `@` is "no such id," not malformed
syntax) and then checked against `self.sessions().iter().any(|s| s.id() == parsed)` (or the
tree-wide `all_panes()`/a parallel `all_tabs()` helper added here beside it, filtering by the
parsed id) rather than `self.sessions()` narrowed to anything. A match is `Found`; no match is
`NotFound` with an empty candidate list (R3: "never `Ambiguous`" - two things cannot share a raw
id, so there is nothing to list even on failure).

**A bare pane part with nothing before it (R6).** `Tree::resolve_pane_path` already knows,
from its own splitting above, whether the original string had *no* `:` and *no* `.` at all (the
one-part case, `parts.as_slice() == [pane]` in today's code). When it does not, and the ordinary
scoped resolve (kind 1/2/3 against the current tab's own panes) answers `NotFound` *and* the
part is not all-digit (so it was at least attempted as a name, kind 2, not merely a failed
position guess), retry once against a new `Tree::resolve_pane_by_name_anywhere(part) -> Result
<PaneId, Error>` (case-insensitive, over `all_panes()`, R4's own uniqueness guarantee is what
makes this safe) before giving up. **Plan's own reading, not stated by the spec's partial-
target table, which only pairs `.2`/`2` for a *position*, never a name:** a part written with an
empty leading `.` (`".quirky-hopper"`) is treated the same as no leading separator at all (the
same normalisation the tab/session parsing already gives an empty leading `:`), so it *also*
gets this fallback - an explicit, non-empty tab part (`"2.quirky-hopper"`) does not. A test
proves this reading explicitly, flagged here as overturnable since the table itself is silent on
it.

**`crates/kernel/src/error.rs`** needs no new variant for any of the above: `NotFound`/
`Ambiguous`/`InvalidTargetPath` already say everything R1-R3/R11 need.

**`crates/server/src/dispatch/lookup.rs`** - `resolve_tab_str`/`resolve_pane_str`/
`segments_exactly` rewritten for the new separators (counting `:`/`.` occurrences instead of
`/`-split length) - the same structural job, new characters. **Ordering with the sibling
intent `closing-an-idle-pane`:** that intent is smaller and is expected to land first (its own
spec is still being drafted as of this plan); it touches `missing_context`'s own message text in
this same file for an *incomplete* target ("no target given" when one was in fact given, just
partial). This step changes only the separator-parsing logic above `missing_context` - whatever
wording that intent leaves behind is read as-is and not reworded here; if that intent's own pull
request has not yet merged when this step starts, this step rebases onto it rather than redoing
its message-text work.

**`crates/server/src/dispatch/client.rs`** - no change: `tree.resolve_client(part)` already
calls straight into the kernel, which now speaks the new grammar on its own.

**`crates/app/src/startup.rs`** - every hand-built target string moves from `/` to `:`/`.`:
`format!("{session_id}/{tab_id}")` → `format!("{session_id}:{tab_id}")` (two call sites, lines
299 and 427 in today's file); `format!("{tab_target}/{pane_id}")` → `format!("{tab_target}.
{pane_id}")` (line 301); `json!(format!("{session_id}/{new_tab_id}"))` → `json!(format!("
{session_id}:{new_tab_id}"))` (line 464, inside `resolve_pane`'s stale-pane branch). This is the
one and only app change in this whole intent - the daily-terminal intent (`a-terminal-to-use-
every-day`) is still landing unrelated app work (`window.rs`, `mouse.rs`, `selection.rs`) in
parallel, and nothing here touches any of those files.

**Every other hand-built `/`-joined target string in the repository**, found by search, moves
the same way in this same step (none of them are "the behaviour," all of them are test fixtures
exercising it through the old grammar): `crates/server/src/dispatch/lookup.rs`'s own test module
(six `format!("{session}/{tab}[/{pane}]")` call sites), `crates/server/tests/attach.rs`,
`pane_environment.rs`, `events.rs`, `pane_page.rs`, `pane_send.rs`, `pane_wait.rs`,
`pane_capture.rs`, `routing.rs`, `crates/steg/tests/cli_output_formats.rs::full_pane_path`,
`crates/steg/tests/cli_api_call.rs` (two sites), and `crates/steg/tests/cli_terminal_context.rs`
line 226 - **this last one despite the spec's own "Product spec documents" section naming this
file as unaffected by Q13: that claim is true of the `STEG_*` environment-variable behaviour the
file is about, but the file also builds one ordinary `/`-joined positional target at line 226,
which is exactly the mechanical fix every other file in this list gets, not a reopening of Q13.**

**`docs/spec/doc-2 - Spec-CLI.md` section 4** reworded wholesale: the grammar block, the bullet
list (folding in Step 1's already-widened label-ban bullet), the partial-target table (copied
from this spec's own Design section, Q11), the `@` sigil and `steg://local/` forms, and R9's new
per-parameter help sentence (named here since it shares this section, built in Step 7).

**`docs/spec/doc-15 - Spec-domain.md` R10** loses its suffix clause, gains the marked-id and
position-guard wording (the length bound, kind 1/kind 2-only path for eight-or-more characters).

Tests, by kind:
- Unit (`target.rs`'s own module): every row of the spec's partial-target table (`work`, `logs`/
  `2`, `:2`, `work:logs`, `quirky-hopper`, `2`/`.2`, `2.1`, `1:2.1`, `work:logs.quirky-hopper`) -
  each a direct `resolve_tab_path`/`resolve_pane_path` call against a built `Tree`, asserting
  the exact id it should answer; the eight-character position guard (a position-shaped part of
  exactly 8 and of 7 characters, proving the boundary); the sigil's scope-free lookup finding a
  session/tab/pane/client by raw value anywhere in the tree, including one minted in a
  *different* session than the one named by context; R6's tree-wide name fallback, and its own
  explicit-prefix narrowing (C3: `work:2.quirky-hopper` fails when `quirky-hopper` is really in
  a different tab, even though the bare name would find it); the `.quirky-hopper`-equals-bare
  reading above.
- Functional (`crates/server/tests/dispatch/pane.rs`/`tab.rs`/`session.rs`, extended): a CLI-
  shaped request with a `/` target is refused, and the refusal's own message says what to type
  instead (not merely a generic parse failure) - a new, explicit assertion, since nothing today
  tests for *that* wording. `crates/server/tests/dispatch/client.rs` and `tab.rs`'s own
  ambiguous-target tests updated to reach ambiguity through a name collision (two panes/clients
  sharing a label) rather than the retired suffix kind - updated, not retired, since the
  *behaviour* (ambiguity is refused, never guessed) still exists.
- `crates/steg/tests/cli_output_formats.rs`, `cli_api_call.rs`, `cli_terminal_context.rs`: every
  updated `/`→`:`/`.` literal re-passes unchanged in what it asserts (proving the migration
  didn't change behaviour, only syntax).

**Server restart and the app/server build boundary (asked for explicitly):** needs a server
restart - yes, unconditionally, since this step changes what the kernel accepts on the wire.
**Can the app and server halves ever be seen apart?** In Bruk's actual daily workflow, no: he
runs a bundle built from `main` as one unit, so the app and the server binary inside it are
always built together. The only way they are *not* in lockstep is if an on-demand server process
started from a *previous* bundle is still alive (never stopped) when a newly-built app connects.
If that happens: the new app's `:`/`.`-separated strings reach the old server's still-`/`-only
kernel, which finds no `/` in them at all and treats the whole string as one unsplit part - that
part then fails every kind (id/label/position/suffix) against whatever it was being resolved
against, and the call fails cleanly as `NoSuchTarget`/`InvalidTargetPath` (the old kernel's own
existing error paths), never a crash, a hang, or a wrong pane being acted on. The fix is still
"stop the old server" - there is no protocol version bump accompanying this change (same as
R10's own wire field, Step 6), so nothing *negotiates* a mismatch; a person simply notices the
error and restarts.

### Step 6: sdk - the wire field (R10)
- delivers: R10

`crates/sdk/src/description/methods/pane.rs::pane_fields` gains one field, `name`, appended
after `size` (the table's current last field) - `field("name", ValueKind::Text, "Its name: the
label if it has one, the generated name otherwise")`. No change to `crates/steg/src/cli/
output.rs`'s own rendering rules (doc-2 section 6's "fields only ever added," already true of
every other field here). `session`/`tab`/`client` records are unchanged (Q6).

`docs/spec/doc-14 - Spec-wire-protocol.md`'s pane row gains `name` at its own end.

No kernel/server dispatch change: `crates/server/src/dispatch/outcome.rs` (or wherever a
`PaneRecord` is actually built from a `Pane`) already has to read `Pane::name()` to populate this
field - check, while building this step, whether that record-building code reads fields by name
already generically or lists them by hand; if by hand, add `name: pane.name().to_string()` there
too. Depends only on Step 2 (`Pane::name()` existing) - independent of Steps 4-5, may land any
time after Step 2, chosen here to land right after the step it depends on so the field is real
as soon as possible.

Tests: `crates/sdk/src/description/methods/pane.rs`'s own existing field-count/shape test
(wherever `pane_fields`'s length or last-field identity is asserted today) extended for the new
field; a functional test in `crates/server/tests/dispatch/pane.rs` that `pane.show`/`pane.list`'s
own JSON reply carries `name`, matching a label when set and a generated name otherwise.

Needs a server restart (new field on an existing method's reply). No app change (R10's own
Design text: a tab/status bar reading this field is M1b's job, not built here).

### Step 7: CLI - discoverability (R9)
- delivers: R9

`crates/steg/src/cli/tree.rs::add_param` gains one branch: when `param.value == ValueKind::
Target`, append one fixed sentence to the `Arg`'s own `.help(...)` naming the forms a target can
take (a full identifier, `@`-marked and shortened, a name, a position, or `steg://local/...`) -
written once, in this one function, reaching every `ValueKind::Target` parameter the same way
`add_param` already reaches every parameter (roughly thirty call sites across the generated
tree, none touched by hand). `setting.show`/`setting.set --value`/`api.show`/`api.call`'s own
target-shaped parameter is `ValueKind::Text`, not `Target` (already, today - confirmed in
`shared.rs`), so it is untouched, automatically.

`crates/steg/src/cli/connect.rs::run` - the error-printing arm (`Ok(Response::Error(err)) =>
...`) gains `err.candidates`, printed one per line after the message when non-empty (`ApiError.
candidates: Vec<String>`, already populated server-side by `map_kernel_error` for `NoSuchTarget`/
`AmbiguousTarget` - this is the CLI finally reading a field the wire has carried since before
this intent).

Tests: `tree.rs`'s own existing help-text tests (`cli_drift.rs`-adjacent, wherever a command's
generated help is asserted) extended to check the new sentence appears for a target parameter
and does not appear for `setting.show`'s own target. A new test in `connect.rs`'s own module (or
a CLI-level test under `crates/steg/tests/`) driving a real `NoSuchTarget`/`AmbiguousTarget`
reply through `run` and asserting the candidates print on stderr.

Independent of every other step (Design's own "can land before or after the grammar change");
placed last here only because it is the smallest, least urgent piece. Needs a new `steg`/server
binary (one binary, doc-16 R98) for `--help` text and the candidate-printing fix to appear; no
behaviour change on the wire itself, so no *running* server needs restarting for this one -
only the CLI binary a person actually runs needs to be the new build.

### Step 8: kernel - `steg://local/` (R8)
- delivers: R8

`crates/kernel/src/target.rs` - a small private helper, `fn strip_local_scheme(s: &str) -> &str`
(`s.strip_prefix("steg://local/").unwrap_or(s)`), called at the very start of each of the four
top-level entry points Step 5 already names (`Tree::resolve_session`, `Tree::resolve_client`,
`Tree::resolve_tab_path`, `Tree::resolve_pane_path`) - before anything else in each, including
the `@`-sigil check, so `steg://local/@1a2b` and `@1a2b` are the same input past this point. **No
bullet in the spec's own "Where the code changes" section names a home for this logic at all**
(checked: every bullet there is accounted for by Steps 1, 2, 5 and 6, and none mentions `steg://
`) - this plan places it in the kernel, the one place the module's own doc already says "the
four match kinds and their order are behaviour... so they stay here," reached through these four
functions specifically because they are the complete set of places a whole target string (as
opposed to one already-split part) first arrives. Flagged under Risks as this plan's own choice.

Independent of Steps 5-7 (Design: "`steg://` ... can land before or after the grammar change" -
built here, after, since it is one line simpler once the four entry points' own shapes from
Step 5 are settled, rather than touching them twice).

Tests: one unit test per of the nine example forms the spec's own Design section lists (`steg://
local/1a2b`, `steg://local/work:2.1`, `steg://local/.2`, and so on) round-tripping to the same
id a bare equivalent target would, through each of the four entry points at least once; one test
proving a target with *no* `steg://local/` prefix is completely unaffected (the strip is a no-
op); one proving a malformed scheme (`steg://other-host/...`, `steg:/local/...`) is simply read
as literal target text (and so, almost always, `NotFound`) rather than specially rejected - R8's
own text never asks for a dedicated "unknown host" error, only for the one reserved name `local`
to work.

Needs a server restart. No app change (Design: printing a `steg://` link anywhere is M1b's,
not built here).

## Risks

- **Step 5's size and the app/server build boundary** are covered in that step's own text at
  length, per the request to answer this for every step - repeated here only to flag it as the
  plan's single riskiest step: the most files, the most pre-existing tests to migrate, and the
  one step where "half-landed" would leave `main` broken (which is exactly why C10/Design insist
  it is one step, not several).
- **The `closing-an-idle-pane` intent and this plan's Step 5 touch the same file**
  (`crates/server/src/dispatch/lookup.rs`), in the same function's neighbourhood
  (`missing_context`). That intent is smaller and is expected to land first; Step 5 starts from
  whatever its own pull request leaves `missing_context`'s wording as and changes only the
  separator-parsing code around it, never redoing that intent's own message-text work. If Step 5
  is built before that intent's own pull request merges, it rebases onto it rather than the
  reverse.
- **Three places this plan's own reading goes beyond the spec's literal text, each named again
  here for visibility:**
  1. Step 2 mints a name at `Tree::new_tab`'s own first pane, a third call site the spec's
     "where the code changes" section does not list (only `new_session`'s first pane and
     `split_pane`'s new one) - R4's own universal wording ("every pane with no person-given
     label") leaves no room to omit it, and omitting it would be a real, user-visible gap (a
     plain `steg tab new` leaving its one pane unnamed).
  2. Step 5's reading of a bare pane part written with an empty leading `.` (`.quirky-hopper`) as
     equivalent to no leading separator at all, so it also gets R6's whole-server name fallback -
     the partial-target table never states this combination either way.
  3. Step 8 places `steg://local/` stripping inside the kernel, at the top of the same four
     entry points Step 5's `@`-sigil check reaches - the spec's own "where the code changes"
     list names no home for this at all.

  None of these are open product questions left for a worker to guess at differently; each is
  this plan's own concrete, tested resolution, overturnable the same way C1-C9 are.
- **C7's exact trait shape (`&self`, not `&mut self`, backed by atomics) is this plan's own
  choice**, made so `Arc<dyn RandomIndex>` stays `Clone` the same way `Arc<dyn ProgramLauncher>`
  already is on `ServerConfig` - a `&mut self` shape would have forced either a `Mutex` inside
  the trait object anyway (no real simplification) or a non-`Clone` `ServerConfig`, breaking an
  existing derive for every other field's sake.
- **Step 3's call-site count (~36, for `Runtime::new`'s new parameter) is pure mechanical churn**,
  not a sign the design is wrong - `ServerConfig.launcher`/`force_grace`/`attach_tick` already
  established this is how a new outside-world dependency gets threaded into `Runtime` in this
  codebase.
- **The daily-terminal intent (`a-terminal-to-use-every-day`) is landing app work in parallel**
  (`crates/app/src/window.rs`, `mouse.rs`, `selection.rs` per its own plan) - this plan's only
  app file is `crates/app/src/startup.rs` (Step 5), and no step here touches any of those three
  files, so the two intents' own app changes cannot collide.
- Two inaccuracies in the spec's own citations, found while reading the code it names, affect
  nothing this plan builds but are worth a person's eye before they propagate further: R11 cites
  "decision-5: 'a client is named like anything else'" - that sentence is doc-2 section 4's own
  text, not decision-5's (decision-5's real text is about who holds focus and what a window is,
  and says nothing about how a client is matched). The Design section's `steg://` discussion
  cites "decision-13's own M3 shape" - no `decision-13` file exists in `docs/decisions/` (the
  highest numbered one on `main` is `decision-11`). Neither citation is load-bearing for anything
  this plan builds.

## Proof

- R1: Step 5's partial-target-table unit tests, plus the explicit "a `/` target is refused with
  a message saying what to type" functional test.
- R2: Step 5's eight-character position-guard unit tests (exactly 8, exactly 7); the retired
  suffix-kind tests' absence (`cargo clippy`/`cargo test` both pass with no reference to them
  left anywhere).
- R3: Step 5's sigil unit tests (one per kind: session, tab, pane, client, each found across a
  tree-wide search rather than a narrowed one).
- R4: Step 2's mint tests (no collision with `existing`; the 20-retry-then-suffix fallback) and
  `tree.rs`'s three-call-site tests (`new_session`, `new_tab`, `split_pane` each mint a name).
- R5: `pane.rs`'s own `name()` tests (label shadows, unchanged generated name across set-then-
  clear).
- R6: Step 5's tree-wide name-fallback unit test and its explicit-prefix-narrowing test (C3).
- R7: Step 1's `label.rs` ban tests and `tree.rs`'s `set_pane_label` collision-refusal test;
  `kernel_error.rs`'s new mapping test.
- R8: Step 8's nine round-trip tests, the no-prefix-is-a-no-op test, and the malformed-scheme
  test.
- R9: `tree.rs`'s (the CLI one, `crates/steg/src/cli/tree.rs`) help-text test and `connect.rs`'s
  candidate-printing test.
- R10: `pane.rs`'s (sdk) field-shape test and the functional `pane.show`/`pane.list` reply test.
- R11: Step 5's client-target tests (sigil, name, position; never a suffix; never a generated
  name).
- All requirements together: `just check` passes on each step's own branch; `asdlc document
  check` and `asdlc branch check` print nothing on this plan's own branch.
