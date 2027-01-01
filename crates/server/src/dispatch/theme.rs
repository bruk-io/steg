//! The `theme` noun's dispatch arms: steg's own two themes, which need no
//! file.

use steg_sdk::{ApiError, BuiltinTheme, ErrorCode, Request, STEG_DARK, STEG_LIGHT};

use super::outcome::Outcome;
use super::{bad_request, param_str};

/// Every `theme.*` method this module matches on, checked against
/// `description().methods` by `mod.rs`'s own completeness test.
pub(super) const HANDLED: &[(&str, &str)] = &[("theme", "list"), ("theme", "show")];

/// The built-in themes, in the order they are listed.
const BUILT_IN: [BuiltinTheme; 2] = [STEG_LIGHT, STEG_DARK];

pub(super) fn dispatch(request: &Request, verb: &str) -> Result<Outcome, ApiError> {
    match verb {
        "list" => Ok(Outcome::ThemeRecords(
            BUILT_IN.iter().map(BuiltinTheme::listed).collect(),
        )),
        "show" => show(request),
        _ => unreachable!("HANDLED names every verb this match covers"),
    }
}

fn show(request: &Request) -> Result<Outcome, ApiError> {
    let name = param_str(request, "target").ok_or_else(|| bad_request("needs target"))?;
    BUILT_IN
        .iter()
        .find(|theme| theme.name == name)
        .map(|theme| Outcome::ThemeRecord(Box::new(theme.shown())))
        .ok_or_else(|| {
            ApiError::new(
                ErrorCode::NoSuchTarget,
                format!("no theme is named {name:?}"),
            )
        })
}
