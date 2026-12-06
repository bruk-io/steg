---
name: reviewing-a-pull-request
description: How a reviewer judges a finished task's pull request - the passes it's judged against (bugs, security, compliance, evidence, size and plan), the severities, the nit cap, and how the verdict is posted. Load it before reviewing any finished task's pull request, even a small one. Without it, a reviewer uses GitHub's own approve or request-changes instead of posting one comment, misses a missing negative control, or lets an unexplained departure from the plan through.
---

# How the team reviews a pull request

A reviewer agent judges one finished task, from a fresh context: its diff against the
repository's default branch (`main`), judged against the task and this policy.

The review posts its findings and a verdict - clean, or changes requested, with counts of
Important and nit findings - as one comment on the task's pull request. It never uses GitHub's
own approve or request-changes review actions, and it never merges: a person merges.

## What the work is judged against

- The task: its `task.md` (the description and acceptance criteria) and its own `plan.md` when
  it has one, both under `intent/<slug>/tasks/<task>/`, and the evidence posted as comments on
  its pull request.
- The intent's spec, `intent/<slug>/spec.md`, including its "Contract" section when the intent
  spans more than one repository or layer (`.claude/skills/writing-a-contract/SKILL.md`). Only
  a `spec/<slug>` pull request changes it, opened by the orchestrator with the engineer's
  agreement.
- This policy, in full: steg's own additions are folded into the same passes, in the "Steg"
  section below.

## Passes

Tag every finding with its pass.

- **Bugs.** Logic errors, unhandled edge cases, regressions, code that won't build or run, and
  tests that don't test what they claim. Where the change starts a child process or a thread,
  ask which code waits on it, and follow every path that can end its life or drop its last
  handle: the ordinary end, an early return, an error branch, a shutdown. A path that leaves a
  child unreaped or a thread blocked for good is a finding, unless a comment on the pull
  request says why that path is meant to leave it and who takes it over.
- **Security.** Secrets or tokens in code or logs, input reaching a shell, a query or a file
  path unchecked, permissions widened, and errors swallowed instead of reported.
- **Compliance.** Does the change do what the task's plan says (its own `plan.md` when it has
  one, otherwise its step in the intent's `plan.md`), and meet each line of the task's "Done
  when"? Compare the files it touches with the plan's files and its order of work. Judge
  each criterion clause by clause: when a comment says a criterion is covered, find the test or
  recorded run behind each of its clauses, and treat a clause with nothing behind it as unmet,
  whatever the summary says. The same holds for a branch the plan, a criterion or the review's
  brief names as worth proving, such as an error path, a retry, a refusal or one direction of a
  pair: it needs a test that reaches that branch, and a test of the ordinary path does not
  cover it. A change that builds against something other than the contract is a finding. A
  departure from the plan is a finding unless a comment on the pull request says what changed
  and why. That includes a decision the plan never made because something outside its order of
  work forced it, such as a merge or a rebase that brought in code the plan had not seen: which
  file to touch, which existing name or code to reuse, which case to handle how. Finding such a
  decision in the history when nothing on the pull request mentions it is a finding even if the
  decision was right, and a comment that was true of an earlier state and never revisited does
  not count.
- **Evidence.** Were the checks posted as pull request comments run on this branch, after its
  last change, and did they pass? A comment posted before the last commit, or a check not
  posted at all, is a finding. So is a check posted through a pipe or a wrapper that hides its
  exit status, such as `sh -c '... | tail -1'` without `pipefail`: it can only ever read as a
  pass, so it is no evidence, and it is Important when a comment rests a claim on it. So is a
  proof step the plan or an acceptance criterion calls for that the pull request describes but
  no posted run shows, even when it was a demonstration meant to be reverted. A test cited as
  proof that a mechanism works needs a negative control: a posted pair of comments, the failing
  run with the mechanism removed and then the passing run with the worktree clean, both at the
  final commit. That applies to the test behind the main mechanism of each acceptance
  criterion, to any test the plan's proof names, and to any test that claims something never
  changes; it does not apply to every unit test. A missing control is a finding. Repeat at
  least one yourself, in a scratch edit you revert, and say which: a test that still passes
  with its mechanism removed proves nothing about it, and is Important. When you repeat one,
  trace why it fails, and check that no other branch, check or earlier condition on the same
  path would give the same result with the named mechanism in place: a control that fails by
  another route, or a test kept green by a second mechanism beside the named one, is no
  evidence for the named mechanism, even when it does cover the other. A change to what an app
  draws whose pull request shows no image of the result, or no recording where the change is
  motion or a sequence of interactions, is an Important finding: look at the image against the
  task and its design source, and say what you compared. Never put a failing test's output, an
  environment dump or `env`'s own output into your review comment without first confirming it
  carries nothing from this machine's environment (it holds credentials); summarise in your own
  words when in doubt.
- **Size and plan.** A plan is approved by the merge that put it on `main`: the intent's
  `plan.md`, and the `task.md` cut from one of its steps. A task of size 8 also has a plan of
  its own, `intent/<slug>/tasks/<task>/plan.md`, as the first commit of its branch, talking
  through the risk its `task.md` names; a size-8 task without one is an Important Compliance
  finding. A task of size 1 must really be small and mechanical, a few lines in a few files
  with no design choice left open; a design choice made on a size-1 task with nothing on the
  pull request saying so is an Important Compliance finding.

## Severity

- **Important**: breaks behaviour, leaves an acceptance criterion unmet, weakens a check or a
  test, leaks a credential, departs from the plan or the contract without saying so, or made a
  design choice no accepted plan covers.
- **Nit**: anything else. Report at most five nits per review, and summarise the rest as a
  count.

The verdict is `changes` when there is at least one Important finding, and `clean` otherwise;
nits alone don't send work back.

## Skip

- Anything the repository's own checks already enforce: formatting, lint and type errors they
  catch, tests they run.
- Wording and style preferences, unless the wording would make a reader or a model do the
  wrong thing.

## Steg

These add to the passes above for work in steg. The rules they cite are in `.claude/rules/`.

- **Boundaries** (Compliance). A change that breaks a line of `.claude/rules/architecture.md`
  is Important unless the task's plan says why: I/O in the kernel, session state kept in a
  client, a client reaching the server by anything but the public API, an API method defined
  outside the API description, or code that assumes a pane is a terminal.
- **Licence** (Compliance). Code copied or closely adapted from a GPL or AGPL source, Zed's
  terminal and editor crates above all, is Important, as is an exception added to the licence
  check. A new dependency or borrowed code with no source and licence named on the pull request
  is a Nit.
- **Requirements** (Compliance). The task cites spec requirement numbers. A change that does
  something no cited requirement asks for, or builds a name, flag or exit status the CLI design
  document does not have, is a finding.
- **Tests** (Bugs). A mocking crate used on code inside the boundary, a test that sleeps to
  wait, or a terminal test that inspects the emulator's internals instead of the screen, is a
  finding under `.claude/rules/testing-rust.md`.
- **Rust** (Bugs). Judge the change against `.claude/rules/rust.md` where clippy cannot: a
  trait used to share code, a wildcard arm or a flag-plus-field where an enum belongs, an error
  turned into a string, shared locked state with no reason given, or `unsafe` outside its one
  module. Anything the workspace's lints already catch is skipped, as above.
