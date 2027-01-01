"""Which of `just check`'s own steps a scoped run should run, beyond `selection()` itself."""

import pytest

from steg_tools.affected import Crate, runs_for_prefixes
from steg_tools.check_affected import crates_line, ui_runs

# steg-app depends on steg-ui, one-directionally, the same shape the real workspace has
# (tools/tests/adapter/test_affected_real_workspace.py): nothing depends on steg-app, and
# steg-ui depends on nothing.
CRATES = (
    Crate("steg-kernel", "crates/kernel", frozenset(), frozenset({"serde"})),
    Crate("steg-server", "crates/server", frozenset({"steg-kernel"}), frozenset({"steg-kernel"})),
    Crate("steg-ui", "crates/ui", frozenset(), frozenset()),
    Crate("steg-app", "crates/app", frozenset({"steg-server", "steg-ui"}), frozenset({"steg-server", "steg-ui"})),
)

ARCHITECTURE = frozenset({"architecture/"})


@pytest.mark.parametrize(
    ("changed", "expected"),
    [
        (("architecture/some-view.c4",), True),
        (("crates/kernel/src/layout.rs",), False),
        (("justfile",), True),  # is_global fires regardless of the prefix
    ],
)
def test_runs_for_prefixes(changed: tuple[str, ...], expected: bool) -> None:
    assert runs_for_prefixes(changed, ARCHITECTURE, CRATES) == expected


@pytest.mark.parametrize(
    ("changed", "expected"),
    [
        (("crates/ui/src/lib.rs",), True),
        # steg-app depends on steg-ui, but nothing under crates/app/ is steg-ui's own
        # content, so a change confined to it must not turn the UI family on.
        (("crates/app/src/main.rs",), False),
        # check-foundations' generated file outside crates/ui/: a hand edit of it alone.
        (("crates/sdk/src/theme_builtin.rs",), True),
    ],
)
def test_ui_runs(changed: tuple[str, ...], expected: bool) -> None:
    assert ui_runs(changed, CRATES) == expected


def test_a_document_only_change_runs_neither_the_ui_family_nor_architecture() -> None:
    """R5's case, for the two non-crate rules this task adds (the crate-based half - `selection()` giving `none` -
    is already proven in tools/tests/unit/test_affected.py)."""
    changed = ("intent/full-check-every-change/spec.md",)
    assert ui_runs(changed, CRATES) is False
    assert runs_for_prefixes(changed, ARCHITECTURE, CRATES) is False


@pytest.mark.parametrize(
    "crates",
    [
        "all",
        "none",
        "-p steg",
        # The case that broke `eval` before `crates_line` quoted its value (found while
        # building this task): a multi-crate selection contains spaces.
        "-p steg -p steg-kernel -p steg-server",
    ],
)
def test_crates_line_quotes_its_value(crates: str) -> None:
    assert crates_line(crates) == f'CRATES="{crates}"'
