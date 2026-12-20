"""Refuse any workspace member that carries GPUI's `test-support` feature onto a shipped edge.

`test-support` is the off-screen drawing the capture tool needs, and R11's own isolation keeps it
off a `normal` or `build` edge entirely: it reaches `steg-app` only through a `[dev-dependencies]`
edge and an `[[example]]` target. This is the standing check that edge never moves (doc-16 R12) -
wired into `just check`, not a one-off command.

Every workspace member is watched, not a fixed pair of names: `cargo build --workspace` unifies
a normal edge on any member into the shipped app, so a leak on a third crate is exactly as live
as one on `steg-app` itself. `cargo metadata --no-deps` already returns only workspace members
(`workspace.cargo_metadata` always calls it that way), so reading every package in `metadata` is
reading every member - no `workspace_members` filter of its own is needed here.

Two separate mechanisms are checked, straight from the declared manifest data, never the
resolved build graph:

- `violations()` reads each member's own declared dependency edges and enforces R11: `test-support`
  never sits on a `normal` or `build` edge any workspace member declares. Reading the declared
  manifest rather than the resolved, workspace-unified build graph is enough for this one, because
  this very check is what keeps that property true - there is nothing left for a resolved-graph
  check to catch that this declared-edge one would miss, as long as it keeps running.
- `feature_violations()` reads each member's own `[features]` table, since a table entry such as
  `default = ["gpui_platform/test-support"]` turns `test-support` on for the shipped build - by
  that crate's own default feature set, by `--all-features`, or by a dependent crate turning the
  host feature on - none of which a dependency-edge check can see at all. Any entry naming
  `<a GPUI package>/test-support` (plain or weak, `?`) is treated as a violation regardless of
  which host feature it sits under and regardless of whether the GPUI dependency it names also
  has a `dev` edge elsewhere in the same manifest: a precise "only matters if unreachable except
  through a dev edge" rule would need to cross-reference every edge the table could ever touch,
  so this stays simple and strict instead and may flag a table entry that a closer reading would
  clear.

`GPUI_PACKAGES` names the dependencies this whole check turns on, by their real package name, so
a local rename (`[dependencies] gp = { package = "gpui_platform" }`) cannot hide an edge from
`violations()` (`cargo metadata`'s own `name` field is always the real package name) and is
resolved back to it for `feature_violations()` (which only ever sees the local name or alias,
since that is what a `[features]` table entry names). `missing_gpui_names()` is the guard: if
neither name is a dependency of any workspace member any more, this check has silently gone
dark - the same reason `steg_tools.boundaries.unknown_rules()` exists - and `main()` fails loudly
on it rather than reporting a clean workspace.

Usage: steg-shipped-features
"""

import re
import sys
from dataclasses import dataclass

from steg_tools import workspace

# The feature R11 isolates, and the dependencies that carry it - by their real package name, not
# a local rename. Neither is config (no per-crate reason to carry, unlike boundaries.toml): the
# rule is the same one fixed policy, R12, for every workspace member.
WATCHED_FEATURE = "test-support"
GPUI_PACKAGES = frozenset({"gpui", "gpui_platform"})
# cargo metadata spells a normal edge's `kind` as `None`, never the string "normal".
SHIPPED_KINDS = frozenset({None, "build"})
# A `[features]` table entry that forwards a feature onto a dependency: "dep/feature" or the weak
# form "dep?/feature". `dep` is whatever name the manifest's own [dependencies] table uses for
# that edge - the real package name, or a rename/alias if one is declared.
_FORWARD = re.compile(r"^(?P<dep>[^/?]+)\??/(?P<feature>.+)$")


@dataclass(frozen=True)
class Violation:
    """A workspace member's own normal or build dependency edge that declares `test-support`.

    `kind` is `"normal"` or `"build"` - never `"dev"`, which this check never flags.
    """

    crate: str
    dependency: str
    kind: str


@dataclass(frozen=True)
class FeatureViolation:
    """A workspace member's own `[features]` table entry that forwards a GPUI dependency's `test-support`.

    `feature` is the host crate's own feature name the entry sits under (`"default"` or any
    other); `dependency` is the real GPUI package name the entry resolves to; `entry` is the raw
    string from the `[features]` table (for example `"gpui_platform?/test-support"`).
    """

    crate: str
    feature: str
    dependency: str
    entry: str


def violations(metadata: dict[str, object]) -> tuple[Violation, ...]:
    """Say which workspace member's own declared edge carries `test-support` on a shipped edge."""
    found = []
    for package in metadata["packages"]:  # type: ignore[union-attr]
        for dependency in package["dependencies"]:
            if dependency["name"] not in GPUI_PACKAGES:
                continue
            kind = dependency.get("kind")
            if kind not in SHIPPED_KINDS:
                continue
            if WATCHED_FEATURE in dependency.get("features", []):
                found.append(Violation(package["name"], dependency["name"], kind or "normal"))
    return tuple(found)


def feature_violations(metadata: dict[str, object]) -> tuple[FeatureViolation, ...]:
    """Say which workspace member's own `[features]` table forwards a GPUI dependency's `test-support`."""
    found = []
    for package in metadata["packages"]:  # type: ignore[union-attr]
        aliases = {
            dependency["rename"]: dependency["name"]
            for dependency in package["dependencies"]
            if dependency.get("rename")
        }
        for feature, entries in package.get("features", {}).items():  # type: ignore[union-attr]
            for entry in entries:
                match = _FORWARD.match(entry)
                if match is None or match["feature"] != WATCHED_FEATURE:
                    continue
                real = aliases.get(match["dep"], match["dep"])
                if real in GPUI_PACKAGES:
                    found.append(FeatureViolation(package["name"], feature, real, entry))
    return tuple(found)


def missing_gpui_names(metadata: dict[str, object]) -> frozenset[str]:
    """Say which of `GPUI_PACKAGES` is a dependency of no workspace member.

    `nothing_left_to_watch()` is the policy built on this: every watched name gone at once, which
    is what a silent rename upstream looks like - not just one missing, since nothing promises
    both names stay direct dependencies of something forever.
    """
    present = frozenset(
        dependency["name"] for package in metadata["packages"] for dependency in package["dependencies"]  # type: ignore[union-attr]
    )
    return GPUI_PACKAGES - present


def nothing_left_to_watch(metadata: dict[str, object]) -> bool:
    """Say whether every name in `GPUI_PACKAGES` is gone from the workspace at once - the guard `main()` fails on."""
    return missing_gpui_names(metadata) == GPUI_PACKAGES


def format_violation(violation: Violation) -> str:
    """Report one edge violation, naming the crate, the dependency, the edge kind and why it matters."""
    return (
        f'{violation.crate} declares {violation.dependency} with its "{WATCHED_FEATURE}" feature on, on a '
        f"{violation.kind} dependency edge - the shipped binary would carry GPUI's off-screen drawing "
        f"capability with it (doc-16 R12). Move the feature onto a [dev-dependencies] edge."
    )


def format_feature_violation(violation: FeatureViolation) -> str:
    """Report one feature-table violation, naming the crate, the entry and why an edge check can't see it."""
    return (
        f"{violation.crate}'s own \"{violation.feature}\" feature turns on {violation.dependency}'s "
        f'"{WATCHED_FEATURE}" feature ("{violation.entry}" in its [features] table) - the shipped binary '
        f"would carry GPUI's off-screen drawing capability with it (doc-16 R12). A [features] table entry "
        f"like this one can be turned on for the shipped build by this crate's own default feature set, "
        f"by --all-features, or by a dependent crate turning the host feature on, none of which a "
        f"dependency-edge check alone can see. Remove it from {violation.crate}'s [features] table."
    )


def main() -> int:
    """Check the real workspace's members for a shipped `test-support` edge or table entry."""
    root = workspace.repo_root()
    if root is None:
        print("steg-shipped-features: not in a git repository", file=sys.stderr)
        return 2
    metadata = workspace.cargo_metadata(root)
    if metadata is None:
        print("steg-shipped-features: cargo metadata failed", file=sys.stderr)
        return 1
    if nothing_left_to_watch(metadata):
        print(
            "steg-shipped-features: none of "
            f"{sorted(GPUI_PACKAGES)} is a dependency of any workspace member any more - this check has "
            "nothing left to watch (doc-16 R12). If GPUI was renamed, update GPUI_PACKAGES in "
            "tools/src/steg_tools/shipped_features.py."
        )
        return 1
    found = violations(metadata)
    for violation in found:
        print(format_violation(violation))
    found_features = feature_violations(metadata)
    for violation in found_features:
        print(format_feature_violation(violation))
    return 1 if found or found_features else 0
