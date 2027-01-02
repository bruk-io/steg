//! The `theme` noun's dispatch arms: steg's own two themes, which need no
//! file, then those of the themes folder, where one is given.

use std::path::Path;

use steg_kernel::Error;
use steg_sdk::{
    ApiError, BuiltinTheme, Description, ErrorCode, PaletteColours, Request, Response, STEG_DARK,
    STEG_LIGHT, ThemeRecord,
};

use super::outcome::Outcome;
use super::{bad_request, map_kernel_error, param_str, validate};
use crate::themes::{self, THEME_SETTINGS};

/// Every `theme.*` method this module matches on, checked against
/// `description().methods` by `mod.rs`'s own completeness test.
pub(super) const HANDLED: &[(&str, &str)] = &[("theme", "list"), ("theme", "show")];

/// The built-in themes, in the order they are listed.
const BUILT_IN: [BuiltinTheme; 2] = [STEG_LIGHT, STEG_DARK];

/// A file theme that a `setting.set` chooses, with the colours read for it.
pub(crate) struct Chosen {
    pub(crate) name: String,
    pub(crate) colours: PaletteColours,
}

/// Reads the theme `request` chooses, when it is a `setting.set` of a theme
/// setting to a file theme of `folder`. Any other request, and a built-in
/// theme, reads nothing. Like [`answer`] it takes nothing of the server's
/// state, so the caller holds no lock over the file read.
///
/// # Errors
///
/// The setting's invalid value error, saying why, when the name is no usable
/// theme. A request the description refuses is refused the same way here.
pub(crate) fn chosen(
    description: &Description,
    request: &Request,
    folder: Option<&Path>,
) -> Result<Option<Chosen>, ApiError> {
    if request.method != "setting.set" {
        return Ok(None);
    }
    let (Some(setting), Some(name)) = (param_str(request, "target"), param_str(request, "value"))
    else {
        return Ok(None);
    };
    if !THEME_SETTINGS.contains(&setting) || BUILT_IN.iter().any(|theme| theme.name == name) {
        return Ok(None);
    }
    validate(description, request)?;
    let refused = |reason: &str| {
        let mut error = map_kernel_error(Error::InvalidSettingValue {
            name: setting.to_owned(),
            value: name.to_owned(),
            reason: None,
        });
        error.message = format!("{}: {reason}", error.message);
        error
    };
    let record = folder
        .and_then(|folder| themes::find(folder, name))
        .ok_or_else(|| refused("no theme has that name"))?;
    match record.colours {
        Some(colours) => Ok(Some(Chosen {
            name: record.name,
            colours,
        })),
        None => Err(refused(
            record.reason.as_deref().unwrap_or("it is not usable"),
        )),
    }
}

/// `theme.list` and `theme.show` with the files of `folder`. It takes nothing
/// of the server's state, so the caller holds no lock over the file reads.
/// `kept` is the theme asked for as it was when chosen, which `theme.show`
/// answers with in place of reading its file.
pub(crate) fn answer(
    description: &Description,
    request: &Request,
    folder: Option<&Path>,
    kept: Option<ThemeRecord>,
) -> Response {
    let outcome = validate(description, request).and_then(|()| match (&*request.method, kept) {
        ("theme.list", _) => dispatch(request, "list", folder),
        (_, Some(record)) => Ok(Outcome::ThemeRecord(Box::new(record))),
        (_, None) => dispatch(request, "show", folder),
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
