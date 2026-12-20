---
kind: task
step: 2
delivers: [R4, R5]
depends: [01-label-rules-and-pane-name-uniqueness]
size: 5
---
# Task: kernel: mint a generated name for every pane with no label

## What to build

This is plan step 2. Depends on the previous task: its `Tree::set_pane_label` uniqueness check
must already exist, since minting here retries against it.

New module `crates/kernel/src/name.rs`:

- Two `const` word lists, `ADJECTIVES: &[&str]` and `NOUNS: &[&str]`, about 100 entries each,
  plain lowercase ASCII, 3 to 8 letters. Write them yourself; the lists are reviewed by eye on
  the pull request, not unit-tested word by word, but every entry must satisfy all of: nothing
  rude; not a CLI noun or verb from `docs/spec/doc-2 - Spec-CLI.md` section 3's closed set
  (nouns: `session`, `tab`, `pane`, `server`, `event`, `api`, `client`, `setting`, `config`,
  `plugin`, `action`, `status`, `host`; verbs: `list`, `show`, `new`, `close`, `move`, `set`,
  `unset`, `focus`, `start`, `stop`, `check`, `watch`, `wait`, `split`, `resize`, `swap`,
  `declare-size`, `send`, `capture`, `attach`, `detach`, `reload`, `run`, `call`); not
  hex-looking (not spelled only from the letters `a` through `f` - excludes words like `cafe`,
  `beef`, `faded`, `decade`, `deaf`, `aced`); and not a colour name `crates/ui/design/
  foundations.json`'s colour tokens use (`violet`, `pink`, `red`, `orange`, `amber`, `green`,
  `blue` - checked directly against that file's `colours` list, not guessed). A dozen examples
  of the intended flavour, adjective-noun pairs in the same shape the two lists should produce:
  `quiet-otter`, `brisk-falcon`, `mellow-heron`, `plucky-badger`, `nimble-wren`, `sturdy-moose`,
  `jolly-sparrow`, `tidy-raccoon`, `gentle-lynx`, `swift-ibex`, `calm-puffin`, `eager-marten`.
- `pub trait RandomIndex: Send + Sync { fn below(&self, n: usize) -> usize; }`, documented with
  a `# Panics` note: implementations may assume `n > 0` and should answer a value strictly less
  than `n`.
- `pub(crate) fn mint(existing: &HashSet<&str>, random: &dyn RandomIndex) -> String`: picks
  `ADJECTIVES[random.below(ADJECTIVES.len())]` and `NOUNS[random.below(NOUNS.len())]`, joins with
  `-`, retries with a fresh pair up to 20 times while the candidate is in `existing`, then falls
  back to appending `-2`, `-3`, ... to the last candidate tried until one is free.
- A private, deterministic default implementor, `DefaultRandom` (an `AtomicUsize` counter,
  `below` returns `counter.fetch_add(1, Relaxed) % n`) - pure computation, used only by
  `Tree::new()`'s own zero-argument default below, so none of the kernel's existing `Tree::new()`
  call sites need to change.
- A tiny `#[cfg(test)]`-only fake, `FixedRandom` (holds a `Vec<usize>` and an index, cycling
  through it), for this module's own collision tests.

`crates/kernel/src/lib.rs` gains `mod name;` and `pub use name::RandomIndex;` (the real
implementation lives in the server, a later task).

`crates/kernel/src/pane.rs` - `Pane` gains `generated_name: String`, defaulted to `String::new()`
in `Pane::new` (never observed empty outside one atomic `Tree`-level operation, below) and a new
`pub(crate) fn set_generated_name(&mut self, name: String)` setter. New `pub fn name(&self) ->
&str`: `self.label().unwrap_or(&self.generated_name)`. `Pane::new`'s own signature is unchanged.

`crates/kernel/src/tree.rs` - new private method `fn mint_and_assign_pane_name(&mut self, pane:
PaneId)`: collects `self.all_panes().map(Pane::name).collect::<HashSet<_>>()` (the previous
task's `all_panes` helper), calls `name::mint(&existing, self.random.as_ref())`, then looks the
pane up again by id and calls `set_generated_name`. Call it once in each of the three places a
pane is actually minted: `Tree::new_session` (after `self.sessions.push(session)`, naming
`first_pane`), `Tree::new_tab` (after `tab.set_label(...)`, naming `pane_id` - **this third call
site is not named in the spec's own "where the code changes" list, which names only
`new_session`'s first pane and `split_pane`'s new one, but `new_tab` mints a first pane the
identical way, and leaving it out would mean a plain `tab new` leaves its one pane unnamed,
which R4's own universal wording ("every pane with no person-given label has a generated name")
leaves no room for - add it**), and `Tree::split_pane` (after `tab.split_pane(...)?`, naming
`new_id`). Each insertion point runs after the pane already exists in the tree and before the
method returns, so no caller ever observes a pane with an empty name.

Update the previous task's `Tree::set_pane_label` collision check to read `Pane::name()` instead
of `Pane::label()` now that `name()` exists, so a new label can also be refused for colliding
with another pane's *generated* name, not only a chosen one.

`Tree` gains a `random: Arc<dyn RandomIndex>` field. `Tree::new()` keeps its exact existing
signature, defaulting to `Arc::new(name::DefaultRandom::default())`. New `Tree::new_with_random
(random: Arc<dyn RandomIndex>) -> Self`, otherwise identical to `new()` - this is what the
server's real `Runtime` uses in a later task.

`docs/spec/doc-15 - Spec-domain.md` gains one new requirement, numbered when you edit the
document (not guessed at here), stating a pane carries a generated name when it has no label,
minted once and never reminted for its life, unique at the moment it is minted among every
pane's current name on the whole server.

This task changes what a pane's name is and reads `docs/spec/doc-15 - Spec-domain.md` in the
same pull request, per the above.

Needs a server restart, same reasoning as the previous task. No app change.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or comment.

## Done when

- `ADJECTIVES` and `NOUNS` each hold about 100 plain lowercase ASCII words, 3 to 8 letters,
  reviewed by eye against the five bans above (rude, CLI noun/verb, hex-only spelling, colour
  token, and - by construction of the two-word hyphenated form itself - never mistakable for a
  position or an identifier).
- `name::mint` avoids every name already in `existing`; a unit test using `FixedRandom` drives
  the 20-retry-then-suffix fallback and proves it; `DefaultRandom` produces a value under `n`
  that varies across calls.
- `Pane::name()` falls back to the generated name with no label, prefers the label once one is
  set, and is unchanged by setting *and clearing* a label (proven by asserting the *same*
  generated-name string before and after).
- `Tree::new_session`, `Tree::new_tab` and `Tree::split_pane` each mint a non-empty, unique name
  for their new pane, each proven by its own test - the `new_tab` case is a regression test
  against the omission named above.
- Two panes minted back to back with a `FixedRandom` forced to collide once still end up with
  two distinct names.
- `Tree::set_pane_label`'s collision check reads `Pane::name()`, not `Pane::label()`, proven by a
  test that a label collides with another pane's *generated* name, not only a chosen one.
- `docs/spec/doc-15 - Spec-domain.md` gains the new requirement described above, numbered as of
  this task's own edit.
- Negative control, posted on the pull request, for the mint's own uniqueness retry: with
  `mint`'s retry-on-collision disabled by a scratch edit, a test that forces a collision with
  `FixedRandom` fails (two panes end up with the same name); restored to the final commit, it
  passes.
- Negative control, posted on the pull request, for the "unchanged by set-then-clear" claim
  (a never-changes test): with `set_label`/`unset` wired, by a scratch edit, to also overwrite
  `generated_name`, the before/after equality test fails; restored to the final commit, it
  passes.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch.
