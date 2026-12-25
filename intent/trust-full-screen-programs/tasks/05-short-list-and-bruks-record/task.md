---
kind: task
step: 5
delivers: [R5, R6]
depends: [04-written-check-and-machine-lines]
size: 2
---
# Task: Bruk goes through the short list, and every line passes

## What to build

Step 5 of `intent/trust-full-screen-programs/plan.md`: the short list Bruk goes through himself, and his results. It builds on `docs/acceptance/full-screen-programs.md` and `just check-full-screen` from task `04-written-check-and-machine-lines`.

- Add to the acceptance document a short list written so Bruk can follow it in the built app: every Claude Code line, and, for all four programs, that no redraw is seen half drawn and the lines that need a real window (focus on switching apps, colours in light and dark, mouse). Each entry names its line id, what to do and what passes.
- The builder records no by-hand line. Bruk does; until then they read "not run". The pull request stays unmerged until his results are in it.
- Run `just check-full-screen` again and keep its record.
- A machine or by-hand line that fails is not fixed on this task. A fix within the spec's requirements is its own task with a test, after which the check is run again. A failure that needs another terminal name (spec Q3 and C5), or a feature no requirement asks for, goes back to Bruk as a change of the spec.

## Done when

- The acceptance document holds the short list, covering every by-hand line.
- Every by-hand result in it was recorded by Bruk, with every line passing.
- A record from `just check-full-screen` has every machine line passing.
- The record holds no screen text, screenshot, path under a home directory or host name.
- `just check` passes.
