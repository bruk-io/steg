"""`just _trim-cache`, the real recipe, run on a made-up `target/` in a scratch folder."""

import subprocess
from pathlib import Path

from steg_tools import workspace


def fill(folder: Path, files: int) -> None:
    folder.mkdir(parents=True)
    for number in range(files):
        (folder / f"dep-{number}").touch()


def trim(folder: Path, limit: int, files: int) -> str:
    root = workspace.repo_root()
    assert root is not None, "this test runs inside a git checkout"
    done = subprocess.run(
        [
            "just",
            "--justfile",
            str(root / "justfile"),
            "--working-directory",
            str(folder),
            "_trim-cache",
            str(limit),
            str(files),
        ],
        capture_output=True,
        text=True,
        timeout=60,
    )
    assert done.returncode == 0, done.stderr
    return done.stdout


def test_a_profile_whose_deps_hold_too_many_files_is_removed_and_the_rest_kept(
    tmp_path: Path,
) -> None:
    fill(tmp_path / "target/debug/deps", 60)
    fill(tmp_path / "target/release/deps", 3)

    said = trim(tmp_path, limit=20, files=50)

    assert not (tmp_path / "target/debug").exists()
    assert (tmp_path / "target/release/deps/dep-0").exists()
    assert "removed target/debug" in said


def test_nothing_is_removed_under_both_limits(tmp_path: Path) -> None:
    fill(tmp_path / "target/debug/deps", 3)

    assert trim(tmp_path, limit=20, files=50) == ""
    assert (tmp_path / "target/debug/deps/dep-0").exists()


def test_a_folder_with_no_target_is_left_alone(tmp_path: Path) -> None:
    assert trim(tmp_path, limit=20, files=50) == ""


def test_too_large_a_target_loses_its_debug_build(tmp_path: Path) -> None:
    fill(tmp_path / "target/debug/deps", 3)

    # Any size is past a limit of nothing.
    trim(tmp_path, limit=0, files=50)

    assert not (tmp_path / "target/debug").exists()
