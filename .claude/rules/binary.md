---
paths:
  - "crates/steg/**"
---
# The steg package

Applies to code in crates/steg.

- What this package is, what it may depend on and how to test it: `crates/steg/CLAUDE.md`.
- No command, flag or exit status is written by hand. They come from the API description
  (`backlog/docs/doc-2 - Spec-CLI.md`,
  `backlog/decisions/decision-4 - The-CLI-keeps-stegs-grammar-and-follows-Rex-where-undecided.md`);
  read doc-2 before changing how anything prints.
