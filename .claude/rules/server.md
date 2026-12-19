---
paths:
  - "crates/server/**"
---
# The server

Applies to code in crates/server. `crates/server/CLAUDE.md` has what this package is, its
dependencies and its tests; this file is the judgement `boundaries.toml` can't make for you.

- The server owns every session, tab, pane and running program. A client asks the server and
  draws what it reports; it never keeps a copy it treats as the truth (R1, R2).
- How it starts, detaches and stops is `backlog/docs/doc-8 - Spec-server-and-sessions.md`
  (R99), and that code lives here, not in any client.
- The wire protocol it speaks is `backlog/docs/doc-14 - Spec-wire-protocol.md`, and the
  decisions behind it are
  `backlog/decisions/decision-1 - The-one-description-stegs-API-is-defined-in.md` and
  `backlog/decisions/decision-2 - stegs-wire-protocol.md`.
