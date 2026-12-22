"""Shared access to this repository's root, its workspace's `cargo metadata`, and its justfile's `just --dump`.

Every tool that reads the workspace's crates (steg-affected, steg-boundaries) does it
through here, so there is one place that knows how to find the repository and run
`cargo metadata`, not one copy per tool. steg-recipes reads the justfile the same way,
through `just_dump`.
"""

import json
import subprocess
from pathlib import Path


class GitCommandFailed(Exception):
    """A git command a caller needs to have actually succeeded did not; its own stderr is why.

    `git()` below silently returns `[]` on any failure instead - safe only for a caller
    that already reads "no lines" and "the command failed" as the same, correct thing (such
    as `repo_root()`'s own "not a git checkout" below). A caller for which a failure instead
    means "I don't actually know the answer" uses `git_strict` instead: found on pull
    request 264, `changed_files`'s own `merge-base` call used `git()`, so an unresolvable
    `base` (never fetched, a shallow clone, a renamed remote) silently read as "no merge
    base found" rather than refusing - and `since` became `[]`, exactly as if nothing had
    changed.
    """


def git(*args: str) -> list[str]:
    """Run git and return its stdout as non-empty lines, or an empty list if it failed."""
    done = subprocess.run(["git", *args], capture_output=True, text=True)
    return [line for line in done.stdout.splitlines() if line] if done.returncode == 0 else []


def git_strict(*args: str) -> list[str]:
    """Run git and return its stdout as non-empty lines.

    Raises:
        GitCommandFailed: the command exited non-zero - its own stderr, trimmed, is the reason.
    """
    done = subprocess.run(["git", *args], capture_output=True, text=True)
    if done.returncode != 0:
        raise GitCommandFailed(f"git {' '.join(args)}: {done.stderr.strip()}")
    return [line for line in done.stdout.splitlines() if line]


def head_exists() -> bool:
    """Say whether `HEAD` resolves to a real commit.

    False only for a repository with no commit yet at all (its very first commit hasn't
    happened) - the one case `--verify`'s own quiet failure names, distinct from any other
    reason a git command might fail.
    """
    done = subprocess.run(["git", "rev-parse", "--verify", "-q", "HEAD"], capture_output=True, text=True)
    return done.returncode == 0


def repo_root() -> Path | None:
    """Find the repository root, or None if this isn't a git checkout."""
    top = git("rev-parse", "--show-toplevel")
    return Path(top[0]) if top else None


def cargo_metadata(root: Path) -> dict[str, object] | None:
    """Run `cargo metadata` for the workspace at `root`, or None if it fails."""
    done = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        capture_output=True,
        text=True,
        cwd=root,
    )
    return json.loads(done.stdout) if done.returncode == 0 else None


def just_dump(root: Path) -> dict[str, object] | None:
    """Run `just --dump --dump-format json` for the justfile at `root`, or None if it fails."""
    done = subprocess.run(
        ["just", "--justfile", str(root / "justfile"), "--dump", "--dump-format", "json"],
        capture_output=True,
        text=True,
        cwd=root,
    )
    return json.loads(done.stdout) if done.returncode == 0 else None
