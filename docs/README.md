# docs

- `spec/` is the product's spec: the numbered documents, `doc-1` (the overview) through
  `doc-17`, cited everywhere by id and by requirement number (`R`-numbers).
- `decisions/` is the product's decision records, cited by id. A decision record changes
  only by a pull request that contains nothing else.
- `history/board/` is the board steg was tracked on until 5 December 2026, before the
  move to asdlc 2. It is kept unchanged, only so the `TASK-n` ids cited in code comments
  still resolve. Nothing is added to it.

Work itself is tracked now as documents under `intent/` (asdlc 2): an intent, its spec,
its plan and its tasks, each added on its own branch and accepted when a person merges
its pull request.
