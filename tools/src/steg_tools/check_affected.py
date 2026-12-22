"""Decide which of `just check`'s own steps a scoped run should run for the current change.

Prints three lines the `justfile`'s `check-affected` recipe reads with `eval "$(...)"`:

  CRATES=<selection() string>   all | none | -p a -p b ...   (test/check-packages/lint)
  UI=yes|no                     check-design/foundations(-public-surface)/ui-levels/ui-colours
  ARCHITECTURE=yes|no           check-architecture

The decision lives in `affected.py` (`selection`, `touched_crates`, `is_global`,
`runs_for_prefixes`); `ui_runs` below is a small composition of two of those, kept here
because it is this tool's own rule rather than a general crate-selection primitive. This
file's `main()` only reads the diff and `cargo metadata` and prints what they decided -
the same thin shape `affected.py`'s own `main()` already is relative to `selection()`.

Usage: steg-check-affected [--base <ref>]
"""

import sys

from steg_tools import workspace
from steg_tools.affected import (
    Crate,
    changed_files,
    crates_from_metadata,
    is_global,
    runs_for_prefixes,
    selection,
    touched_crates,
)

ARCHITECTURE_PREFIXES = frozenset({"architecture/"})


def crates_line(crates: str) -> str:
    """Format the `CRATES=` line `main()` prints, safe for `justfile`'s `eval "$(...)"` to read back.

    Quoted: unlike `all`/`none`, a `-p a -p b` selection contains spaces, and `eval` parses an
    unquoted `CRATES=-p a -p b` as the assignment `CRATES=-p` followed by a separate command
    `a -p b` - found while building this task, where an unquoted `CRATES=-p steg -p steg-kernel
    -p steg-server` evaluated as `CRATES=-p` followed by running `steg -p steg-kernel -p
    steg-server` as a command, failing with "steg: command not found".
    """
    return f'CRATES="{crates}"'


def ui_runs(changed: tuple[str, ...], crates: tuple[Crate, ...]) -> bool:
    """Say whether the UI family (design/foundations/foundations-public-surface/ui-levels/ui-colours) should run.

    True when `is_global` fires for any changed file, or steg-ui is touched directly -
    deliberately `touched_crates`'s own direct set, not `selection()`'s dependents-expanded
    one: a change confined to crates/app/ (which depends on steg-ui) must not turn this on,
    since nothing under crates/app/ is steg-ui's own content.
    """
    return any(is_global(path) for path in changed) or "steg-ui" in touched_crates(changed, crates)


def main() -> int:
    """Print the three scope lines for the current change."""
    base = sys.argv[2] if len(sys.argv) == 3 and sys.argv[1] == "--base" else "origin/main"
    root = workspace.repo_root()
    if root is None:
        print("steg-check-affected: not in a git repository", file=sys.stderr)
        return 2
    metadata = workspace.cargo_metadata(root)
    if metadata is None:
        print("steg-check-affected: cargo metadata failed, so every step runs", file=sys.stderr)
        print(crates_line("all"))
        print("UI=yes")
        print("ARCHITECTURE=yes")
        return 0
    changed = changed_files(base)
    crates = crates_from_metadata(metadata, root)
    print(crates_line(selection(changed, crates)))
    print(f"UI={'yes' if ui_runs(changed, crates) else 'no'}")
    architecture = runs_for_prefixes(changed, ARCHITECTURE_PREFIXES, crates)
    print(f"ARCHITECTURE={'yes' if architecture else 'no'}")
    return 0
