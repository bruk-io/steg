"""Bug reproduction (the owner's own finding on pull request 264): an unresolvable `base`
must refuse, not silently read as "no merge base, so nothing changed since it".

`changed_files`'s own `merge-base` call, read at `tools/src/steg_tools/workspace.py`'s
`git()`, returns an empty list on *any* git failure - an invalid ref exactly like a missing
error. `just check`'s own `test` step, and the scoped `check-affected` recipe, both diff
against `origin/main` by default; in a checkout where that ref cannot be resolved (never
fetched, a shallow clone, a renamed remote), this reads as "nothing changed since
origin/main" and the step that should run everything silently runs nothing instead - exactly
what this whole intent exists to prevent.

A new file, not a row in an existing table, per this repository's testing skill: a bug's
reproducing test lives on its own so the fix that follows never has to touch it.
"""

import pytest

from steg_tools import affected


def test_an_unresolvable_base_refuses_rather_than_reading_as_no_merge_base() -> None:
    with pytest.raises(Exception, match="."):
        affected.changed_files("origin/this-ref-does-not-exist-anywhere-ever-7f3a9c")
