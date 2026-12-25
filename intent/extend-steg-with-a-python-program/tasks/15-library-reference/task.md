---
kind: task
step: 11
delivers: [R25]
depends: [14-suggested-keys, 11-action-timeout]
size: 3
---
# Task: The Python library has a generated reference page

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

**Must be on `main`, built, first** (another intent's work; if it is not, stop and say so): Step 1 of `read-reference-docs-for-the-cli-and-api`, built (the generator, C9 of the spec).

Plan step 11: R25. It goes last, so that the page is made from the finished library; `just check` holds it to any later change.

The renderer, `just generate-reference` and the comparing test belong to `read-reference-docs-for-the-cli-and-api`: `render()` in `crates/steg/src/reference.rs` returns a list of (file name, text) pairs that the recipe and test loop over. Add a page to it; make no second generator.

- `python/reference.py` (new) renders `docs/reference/python.md` from the library by `inspect` (public classes, functions, signatures and docstrings) and from the API description, given to it as JSON by the Rust side: each method's call form and each event's handler form. It reads nothing else from the machine.
- `crates/steg/examples/generate_reference.rs` writes it with the other pages, `crates/steg/src/reference.rs` holds what they share, and `crates/steg/tests/reference.rs` compares it. Run Python through uv with `--python ">=3.14"`, never a bare `python3`.
- `docs/reference/` already counts as `steg`'s for the test selector if that plan's step 2 is built; a change under `python/` must also run the comparing test.

Try it: read `docs/reference/python.md`; change a docstring and run `just check`.

## Done when

- `docs/reference/python.md` is committed, and `just generate-reference` on a clean checkout with no server leaves `git status` clean.
- `just check` fails when a public function of the library is added without regenerating.
- The page holds no home directory or other machine path.
- `just check` passes.
