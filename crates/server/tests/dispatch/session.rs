use serde_json::json;
use steg_kernel::Settings;
use steg_sdk::{Description, ErrorCode, SessionId};
use steg_server::dispatch;

use crate::fixtures::{err, fresh, moment, ok, request, tree_with_no_context};

#[test]
fn session_new_creates_a_plain_shell_session() {
    let (mut tree, context, api) = fresh();
    let before = tree.sessions().len();

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("session.new", vec![]),
        moment(0),
    ));

    assert_eq!(tree.sessions().len(), before + 1);
    assert!(value.get("id").is_some());
}

#[test]
fn session_show_matches_exactly_the_fields_the_description_declares() {
    let (mut tree, context, api) = fresh();

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("session.show", vec![]),
        moment(0),
    ));

    let declared = declared_fields(&api, "session.show");
    let returned: Vec<String> = value
        .as_object()
        .expect("a session record is an object")
        .keys()
        .cloned()
        .collect();
    assert_same_set(&declared, &returned);
    assert_eq!(value["position"], 1);
}

#[test]
fn session_list_matches_exactly_the_fields_the_description_declares_per_record() {
    let (mut tree, context, api) = fresh();
    tree.new_session(Some("second".to_string())).unwrap();

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("session.list", vec![]),
        moment(0),
    ));

    let records = value.as_array().expect("session.list returns an array");
    assert_eq!(records.len(), 2);
    let declared = declared_fields(&api, "session.list");
    for record in records {
        let keys: Vec<String> = record.as_object().unwrap().keys().cloned().collect();
        assert_same_set(&declared, &keys);
    }
}

fn declared_fields(api: &Description, dotted: &str) -> Vec<String> {
    let method = api.method(dotted).unwrap();
    match &method.returns {
        steg_sdk::Returns::Record { fields } | steg_sdk::Returns::Records { fields } => {
            fields.iter().map(|f| f.name.clone()).collect()
        }
        other @ (steg_sdk::Returns::Nothing
        | steg_sdk::Returns::Identifier { .. }
        | steg_sdk::Returns::Text
        | steg_sdk::Returns::Nested { .. }) => {
            panic!("{dotted}'s returns is not a record: {other:?}")
        }
    }
}

fn assert_same_set(expected: &[String], actual: &[String]) {
    let mut expected = expected.to_vec();
    let mut actual = actual.to_vec();
    expected.sort();
    actual.sort();
    assert_eq!(expected, actual);
}

#[test]
fn session_close_removes_it() {
    let (mut tree, context, api) = fresh();

    ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("session.close", vec![]),
        moment(0),
    ));

    assert!(tree.session(context.default_session.unwrap()).is_none());
}

#[test]
fn session_move_converts_the_wire_position_before_calling_the_kernel() {
    let (mut tree, context, api) = fresh();
    let second = tree.new_session(None).unwrap();

    ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "session.move",
            vec![
                ("target", json!(second.to_string())),
                ("position", json!(1)),
            ],
        ),
        moment(0),
    ));

    assert_eq!(tree.sessions()[0].id(), second);
}

#[test]
fn session_move_rejects_a_zero_position_without_touching_the_tree() {
    let (mut tree, context, api) = fresh();
    let second = tree.new_session(None).unwrap();
    let before: Vec<SessionId> = tree
        .sessions()
        .iter()
        .map(steg_kernel::Session::id)
        .collect();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "session.move",
            vec![
                ("target", json!(second.to_string())),
                ("position", json!(0)),
            ],
        ),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::BadRequest);
    let after: Vec<SessionId> = tree
        .sessions()
        .iter()
        .map(steg_kernel::Session::id)
        .collect();
    assert_eq!(before, after);
}

#[test]
fn session_set_and_unset_change_and_clear_the_label() {
    let (mut tree, context, api) = fresh();

    ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("session.set", vec![("label", json!("work"))]),
        moment(0),
    ));
    assert_eq!(
        tree.session(context.default_session.unwrap())
            .unwrap()
            .label(),
        Some("work")
    );

    ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("session.unset", vec![("label", json!(true))]),
        moment(0),
    ));
    assert_eq!(
        tree.session(context.default_session.unwrap())
            .unwrap()
            .label(),
        None
    );
}

fn set(
    tree: &mut steg_kernel::Tree,
    context: &steg_server::Context,
    api: &Description,
    params: Vec<(&str, serde_json::Value)>,
) -> steg_sdk::Response {
    let request = request("session.set", params);
    dispatch(
        tree,
        &mut Settings::new(),
        api,
        context,
        &request,
        moment(0),
    )
}

#[test]
fn session_set_gives_a_session_each_of_the_five_colours() {
    let (mut tree, context, api) = fresh();
    for colour in ["pink", "orange", "blue", "green", "violet"] {
        ok(set(
            &mut tree,
            &context,
            &api,
            vec![("colour", json!(colour))],
        ));
        let shown = ok(dispatch(
            &mut tree,
            &mut Settings::new(),
            &api,
            &context,
            &request("session.show", vec![]),
            moment(0),
        ));
        assert_eq!(shown["colour"], colour);
        assert_eq!(shown["label"], json!(null), "the label is left as it was");
    }
}

/// Two sessions may have the same colour, and one refused property leaves the other as it was.
#[test]
fn session_set_applies_neither_when_the_label_or_the_colour_is_refused() {
    let (mut tree, context, api) = fresh();
    let other = tree.new_session(None).unwrap();
    let target = ("target", json!(other.to_string()));
    let good = vec![
        target.clone(),
        ("label", json!("work")),
        ("colour", json!("violet")),
    ];
    ok(set(&mut tree, &context, &api, good));
    for (label, colour) in [("a/b", "green"), ("play", "red"), ("play", "Pink")] {
        let params = vec![
            target.clone(),
            ("label", json!(label)),
            ("colour", json!(colour)),
        ];
        let error = err(set(&mut tree, &context, &api, params));
        assert_eq!(error.code, ErrorCode::BadRequest);
        let session = tree.session(other).unwrap();
        assert_eq!(session.label(), Some("work"), "{label} {colour}");
        assert_eq!(
            session.colour(),
            steg_sdk::Colour::Violet,
            "{label} {colour}"
        );
    }
}

#[test]
fn session_show_with_an_unknown_target_is_no_such_target() {
    let (mut tree, context, api) = fresh();
    let unknown = SessionId::from_raw(999);

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("session.show", vec![("target", json!(unknown.to_string()))]),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::NoSuchTarget);
}

/// `names-for-panes-nobody-named` R3: a sigil-marked session target
/// (`@<hex>`, leading zeros dropped) is found by raw id, through a real
/// dispatch call.
#[test]
fn session_show_resolves_a_sigil_marked_session() {
    let (mut tree, context, api) = fresh();
    let other = tree.new_session(None).unwrap();
    let target = format!("@{:x}", other.into_raw());

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("session.show", vec![("target", json!(target))]),
        moment(0),
    ));

    assert_eq!(value["id"], json!(other.to_string()));
}

/// R11: a session target's own length-guarded position kind, and the
/// absence of the old identifier-suffix kind - both already true of the
/// shared matcher every noun goes through, exercised here once more at
/// the dispatch level for sessions specifically.
#[test]
fn session_show_no_longer_resolves_by_identifier_suffix() {
    let (mut tree, context, api) = fresh();
    let session = context.default_session.unwrap();
    let suffix = session.to_string()[4..].to_string();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("session.show", vec![("target", json!(suffix))]),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::NoSuchTarget);
}

/// Review of `names-for-panes-nobody-named/12-target-errors-that-say-
/// what-to-type`'s own prerequisite, second round: `session.close`
/// with no target and no context, against a one-session server, must
/// not use a server-worked-out default - it changes something, so it
/// is refused exactly as before this requirement, now with candidates.
/// The session is still there afterward, proved by a second, explicit
/// call.
#[test]
fn session_close_with_no_target_and_no_context_is_refused_and_the_session_is_still_there() {
    let (mut tree, context, api) = tree_with_no_context();
    let session = tree.new_session(None).unwrap();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("session.close", vec![]),
        moment(0),
    ));
    assert_eq!(error.code, ErrorCode::BadRequest);
    // `writes-need-a-real-target.R1`: `session.close` changes something,
    // so the message says why in plain words, and still ends in a real,
    // typeable example (task 12, item 1 of R9) - this session is
    // unlabelled, the tree's own only one, named by position (`1`).
    assert_eq!(
        error.message,
        "no target given, and `session.close` changes something: give a target, such as `1`, \
         or run this from inside a pane"
    );
    assert!(!error.candidates.is_empty());

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("session.show", vec![("target", json!(session.to_string()))]),
        moment(0),
    ));
    assert_eq!(
        value["id"],
        json!(session.to_string()),
        "the session must still exist"
    );
}
