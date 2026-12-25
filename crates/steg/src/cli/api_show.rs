//! `steg api show` with no method named: the whole description, which is not
//! the one record the method declares (doc-2 section 8).

use serde_json::{Value, json};
use steg_sdk::Description;

use super::output::{RenderError, json_line, lines, push_value_lines};

/// Renders the whole description: indented lines as text, unchanged as
/// JSON, and with `quiet` every method's dotted name, as `api list` has it.
///
/// # Errors
/// [`RenderError::NotAnObject`] when `value` is not a description.
pub(super) fn render_whole(value: &Value, json: bool, quiet: bool) -> Result<Vec<u8>, RenderError> {
    if quiet {
        let api: Description =
            serde_json::from_value(value.clone()).map_err(|_| RenderError::NotAnObject {
                value: value.clone(),
            })?;
        let names: Vec<String> = api.methods.iter().map(|m| m.name.dotted()).collect();
        return Ok(if json {
            json_line(&json!(names))
        } else {
            lines(names.into_iter())
        });
    }
    if json {
        return Ok(json_line(value));
    }
    if !value.is_object() {
        return Err(RenderError::NotAnObject {
            value: value.clone(),
        });
    }
    let mut text = Vec::new();
    push_value_lines(&mut text, value, 0);
    Ok(lines(text.into_iter()))
}

#[cfg(test)]
mod tests {
    use super::render_whole;
    use steg_sdk::description;

    fn rendered(json: bool, quiet: bool) -> String {
        let value = serde_json::to_value(description()).unwrap();
        String::from_utf8(render_whole(&value, json, quiet).unwrap()).unwrap()
    }

    #[test]
    fn quiet_is_every_methods_dotted_name() {
        let names: Vec<String> = description()
            .methods
            .iter()
            .map(|method| method.name.dotted())
            .collect();

        assert_eq!(rendered(false, true).lines().collect::<Vec<_>>(), names);
        assert_eq!(
            serde_json::from_str::<Vec<String>>(&rendered(true, true)).unwrap(),
            names
        );
    }

    #[test]
    fn text_has_the_methods_the_events_and_the_errors() {
        let text = rendered(false, false);
        for heading in ["api_version:", "methods:", "events:", "errors:"] {
            assert!(text.lines().any(|line| line == heading), "no {heading}");
        }
        assert!(text.contains("Split a pane and run a program in the new one"));
    }
}
