"""The vendored engine is upstream's plus `third_party/ghostty-wrap-marks.patch`, and the build knows
which patch that is (third_party/README.md). Real files and a real `git apply`."""

import hashlib
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
PATCH = ROOT / "third_party" / "ghostty-wrap-marks.patch"


def test_the_build_is_stamped_with_the_patch_it_compiles() -> None:
    """A stale stamp would leave a warm `target/` linking the engine as it was."""
    config = tomllib.loads((ROOT / ".cargo" / "config.toml").read_text(encoding="utf-8"))
    stamp = config["env"]["GHOSTTY_SOURCE_URL"]
    digest = hashlib.sha256(PATCH.read_bytes()).hexdigest()
    assert stamp == f"vendored+{PATCH.name}:sha256:{digest}"


def test_the_engine_source_holds_the_patch_as_committed() -> None:
    """An edit to the engine that the patch does not record would not change the stamp."""
    applied = subprocess.run(
        ["git", "apply", "--reverse", "--check", "--directory=third_party/ghostty", str(PATCH)],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    assert applied.returncode == 0, applied.stderr
