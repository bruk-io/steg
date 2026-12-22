//! Shared between `main.rs`'s own `[[setup]]` loop (the tool's first, control connection) and
//! `sampler.rs`'s own mid-scenario `Step::Call`/`Step::ExpectPaneCount` (the harness's own
//! second, wait connection) - `a-window-to-work-in` task 09's own departures 4 and 5: the same
//! target substitution and the same call-failure message, by the same code, never two
//! separately-worded copies that could silently drift apart.

use serde_json::Value;
use steg_sdk::Response;

/// Unwraps `response`, panicking with `context` (e.g. `"scenario {name:?}: setup call 0"` or
/// `"scenario {name:?}: step 2"`), `method` and the server's own error if it refused the call -
/// the one shared message both the `[[setup]]` loop and a mid-scenario `Step::Call` use.
pub fn ok_or_panic(response: Response, context: &str, method: &str) -> Value {
    match response {
        Response::Ok(value) => value,
        Response::Error(error) => {
            panic!("{context} ({method:?}) was refused by the server: {error:?}")
        }
    }
}

/// Substitutes a call's own `target` parameter, resolved fresh for each call: `"$tab"` is this
/// run's own tab (`tab_target`, already the new, colon-separated grammar every method's own
/// target needs); `"$last_pane"` is the pane the most recent call (a `[[setup]]` entry or a
/// mid-scenario `Step::Call` alike - `last_pane_id` is carried from one into the other,
/// `main.rs`'s own doc on why) resolved or created, or the tab's one original pane before any
/// call has run, in that same grammar's own `[session:]tab.pane` form. Any other string passes
/// through unchanged - a call naming a real id directly, not a substitution, is not this
/// function's concern to validate; the server is.
pub fn substitute_target(target: &str, tab_target: &str, last_pane_id: &str) -> String {
    match target {
        "$tab" => tab_target.to_string(),
        "$last_pane" => format!("{tab_target}.{last_pane_id}"),
        other => other.to_string(),
    }
}

/// `pane.split`'s own reply, read directly (confirmed against the real server, never assumed):
/// `Returns::Identifier`'s wire form for a call that creates a pane is `{"id": "<hex>"}`, an
/// object, never a bare string - the only shape this function reads, which is why a call that
/// does not create a pane (`pane.focus`, `pane.close`, ...) simply leaves `last_pane_id`
/// unchanged rather than needing its own case here.
pub fn update_last_pane_id_from_reply(result: &Value, last_pane_id: &mut String) {
    if let Some(new_pane_id) = result.get("id").and_then(Value::as_str) {
        *last_pane_id = new_pane_id.to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::substitute_target;

    /// `"$tab"` substitutes to this run's own tab target, not the pane one.
    #[test]
    fn dollar_tab_substitutes_to_the_tab_target() {
        assert_eq!(
            substitute_target("$tab", "session:tab", "pane"),
            "session:tab"
        );
    }

    /// The other half of the same pair (R6's own "a branch... has its own test"):
    /// `"$last_pane"` substitutes to the tab target joined with the last pane's own id, not
    /// the bare tab target `"$tab"` already proves above.
    #[test]
    fn dollar_last_pane_substitutes_to_the_tab_target_joined_with_the_last_pane_id() {
        assert_eq!(
            substitute_target("$last_pane", "session:tab", "pane"),
            "session:tab.pane"
        );
    }

    /// Any other string - a scenario naming a real id directly, not one of the two
    /// substitution forms - passes through unchanged, not silently replaced.
    #[test]
    fn any_other_target_passes_through_unchanged() {
        assert_eq!(
            substitute_target("session:tab.some-real-pane-id", "session:tab", "pane"),
            "session:tab.some-real-pane-id"
        );
    }
}
