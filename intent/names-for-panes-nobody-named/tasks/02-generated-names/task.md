---
kind: task
step: 2
delivers: [a-panes-generated-name-stays-its-own.R1, a-panes-generated-name-stays-its-own.R2, R5]
depends: [01-label-rules-and-pane-name-uniqueness]
size: 5
---
# Task: kernel: mint a generated name for every pane with no label

## What to build

**See "Amended 2026-12-20" at the end of this file before reading any further.** This task now
delivers `a-panes-generated-name-stays-its-own.R1` and `.R2`
(`intent/a-panes-generated-name-stays-its-own/spec.md`), which replace this intent's own R4 and
R7 (`asdlc requirement show names-for-panes-nobody-named.R4`/`.R7` show `state: replaced`,
`replaced-by: a-panes-generated-name-stays-its-own.R1`/`.R2`), alongside R5, unchanged.
Everything below is reworded to the replacement requirements; this task's own frontmatter now
reads
`delivers: [a-panes-generated-name-stays-its-own.R1, a-panes-generated-name-stays-its-own.R2, R5]`,
changed from `[R4, R5]` by this amendment, as the Amended section explains.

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
  `beef`, `faded`, `decade`, `deaf`, `aced`); and not a colour name
  `crates/ui/design/foundations.json`'s colour tokens use (`violet`, `pink`, `red`, `orange`,
  `amber`, `green`, `blue` - checked directly against that file's `colours` list, not guessed).
  A dozen examples
  of the intended flavour, adjective-noun pairs in the same shape the two lists should produce:
  `quiet-otter`, `brisk-falcon`, `mellow-heron`, `plucky-badger`, `nimble-wren`, `sturdy-moose`,
  `jolly-sparrow`, `tidy-raccoon`, `gentle-lynx`, `swift-ibex`, `calm-puffin`, `eager-marten`.
  **This amendment's own correction (c), below: `tart` and `plump` (adjectives) and `shrew` (a
  noun) are to be replaced by `spiffy`, `zesty` and `toucan`, in pull request 195, before it
  merges - not yet done as of this amendment; the diff at this amendment's own head still has
  all three.**
- `pub trait RandomIndex: Send + Sync { fn below(&self, n: usize) -> usize; }`, documented with
  a `# Panics` note: implementations may assume `n > 0` and should answer a value strictly less
  than `n`.
- `pub(crate) fn mint(existing: &[&str], random: &dyn RandomIndex) -> String` (this signature,
  not `&HashSet<&str>` - this amendment's own correction (a), below): picks
  `ADJECTIVES[random.below(ADJECTIVES.len())]` and `NOUNS[random.below(NOUNS.len())]`, joins with
  `-`, retries with a fresh pair up to 20 times while the candidate equals any of `existing`
  without regard to case (`label::eq_ignoring_case` - the same fold `Tree::set_pane_label`'s own
  uniqueness check and `target.rs::resolve`'s label kind already use, not an exact string
  comparison), then falls back to appending `-2`, `-3`, ... to the last candidate tried, checked
  the same way, until one is free.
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
`pub(crate) fn set_generated_name(&mut self, name: String)` setter. New
`pub fn name(&self) -> &str`: `self.label().unwrap_or(&self.generated_name)`. `Pane::new`'s own
signature is unchanged.
**New in this amendment:** one further accessor, `pub(crate) fn generated_name(&self) -> &str`,
returning that field directly - used only by `Tree::reserved_names` below, never by anything
that wants a pane's single, currently-showing name (still `Pane::name()`, itself untouched).

`crates/kernel/src/tree.rs` - **the pool this method builds is corrected by this amendment, (a)
and the spec's own Design both explain why; was:
`self.all_panes().map(Pane::name).collect::<HashSet<_>>()`.** A new private method, beside
`all_panes` (the previous task's helper):
`fn reserved_names(&self, excluding: PaneId) -> impl Iterator<Item = &str> + '_` - every pane's
label, where it has one, chained with every pane's generated name, where it is non-empty, across
the whole tree, except the pane named by `excluding`.
`fn mint_and_assign_pane_name(&mut self, pane: PaneId)` collects
`self.reserved_names(pane).collect::<Vec<&str>>()` (`pane` is the new pane's own id - harmless
to exclude or not, since its own label and generated name are both still absent at this point),
calls `name::mint(&existing, self.random.as_ref())`, then looks the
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

Update the previous task's `Tree::set_pane_label` collision check (built reading `Pane::label()`;
task 02's own earlier work changed it once already, to read `Pane::name()` - **corrected again
by this amendment**) to instead compare `text`, via `label::eq_ignoring_case`, against
`self.reserved_names(pane)` - every *other* pane's label and generated name, shown or not -
excluding `pane` itself exactly as it does today, so a new label is refused for colliding with
any other pane's reserved name, not only whichever one `Pane::name()` happens to be showing for
it. This is what delivers `a-panes-generated-name-stays-its-own.R2`.

`Tree` gains a `random: Arc<dyn RandomIndex>` field. `Tree::new()` keeps its exact existing
signature, defaulting to `Arc::new(name::DefaultRandom::default())`. New
`Tree::new_with_random(random: Arc<dyn RandomIndex>) -> Self`, otherwise identical to `new()` -
this is what the server's real `Runtime` uses in a later task.

`docs/spec/doc-15 - Spec-domain.md` gains one new requirement (R128, confirmed as the next free
number when this task first edited the document) - **its own wording corrected by this
amendment, (e) below, before this pull request merges** - stating a pane carries a generated
name when it has no label, minted once and never reminted for its life, unique at the moment it
is minted among every pane's label and every pane's generated name on the whole server, whether
or not each is currently showing.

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
  position or an identifier). This amendment's own correction (c), below, replaces `tart` and
  `plump` (adjectives) and `shrew` (a noun) with `spiffy`, `zesty` and `toucan`, each checked
  against the same script already run on the pull request against all five bans and against
  both lists for a duplicate or an overlap, before this task is called done.
- `name::mint(existing: &[&str], random: &dyn RandomIndex) -> String` (the signature as built,
  recorded in (a) below) avoids every name in `existing`, compared through
  `label::eq_ignoring_case`, not an exact string match; a unit test using `FixedRandom` drives
  the 20-retry-then-suffix fallback and proves it; `DefaultRandom` produces a value under `n`
  that varies across calls.
- `Pane::name()` falls back to the generated name with no label, prefers the label once one is
  set, and is unchanged by setting *and clearing* a label (proven by asserting the *same*
  generated-name string before and after). `Pane::generated_name()` (this amendment's own
  addition) returns the field directly.
- `Tree::new_session`, `Tree::new_tab` and `Tree::split_pane` each mint a non-empty, unique name
  for their new pane, each proven by its own test - the `new_tab` case is a regression test
  against the omission named above.
- `Tree::reserved_names` (this amendment's own addition) yields every *other* pane's label,
  where it has one, and every *other* pane's generated name, where it is non-empty; both
  `mint_and_assign_pane_name` and `set_pane_label` read it in place of their former
  `Pane::name()` reads, proven by the cases below.
- The review's own first scratch case, as a named test: with pane A's generated name shadowed by
  its own label, minting a new pane B retries past A's shadowed name and lands on something
  else - not the exact same pair. Negative control: narrowing `reserved_names` back to reading
  only `Pane::name()` makes this test fail, landing B on A's exact shadowed name with no retry;
  restored, it passes.
- The review's own second scratch case, as a named test: with A's generated name shadowed,
  `Tree::set_pane_label(B, Some(a's shadowed name))` is refused, naming A. Negative control: the
  same narrowing makes this call succeed instead; restored, it is refused again.
- The clear-label case, end to end, as a named test: shadow A's generated name with a label;
  mint or label B with text that would have collided had A's name been visible; clear A's label;
  assert A's and B's names are distinct.
- The self-label case, as a named test: A is given its own generated name as a label -
  succeeds (a generated name is always `word-word`; the hyphen alone defeats every one of
  `label::validate`'s six bans). A's label is then cleared - A's name is the identical string it
  was before, unchanged.
- The fallback, forced, as a named test: give A a generated name that is a plain, unsuffixed
  pair, shadow it with a label, then force all 20 of B's fresh-pair picks (`FixedRandom`) to
  land on that pair. B's mint falls back to a suffix and lands on `<pair>-2`, not on the bare,
  still-reserved `<pair>` itself. Negative control: the same narrowing makes B's very first pick
  succeed immediately on the bare `<pair>` - A's own shadowed name - with no retry and no
  fallback ever reached; restored, B lands on the suffix again.
- Negative control, posted on the pull request, for the retry alone (this amendment's own
  correction (b), replacing the single, non-isolating control the task originally asked for):
  with only `mint`'s retry `while` loop removed - `is_free` and the suffix fallback left exactly
  as built - `name::tests::mint_retries_a_single_collision_and_lands_on_a_free_pair` fails,
  because the result becomes a suffixed string instead of the genuinely fresh second pair the
  test asserts; restored to the final commit, it passes.
- Negative control, posted on the pull request, for the fallback alone (the same correction
  (b)): with only the suffix loop removed - the retry loop, still exhausting all 20 tries on a
  forced collision, left exactly as built -
  `name::tests::mint_falls_back_to_a_numeric_suffix_after_twenty_collisions` fails, because the
  result is left colliding instead of landing on the free suffix the test asserts; restored to
  the final commit, it passes.
- `Tree::set_pane_label`'s collision check reads `Tree::reserved_names`, not `Pane::name()` or
  `Pane::label()`, proven by a test that a label collides with another pane's *generated* name
  while it is shadowed by a label, not only a chosen or currently-visible one (the clear-label
  case above already proves this end to end).
- `docs/spec/doc-15 - Spec-domain.md`'s R128 reads the corrected sentence given in (e), below,
  before this pull request merges.
- Negative control, posted on the pull request, for the "unchanged by set-then-clear" claim (a
  never-changes test, unaffected by this amendment): with `set_label`/`unset` wired, by a scratch
  edit, to also overwrite `generated_name`, the before/after equality test fails; restored to the
  final commit, it passes.
- `just check` passes, posted as evidence on the pull request at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch;
  `asdlc requirement list --all` shows `a-panes-generated-name-stays-its-own.R1` and `.R2` as
  `in tasks`, and `names-for-panes-nobody-named.R5` still carries this task as its own delivering
  task (not orphaned by this amendment's `delivers` change) - all confirmed before the final
  commit.

## Amended 2026-12-20

Pull request 195's own review
(https://github.com/bruk-io/steg/pull/195#issuecomment-7899326447) found that R4 and R7 both
scoped uniqueness to every pane's single *current* name (`Pane::name()`), so a pane's reserved
generated name is unprotected while its own label shadows it - reachable today through
`pane set --label`, `pane split --label` and `pane unset --label`. A new, small intent -
`a-panes-generated-name-stays-its-own`, a child of this one (pull request 199, merged) -
captured this finding; its spec (pull request 201, merged) replaces this intent's own R4 and R7
with `a-panes-generated-name-stays-its-own.R1` and `.R2`
(`asdlc requirement show names-for-panes-nobody-named.R4`/`.R7` now read `state: replaced`,
`replaced-by: a-panes-generated-name-stays-its-own.R1`/`.R2`). As with
`drawing-defects-seen-on-first-use`'s own precedent on its task 03 (the padding task, reworded
in place for `padding-the-design-draws`), this task's own body - "What to build" and "Done
when" - is reworded in place to the new requirements, rather than cutting a fresh task for them:
pull request 195 is already
open, already builds most of what R1 and R2 now ask for, and already touches exactly the two
call sites (`mint_and_assign_pane_name`, `Tree::set_pane_label`) that still need correcting (d);
its builder continues there, not restarted.

This task's own `size: 5` stays unchanged: decided by the orchestrator, standing in for the
owner, because what remains on pull request 195 is one pool function, two call sites, three
words, one sentence and the named tests above, all in files that pull request already holds,
and splitting it would leave `main` with the defect in between.

Its frontmatter's own `delivers` is changed too, from `[R4, R5]` to
`[a-panes-generated-name-stays-its-own.R1, a-panes-generated-name-stays-its-own.R2, R5]`. R5 is
unaffected by the spec's own correction and stays as this task's own, unqualified id; R4's
replacement, R1, takes its place; R7's replacement, R2, is added - this task now also delivers
R2, since the one collision-check correction it makes (reading `reserved_names` instead of
`Pane::name()`) is exactly what completes R7's own replacement text, not a separate piece of
work. Confirmed before this amendment: `asdlc document check` passes against this `delivers`
line, and `asdlc requirement list --all` now shows `a-panes-generated-name-stays-its-own.R1` and
`.R2` as `in tasks`, with `names-for-panes-nobody-named.R5` still carrying this same task as its
own delivering task (not orphaned).

**(a) The `mint` signature, and why it is recorded as built, not reopened.** The task's own text
specified `mint(existing: &HashSet<&str>, ...)`, retrying "while the candidate is in `existing`"
- an exact, case-sensitive comparison. Task 02's own pull request description recorded a
departure: "The standing brief for this task asked me to verify and answer, from task 01's
reviews: the collision check must cover generated names in both directions, 'using the same
folding function' `label::eq_ignoring_case`... Implemented `mint(existing: &[&str], ...)`
comparing with `label::eq_ignoring_case` instead." Pull request 195's own review found this
sound but irregular: a design change made on the orchestrator's instruction by message,
mid-build, rather than landed in this task's own text by its own amendment first, per the
owner's standing rule - the precedent the review itself names being task 01's own
`pane split --label` finding, amended before, not after, the fact. It is recorded here, not
undone: the built signature,
`mint(existing: &[&str], random: &dyn RandomIndex) -> String`, comparing via
`label::eq_ignoring_case`, is now this task's own
authoritative text ("What to build," above) - the departure is not reopened, only made the
record instead of staying a verbal instruction nowhere written down.

**(b) Negative controls that isolate the retry alone and the fallback alone.** The task's own
text asked for one negative control, for "the mint's own uniqueness retry," disabling "`mint`'s
retry-on-collision." The review found this does not isolate the retry:
`tree::tests::two_panes_minted_back_to_back_with_a_forced_collision_still_get_distinct_names`
(the test this control was meant to prove) still passes with only the retry `while` loop
deleted, because the numeric-suffix fallback also makes the two names distinct - the review
reran it directly, confirmed, and reverted the scratch edit. "Done when," above, now asks for
two controls instead of one: the retry alone, proven against
`name::tests::mint_retries_a_single_collision_and_lands_on_a_free_pair` (which asserts the
specific fresh pair chosen, not merely that two names differ, so collapsing to a suffix instead
is a real failure); and the fallback alone, proven against
`name::tests::mint_falls_back_to_a_numeric_suffix_after_twenty_collisions` (which forces all 20
retries to collide, so the fallback is what the result actually depends on).

**(c) Three words replaced in the lists.** The review read `tart` and `shrew` as carrying a
dated, gendered-insult sense, and `plump` as body commentary once attached to a pane a person is
looking at all day; the orchestrator, standing in for the owner, decided to drop all three.
Replaced: `tart` (an adjective) with `spiffy`; `plump` (an adjective) with `zesty`; `shrew` (a
noun) with `toucan` - each checked mechanically, for this amendment, against this task's own
five bans and against both lists for a duplicate or an overlap: all three pass every check, and
`ADJECTIVES` and `NOUNS` each still hold exactly 100 entries, still disjoint. The review's own
milder suggestions (`moody`, `muddy`, `nosy`, `stubborn`, `skunk`, `jackal`) were not asked for
and are not made part of this amendment; they stay in the lists.

**(d) Pull request 195 continues.** It is open, with most of R1 and R2 already built; the
`reserved_names`-shaped pool correction and the proof cases above are what remain. Its existing
builder continues there, rather than a fresh task or pull request being cut.

**(e) doc-15's R128, corrected before pull request 195 merges.**
`docs/spec/doc-15 - Spec-domain.md`'s R128, as pull request 195 has drafted it (not yet on
`main`), reads "...unique, at the moment it is minted, among every pane's current name - its
label if it has one, its
generated name otherwise - on the whole server." This is the exact wording
`a-panes-generated-name-stays-its-own.R1` replaces (its own spec, "doc-15's own R128," names this
correction without making it, since R128 is not yet an accepted requirement for any
`- replaces:` lineage to end). The corrected sentence, to be written into pull request 195 before
it merges: "A pane with no person-given label carries a generated name instead: two lowercase
words, minted once when the pane is created. It is never reminted for that pane's life, and it
is unique, at the moment it is minted, among every pane's label and every pane's generated name
on the whole server, whether or not each is currently showing."

The orchestrator decided this, standing in for the owner, on 2026-12-20. Being built in pull
request 195 (bruk-io/steg), open at the time of this amendment.
