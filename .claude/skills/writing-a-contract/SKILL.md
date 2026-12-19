---
name: writing-a-contract
description: Write and keep the contract for a large feature that spans repositories - the behaviour and states every client implements, the API between repositories, the analytics events table, the traces and logs, and which child task builds which part - as the "Contract" section of the intent's spec. Load it when you write the spec for an intent, before splitting it into child tasks, before checking a child's plan against the contract, and when a worker asks for a contract change. Without it, platforms name the same event differently, two tasks build the same endpoint, and plans are approved against a contract nobody wrote down.
---

# Writing a contract

- Owner: the team. Changes arrive as pull requests to this skill.
- Source: this skill and `contract.md` beside it.
- Enforced by: the orchestrator, who checks each child's plan against the contract before its
  engineer approves it, and checks across repositories when the children reach review.
  Advisory otherwise.

A large feature is built by several workers in several repositories at once, and none of them
can see the others' work. The contract is the one place they agree: what the feature does,
what crosses each boundary, what is measured and observed, and who builds which piece. If it
isn't in the contract, two workers will each decide it differently.

## When to write one

Write a contract when an intent's children touch more than one repository, or more than one
layer that another team owns. A feature inside one repository and one layer needs a plan, not
a contract.

Write it before the child tasks are split, since the split comes from "Who builds what".

## Where it lives

The contract is the `## Contract` section of `intent/<slug>/spec.md`, not a document of its
own. The guard behind `asdlc branch check` lets a `spec/<slug>` branch change only
`intent/<slug>/spec.md`, and a `task/<slug>/<task>` branch change only its own `task.md` and,
when it marks a change, the intent's `plan.md` - no other file under `intent/` is reachable
from a task's branch. A contract kept anywhere a child's own branch could touch would let one
worker rewrite the single place every other worker relies on, so it goes where only a
`spec/<slug>` pull request can change it.

## Writing it

1. Copy `contract.md`, beside this skill, into a scratch file and fill it in from the intent
   and its spec. It becomes the spec's `## Contract` section, written on the `spec/<slug>`
   branch once the intent is on `main`.
2. **Behaviour and states.** Name every state the user or caller can be in, with what they see
   and the events that move between states. Use the same state names on every platform. Cover
   offline, empty, error and permission-denied explicitly.
3. **API.** For each operation that crosses a repository, name the owning repository and give
   the request, response and errors exactly enough that both sides can build against it alone.
   Say how old clients behave.
4. **Analytics events.** One row per event: its name, every property with its type, the exact
   trigger, and every platform that sends it. Follow the team's analytics conventions if one
   exists; otherwise match the names already in use in the repositories.
5. **Traces and logs.** The spans and log events an on-call engineer needs to follow one
   request across repositories, with the ids that join them. Follow the team's observability
   conventions where they exist. No personal data in logs.
6. **Who builds what.** Every part of the contract maps to exactly one child task in one
   repository, with its dependencies. This table is the split: cut the child tasks from it,
   one `task/<slug>/<task>` per row, once the plan is on `main`, then fill in each task's id.
7. Open the `spec/<slug>` pull request with the whole spec, including this section, and merge
   it like any other document. There is nothing further to add elsewhere: each child task
   already points back to the contract through what it `delivers`, since a task's `delivers`
   is checked against the spec's own requirement ids.

## Keeping it

- Only the orchestrator opens the `spec/<slug>` pull request that revises the contract, with
  the engineer for anything that changes the rest of the spec. A worker who needs a change
  asks as a comment on its task's pull request, saying what and why; the orchestrator decides.
- Every change bumps the version, adds a line under "Changes", and notes each affected child
  task - as a comment on its pull request where one is open - so its worker re-reads the
  contract before continuing.
- Before an engineer approves a child's plan, check it against the contract: the states, the
  API shapes, the event names and properties, the spans. A difference is fixed in the plan or,
  if the contract was wrong, in the contract first.
- When the children reach review, check across repositories: the same event sent with the same
  properties everywhere, both sides of each API agreeing.
- Keep the contract, its changes and your checks in the spec itself and in comments on the
  pull requests that touch it. A restarted session picks up from `main` and the open pull
  requests, and that is all it will have.
