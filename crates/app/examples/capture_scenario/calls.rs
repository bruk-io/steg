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

/// What a scenario's `$` targets stand for, carried from `[[setup]]` into the timeline.
pub struct Targets {
    /// The session's id.
    pub session: String,
    /// The first tab, as `session:tab`: the one the harness's own connection watches.
    pub tab: String,
    /// The pane the last `pane.split` made, else the first tab's one pane.
    pub last_pane: String,
    /// The tab the last `tab.new` made, else the first.
    pub last_tab: String,
    /// The session the last `session.new` made, else this run's own.
    pub last_session: String,
}

/// Substitutes a call's own `target` parameter, resolved fresh for each call: `"$session"` is
/// this run's session; `"$tab"` is its first tab; `"$last_tab"` is the tab last made;
/// `"$last_session"` is the session last made;
/// `"$last_pane"` is the pane the most recent call (a `[[setup]]` entry or a
/// mid-scenario `Step::Call` alike - `last_pane_id` is carried from one into the other,
/// `main.rs`'s own doc on why) resolved or created, or the tab's one original pane before any
/// call has run, in that same grammar's own `[session:]tab.pane` form. Any other string passes
/// through unchanged - a call naming a real id directly, not a substitution, is not this
/// function's concern to validate; the server is.
pub fn substitute_target(target: &str, targets: &Targets) -> String {
    match target {
        "$session" => targets.session.clone(),
        "$last_session" => targets.last_session.clone(),
        "$tab" => targets.tab.clone(),
        "$last_tab" => format!("{}:{}", targets.session, targets.last_tab),
        "$last_pane" => format!("{}.{}", targets.tab, targets.last_pane),
        other => other.to_string(),
    }
}

/// Keeps what a call made: `pane.split`, `tab.new` and `session.new` each reply `{"id": "<hex>"}`. Any other
/// method leaves the targets as they were.
pub fn update_targets_from_reply(method: &str, result: &Value, targets: &mut Targets) {
    let made = match method {
        "pane.split" => &mut targets.last_pane,
        "tab.new" => &mut targets.last_tab,
        "session.new" => &mut targets.last_session,
        _ => return,
    };
    if let Some(id) = result.get("id").and_then(Value::as_str) {
        *made = id.to_string();
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Targets, substitute_target, update_targets_from_reply};

    fn targets() -> Targets {
        Targets {
            session: "session".to_string(),
            tab: "session:tab".to_string(),
            last_pane: "pane".to_string(),
            last_tab: "tab".to_string(),
            last_session: "session".to_string(),
        }
    }

    #[test]
    fn each_dollar_target_stands_for_its_own_thing() {
        let mut targets = targets();
        targets.last_tab = "other".to_string();
        targets.last_session = "made".to_string();
        for (from, to) in [
            ("$session", "session"),
            ("$last_session", "made"),
            ("$tab", "session:tab"),
            ("$last_tab", "session:other"),
            ("$last_pane", "session:tab.pane"),
        ] {
            assert_eq!(substitute_target(from, &targets), to);
        }
    }

    /// A scenario naming a real id directly passes through unchanged.
    #[test]
    fn any_other_target_passes_through_unchanged() {
        assert_eq!(
            substitute_target("session:tab.some-real-pane-id", &targets()),
            "session:tab.some-real-pane-id"
        );
    }

    /// A new tab's id must never pass for a pane's.
    #[test]
    fn only_a_split_sets_the_last_pane_and_only_a_new_tab_the_last_tab() {
        let mut targets = targets();
        update_targets_from_reply("session.new", &json!({"id": "s2"}), &mut targets);
        assert_eq!(targets.last_session, "s2");
        assert_eq!(targets.session, "session");
        update_targets_from_reply("tab.new", &json!({"id": "t2"}), &mut targets);
        assert_eq!(
            (targets.last_pane.as_str(), targets.last_tab.as_str()),
            ("pane", "t2")
        );
        update_targets_from_reply("pane.split", &json!({"id": "p2"}), &mut targets);
        assert_eq!(
            (targets.last_pane.as_str(), targets.last_tab.as_str()),
            ("p2", "t2")
        );
        update_targets_from_reply("pane.focus", &json!({"id": "x"}), &mut targets);
        assert_eq!(
            (targets.last_pane.as_str(), targets.last_tab.as_str()),
            ("p2", "t2")
        );
    }
}
