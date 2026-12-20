---
kind: task
step: 2
delivers: []
size: 1
---
# Task: Reverse decision-4's A2 and B10, dated 2026-12-20

## What to build

Groundwork for the plan's step 2. No requirement is delivered by this task; it only
records, as its own pull request, that Bruk has reversed a decision his own earlier
decision record states - strictly before Step 3 builds the behaviour that reversal
describes. Read `intent/a-command-line-a-person-can-read/intent.md`'s Problem section
(the quoted exchange) and the plan's own Step 2 before starting.

**This pull request contains nothing else** (CLAUDE.md: "A decision record changes only
by a pull request that contains nothing else"). No code, no spec edit, in this task's own
branch.

Edit `docs/decisions/decision-4 - The-CLI-keeps-stegs-grammar-and-follows-Rex-where-undecided.md`
in three places, each dated 2026-12-20 and quoting Bruk's own words from the intent's
Problem section - the orchestrator put the output question to him directly: "I lean
towards the same output everywhere plus `--json` for scripts", and he replied on
2026-12-20: "agreed and we can reverse that earlier decision":

1. The "Answered by Bruk on 2026-11-15" table's own A2-and-B10 row (around `:68`,
   "Not as Rex: a list is tab-separated, with full identifiers, no header and no
   alignment, the same piped or not") is edited in place to record the reversal: the
   list is now a readable, aligned table with a header, the same piped or not, and
   `--json` is the form a script uses instead.
2. Section A2's own "Recommended"/"Alternative"/"Cost of the wrong choice"/"Related"
   prose (around `:94-108`) is edited to say the table (header included) is now printed,
   reversing its own "never print one" text, with the 2026-12-20 date and quote added.
3. Section B10's own equivalent prose (around `:335-346`, "Are list columns aligned when
   stdout is a terminal?") is edited the same way, reversing its own "no alignment,
   ever" text.

This is **not** superseded by a new decision record: it changes exactly these two
existing points (A2, B10), which is what the repository's rule for a decision record
changing "only by a pull request that contains nothing else" is about - not a new topic,
the same one reopened and answered the other way.

Leave every other point in decision-4 (A1, A3-A6, B1-B9, and part B's own edits list,
including edit 3's note that colour remains the one terminal-dependent behaviour)
untouched: R2 (Step 3) keeps the table's own bytes identical piped or not, so edit 3's
conclusion - colour is the only thing that depends on whether a person is watching -
still holds and needs no change.

## Standing limits

- Do not launch the app, inject keyboard or mouse input, capture the screen or touch the
  clipboard.
- Run project commands only through `just`; never run Zig by hand or edit `third_party/`.
- Never paste environment output or raw failing output into a commit, pull request or
  comment.
- Follow in full every skill you load for this task, use `asdlc` for this task's own
  branch and documents, never typing frontmatter by hand.

## Done when

- The A2-and-B10 row, and the A2 and B10 sections' own prose, each say the readable
  table (with its header) is printed the same piped or not, and `--json` is the script
  form - reversing, not appending to, their earlier "never"/"no alignment, ever" text.
- Each edit is dated 2026-12-20 and quotes Bruk's own reversal from the intent's Problem
  section.
- Nothing else in `decision-4` changes.
- `asdlc branch check` prints nothing on this task's own branch, posted as evidence on
  the pull request - this is what proves the pull request touches only this one
  document.
- No image is owed by this task: nothing drawn in the app changes.
- This task reads `a-command-line-a-person-can-read`'s plan Step 2 before building.
- `asdlc document check` passes on this task's own branch, posted on the pull request.
- The pull request's push is verified on GitHub (`gh pr view <n> -R bruk-io/steg --json
  headRefOid,changedFiles`) before reporting this task done.
