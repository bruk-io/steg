---
kind: task
step: 3
delivers: [R1, R4, R5, R6, R8, R13, R24]
depends: [03-run-plugins]
size: 5
---
# Task: Plugin environments follow their declarations and lock files

## What to build

Read `intent/extend-steg-with-a-python-program/spec.md` for the requirements named here and `intent/extend-steg-with-a-python-program/plan.md` for the step.

Plan step 3, second part: R4, R5 and R6 on top of the supervisor of task `03-run-plugins` (`crates/server/src/plugins.rs`). Size 5: the behaviour of an outside program, and a test index to serve. It is not split further, since the flags and their proof are one change.

- **A changed declaration.** The server keeps a copy of the PEP 723 block last synced, in the plugin's state directory. When the block differs, or there is no copy, it first runs `uv sync --python ">=3.14" --exact --script <entry>` in the same process group, and writes the copy only if that succeeds. `--exact` is nowhere else.
- **A lock file.** With `<entry>.lock` present add `--locked` to both commands. A stale lock makes the plugin `failed` with uv's message, and nothing is written.
- **Tests** serve their own index on 127.0.0.1 with small wheels they write, set it as `UV_DEFAULT_INDEX` with `NO_PROXY=127.0.0.1`, answer `Cache-Control: max-age=0` and count requests (uv has no `UV_NO_INDEX`). Keep the other settings of task 03's tests. The plan tried uv 0.12.15; CI pins another version, so rely on the tests.

Try it: list a script with a dependency, restart twice, then take the dependency out and restart.

## Done when

- Two files with the same declaration, and two with none, each print a different `sys.prefix`; `VIRTUAL_ENV` and a `PYTHONHOME` set in the login environment are not seen.
- A folder plugin importing a second module, with a current and then a stale lock file, leaves the folder's files and bytes unchanged and no `__pycache__`.
- After a newer wheel is added, a second start uses the same version and asks the index nothing; with the index stopped it still runs, with and without a lock file.
- A changed declaration is resolved again and a dependency taken out is gone.
- A unit test shows `--exact` only in the sync for a changed declaration.
- `just check` passes.
