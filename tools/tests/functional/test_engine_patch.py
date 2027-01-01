"""The vendored engine is upstream's plus steg's patches in `third_party/`, and the build knows
which patches those are (third_party/README.md). Real files and a real `git apply`."""

import hashlib
import subprocess
import tomllib
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[3]
# In the order they are applied to upstream.
PATCHES = [
    ROOT / "third_party" / "ghostty-wrap-marks.patch",
    ROOT / "third_party" / "ghostty-prompt-marks.patch",
]


def test_the_build_is_stamped_with_the_patches_it_compiles() -> None:
    """A stale stamp would leave a warm `target/` linking the engine as it was."""
    config = tomllib.loads((ROOT / ".cargo" / "config.toml").read_text(encoding="utf-8"))
    stamp = config["env"]["GHOSTTY_SOURCE_URL"]
    named = [
        f"{patch.name}:sha256:{hashlib.sha256(patch.read_bytes()).hexdigest()}"
        for patch in PATCHES
    ]
    assert stamp == "+".join(["vendored", *named])


@pytest.mark.parametrize("patch", PATCHES, ids=lambda patch: patch.name)
def test_the_engine_source_holds_the_patch_as_committed(patch: Path) -> None:
    """An edit to the engine that the patch does not record would not change the stamp."""
    applied = subprocess.run(
        ["git", "apply", "--reverse", "--check", "--directory=third_party/ghostty", str(patch)],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    assert applied.returncode == 0, applied.stderr
