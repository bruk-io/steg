"""Refuse a declared `steg-app`/`steg-ui` dependency edge that carries GPUI's `test-support` feature.

`test-support` is the off-screen drawing the capture tool needs, and R11's own isolation keeps it
off a `normal` or `build` edge entirely: it reaches `steg-app` only through a `[dev-dependencies]`
edge and an `[[example]]` target. This is the standing check that edge never moves (doc-16 R12) -
wired into `just check`, not a one-off command.

Reading each watched package's own *declared* dependency edges, straight from `cargo metadata
--no-deps` (through `tools/src/steg_tools/workspace.py`'s `cargo_metadata`), rather than the
resolved, workspace-unified build graph a plain `cargo metadata` would give, is sufficient only
because of R11's own structure: `test-support` never sits on a `normal` edge any package shares
with `steg-app`, so there is no resolver-unification leak for a resolved-graph check to catch that
a declared-edge one would miss.

Usage: steg-shipped-features
"""

import sys
from dataclasses import dataclass

from steg_tools import workspace

# The feature R11 isolates, and the two packages that ship: the app itself, and the UI crate it
# links. Neither is config (no per-crate reason to carry, unlike boundaries.toml): the rule is
# the same one fixed policy, R12, for both.
WATCHED_FEATURE = "test-support"
WATCHED_PACKAGES = frozenset({"steg-app", "steg-ui"})
# cargo metadata spells a normal edge's `kind` as `None`, never the string "normal".
SHIPPED_KINDS = frozenset({None, "build"})


@dataclass(frozen=True)
class Violation:
    """A watched package's own normal or build dependency edge that declares `test-support`.

    `kind` is `"normal"` or `"build"` - never `"dev"`, which this check never flags.
    """

    crate: str
    dependency: str
    kind: str


def violations(metadata: dict[str, object]) -> tuple[Violation, ...]:
    """Say which of `steg-app`'s and `steg-ui`'s own declared edges carry `test-support` on a shipped edge."""
    found = []
    for package in metadata["packages"]:  # type: ignore[union-attr]
        if package["name"] not in WATCHED_PACKAGES:
            continue
        for dependency in package["dependencies"]:
            kind = dependency.get("kind")
            if kind not in SHIPPED_KINDS:
                continue
            if WATCHED_FEATURE in dependency.get("features", []):
                found.append(Violation(package["name"], dependency["name"], kind or "normal"))
    return tuple(found)


def format_violation(violation: Violation) -> str:
    """Report one violation, naming the crate, the dependency, the edge kind and why it matters."""
    return (
        f'{violation.crate} declares {violation.dependency} with its "{WATCHED_FEATURE}" feature on, on a '
        f"{violation.kind} dependency edge - the shipped binary would carry GPUI's off-screen drawing "
        f"capability with it (doc-16 R12). Move the feature onto a [dev-dependencies] edge."
    )


def main() -> int:
    """Check the real workspace's `steg-app` and `steg-ui` packages for a shipped `test-support` edge."""
    root = workspace.repo_root()
    if root is None:
        print("steg-shipped-features: not in a git repository", file=sys.stderr)
        return 2
    metadata = workspace.cargo_metadata(root)
    if metadata is None:
        print("steg-shipped-features: cargo metadata failed", file=sys.stderr)
        return 1
    found = violations(metadata)
    for violation in found:
        print(format_violation(violation))
    return 1 if found else 0
