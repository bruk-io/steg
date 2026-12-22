"""`ui_runs` covers every real input of the five tools it gates - bound to each tool's own
constant, not a copy of the path string, so a tool that starts reading a new folder (or
renames one it already reads) fails here instead of being silently skipped.

The pull request 262 review asked for this where it is cheap: each of these five tools
already names its own inputs as a module-level constant `ui_runs`/`check_affected.py` can
import directly. `check-architecture`, `check-boundaries`, `check-shipped-features`,
`check-recipes` and `test-tools` have no such constant to bind to (their own real inputs are
either a `justfile`-only CLI argument with no Python-side name, or already named directly in
`tools/src/steg_tools/affected.py`'s own `GLOBAL_FILES`/`GLOBAL_FOLDERS`, which
`tools/tests/unit/test_affected.py` and `tools/tests/adapter/test_affected_real_workspace.py`
already exercise against the real workspace) - see the pull request's own inputs table for
the full accounting of all fifteen steps.
"""

from steg_tools import design_pages, foundations_generate, foundations_public_surface, ui_colours, ui_levels
from steg_tools.affected import Crate
from steg_tools.check_affected import ui_runs

CRATES: tuple[Crate, ...] = (Crate("steg-ui", "crates/ui", frozenset(), frozenset()),)

# Each real input, read directly from the tool that declares it - never copied as a string.
TOOL_INPUTS = {
    "check-foundations: data file": foundations_generate.REPO_ROOT_RELATIVE_DATA_FILE,
    "check-foundations: generated file": foundations_generate.REPO_ROOT_RELATIVE_GENERATED_FILE,
    "check-foundations-public-surface: src": foundations_public_surface.REPO_ROOT_RELATIVE_SRC_DIR,
    "check-foundations-public-surface: gallery": foundations_public_surface.REPO_ROOT_RELATIVE_GALLERY_DIR,
    "check-ui-levels: src": ui_levels.UI_SRC,
    "check-ui-colours: src": ui_colours.UI_SRC,
    "check-ui-colours: design data": ui_colours.DESIGN_DATA,
    "check-ui-colours: gallery": ui_colours.GALLERY,
    "check-design: data file": design_pages.DATA_FILE,
    "check-design: Tokens page": design_pages.TOKENS_PAGE,
    "check-design: Details page": design_pages.DETAILS_PAGE,
}


def test_every_named_tool_input_turns_the_ui_family_on() -> None:
    not_covered = [label for label, path in TOOL_INPUTS.items() if not ui_runs((path,), CRATES)]
    assert not_covered == []
