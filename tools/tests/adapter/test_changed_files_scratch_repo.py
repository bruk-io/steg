"""`changed_files`'s two genuinely different failure/edge shapes, against real scratch git
repositories (never this repository's own) - the real gateway the unit suite cannot reach:

- A real checkout where `origin/main` cannot be resolved at all (never fetched, a shallow
  clone, a renamed remote) - the recipe-level shape of the bug on pull request 264:
  `steg-affected`/`steg-check-affected` must refuse, naming `git fetch origin`, not print a
  plausible-looking but wrong answer.
- A real checkout with no commit yet at all (its very first commit hasn't happened) - the
  one legitimate case where a missing ref is not an error (`.github/workflows/ci.yml` pins
  `fetch-depth: 0`, so this is never CI's own shape of this problem; it is `head_exists`'s
  own name for the one case that is not a wrong `base` at all).
"""

import os
import subprocess
from pathlib import Path

import pytest

from steg_tools import affected, workspace

_COMMIT_ENV = {
    "GIT_AUTHOR_NAME": "steg-tools-test",
    "GIT_AUTHOR_EMAIL": "steg-tools-test@example.invalid",
    "GIT_COMMITTER_NAME": "steg-tools-test",
    "GIT_COMMITTER_EMAIL": "steg-tools-test@example.invalid",
}


def _run(args: list[str], cwd: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(args, cwd=cwd, capture_output=True, text=True, env={**os.environ, **_COMMIT_ENV}, check=True)


def test_steg_check_affected_refuses_when_origin_main_cannot_be_resolved(tmp_path: Path) -> None:
    """A real repository, one real commit, no remote at all - `origin/main` cannot resolve.

    A minimal `Cargo.toml` so `cargo metadata` itself succeeds and execution actually
    reaches `changed_files`'s own `base` resolution, rather than failing one step earlier
    for an unrelated reason (no workspace at all).
    """
    _run(["git", "init", "-q"], tmp_path)
    (tmp_path / "Cargo.toml").write_text('[package]\nname = "scratch"\nversion = "0.1.0"\nedition = "2021"\n')
    (tmp_path / "src").mkdir()
    (tmp_path / "src" / "main.rs").write_text("fn main() {}\n")
    (tmp_path / "a.txt").write_text("hi\n")
    _run(["git", "add", "Cargo.toml", "src/main.rs", "a.txt"], tmp_path)
    _run(["git", "commit", "-q", "-m", "init"], tmp_path)

    result = subprocess.run(["steg-check-affected"], cwd=tmp_path, capture_output=True, text=True)

    assert result.returncode != 0
    assert "origin/main" in result.stderr
    assert "git fetch origin" in result.stderr
    assert result.stdout == ""  # never a plausible-looking CRATES=/UI=/ARCHITECTURE= line


def test_changed_files_with_no_commit_yet_counts_the_index_explicitly(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """No commit has ever been made - `head_exists()` is False, handled explicitly, not read
    as "nothing changed": a staged file (which would become the first commit) still counts.
    """
    _run(["git", "init", "-q"], tmp_path)
    (tmp_path / "staged.txt").write_text("hi\n")
    _run(["git", "add", "staged.txt"], tmp_path)
    (tmp_path / "untracked.txt").write_text("bye\n")

    monkeypatch.chdir(tmp_path)
    assert workspace.head_exists() is False

    changed = affected.changed_files("origin/main")  # never reached: head_exists() is False first

    assert "staged.txt" in changed
    assert "untracked.txt" in changed
