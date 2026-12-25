---
kind: intent
author: Bruk Habtu
---
# Intent: A person or agent can read reference docs for the CLI and API that match the build

## Problem

An agent drafted this intent. It rests on a requirement already accepted and on what the repository holds today, not on a new request. The owner has not read or confirmed this wording; nothing here is quoted from the owner except what the requirement says.

The requirement, in `docs/spec/doc-13 - Spec-remote-hosts-and-distribution.md`:

- R62 (M2): "Reference docs for the CLI and the API are generated from the API description."

Today there are no such pages. What a reader has is:

- `--help` on the `steg` command.
- `steg api list` and `steg api show`, which a server answers, one method at a time or as the whole description.
- The specs under `docs/spec/`, which are written by hand and say what is to be built, not only what the build does.

So someone writing a script or a plugin, or an agent doing either, has no complete page to read. No generator of reference pages was found in the `justfile` or in `tools/`.

## Proposed outcome

- A person or agent can read reference pages for the CLI and the API without a server running.
- The pages list every command, method, parameter, event and error that the build has.
- The pages are generated from the API description, not written by hand.
- A change to the API that is not reflected in the pages fails `just check`.

## Affected users and systems

- The owner, and the coding agents that drive steg through the CLI (doc-1, section 2).
- Later, developers who install a release build and people who write plugins.
- `steg-sdk`, where the API description is; the repository's tooling and checks; its docs.

## Constraints

- The API description stays the one place a method, parameter, event or error is defined (decision-1).
- The pages describe the build they come from, never a planned or an earlier one.
- The repository is public: the pages carry no personal details or home paths.

## Open questions

### Q1: Where are the pages kept or published?

R62 does not say. Recommendation: Markdown files committed under `docs/`, so they are readable on the repository's host and by an agent with a checkout, and the check can compare them. No website in this intent.

### Q2: Is a separate form made for agents, beside the Claude Code skill of R53?

No requirement asks for one. Recommendation: no. The same plain Markdown serves a person and an agent, and teaching an agent to use the CLI belongs to the skill.

### Q3: What do the pages say about things the description may not hold?

The description gives each error its exit status. Other things are part of the CLI but not plainly in it: the forms a target can take, and `version`, `completion` and `--help`, which are not API methods (doc-2, section 2). Recommendation: the pages cover all of the CLI, and whatever they list comes from data the build itself uses, with as little hand-written text as possible.

### Q4: Are Python's interfaces part of this?

R62 names only the CLI and the API, and Python is not built. Recommendation: no, leave them to the work that builds Python.
