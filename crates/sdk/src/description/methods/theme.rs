//! The `theme` noun's methods.

use crate::description::shapes::{ErrorCode, Field, Follows, Method, Returns, ValueKind};

use super::shared::{FIFTH_ADDITION, field, method, target_of_kind};

/// What `theme.list` gives of each theme.
fn listed_fields() -> Vec<Field> {
    vec![
        field("name", ValueKind::Text, "The name the theme is chosen by"),
        field(
            "source",
            ValueKind::Text,
            "Where it comes from: builtin or file",
        ),
        field("usable", ValueKind::Boolean, "Whether it can be chosen"),
        field("reason", ValueKind::Text, "Why it cannot be chosen"),
    ]
}

/// What `theme.show` gives: the listed fields, then the nineteen colours.
fn shown_fields() -> Vec<Field> {
    let mut fields = listed_fields();
    fields.extend([
        field(
            "background",
            ValueKind::Text,
            "The terminal's background, as #rrggbb",
        ),
        field(
            "foreground",
            ValueKind::Text,
            "The default text colour, as #rrggbb",
        ),
        field(
            "selection_background",
            ValueKind::Text,
            "The background of selected text, as #rrggbb",
        ),
        field(
            "palette",
            ValueKind::Structured,
            "The sixteen colours, 0 to 15, in order, each as #rrggbb",
        ),
    ]);
    fields
}

pub(super) fn theme_methods() -> Vec<Method> {
    vec![
        Method {
            name: method("theme", "list"),
            summary: "Every terminal theme, and whether it can be used".into(),
            details: String::new(),
            params: Vec::new(),
            returns: Returns::Records {
                fields: listed_fields(),
            },
            errors: vec![ErrorCode::BadRequest],
            follows: Follows::Nothing,
            since: FIFTH_ADDITION,
        },
        Method {
            name: method("theme", "show"),
            summary: "One terminal theme and its colours".into(),
            details: "A theme that cannot be used has no colours.".into(),
            params: vec![target_of_kind(
                ValueKind::Text,
                true,
                "The theme to show, by its name",
            )],
            returns: Returns::Record {
                fields: shown_fields(),
            },
            errors: vec![ErrorCode::BadRequest, ErrorCode::NoSuchTarget],
            follows: Follows::Nothing,
            since: FIFTH_ADDITION,
        },
    ]
}
