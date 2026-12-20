"""R12: no workspace member's own declared edge or [features] table carries GPUI's test-support."""

from steg_tools.shipped_features import (
    FeatureViolation,
    Violation,
    feature_violations,
    format_feature_violation,
    format_violation,
    missing_gpui_names,
    nothing_left_to_watch,
    violations,
)


def package(
    name: str,
    dependencies: list[dict[str, object]],
    features: dict[str, list[str]] | None = None,
) -> dict[str, object]:
    package_dict: dict[str, object] = {"name": name, "dependencies": dependencies}
    if features is not None:
        package_dict["features"] = features
    return package_dict


def metadata(*packages: dict[str, object]) -> dict[str, object]:
    return {"packages": list(packages)}


# -- Declared dependency edges (violations()) --------------------------------------------------


def test_a_normal_edge_with_test_support_is_a_violation() -> None:
    found = violations(
        metadata(
            package(
                "steg-app",
                [{"name": "gpui_platform", "kind": None, "features": ["font-kit", "test-support"]}],
            )
        )
    )
    assert found == (Violation("steg-app", "gpui_platform", "normal"),)


def test_the_same_edge_moved_to_dev_is_no_violation() -> None:
    found = violations(
        metadata(
            package(
                "steg-app",
                [{"name": "gpui_platform", "kind": "dev", "features": ["font-kit", "test-support"]}],
            )
        )
    )
    assert found == ()


def test_no_edge_at_all_is_no_violation() -> None:
    found = violations(metadata(package("steg-app", [])))
    assert found == ()


def test_a_build_edge_with_test_support_is_also_a_violation() -> None:
    found = violations(metadata(package("steg-app", [{"name": "gpui_platform", "kind": "build", "features": ["test-support"]}])))
    assert found == (Violation("steg-app", "gpui_platform", "build"),)


def test_an_edge_with_no_denied_feature_is_no_violation() -> None:
    found = violations(metadata(package("steg-app", [{"name": "gpui_platform", "kind": None, "features": ["font-kit"]}])))
    assert found == ()


def test_steg_ui_is_watched_too() -> None:
    found = violations(metadata(package("steg-ui", [{"name": "gpui_platform", "kind": None, "features": ["test-support"]}])))
    assert found == (Violation("steg-ui", "gpui_platform", "normal"),)


def test_a_third_members_own_normal_edge_is_a_violation_too() -> None:
    """Every workspace member is watched, not a fixed pair - the reviewer's nit this closes."""
    found = violations(metadata(package("steg-sdk", [{"name": "gpui_platform", "kind": None, "features": ["test-support"]}])))
    assert found == (Violation("steg-sdk", "gpui_platform", "normal"),)


def test_a_third_members_own_dev_edge_is_still_allowed() -> None:
    found = violations(metadata(package("steg-sdk", [{"name": "gpui_platform", "kind": "dev", "features": ["test-support"]}])))
    assert found == ()


def test_a_dependency_that_is_not_a_gpui_package_never_counts_even_with_the_feature() -> None:
    """A non-GPUI dependency can't carry GPUI's own feature; GPUI_PACKAGES scopes the check to real names."""
    found = violations(metadata(package("steg-app", [{"name": "some-other-crate", "kind": None, "features": ["test-support"]}])))
    assert found == ()


def test_format_violation_names_the_crate_the_dependency_and_the_edge_kind() -> None:
    message = format_violation(Violation("steg-app", "gpui_platform", "normal"))
    assert "steg-app" in message
    assert "gpui_platform" in message
    assert "normal" in message


# -- [features] table forwarding (feature_violations()) ----------------------------------------


def test_a_plain_features_table_entry_naming_gpui_platform_is_a_violation() -> None:
    found = feature_violations(
        metadata(package("steg-app", [], features={"default": ["gpui_platform/test-support"]}))
    )
    assert found == (FeatureViolation("steg-app", "default", "gpui_platform", "gpui_platform/test-support"),)


def test_a_weak_features_table_entry_is_a_violation_too() -> None:
    found = feature_violations(
        metadata(package("steg-app", [], features={"default": ["gpui_platform?/test-support"]}))
    )
    assert found == (FeatureViolation("steg-app", "default", "gpui_platform", "gpui_platform?/test-support"),)


def test_a_features_table_entry_naming_plain_gpui_is_a_violation() -> None:
    found = feature_violations(metadata(package("steg-ui", [], features={"default": ["gpui/test-support"]})))
    assert found == (FeatureViolation("steg-ui", "default", "gpui", "gpui/test-support"),)


def test_a_features_table_entry_under_any_feature_name_is_a_violation() -> None:
    """Whatever the host feature is called - --all-features and a dependant can both turn it on."""
    found = feature_violations(
        metadata(package("steg-app", [], features={"some-other-feature": ["gpui_platform/test-support"]}))
    )
    assert found == (
        FeatureViolation("steg-app", "some-other-feature", "gpui_platform", "gpui_platform/test-support"),
    )


def test_a_features_table_entry_through_a_renamed_dependency_is_a_violation() -> None:
    found = feature_violations(
        metadata(
            package(
                "steg-app",
                [{"name": "gpui_platform", "kind": None, "rename": "gp", "features": []}],
                features={"default": ["gp/test-support"]},
            )
        )
    )
    assert found == (FeatureViolation("steg-app", "default", "gpui_platform", "gp/test-support"),)


def test_a_features_table_entry_for_an_unrelated_dependency_is_no_violation() -> None:
    found = feature_violations(metadata(package("steg-sdk", [], features={"default": ["serde/derive"]})))
    assert found == ()


def test_a_features_table_entry_naming_a_different_gpui_feature_is_no_violation() -> None:
    found = feature_violations(
        metadata(package("steg-app", [], features={"default": ["gpui_platform/font-kit"]}))
    )
    assert found == ()


def test_a_package_with_no_features_table_at_all_is_no_violation() -> None:
    found = feature_violations(metadata(package("steg-app", [])))
    assert found == ()


def test_format_feature_violation_names_the_crate_the_entry_and_why() -> None:
    message = format_feature_violation(FeatureViolation("steg-app", "default", "gpui_platform", "gpui_platform/test-support"))
    assert "steg-app" in message
    assert "gpui_platform/test-support" in message
    assert "--all-features" in message


# -- The guard (missing_gpui_names()) -----------------------------------------------------------


def test_the_guard_fires_when_no_gpui_package_is_a_dependency_of_any_member() -> None:
    found = missing_gpui_names(metadata(package("steg-app", [{"name": "serde", "kind": None, "features": []}])))
    assert found == frozenset({"gpui", "gpui_platform"})


def test_the_guard_does_not_fire_when_one_gpui_package_is_still_a_dependency() -> None:
    found = missing_gpui_names(
        metadata(package("steg-app", [{"name": "gpui_platform", "kind": "dev", "features": []}]))
    )
    assert found == frozenset({"gpui"})


def test_nothing_left_to_watch_is_true_only_when_every_gpui_name_is_gone_at_once() -> None:
    all_gone = metadata(package("steg-app", [{"name": "serde", "kind": None, "features": []}]))
    one_left = metadata(package("steg-app", [{"name": "gpui_platform", "kind": "dev", "features": []}]))
    assert nothing_left_to_watch(all_gone) is True
    assert nothing_left_to_watch(one_left) is False
