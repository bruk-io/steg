//! The `theme` noun's dispatch arms: steg's own two themes, which need no
//! file, then those of the themes folder, where one is given.

use std::path::Path;

use steg_sdk::{
    ApiError, BuiltinTheme, Description, ErrorCode, Request, Response, STEG_DARK, STEG_LIGHT,
};

use super::outcome::Outcome;
use super::{bad_request, param_str, validate};
use crate::themes;

/// Every `theme.*` method this module matches on, checked against
/// `description().methods` by `mod.rs`'s own completeness test.
pub(super) const HANDLED: &[(&str, &str)] = &[("theme", "list"), ("theme", "show")];

/// The built-in themes, in the order they are listed.
const BUILT_IN: [BuiltinTheme; 2] = [STEG_LIGHT, STEG_DARK];

/// `theme.list` and `theme.show` with the files of `folder`. It takes nothing
/// of the server's state, so the caller holds no lock over the file reads.
pub(crate) fn answer(
    description: &Description,
    request: &Request,
    folder: Option<&Path>,
) -> Response {
    let outcome = validate(description, request).and_then(|()| match &*request.method {
        "theme.list" => dispatch(request, "list", folder),
        _ => dispatch(request, "show", folder),
    });
    match outcome {
        Ok(outcome) => Response::Ok(outcome.into_value()),
        Err(error) => Response::Error(error),
    }
}

pub(super) fn dispatch(
    request: &Request,
    verb: &str,
    folder: Option<&Path>,
) -> Result<Outcome, ApiError> {
    match verb {
        "list" => {
            let mut records: Vec<_> = BUILT_IN.iter().map(BuiltinTheme::listed).collect();
            if let Some(folder) = folder {
                let names = BUILT_IN.map(|theme| theme.name);
                records.extend(themes::list(folder, &names));
            }
            Ok(Outcome::ThemeRecords(records))
        }
        "show" => show(request, folder),
        _ => unreachable!("HANDLED names every verb this match covers"),
    }
}

fn show(request: &Request, folder: Option<&Path>) -> Result<Outcome, ApiError> {
    let name = param_str(request, "target").ok_or_else(|| bad_request("needs target"))?;
    BUILT_IN
        .iter()
        .find(|theme| theme.name == name)
        .map(BuiltinTheme::shown)
        .or_else(|| themes::find(folder?, name))
        .map(|record| Outcome::ThemeRecord(Box::new(record)))
        .ok_or_else(|| {
            ApiError::new(
                ErrorCode::NoSuchTarget,
                format!("no theme is named {name:?}"),
            )
        })
}
