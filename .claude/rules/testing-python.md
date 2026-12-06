---
paths:
  - "tools/tests/**/*.py"
  - "tools/src/**/*.py"
---
# Testing the Python tools

Applies to the tools in tools/ and their tests. These are the team's general Python testing
techniques, narrowed to how this repository runs them; where these tests already do something
differently, they govern.

## Layout

- A folder per kind of test, named for what it proves: `tools/tests/unit/`,
  `tools/tests/adapter/`. Only a functional folder, if one is added, uses doubles.

## Logic

- Put the decision in a function that takes plain data and returns a value saying what should
  happen next (an Enum, or a frozen dataclass when the step carries data). The function that
  does the I/O calls it and acts on the result. `tools/tests/unit/` tests these decision
  functions with plain data, as a table of cases with `pytest.mark.parametrize` (see
  `test_affected.py`).
- `now`, `rng` and id generators are parameters with production defaults at the edge. A test
  passes a fixed `datetime` or `random.Random(0)`. Never `unittest.mock.patch` the clock,
  `random` or `uuid`.

## Fakes

- A fake is a small class implementing the same `Protocol` as the real gateway, holding its
  state in plain collections. `unittest.mock.Mock`, `MagicMock` and `patch` are not fakes;
  don't use them on code inside the boundary, and don't assert on `called_with`.
- `tools/tests/adapter/` runs a tool against this repository's real workspace, with no doubles.
  A new tool that reads git or cargo gets one test there. A real temporary directory
  (`tempfile.TemporaryDirectory`, pytest's `tmp_path`) is cheap and is not a double.

## Running

- `just test-tools` runs them. One file:
  `uv run --project tools pytest -q tools/tests/unit/test_affected.py`.
- A test that is slow or needs the network belongs in the adapter folder, marked so the fast
  tier can leave it out.
