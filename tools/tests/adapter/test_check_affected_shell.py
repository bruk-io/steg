"""`crates_line`'s own output, against the real shell `justfile`'s `check-affected` reads it with.

The unit suite in tests/unit/test_check_affected.py proves `crates_line` returns the right
string; this is the other half, against bash's own real `eval` - the boundary that actually
broke (found while building this task): an unquoted multi-crate `CRATES=-p a -p b` line, once
`eval`-ed, is parsed as the assignment `CRATES=-p` followed by a separate command `a -p b`.
"""

import shlex
import subprocess

from steg_tools.check_affected import crates_line


def eval_and_read_crates(line: str) -> subprocess.CompletedProcess[str]:
    """Run `eval '<line>'; printf '%s' "$CRATES"` in a real bash, the way `justfile` does."""
    script = f'eval {shlex.quote(line)}; printf "%s" "${{CRATES:-}}"'
    return subprocess.run(["bash", "-c", script], capture_output=True, text=True)


def test_eval_recovers_a_single_crate_selection() -> None:
    result = eval_and_read_crates(crates_line("-p steg-kernel"))
    assert result.returncode == 0
    assert result.stdout == "-p steg-kernel"


def test_eval_recovers_a_multi_crate_selection() -> None:
    result = eval_and_read_crates(crates_line("-p steg -p steg-kernel -p steg-server"))
    assert result.returncode == 0
    assert result.stdout == "-p steg -p steg-kernel -p steg-server"


def test_eval_recovers_all_and_none() -> None:
    assert eval_and_read_crates(crates_line("all")).stdout == "all"
    assert eval_and_read_crates(crates_line("none")).stdout == "none"
