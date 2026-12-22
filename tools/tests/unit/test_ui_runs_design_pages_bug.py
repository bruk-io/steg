"""Bug reproduction (pull request 262's review): a diff confined to `check-design`'s own two
saved-page inputs is silently skipped by `check-affected`.

`ui_runs` (`check_affected.py`) decides whether the whole UI family, `check-design` among
them, runs. The task and R3 both claimed the UI family reads only `crates/ui/design/`,
`crates/ui/src/` and `crates/ui/gallery/`; read at `design_pages.py`'s own source
(`design_pages.TOKENS_PAGE`, `design_pages.DETAILS_PAGE`), `check-design` also reads two
files outside `crates/ui/` entirely and not in `GLOBAL_FILES`/`GLOBAL_FOLDERS` - a diff
confined to one of them must still turn the UI family on, so `check-design` runs.

A new file, not a new row in tools/tests/unit/test_check_affected.py's own `test_ui_runs`
table, per this repository's testing skill: a bug's reproducing test lives on its own, so
the fix that follows never has to touch it.
"""

from steg_tools import design_pages
from steg_tools.affected import Crate
from steg_tools.check_affected import ui_runs

CRATES: tuple[Crate, ...] = ()


def test_a_tokens_page_change_runs_the_ui_family() -> None:
    assert ui_runs((design_pages.TOKENS_PAGE,), CRATES) is True


def test_a_details_page_change_runs_the_ui_family() -> None:
    assert ui_runs((design_pages.DETAILS_PAGE,), CRATES) is True
