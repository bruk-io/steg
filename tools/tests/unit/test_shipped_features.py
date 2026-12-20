"""R12: steg-app's and steg-ui's own declared dependency edges never carry GPUI's test-support feature."""

from steg_tools.shipped_features import Violation, format_violation, violations


def package(name: str, dependencies: list[dict[str, object]]) -> dict[str, object]:
    return {"name": name, "dependencies": dependencies}


def metadata(*packages: dict[str, object]) -> dict[str, object]:
    return {"packages": list(packages)}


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


def test_a_package_outside_the_watched_set_is_never_checked() -> None:
    found = violations(metadata(package("steg-sdk", [{"name": "gpui_platform", "kind": None, "features": ["test-support"]}])))
    assert found == ()


def test_format_violation_names_the_crate_the_dependency_and_the_edge_kind() -> None:
    message = format_violation(Violation("steg-app", "gpui_platform", "normal"))
    assert "steg-app" in message
    assert "gpui_platform" in message
    assert "normal" in message
