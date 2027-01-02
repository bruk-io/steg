//! Typed events a subscribed client reads after `event.watch`'s own reply
//! (TASK-1.46; decision-2 section 3: an event carries no id). One variant
//! per event the description declares (`description::methods::events`) —
//! TASK-1.109 adds its own variants to this same enum, not a second one.

use serde::{Deserialize, Serialize};

use crate::colour::Colour;
use crate::ids::{PaneId, SessionId, TabId};
use crate::layout::Layout;
use crate::status::Status;

/// One of the API's own events, already matched by name against the
/// `Description` (`wire::connection::Incoming::Event`) and now parsed into
/// its own typed fields — mechanical, not new design: every field here is
/// exactly what `description::methods::events()` already declares for that
/// event's name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", content = "data")]
pub enum TreeEvent {
    /// `session.created`.
    #[serde(rename = "session.created")]
    SessionCreated {
        /// The new session's identifier.
        id: SessionId,
        /// Its label, if it has one.
        label: Option<String>,
    },
    /// `session.closed`.
    #[serde(rename = "session.closed")]
    SessionClosed {
        /// The session's identifier.
        id: SessionId,
    },
    /// `session.changed`.
    #[serde(rename = "session.changed")]
    SessionChanged {
        /// The session's identifier.
        id: SessionId,
        /// Its label now, if it has one.
        label: Option<String>,
        /// Its colour now.
        colour: Colour,
        /// Its one-based position among the sessions now. Absent from a server that
        /// predates the field.
        #[serde(default)]
        position: Option<usize>,
    },
    /// `tab.created`.
    #[serde(rename = "tab.created")]
    TabCreated {
        /// The new tab's identifier.
        id: TabId,
        /// The session it was created in.
        session: SessionId,
        /// Its label, if it has one.
        label: Option<String>,
    },
    /// `tab.changed`.
    #[serde(rename = "tab.changed")]
    TabChanged {
        /// The tab's identifier.
        id: TabId,
        /// Its label now, if it has one.
        label: Option<String>,
        /// Its one-based position among its session's tabs now.
        position: usize,
    },
    /// `tab.closed`.
    #[serde(rename = "tab.closed")]
    TabClosed {
        /// The tab's identifier.
        id: TabId,
    },
    /// `tab.focused`.
    #[serde(rename = "tab.focused")]
    TabFocused {
        /// The session on this path.
        session: SessionId,
        /// The tab on this path.
        tab: TabId,
        /// The pane on this path.
        pane: PaneId,
    },
    /// `tab.layout_changed`.
    #[serde(rename = "tab.layout_changed")]
    TabLayoutChanged {
        /// The tab.
        tab: TabId,
        /// Its new layout, whole.
        layout: Layout,
        /// The pane that fills the tab, if any. Absent from a server that
        /// predates the field.
        #[serde(default)]
        zoomed: Option<PaneId>,
    },
    /// `pane.created`.
    #[serde(rename = "pane.created")]
    PaneCreated {
        /// The new pane's identifier.
        id: PaneId,
        /// The tab it was created in.
        tab: TabId,
        /// Its label, if it has one.
        label: Option<String>,
    },
    /// `pane.closed`.
    #[serde(rename = "pane.closed")]
    PaneClosed {
        /// The pane's identifier.
        id: PaneId,
    },
    /// `pane.changed`.
    #[serde(rename = "pane.changed")]
    PaneChanged {
        /// The pane's identifier.
        id: PaneId,
        /// Its label now, if it has one.
        label: Option<String>,
        /// The name it goes by now: its label, or else its generated one.
        name: String,
    },
    /// `pane.focused`.
    #[serde(rename = "pane.focused")]
    PaneFocused {
        /// The session on this path.
        session: SessionId,
        /// The tab on this path.
        tab: TabId,
        /// The pane on this path.
        pane: PaneId,
    },
    /// `pane.cwd_changed`.
    #[serde(rename = "pane.cwd_changed")]
    PaneCwdChanged {
        /// The pane.
        pane: PaneId,
        /// Its new working directory.
        cwd: String,
    },
    /// `pane.title_changed`.
    #[serde(rename = "pane.title_changed")]
    PaneTitleChanged {
        /// The pane.
        pane: PaneId,
        /// Its new title.
        title: String,
    },
    /// `pane.bell`.
    #[serde(rename = "pane.bell")]
    PaneBell {
        /// The pane.
        pane: PaneId,
    },
    /// `pane.exited`.
    #[serde(rename = "pane.exited")]
    PaneExited {
        /// The pane.
        pane: PaneId,
        /// The program's exit code.
        exit_code: i32,
    },
    /// `pane.status_changed`.
    #[serde(rename = "pane.status_changed")]
    PaneStatusChanged {
        /// The pane.
        pane: PaneId,
        /// The new status, or none.
        status: Option<Status>,
    },
    /// `pane.copied`: sent only to a client viewing the pane's session. `text` is what a
    /// program copied, so never log this variant.
    #[serde(rename = "pane.copied")]
    PaneCopied {
        /// The pane.
        pane: PaneId,
        /// The copied text.
        text: String,
    },
    /// `setting.changed`.
    #[serde(rename = "setting.changed")]
    SettingChanged {
        /// The setting's name.
        name: String,
        /// Its new value.
        value: String,
    },
}

impl TreeEvent {
    /// Parses one `Incoming::Event`'s own `name`/`body` into its typed
    /// shape — the name is already known to be one of the description's
    /// own events by the time this is called (`Incoming::Event`, not
    /// `UnknownEvent`); this only has to match it to the right variant and
    /// deserialise its body.
    ///
    /// # Errors
    /// Whatever `serde_json` gives for a body that does not match the
    /// shape this event's own name declares.
    pub fn parse(name: &str, body: serde_json::Value) -> Result<Self, serde_json::Error> {
        // `TreeEvent`'s own externally-tagged representation already
        // expects exactly `{"event": "<name>", "data": <body>}` - building
        // that envelope here, rather than giving this enum a second,
        // hand-written match on `name`, is what keeps the two in lockstep:
        // adding a variant above is the only thing a later task has to do.
        let envelope = serde_json::json!({ "event": name, "data": body });
        serde_json::from_value(envelope)
    }

    /// The reverse of [`TreeEvent::parse`]: the `name`/`body` pair a
    /// producer (`steg-server`'s own `broadcast`) hands to `Connection::
    /// emit_event` - taken from this same enum's own serde representation
    /// (`serde_json::to_value`, then split at the `event`/`data` keys its
    /// derive already writes), so a producer builds the exact same shape
    /// `parse` reads back, from the one definition.
    ///
    /// # Panics
    /// Never in practice: every variant here derives `Serialize` over
    /// plain data with no cycle and no non-finite float.
    #[must_use]
    pub fn to_wire(&self) -> (String, serde_json::Value) {
        let mut value = serde_json::to_value(self).expect("TreeEvent always serialises");
        let object = value
            .as_object_mut()
            .expect("the tag/content representation is always an object");
        let name = object
            .remove("event")
            .expect("the tag field is always present")
            .as_str()
            .expect("the tag is always a string")
            .to_owned();
        let body = object.remove("data").unwrap_or(serde_json::Value::Null);
        (name, body)
    }
}

#[cfg(test)]
mod tests {
    use super::TreeEvent;
    use crate::ids::{PaneId, SessionId, TabId};

    /// A producer's own `to_wire` and a consumer's own `parse` agree on
    /// the exact same `name`/`body` pair - a change to one that the other
    /// does not follow would otherwise only be caught the first time a
    /// real event crossed the wire.
    #[test]
    fn to_wire_and_parse_round_trip() {
        let event = TreeEvent::PaneExited {
            pane: PaneId::from_raw(1),
            exit_code: 3,
        };
        let (name, body) = event.to_wire();
        assert_eq!(name, "pane.exited");
        assert_eq!(TreeEvent::parse(&name, body).unwrap(), event);
    }

    #[test]
    fn parses_a_pane_closed_event_by_name() {
        let event = TreeEvent::parse(
            "pane.closed",
            serde_json::json!({ "id": PaneId::from_raw(1).to_string() }),
        )
        .unwrap();
        assert_eq!(
            event,
            TreeEvent::PaneClosed {
                id: PaneId::from_raw(1)
            }
        );
    }

    #[test]
    fn parses_a_whole_path_event() {
        let event = TreeEvent::parse(
            "pane.focused",
            serde_json::json!({
                "session": SessionId::from_raw(1).to_string(),
                "tab": TabId::from_raw(2).to_string(),
                "pane": PaneId::from_raw(3).to_string(),
            }),
        )
        .unwrap();
        assert_eq!(
            event,
            TreeEvent::PaneFocused {
                session: SessionId::from_raw(1),
                tab: TabId::from_raw(2),
                pane: PaneId::from_raw(3),
            }
        );
    }

    #[test]
    fn a_layout_change_from_a_server_that_predates_zoomed_parses() {
        let layout = crate::layout::Layout::Pane(PaneId::from_raw(1));
        let body = serde_json::json!({ "tab": TabId::from_raw(1).to_string(), "layout": layout });
        assert_eq!(
            TreeEvent::parse("tab.layout_changed", body).unwrap(),
            TreeEvent::TabLayoutChanged {
                tab: TabId::from_raw(1),
                layout,
                zoomed: None,
            }
        );
    }

    #[test]
    fn a_session_change_from_a_server_that_predates_position_parses() {
        let id = SessionId::from_raw(1);
        let body = serde_json::json!({ "id": id.to_string(), "label": null, "colour": "pink" });
        assert_eq!(
            TreeEvent::parse("session.changed", body).unwrap(),
            TreeEvent::SessionChanged {
                id,
                label: None,
                colour: crate::Colour::Pink,
                position: None,
            }
        );
    }

    #[test]
    fn parsing_an_unknown_name_fails_rather_than_guessing() {
        assert!(TreeEvent::parse("made.up", serde_json::json!({})).is_err());
    }

    #[test]
    fn a_pane_status_changed_event_round_trips_a_none_status() {
        let event = TreeEvent::PaneStatusChanged {
            pane: PaneId::from_raw(1),
            status: None,
        };
        let value = serde_json::to_value(&event).unwrap();
        let parsed: TreeEvent = serde_json::from_value(value).unwrap();
        assert_eq!(parsed, event);
    }

    /// Every variant's own fields match the description's own declared
    /// fields for that event name exactly - the completeness check this
    /// enum gets that `TreeSnapshot` cannot (its own reply is nested, with
    /// no flat fields list to check against; event bodies stay flat).
    #[test]
    fn every_variant_matches_the_fields_its_own_event_declares() {
        use std::collections::HashSet;

        let api = crate::description::description();
        let examples: Vec<(&str, TreeEvent)> = vec![
            (
                "session.created",
                TreeEvent::SessionCreated {
                    id: SessionId::from_raw(1),
                    label: None,
                },
            ),
            (
                "session.closed",
                TreeEvent::SessionClosed {
                    id: SessionId::from_raw(1),
                },
            ),
            (
                "session.changed",
                TreeEvent::SessionChanged {
                    id: SessionId::from_raw(1),
                    label: None,
                    colour: crate::Colour::Pink,
                    position: Some(1),
                },
            ),
            (
                "tab.created",
                TreeEvent::TabCreated {
                    id: TabId::from_raw(1),
                    session: SessionId::from_raw(1),
                    label: None,
                },
            ),
            (
                "tab.changed",
                TreeEvent::TabChanged {
                    id: TabId::from_raw(1),
                    label: None,
                    position: 1,
                },
            ),
            (
                "tab.closed",
                TreeEvent::TabClosed {
                    id: TabId::from_raw(1),
                },
            ),
            (
                "tab.focused",
                TreeEvent::TabFocused {
                    session: SessionId::from_raw(1),
                    tab: TabId::from_raw(1),
                    pane: PaneId::from_raw(1),
                },
            ),
            (
                "tab.layout_changed",
                TreeEvent::TabLayoutChanged {
                    tab: TabId::from_raw(1),
                    layout: crate::layout::Layout::Pane(PaneId::from_raw(1)),
                    zoomed: None,
                },
            ),
            (
                "pane.created",
                TreeEvent::PaneCreated {
                    id: PaneId::from_raw(1),
                    tab: TabId::from_raw(1),
                    label: None,
                },
            ),
            (
                "pane.closed",
                TreeEvent::PaneClosed {
                    id: PaneId::from_raw(1),
                },
            ),
            (
                "pane.changed",
                TreeEvent::PaneChanged {
                    id: PaneId::from_raw(1),
                    label: None,
                    name: "otter".to_string(),
                },
            ),
            (
                "pane.focused",
                TreeEvent::PaneFocused {
                    session: SessionId::from_raw(1),
                    tab: TabId::from_raw(1),
                    pane: PaneId::from_raw(1),
                },
            ),
            (
                "pane.cwd_changed",
                TreeEvent::PaneCwdChanged {
                    pane: PaneId::from_raw(1),
                    cwd: "/tmp".to_string(),
                },
            ),
            (
                "pane.title_changed",
                TreeEvent::PaneTitleChanged {
                    pane: PaneId::from_raw(1),
                    title: "x".to_string(),
                },
            ),
            (
                "pane.bell",
                TreeEvent::PaneBell {
                    pane: PaneId::from_raw(1),
                },
            ),
            (
                "pane.exited",
                TreeEvent::PaneExited {
                    pane: PaneId::from_raw(1),
                    exit_code: 0,
                },
            ),
            (
                "pane.status_changed",
                TreeEvent::PaneStatusChanged {
                    pane: PaneId::from_raw(1),
                    status: None,
                },
            ),
            (
                "pane.copied",
                TreeEvent::PaneCopied {
                    pane: PaneId::from_raw(1),
                    text: "x".to_string(),
                },
            ),
            (
                "setting.changed",
                TreeEvent::SettingChanged {
                    name: "appearance".to_string(),
                    value: "dark".to_string(),
                },
            ),
        ];
        assert_eq!(
            examples.len(),
            19,
            "every one of the description's own events"
        );

        for (name, example) in examples {
            let event = api
                .event(name)
                .unwrap_or_else(|| panic!("{name} is not described"));
            let declared: HashSet<&str> = event.fields.iter().map(|f| f.name.as_str()).collect();

            let value = serde_json::to_value(&example).unwrap();
            let body = value["data"].as_object().unwrap();
            let actual: HashSet<&str> = body.keys().map(String::as_str).collect();

            assert_eq!(
                declared, actual,
                "{name}'s declared fields and TreeEvent's own variant must match"
            );
        }
    }
}
