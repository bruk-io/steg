---
name: testing
description: The team's testing policy - which kind of test proves what, where doubles are allowed, how to run the repository's own checks, and how to record their output on the task's pull request as evidence. Load it before writing, changing, reviewing or planning tests, before fixing a bug, and before saying any task is done, even a small one. Without it, agents mock internals, assert on calls, edit the test that judges a bug fix, and report "tests pass" with nothing posted on the pull request.
---

# Testing and verifying work

- Owner: the team. Changes arrive as pull requests to this skill, approved by whoever merges
  them.
- Source: this skill, `.claude/rules/testing.md`, and one techniques file per language beside
  it (`.claude/rules/testing-rust.md`, `.claude/rules/testing-python.md`).
- Enforced by: the repository's own checks and CI, for what they catch. Nothing mechanically
  stops a bug fix from editing an existing test; that rule, like the rest of this skill, is
  advisory, and a reviewer holds it (`.claude/skills/reviewing-a-pull-request/SKILL.md`).

A test is evidence that something works, so it should prove one named thing, and its failure
should say what broke. The evidence that a task is done comes from the toolchain, posted on
its pull request, never from an agent's account of it.

## Choosing a test

Name a test by what it proves, not by how big it is.

| Kind | Proves | Doubles |
|---|---|---|
| Unit | Logic: a function that takes data and returns data | None |
| Functional | Behaviour: a feature through its public entry point, with the outside world faked at the boundary | Fakes at the boundary only |
| Adapter | One gateway (a database, an HTTP client, a queue) against the real thing or its official emulator | None |
| End to end | A user's path through the deployed system | None |

"Integration test" means a different thing to each reader, so don't use it: say which of the
four it is.

- Start from the outside. Write the functional test for the behaviour first, then unit tests
  for the logic it needs.
- Most logic should be pure, so most tests are cheap unit tests with plain inputs. When a test
  needs a page of setup and a stack of mocks, the code made that choice: move the decision out
  of the code that does I/O, then test the decision.
- Doubles appear only at the boundary with the outside world, and only as fakes: a working
  in-memory version that holds state. Assert on the fake's state afterwards, not on which calls
  were made. Never mock the code under test or its collaborators inside the boundary.
- Time, randomness and ids enter as parameters, so a test passes them in. Never patch the clock
  or a random generator.
- Test the shell (the thin code that reads files, calls networks, writes databases) lightly: an
  adapter test or two, not every branch.

## Writing a test

- One behaviour per test, named for that behaviour in the domain's words.
- Arrange, act, assert, in that order, with the assertion saying what the reader should expect.
- A test is independent: it builds its own data, cleans up after itself, and passes alone and
  in any order.
- Follow the repository's existing tests: their layout, framework and helpers. Where they
  differ from this policy, the repository's conventions govern; raise the difference on the
  pull request rather than restyling tests you weren't asked to touch.

## Languages

Techniques expire faster than principles, so they live in one rule per language, delivered when
you touch that language's tests:

- Rust: `.claude/rules/testing-rust.md`.
- Python: `.claude/rules/testing-python.md`.
- Swift, Kotlin and TypeScript: none yet. Onboarding a new area of the repository drafts its
  techniques from the tests it already has, as a rule under `.claude/rules/`. Until then,
  follow the repository's existing tests and don't invent techniques.

## Verifying work

Check as you go, with the repository's own commands, in tiers:

- The worker runs the change's tier: the tests of what the change touches, and the static
  checks (lint, types).
- The full check runs once, at the final commit, by whoever finishes the task. A reviewer reads,
  and runs only a test that settles a doubt.
- CI confirms it.

The commands are the repository's own: run through `just`, never `cargo` directly, as this
repository's `CLAUDE.md` says; `just` lists them. When a command you need isn't one of them,
say so on the pull request rather than guessing.

### Bugs

1. Reproduce the bug as a failing test before changing any code, in a new test file, and
   confirm it fails for the expected reason, not a typo or a missing import.
2. Commit the failing test on its own.
3. Fix the code without editing that test or any other existing test. Nothing mechanically
   stops you from editing an existing test, so put the reproducing test in a new file
   regardless: review holds this rule now (`.claude/skills/reviewing-a-pull-request/SKILL.md`),
   not a guard. If an existing test is itself wrong, say so on the pull request and ask the
   engineer.

### UI changes

Build it, take a screenshot, compare it with the design, and adjust. Two or three rounds is
normal. Attach the final screenshot to the pull request.

### When a check is wrong

A check or test that looks wrong is a finding on the pull request, not something to change now.
Never weaken a check, skip a test or loosen an assertion to make a change pass.

### Processes and threads

Code that starts a child process or a thread owns its end. Before saying the task is done, list
every path that can end it or drop its last handle (the ordinary end, an early return, an error
branch, a shutdown) and check that each one still waits on the child or joins the thread, with
a test for each path that uses a real process and a bounded wait. Where a path leaves one
running on purpose, such as a server that outlives the client that started it, say so on the
pull request, with what is left behind and who takes it over.

## Recording the evidence

Before saying a task is done, run the change's tier yourself, from the task's worktree, and
post the result as a comment on the task's pull request, so the reviewer judges the tool's
output rather than an account of it. A comment holds:

- the commit it ran at (`git rev-parse HEAD`)
- the exact command line, with nothing wrapped around it: no `sh -c`, no pipe, no `tail`. A
  pipeline exits with the status of its last command, so `just check | tail -1` reports
  `tail`'s exit code and reads as a pass whatever the check did. When a command really does
  need a shell, start it with `set -o pipefail`.
- its exit status
- its output, or the tail of it for a long run

Checks can take minutes: give the Bash call a long timeout (up to 600000 ms) or run it in the
background and wait for it. For a bug, also post the failing run of the reproducing test from
step 1, before the fix.

Every proof step the plan or an acceptance criterion calls for is posted this way, including a
demonstration you will revert and never commit, such as showing that a check refuses a
disallowed change. Post it while the tree is in that state, then revert. The worktree being
clean afterwards is no reason to describe a run in a comment instead: a reviewer cannot judge a
run that was only described.

A negative control is a pair of such comments, both posted at the same, final commit, after
your last change: the failing run, made by removing or disabling the mechanism with an
uncommitted scratch edit, then the passing run, made by restoring the worktree to clean before
running again. Post both before moving on to other work; don't let the scratch edit outlive the
comment that proves it ran.

Never post a failing test's output, an environment dump, or `env`'s own output without first
running it and confirming it prints nothing from this machine's environment (it holds
credentials). When in doubt, summarise the output in your own words on the pull request and say
that is what you did, rather than paste it.

Write a departure from the plan as a comment on the pull request when you make it, not at the
end: what changed and why. A merge or a rebase that forces a decision the plan did not make,
such as which existing code or name to reuse for something new, is a departure like any other;
so is a file the plan did not list. Read your comments once more before handing back and
correct any sentence that was true earlier and is not now. A reviewer who has to reconstruct a
decision from the history will report it, even when the decision was right.

Done is measured against the task's acceptance criteria in its `task.md`, written as things a
check can show ("every test in `test_status.py` passes", "the lint command exits 0"). Whether
the pull request is ready to merge is for its reviewer to say; the person merging decides last.

A change to what a person sees needs to be seen. When the change alters anything an app draws,
its pull request's description carries an image of the result, placed so a reviewer sees it
without checking the branch out. A UI pull request's image (and, for motion, its recording)
comes from `just capture-gallery` for a component shown in the gallery, or from
`just capture-scenario <name>` for the app's own running terminal view, never from a worker
launching the app or capturing the screen. Show the state the change is about, and the state
before it when the difference is the point. A diff cannot show that a pane is drawn in the
right place; a picture can, and the person merging may be reading on a phone.

Keep captures small and about the change:

- Run only the scenarios the change can affect, and name them on the pull request with a line on
  why. Never rerun the whole set for one task.
- Prove behaviour with a scenario that checks state and writes no images (`stills = false`).
- Take stills only of what changed, at most five. Add `recording = true` only when the change is
  motion: encoding a recording takes far longer than the rest of a run.

Check a criterion clause by clause before your comments say it is covered. A criterion with two
verbs ("a session takes the next colour, and its colour can be changed") needs a test for each,
reached the way a caller would reach it. Say in your comments which test proves which clause,
and name any clause that has none; "covers every acceptance criterion" as a summary line is a
claim nobody can check.

Do the same for branches. When the plan, a criterion or your brief names a case as worth
proving, such as an error path, a refusal, a retry, the edge of a range or one direction of a
pair, write a test that reaches that branch and name it in your comments beside the case.
Working code with no test reaching it is unproven, however obviously right it reads, and a test
of the ordinary path does not reach it. A test whose name says something never changes has to
capture enough state to fail if it did.

Tick off the plan's own proof against the diff before you finish. When the plan's proof section
lists specific cases, methods or the rows of a table as what proves a criterion ("each exit
status in the table", "show, then a plain close, then swap, against the pane being closed"), go
down that list one item at a time and write beside each the test that reaches it. An item with
no test is either written now or named in your comments as dropped, with the reason, as a
departure from the plan. A table in a plan is not a run, and a test of one method does not
cover the others the plan named beside it.

Give every test you offer as proof a negative control. Before your comments cite a test as
showing that a mechanism works, remove or disable that mechanism in a scratch edit, run the
test, post the failing run as a comment on the pull request, restore the code and post the
passing run. Do it for the test behind the main mechanism of each acceptance criterion, for
each test the plan's proof names, and for each test that claims something never changes; an
ordinary unit test of a pure function does not need one. Watch how it fails: a test that still
passes, or that fails faster or for another reason than you expected, is telling you it was
never exercising the mechanism, because something else produces the same outcome (an earlier
refusal, a helper's leftover state, a value that was already right). Writing the test before
the code and recording it failing is the cheapest control there is; a test written after the
code has never been seen to fail until you make it.
