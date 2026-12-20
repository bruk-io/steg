---
kind: task
step: 5
delivers: [R7]
size: 3
---
# Task: steg and steg <noun> alone print each word next to a one-line description

## What to build

This is the plan's step 5, delivering R7. Read `a-command-line-a-person-can-read.R7`
(`asdlc requirement show a-command-line-a-person-can-read.R7 --root <worktree>`) and the
plan's own Step 5 before starting. Independent of tasks `03-table-renderer` and
`04-show-as-labelled-lines` - touches none of the same files; may land before, after, or
interleaved with them.

**New `crates/sdk/src/description/methods/nouns.rs`:** `pub(super) fn noun_summary(noun:
&str) -> Option<&'static str>`, a `match` over the eight nouns `Description::nouns()` can
return today (`session`, `tab`, `pane`, `server`, `event`, `api`, `client`, `setting` -
confirmed directly: `crates/sdk/src/description/methods/mod.rs`'s own `description()`
extends exactly these eight `*_methods()` functions, nothing else). Text copied verbatim
from `docs/spec/doc-2 - Spec-CLI.md` section 3's "What it is" column (around `:73-87`),
trimmed only for `setting` (that row's own text, "A value the server remembers,
overriding its default until changed again or until the server stops (decision-9). Not
the configuration file", shortened to its first clause, "A value the server remembers,
overriding its default until changed again or until the server stops", so it reads as
one line) - every other noun's text copied exactly, with no invented wording.

A test iterates `description().nouns()` and asserts `noun_summary` answers `Some` for
every one of them, so a ninth noun added without a matching entry fails the build (the
same drift-prevention shape R32 already gives method coverage).

**Wire `noun_summary` out through the crate's existing re-export chain**, each hop a
`pub use` line only (`.claude/rules/rust.md`: "`lib.rs` and `mod.rs` hold `mod` and
`pub use` lines only"): `crates/sdk/src/description/methods/mod.rs` gains `mod nouns;`
and `pub use nouns::noun_summary;`; `crates/sdk/src/description/mod.rs` gains
`noun_summary` to its own `pub use methods::{...}` line; `crates/sdk/src/lib.rs` gains it
to its own `pub use description::{...}` line - the same three-hop shape `description`
(the function) itself already takes from `methods` out to the crate root.

**New `crates/steg/src/cli/describe.rs`:** `pub fn align_two_columns(rows: &[(&str,
&str)]) -> String` - left-pad-to-widest-plus-two-spaces, no header (a command listing is
not a data table, so it does not get R1's header row - this is deliberate: the two are
visually similar, not identical). `crates/steg/src/cli/mod.rs` gains `mod describe;`
(and `pub use describe::align_two_columns;`, or `pub(crate)`, whichever `main.rs`'s own
two call sites actually need - confirmed at implementation time).

**`crates/steg/src/main.rs`'s two bare-listing branches change:**
- Around `:47-52` (no subcommand): `for noun in api.nouns() { println!("{noun}"); }`
  becomes a call to `align_two_columns`, pairing each noun with
  `steg_sdk::noun_summary(noun).unwrap_or_default()` - never panicking on a noun with no
  entry; the coverage test above is what actually enforces every noun has one, and the
  CLI itself degrades to a blank description rather than crashing if that ever
  regresses.
- Around `:69-75` (`steg <noun>` alone): `for method in api.verbs_of(noun) { println!("{}",
  method.name.verb); }` becomes the same call, pairing each verb with `method.summary`
  (`Method.summary`, already written for every method, never invented here).

`docs/spec/doc-2 - Spec-CLI.md` section 2 (around `:55`, the sentence ending "...both
succeed, with status 0...") gains one clause: `steg`/`steg <noun>` alone list with each
word's own one-line description. Status 0 itself is unchanged - this task touches no
exit code.

Tests: `nouns.rs`'s own coverage test (above). A CLI-level test (new, in
`crates/steg/tests/`, or extended in an existing drift-adjacent file - pick whichever
reads more naturally once written) running the real binary with no arguments and with
one noun, asserting the two-column, no-header shape and that every line contains the
noun/verb and a non-empty description.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or
  comment.
- Follow in full every skill you load for this task (including `testing`), use `asdlc`
  for this task's own branch and documents, never typing frontmatter by hand.

## Done when

- `noun_summary` exists in `crates/sdk/src/description/methods/nouns.rs`, answers `Some`
  for all eight of today's nouns with text sourced verbatim from doc-2 section 3 (trimmed
  only for `setting`), and is re-exported through `methods::mod.rs`, `description::mod.rs`
  and `lib.rs`.
- The coverage test fails if a noun is added with no matching `noun_summary` entry.
- `align_two_columns` exists in `crates/steg/src/cli/describe.rs` and produces a
  left-padded, two-space-separated, no-header listing.
- `steg` alone lists each noun beside `noun_summary`'s text; `steg <noun>` alone lists
  each verb beside `Method.summary`; neither panics on a missing description.
- doc-2 section 2 gains the one sentence about descriptions; status 0 is unchanged.
- A CLI-level test asserts the two-column, no-header shape for both `steg` alone and
  `steg <noun>` alone, and that every line's description is non-empty.
- No image is owed by this task: nothing drawn in the app changes.
- `just check` passes on this task's own branch, posted as evidence on the pull request
  at the final commit.
- `asdlc document check` and `asdlc branch check` pass on this task's own branch, both
  posted on the pull request.
- The pull request's push is verified on GitHub (`gh pr view <n> -R bruk-io/steg --json
  headRefOid,changedFiles`) before reporting this task done.
