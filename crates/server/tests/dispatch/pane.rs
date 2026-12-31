use serde_json::{Value, json};
use steg_kernel::{Settings, Tab, Tree};
use steg_sdk::{Description, ErrorCode, PaneId, Response, TabId};
use steg_server::{Context, dispatch};

use crate::fixtures::{err, fresh, moment, ok, request, tree_with_no_context};

#[test]
fn pane_show_returns_the_panes_record() {
    let (mut tree, context, api) = fresh();
    let pane_id = context.default_pane.unwrap();
    tree.start_program(
        pane_id,
        steg_sdk::Program::Command {
            argv: vec!["htop".to_string()],
            cwd: "/tmp".to_string(),
        },
    )
    .unwrap();

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!(pane_id.to_string()))]),
        moment(0),
    ));

    assert_eq!(value["id"], json!(pane_id.to_string()));
    assert_eq!(value["kind"], json!("terminal"));
    assert_eq!(value["cwd"], json!("/tmp"));
    assert_eq!(value["program"], json!("htop"));
    assert_eq!(value["exit_code"], Value::Null);
    assert_eq!(value["program_status"], json!("running"));
    assert_eq!(value["status"], json!("running"));
    assert_eq!(value["title"], value["program"]);
}

/// `names-for-panes-nobody-named` R10: `pane.show`'s and `pane.list`'s own
/// reply both carry `name`, `record_for`'s own new field, read from
/// `Pane::name()` directly (`crates/kernel/src/pane.rs`) rather than
/// re-derived here - the kernel is the one source of truth for what a
/// pane's name is, so this test checks the wire field against it instead
/// of guessing a generated name's exact text by hand. With no label, the
/// pane's generated name (minted by `Tree::new_session`, `02-generated-
/// names`) shows; once a label is set, the label shadows it (R5) and
/// `name` tracks that instead.
#[test]
fn pane_show_and_list_carry_name_matching_the_label_or_the_generated_name() {
    let (mut tree, context, api) = fresh();
    let pane_id = context.default_pane.unwrap();
    let tab_id = context.default_tab.unwrap();

    let generated_name = tree
        .session(context.default_session.unwrap())
        .unwrap()
        .tab(tab_id)
        .unwrap()
        .pane(pane_id)
        .unwrap()
        .name()
        .to_string();
    assert!(!generated_name.is_empty(), "every pane is minted a name");

    let show_before = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!(pane_id.to_string()))]),
        moment(0),
    ));
    assert_eq!(show_before["name"], json!(generated_name));

    let list_before = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.list", vec![("target", json!(tab_id.to_string()))]),
        moment(0),
    ));
    assert_eq!(list_before[0]["name"], json!(generated_name));

    tree.set_pane_label(pane_id, Some("logs".to_string()))
        .unwrap();

    let show_after = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!(pane_id.to_string()))]),
        moment(0),
    ));
    assert_eq!(show_after["name"], json!("logs"));

    let list_after = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.list", vec![("target", json!(tab_id.to_string()))]),
        moment(0),
    ));
    assert_eq!(list_after[0]["name"], json!("logs"));
}

/// Mechanism: `status` and `program_status` are two separate fields, each
/// read from its own place on the kernel's `Pane` - not one derived from
/// the other. A shell pane idling at its own prompt is the case that
/// proves it: `program_status` is `"running"` (the shell process really
/// is), but `status` is `None` (R97/TASK-1.83: idle, no typed command).
/// If `status` were derived from `program_status` instead of the
/// kernel's own `Pane::status`, this would read `"running"` for both.
#[test]
fn an_idle_shell_panes_program_status_and_status_disagree() {
    let (mut tree, context, api) = fresh();
    let pane_id = context.default_pane.unwrap();
    tree.start_program(
        pane_id,
        steg_sdk::Program::Shell {
            cwd: "/tmp".to_string(),
        },
    )
    .unwrap();

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!(pane_id.to_string()))]),
        moment(0),
    ));

    assert_eq!(value["program_status"], json!("running"));
    assert_eq!(value["status"], Value::Null);
}

/// Mechanism: a pane's `size` comes from its tab's declared size and
/// layout, and is `None` whenever the tab has no declared size at all
/// (R91, "where known") - never a guess.
#[test]
fn pane_show_size_is_none_when_the_tab_has_no_declared_size() {
    let (mut tree, context, api) = fresh();
    let pane_id = context.default_pane.unwrap();

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!(pane_id.to_string()))]),
        moment(0),
    ));

    assert_eq!(value["size"], Value::Null);
}

/// The other half of the mechanism above: once the tab has a declared
/// size, `pane.show`'s `size` reflects this pane's own leaf size within
/// it (`Tree::tab_layout`'s `Layout::leaf_sizes`), not the tab's whole
/// size.
#[test]
fn pane_show_size_reflects_the_tabs_declared_size_and_this_panes_own_leaf() {
    let (mut tree, context, api) = fresh();
    let tab_id = context.default_tab.unwrap();
    let pane_id = context.default_pane.unwrap();
    let client = tree.connect_client(steg_sdk::ClientKind::Cli, None);
    tree.view_pane(client, pane_id).unwrap();
    tree.declare_size(client, tab_id, steg_sdk::Size::new(100, 20))
        .unwrap();

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!(pane_id.to_string()))]),
        moment(0),
    ));

    assert_eq!(
        value["size"],
        json!({"columns": 100, "rows": 20}),
        "this tab's only pane fills the whole declared size"
    );
}

/// Mechanism: `pane.list`'s order is R112's layout order (the layout
/// tree's own leaves, first child before second), not creation order or
/// a reversal of it - built so the newest-created pane (`second`) sits
/// on the *left* (R112's first), the opposite of creation order, so
/// "reverse the order" or "return in creation order" would both answer
/// wrong here.
#[test]
fn pane_list_returns_every_pane_of_the_tab_in_r112s_layout_order() {
    let (mut tree, context, api) = fresh();
    let tab_id = context.default_tab.unwrap();
    let first = context.default_pane.unwrap();
    let second = tree
        .split_pane(
            first,
            steg_sdk::Direction::Left,
            steg_sdk::PaneKind::Terminal,
        )
        .unwrap();

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.list", vec![("target", json!(tab_id.to_string()))]),
        moment(0),
    ));

    let records = value.as_array().unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(
        records[0]["id"],
        json!(second.to_string()),
        "second was split to the Left of first, so it reads first in R112's order"
    );
    assert_eq!(records[1]["id"], json!(first.to_string()));
}

#[test]
fn pane_list_with_an_unknown_tab_is_no_such_target() {
    let (mut tree, context, api) = fresh();
    let unknown = TabId::from_raw(999);

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.list", vec![("target", json!(unknown.to_string()))]),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::NoSuchTarget);
}

// --- the ten-minute mark (doc-11 R83; decision-7) ----------------------------

/// The keystone test: AC #2's clock reaches `dispatch` as a `Moment`
/// parameter, and `status`'s ten-minute expiry (R83) is provable straight
/// through the function whose signature just changed for exactly this -
/// no real clock, no wait. `program_status` is read at the same two
/// moments as a negative control: it is a different, clock-free fact
/// (doc-15 R97) and must not move just because `status` did.
#[test]
fn a_finished_status_expires_through_dispatch_at_the_ten_minute_mark_while_program_status_does_not()
{
    let (mut tree, context, api) = fresh();
    let pane_id = context.default_pane.unwrap();
    tree.start_program(
        pane_id,
        steg_sdk::Program::Command {
            argv: vec!["htop".to_string()],
            cwd: "/tmp".to_string(),
        },
    )
    .unwrap();
    tree.record_exit(pane_id, 0, moment(0)).unwrap();

    let still_shown = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!(pane_id.to_string()))]),
        moment(599),
    ));
    assert_eq!(still_shown["status"], json!("finished"));
    assert_eq!(still_shown["program_status"], json!("ended"));

    let gone = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!(pane_id.to_string()))]),
        moment(600),
    ));
    assert_eq!(
        gone["status"],
        Value::Null,
        "R83: finished ends after ten minutes"
    );
    assert_eq!(
        gone["program_status"],
        json!("ended"),
        "program_status is clock-free (doc-15 R97) - it must not expire with status"
    );
}

#[test]
fn pane_split_makes_the_new_pane_current_by_default() {
    let (mut tree, context, api) = fresh();

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.split", vec![("direction", json!("right"))]),
        moment(0),
    ));

    let new_pane: steg_sdk::PaneId = value["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(
        tree.session(context.default_session.unwrap())
            .unwrap()
            .tab(context.default_tab.unwrap())
            .unwrap()
            .current(),
        new_pane
    );
}

#[test]
fn pane_split_with_no_focus_restores_the_previous_current_pane() {
    let (mut tree, context, api) = fresh();
    let before = tree
        .session(context.default_session.unwrap())
        .unwrap()
        .tab(context.default_tab.unwrap())
        .unwrap()
        .clone();

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.split",
            vec![("direction", json!("right")), ("focus", json!(false))],
        ),
        moment(0),
    ));

    let new_pane: steg_sdk::PaneId = value["id"].as_str().unwrap().parse().unwrap();
    let after = tree
        .session(context.default_session.unwrap())
        .unwrap()
        .tab(context.default_tab.unwrap())
        .unwrap();
    assert_ne!(new_pane, before.current());
    // The whole tab, not only `current`: its label and fill are
    // untouched, exactly one pane was added, and the pane that already
    // existed is byte-for-byte unchanged (id, label, kind) - nothing but
    // the one new pane moved.
    assert_eq!(after.label(), before.label());
    assert_eq!(after.fill(), before.fill());
    assert_eq!(after.current(), before.current());
    assert_eq!(after.panes().len(), before.panes().len() + 1);
    assert_eq!(after.panes()[..before.panes().len()], before.panes()[..]);
    assert!(after.panes().iter().any(|pane| pane.id() == new_pane));
}

/// The easy case above splits the tab's only pane, so it is trivially
/// both the split's target and the tab's current pane. Here the split's
/// target is *not* the tab's current pane, which is what actually
/// exercises `pane::split` reading the tab's own `current()` rather than
/// assuming the target it was just given.
#[test]
fn pane_split_with_no_focus_restores_a_current_pane_that_is_not_the_target() {
    let (mut tree, context, api) = fresh();
    let second_pane = tree
        .split_pane(
            context.default_pane.unwrap(),
            steg_sdk::Direction::Right,
            steg_sdk::PaneKind::Terminal,
        )
        .unwrap();
    // `split_pane` just made `second_pane` current (R115); the call below
    // splits `default_pane`, which is *not* current, so a correct restore
    // has to read the tab's own current pane, not assume the target.
    let before = tree
        .session(context.default_session.unwrap())
        .unwrap()
        .tab(context.default_tab.unwrap())
        .unwrap()
        .clone();
    assert_eq!(before.current(), second_pane);
    assert_ne!(before.current(), context.default_pane.unwrap());

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.split",
            vec![
                ("target", json!(context.default_pane.unwrap().to_string())),
                ("direction", json!("right")),
                ("focus", json!(false)),
            ],
        ),
        moment(0),
    ));

    let new_pane: steg_sdk::PaneId = value["id"].as_str().unwrap().parse().unwrap();
    let after = tree
        .session(context.default_session.unwrap())
        .unwrap()
        .tab(context.default_tab.unwrap())
        .unwrap();
    assert_eq!(after.current(), second_pane);
    assert_eq!(after.panes().len(), before.panes().len() + 1);
    assert!(after.panes().iter().any(|pane| pane.id() == new_pane));
}

#[test]
fn pane_split_with_an_invalid_label_leaves_the_tree_exactly_as_it_was() {
    let (mut tree, context, api) = fresh();
    let before = tree
        .session(context.default_session.unwrap())
        .unwrap()
        .tab(context.default_tab.unwrap())
        .unwrap()
        .clone();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.split",
            vec![("direction", json!("right")), ("label", json!("a/b"))],
        ),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::BadRequest);
    let after = tree
        .session(context.default_session.unwrap())
        .unwrap()
        .tab(context.default_tab.unwrap())
        .unwrap();
    assert_eq!(
        after, &before,
        "a rejected label must not leave the split half-done"
    );
}

#[test]
fn pane_split_with_a_label_colliding_with_another_panes_name_leaves_the_tree_exactly_as_it_was() {
    let (mut tree, context, api) = fresh();
    tree.set_pane_label(context.default_pane.unwrap(), Some("logs".to_string()))
        .unwrap();
    let before = tree
        .session(context.default_session.unwrap())
        .unwrap()
        .tab(context.default_tab.unwrap())
        .unwrap()
        .clone();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.split",
            vec![("direction", json!("right")), ("label", json!("logs"))],
        ),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::BadRequest);
    let after = tree
        .session(context.default_session.unwrap())
        .unwrap()
        .tab(context.default_tab.unwrap())
        .unwrap();
    assert_eq!(
        after, &before,
        "a label collision must not leave the split half-done - the same rollback \
         already proven for today's shape-only refusal above: the new pane is gone \
         and the tab's current pane is restored"
    );
}

#[test]
fn pane_split_with_a_label_differing_only_by_case_from_another_panes_name_is_bad_request() {
    let (mut tree, context, api) = fresh();
    tree.set_pane_label(context.default_pane.unwrap(), Some("logs".to_string()))
        .unwrap();

    // A label is matched without regard to case everywhere (doc-2
    // section 4), so "LOGS" collides with "logs" exactly as "logs" would.
    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.split",
            vec![("direction", json!("right")), ("label", json!("LOGS"))],
        ),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::BadRequest);
}

#[test]
fn pane_split_with_a_program_mints_a_pane_but_does_not_start_it() {
    // TASK-1.76: `dispatch` stays I/O-free and does not call
    // `Tree::start_program` itself - that is `Runtime`'s own job, right
    // after this same call, under one lock (its own plan, §1/§2). This
    // test calls `dispatch` directly, bypassing `Runtime` entirely, to
    // prove exactly the one thing `dispatch` alone ever does: mint the
    // pane and nothing more, with `program()`/`program_status()` still
    // `None` regardless of `program`/`cwd`.
    //
    // This is *not* a description of what any real caller sees: every
    // production path that can mint a pane - `pane.split`/`tab.new`/
    // `session.new` called directly, or through `api.call` - goes
    // through `Runtime::start_and_dispatch`, which always starts the
    // program right after this same call completes (confirmed by review:
    // the first version of this comment claimed "that is Runtime's own
    // job, right after this same call" without checking whether every
    // path actually reaches `Runtime` - `api.call` did not, until that
    // finding's fix). `grep -rn 'split_pane(\|new_tab(\|new_session('
    // over `crates/server/src` outside tests shows exactly these three
    // dispatch arms as the only callers.
    let (mut tree, context, api) = fresh();

    let outcome = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.split",
            vec![("direction", json!("right")), ("program", json!(["htop"]))],
        ),
        moment(0),
    ));

    let new_pane: steg_sdk::PaneId = outcome["id"].as_str().unwrap().parse().unwrap();
    let pane = tree
        .session(context.default_session.unwrap())
        .unwrap()
        .tab(context.default_tab.unwrap())
        .unwrap()
        .pane(new_pane)
        .expect("dispatch minted this pane");
    assert_eq!(pane.program(), None);
    assert_eq!(pane.program_status(), None);
}

#[test]
fn pane_close_removes_the_pane() {
    let (mut tree, context, api) = fresh();
    let second = tree
        .split_pane(
            context.default_pane.unwrap(),
            steg_sdk::Direction::Right,
            steg_sdk::PaneKind::Terminal,
        )
        .unwrap();

    ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.close", vec![("target", json!(second.to_string()))]),
        moment(0),
    ));

    assert_eq!(
        tree.session(context.default_session.unwrap())
            .unwrap()
            .tab(context.default_tab.unwrap())
            .unwrap()
            .panes()
            .len(),
        1
    );
}

#[test]
fn pane_move_moves_it_to_another_tab() {
    let (mut tree, context, api) = fresh();
    let second = tree
        .split_pane(
            context.default_pane.unwrap(),
            steg_sdk::Direction::Right,
            steg_sdk::PaneKind::Terminal,
        )
        .unwrap();
    let second_tab = tree
        .new_tab(context.default_session.unwrap(), None)
        .unwrap();

    ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.move",
            vec![
                ("target", json!(second.to_string())),
                ("to", json!(second_tab.to_string())),
            ],
        ),
        moment(0),
    ));

    let target_tab = tree
        .session(context.default_session.unwrap())
        .unwrap()
        .tab(second_tab)
        .unwrap();
    assert!(target_tab.pane(second).is_some());
}

#[test]
fn pane_set_label_colliding_with_another_panes_label_is_bad_request() {
    let (mut tree, context, api) = fresh();
    let first = context.default_pane.unwrap();
    let second = tree
        .split_pane(
            first,
            steg_sdk::Direction::Right,
            steg_sdk::PaneKind::Terminal,
        )
        .unwrap();
    tree.set_pane_label(first, Some("logs".to_string()))
        .unwrap();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.set",
            vec![
                ("target", json!(second.to_string())),
                ("label", json!("logs")),
            ],
        ),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::BadRequest);
    // A refused call changes nothing: the second pane is still unlabelled.
    let tab = tree
        .session(context.default_session.unwrap())
        .unwrap()
        .tab(context.default_tab.unwrap())
        .unwrap();
    assert_eq!(tab.pane(second).unwrap().label(), None);
}

#[test]
fn pane_set_label_differing_only_by_case_from_another_panes_label_is_bad_request() {
    let (mut tree, context, api) = fresh();
    let first = context.default_pane.unwrap();
    let second = tree
        .split_pane(
            first,
            steg_sdk::Direction::Right,
            steg_sdk::PaneKind::Terminal,
        )
        .unwrap();
    tree.set_pane_label(first, Some("logs".to_string()))
        .unwrap();

    // "LOGS" collides with "logs" exactly as "logs" would: a label is
    // matched without regard to case everywhere (doc-2 section 4).
    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.set",
            vec![
                ("target", json!(second.to_string())),
                ("label", json!("LOGS")),
            ],
        ),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::BadRequest);
    let tab = tree
        .session(context.default_session.unwrap())
        .unwrap()
        .tab(context.default_tab.unwrap())
        .unwrap();
    assert_eq!(tab.pane(second).unwrap().label(), None);
}

/// Splits the fixture's tab and returns the new pane, which is then current.
fn split_off(tree: &mut Tree, context: &Context) -> PaneId {
    tree.split_pane(
        context.default_pane.unwrap(),
        steg_sdk::Direction::Right,
        steg_sdk::PaneKind::Terminal,
    )
    .unwrap()
}

fn run(
    tree: &mut Tree,
    context: &Context,
    api: &Description,
    method: &str,
    params: Vec<(&str, Value)>,
) -> Response {
    dispatch(
        tree,
        &mut Settings::new(),
        api,
        context,
        &request(method, params),
        moment(0),
    )
}

fn default_tab<'a>(tree: &'a Tree, context: &Context) -> &'a Tab {
    tree.session(context.default_session.unwrap())
        .unwrap()
        .tab(context.default_tab.unwrap())
        .unwrap()
}

#[test]
fn pane_set_zoomed_on_a_pane_that_is_not_current_makes_it_current_and_moves_no_tab() {
    let (mut tree, context, api) = fresh();
    let first = context.default_pane.unwrap();
    split_off(&mut tree, &context);
    let session = context.default_session.unwrap();
    let other = tree.new_tab(session, None).unwrap();

    // The same target, output and success for both flags, current or not.
    for (method, params) in [
        ("pane.set", vec![("zoomed", json!(true))]),
        ("pane.set", vec![("zoomed", json!(false))]),
        ("pane.set", vec![("zoomed", json!(true))]),
        ("pane.unset", vec![("zoomed", json!(true))]),
    ] {
        let params = [vec![("target", json!(first.to_string()))], params].concat();
        let value = ok(run(&mut tree, &context, &api, method, params));
        assert_eq!(value, Value::Null);
    }

    assert_eq!(default_tab(&tree, &context).current(), first);
    assert_eq!(tree.session(session).unwrap().current_tab(), other);
}

#[test]
fn pane_split_of_a_filled_tab_ends_the_fill_with_or_without_focus() {
    for focus in [true, false] {
        let (mut tree, context, api) = fresh();
        let first = context.default_pane.unwrap();
        split_off(&mut tree, &context);
        tree.fill_pane(first).unwrap();

        ok(run(
            &mut tree,
            &context,
            &api,
            "pane.split",
            vec![("focus", json!(focus))],
        ));

        let tab = default_tab(&tree, &context);
        assert_eq!(tab.fill(), None);
        assert_eq!(tab.current() == first, !focus);
    }
}

#[test]
fn pane_split_refused_for_a_label_leaves_the_fill_and_the_current_pane() {
    let (mut tree, context, api) = fresh();
    let second = split_off(&mut tree, &context);
    tree.fill_pane(second).unwrap();
    let before = default_tab(&tree, &context).clone();

    // The split's target is the hidden pane.
    let error = err(run(
        &mut tree,
        &context,
        &api,
        "pane.split",
        vec![("label", json!("a/b"))],
    ));

    assert_eq!(error.code, ErrorCode::BadRequest);
    assert_eq!(default_tab(&tree, &context), &before);
}

#[test]
fn what_moves_no_focus_and_changes_no_panes_leaves_the_fill() {
    let (mut tree, context, api) = fresh();
    let first = context.default_pane.unwrap();
    let second = split_off(&mut tree, &context);
    tree.fill_pane(first).unwrap();
    let at = |pane: PaneId| json!(pane.to_string());
    let tab = json!(context.default_tab.unwrap().to_string());
    // A resize by cells needs a size to count them in.
    let client = tree.connect_client(steg_sdk::ClientKind::Cli, None);
    tree.view_pane(client, first).unwrap();
    tree.declare_size(
        client,
        context.default_tab.unwrap(),
        steg_sdk::Size::new(100, 30),
    )
    .unwrap();

    for (method, params) in [
        ("tab.new", vec![]),
        ("tab.focus", vec![("target", tab)]),
        (
            "pane.resize",
            vec![
                ("target", at(first)),
                ("direction", json!("right")),
                ("by", json!(1)),
            ],
        ),
        (
            "pane.swap",
            vec![("target", at(first)), ("with", at(second))],
        ),
        (
            "pane.send",
            vec![("target", at(second)), ("text", json!("x"))],
        ),
        ("pane.capture", vec![("target", at(second))]),
    ] {
        // `pane.send` and `pane.capture` need a running program, which this has none of: what
        // they answer is not what is tested.
        let answer = run(&mut tree, &context, &api, method, params);
        if !matches!(method, "pane.send" | "pane.capture") {
            ok(answer);
        }
        assert_eq!(default_tab(&tree, &context).fill(), Some(first), "{method}");
    }
}

#[test]
fn pane_set_zoomed_fills_and_unset_zoomed_unfills() {
    let (mut tree, context, api) = fresh();

    ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.set", vec![("zoomed", json!(true))]),
        moment(0),
    ));
    assert_eq!(
        tree.session(context.default_session.unwrap())
            .unwrap()
            .tab(context.default_tab.unwrap())
            .unwrap()
            .fill(),
        Some(context.default_pane.unwrap())
    );

    ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.unset", vec![("zoomed", json!(false))]),
        moment(0),
    ));
    assert_eq!(
        tree.session(context.default_session.unwrap())
            .unwrap()
            .tab(context.default_tab.unwrap())
            .unwrap()
            .fill(),
        Some(context.default_pane.unwrap()),
        "--no-zoomed leaves the pane as it is"
    );

    ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.unset", vec![("zoomed", json!(true))]),
        moment(0),
    ));
    assert_eq!(
        tree.session(context.default_session.unwrap())
            .unwrap()
            .tab(context.default_tab.unwrap())
            .unwrap()
            .fill(),
        None
    );
}

#[test]
fn pane_focus_moves_to_the_neighbour() {
    let (mut tree, context, api) = fresh();
    let second = tree
        .split_pane(
            context.default_pane.unwrap(),
            steg_sdk::Direction::Right,
            steg_sdk::PaneKind::Terminal,
        )
        .unwrap();
    tree.focus_pane(context.default_pane.unwrap()).unwrap();

    ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.focus",
            vec![
                ("target", json!(context.default_pane.unwrap().to_string())),
                ("direction", json!("right")),
            ],
        ),
        moment(0),
    ));

    assert_eq!(
        tree.session(context.default_session.unwrap())
            .unwrap()
            .tab(context.default_tab.unwrap())
            .unwrap()
            .current(),
        second
    );
}

#[test]
fn pane_swap_exchanges_two_panes() {
    let (mut tree, context, api) = fresh();
    let second = tree
        .split_pane(
            context.default_pane.unwrap(),
            steg_sdk::Direction::Right,
            steg_sdk::PaneKind::Terminal,
        )
        .unwrap();

    ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.swap",
            vec![
                ("target", json!(context.default_pane.unwrap().to_string())),
                ("with", json!(second.to_string())),
            ],
        ),
        moment(0),
    ));

    let panes = tree
        .session(context.default_session.unwrap())
        .unwrap()
        .tab(context.default_tab.unwrap())
        .unwrap()
        .panes()
        .iter()
        .map(steg_kernel::Pane::id)
        .collect::<Vec<_>>();
    assert_eq!(panes, vec![second, context.default_pane.unwrap()]);
}

// --- the tmux-style grammar, through a real dispatch call ---------------
// (`names-for-panes-nobody-named` R2, R3, R6, R11)

/// Representative rows of the new grammar's own partial-target table
/// (step 5's task document, and this task's own plan), each reached
/// through a real `pane.show` dispatch call - proving the server's own
/// plumbing reaches the kernel's new parser, not only the kernel's own
/// unit tests (`crates/kernel/src/target.rs`).
#[test]
fn pane_show_resolves_several_rows_of_the_new_grammars_partial_target_table() {
    let (mut tree, context, api) = fresh();
    let work = context.default_session.unwrap();
    tree.session_mut(work)
        .unwrap()
        .set_label(Some("work".to_string()))
        .unwrap();
    let logs = tree.new_tab(work, Some("logs".to_string())).unwrap();
    let logs_pane = tree.session(work).unwrap().tab(logs).unwrap().panes()[0].id();
    tree.set_pane_label(logs_pane, Some("quirky-hopper".to_string()))
        .unwrap();

    for target in ["2.1", "logs.1", "work:logs.1", "work:logs.quirky-hopper"] {
        let value = ok(dispatch(
            &mut tree,
            &mut Settings::new(),
            &api,
            &context,
            &request("pane.show", vec![("target", json!(target))]),
            moment(0),
        ));
        assert_eq!(value["id"], json!(logs_pane.to_string()), "target {target}");
    }
}

/// R3: a sigil-marked pane with no prefix at all is found anywhere on
/// the server, through a real dispatch call - not only within the
/// connection's own default tab.
#[test]
fn pane_show_resolves_a_sigil_marked_pane_anywhere_on_the_server() {
    let (mut tree, context, api) = fresh();
    let other = tree.new_session(None).unwrap();
    let other_tab = tree.session(other).unwrap().tabs()[0].id();
    let other_pane = tree.session(other).unwrap().tab(other_tab).unwrap().panes()[0].id();

    let target = format!("@{:x}", other_pane.into_raw());

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!(target))]),
        moment(0),
    ));

    assert_eq!(value["id"], json!(other_pane.to_string()));
}

/// Task 12, item 1: a sigil whose own text after `@` cannot even be read
/// as a hexadecimal identifier - through a real dispatch call, naming
/// that directly, not the ordinary "matches nothing among 0
/// candidate(s)" a real, failed search gives (`crates/kernel/src/
/// target.rs`'s own unit tests already prove this at the `Display`
/// level; this is the same claim through `pane.show`'s real dispatch
/// arm, end to end).
#[test]
fn pane_show_with_a_malformed_sigil_says_the_identifier_could_not_be_read() {
    let (mut tree, context, api) = fresh();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!("@zz"))]),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::NoSuchTarget);
    assert_eq!(
        error.message,
        "the text after '@' in `@zz` is not hexadecimal, so it cannot be read as an identifier"
    );
}

/// R6: a bare pane name is found anywhere on the server, through a real
/// dispatch call.
#[test]
fn pane_show_resolves_a_bare_pane_name_anywhere_on_the_server() {
    let (mut tree, context, api) = fresh();
    let other = tree.new_session(None).unwrap();
    let other_tab = tree.session(other).unwrap().tabs()[0].id();
    let other_pane = tree.session(other).unwrap().tab(other_tab).unwrap().panes()[0].id();
    tree.set_pane_label(other_pane, Some("quirky-hopper".to_string()))
        .unwrap();

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!("quirky-hopper"))]),
        moment(0),
    ));

    assert_eq!(value["id"], json!(other_pane.to_string()));
}

/// The old-form removal (`names-for-panes-nobody-named` task 07, R1),
/// at the dispatch level this time (the kernel's own version of this
/// test is in `crates/kernel/src/target.rs`): a daily-driver script's
/// `/`-shaped target, which used to resolve unchanged during the
/// transition window the migration task opened, is now refused
/// outright, with the message naming what to type instead.
#[test]
fn pane_show_now_refuses_the_old_slash_shaped_target() {
    let (mut tree, context, api) = fresh();
    let session = context.default_session.unwrap();
    let tab = context.default_tab.unwrap();
    let pane = context.default_pane.unwrap();
    let target = format!("{session}/{tab}/{pane}");

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!(target.clone()))]),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::BadRequest);
    assert_eq!(
        error.message,
        format!(
            "{target:?} is not a valid target: use ':' between a session and what follows \
             it, '.' between a tab and a pane, never '/'"
        )
    );
}

// --- a connection with no context at all (review of this task's own
// pull request: R3 and R6 must not be refused before the kernel is even
// asked, since a scope-free sigil or a bare name needs no session or tab
// from context at all) -----------------------------------------------

/// A tree with one session, one tab and one pane (`Tree::new`'s own
/// deterministic ids), with nothing set in that pane's label - the same
/// shape `fixtures::fresh` builds, but paired with `Context::none()`
/// instead of a context defaulted to it, for this file's own no-context
/// tests. Now `fixtures::tree_with_no_context` (review of task 06's
/// own pull request, second round): `tab.rs`/`session.rs` needed the
/// identical fixture too.
#[test]
fn pane_show_resolves_a_bare_name_with_no_context_at_all() {
    let (mut tree, context, api) = tree_with_no_context();
    let session = tree.new_session(None).unwrap();
    let tab = tree.session(session).unwrap().tabs()[0].id();
    let pane = tree.session(session).unwrap().tab(tab).unwrap().panes()[0].id();
    tree.set_pane_label(pane, Some("quirky-hopper".to_string()))
        .unwrap();

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!("quirky-hopper"))]),
        moment(0),
    ));

    assert_eq!(value["id"], json!(pane.to_string()));
}

#[test]
fn pane_show_resolves_a_bare_marked_pane_id_with_no_context_at_all() {
    let (mut tree, context, api) = tree_with_no_context();
    let session = tree.new_session(None).unwrap();
    let tab = tree.session(session).unwrap().tabs()[0].id();
    let pane = tree.session(session).unwrap().tab(tab).unwrap().panes()[0].id();

    let target = format!("@{:x}", pane.into_raw());
    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!(target))]),
        moment(0),
    ));

    assert_eq!(value["id"], json!(pane.to_string()));
}

#[test]
fn tab_show_resolves_a_bare_marked_tab_id_with_no_context_at_all() {
    let (mut tree, context, api) = tree_with_no_context();
    let session = tree.new_session(None).unwrap();
    let tab = tree.session(session).unwrap().tabs()[0].id();

    let target = format!("@{:x}", tab.into_raw());
    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("tab.show", vec![("target", json!(target))]),
        moment(0),
    ));

    assert_eq!(value["id"], json!(tab.to_string()));
}

/// Task 12, item 4: a bare, *unmarked* full identifier with no tab in
/// scope is still refused needing `"tab"` (R2/R3's own decision: an
/// unmarked identifier-shaped part stays scoped, unlike the marked `@`
/// form above) - but the message now points at the one concrete
/// alternative that already exists for exactly this part: retype it
/// with a leading `@`, through a real dispatch call.
#[test]
fn pane_show_with_a_bare_unmarked_identifier_and_no_tab_in_scope_points_at_the_sigil_form() {
    let (mut tree, context, api) = tree_with_no_context();
    let session = tree.new_session(None).unwrap();
    let tab = tree.session(session).unwrap().tabs()[0].id();
    let pane = tree.session(session).unwrap().tab(tab).unwrap().panes()[0].id();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!(pane.to_string()))]),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::BadRequest);
    assert_eq!(
        error.message,
        format!(
            "target `{pane}` has no tab, and this connection has no tab context to fall back \
             on: try `@{pane}` instead, which resolves from anywhere with no tab needed"
        )
    );
}

/// A bare *position* has no whole-server fallback (R6 is never tried for
/// an all-digit part) - unlike a name or a marked id above, this
/// genuinely has nothing left to try once there is no tab to scope it
/// to, so it still fails - naming `"tab"`, and (task 12, item 5: a
/// position has no `@`-equivalent shortcut at all) completing what was
/// typed into one real, typeable example built from the live tree.
#[test]
fn pane_show_with_a_bare_position_and_no_context_at_all_names_the_missing_tab() {
    let (mut tree, context, api) = tree_with_no_context();
    tree.new_session(None).unwrap();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!("2"))]),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::BadRequest);
    // Both the session and the tab are unlabelled, each the tree's own
    // first and only one - named by position (`1`), the same typed form
    // `session_candidates` already uses, not by raw id.
    assert_eq!(
        error.message,
        "target `2` has no tab, and this connection has no tab context to fall back on: give \
         an explicit session:tab prefix, such as `1:1.2`"
    );
}

/// A bare name that matches no pane anywhere on the server reports
/// `NoSuchTarget` (R6's own fallback genuinely ran and found nothing),
/// never the missing-context message - even with no context at all to
/// have refused it with instead. Task 12, item 2: the candidate count
/// must be honest about what was actually searched - one real pane
/// exists on this server (this session's own default pane), so the
/// message says "1 candidate(s)", never "0" the way it did before the
/// search's own `resolve_pane_by_name_anywhere` stopped hardcoding an
/// empty list regardless of how many panes it actually walked.
#[test]
fn pane_show_with_a_bare_name_matching_nothing_and_no_context_is_not_found_not_incomplete() {
    let (mut tree, context, api) = tree_with_no_context();
    let _session = tree.new_session(None).unwrap();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!("nonsense"))]),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::NoSuchTarget);
    assert_eq!(
        error.message,
        "\"nonsense\" matches nothing among 1 candidate(s)"
    );
}

/// A malformed target (`a::b`) reaches the kernel's own
/// `InvalidTargetPath` refusal regardless of context - never the
/// missing-context message, even with none at all.
#[test]
fn pane_show_with_a_malformed_target_and_no_context_is_the_kernels_own_invalid_target_error() {
    let (mut tree, context, api) = tree_with_no_context();
    let _session = tree.new_session(None).unwrap();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!("a::b"))]),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::BadRequest);
    assert_eq!(error.message, "\"a::b\" is not a valid target path");
}

// --- `a-command-line-a-person-can-read` R8: a worked-out default when
// no target is given at all, before refusing -------------------------

/// The intent's own reported scenario: `steg pane list`/`steg pane show`,
/// no target, outside any pane, against a server with exactly one
/// session - refused today with no attempt to work one out
/// (`missing_context`); succeeds once R8's `default_session` is wired
/// into `target_tab`/`target_pane`, through the real `pane.list`/
/// `pane.show` dispatch, not only through the lower-level helper.
#[test]
fn pane_list_with_no_target_and_no_context_succeeds_against_a_single_session_server() {
    let (mut tree, context, api) = tree_with_no_context();
    let session = tree.new_session(None).unwrap();
    let pane = tree.session(session).unwrap().tabs()[0].panes()[0].id();

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.list", vec![]),
        moment(0),
    ));

    let panes = value.as_array().expect("pane.list returns an array");
    assert_eq!(panes.len(), 1);
    assert_eq!(panes[0]["id"], json!(pane.to_string()));
}

#[test]
fn pane_show_with_no_target_and_no_context_succeeds_against_a_single_session_server() {
    let (mut tree, context, api) = tree_with_no_context();
    let session = tree.new_session(None).unwrap();
    let pane = tree.session(session).unwrap().tabs()[0].panes()[0].id();

    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![]),
        moment(0),
    ));

    assert_eq!(value["id"], json!(pane.to_string()));
}

/// The matching negative case: with two sessions and no connected app
/// client, `default_session` answers `None` too, so the same no-target
/// request is still refused, now carrying the server's own sessions as
/// candidates (R9's own item 3).
#[test]
fn pane_show_with_no_target_and_no_context_still_refuses_with_two_sessions() {
    let (mut tree, context, api) = tree_with_no_context();
    let first = tree.new_session(Some("work".to_string())).unwrap();
    tree.new_session(None).unwrap();
    let pane_name = tree.session(first).unwrap().tabs()[0].panes()[0]
        .name()
        .to_string();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![]),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::BadRequest);
    // Task 12, item 1 of R9: ends in a real, typeable example built from
    // the live tree - the first session (`work`, this tree's own insertion
    // order), its own unlabelled first tab by position (`1`), and that
    // tab's own pane, by name.
    assert_eq!(
        error.message,
        format!(
            "no target given, and this connection has no pane context to fall back on - try \
             `work:1.{pane_name}`"
        )
    );
    assert!(!error.candidates.is_empty());
}

// --- review of this task's own pull request, second round: a server-
// worked-out default is for reads only - `pane.close`/`pane.send`
// change something, so neither may use it, even against a one-pane
// server where the guess would have been unambiguous ---------------

/// `pane.close` with no target and no context, against a one-pane
/// server: before this round's fix, the worked-out default closed that
/// pane, naming nothing the caller typed. Refused now, with candidates,
/// and the pane is still there - proved by a second, explicit call,
/// not merely by the absence of an error from the first.
#[test]
fn pane_close_with_no_target_and_no_context_is_refused_and_the_pane_is_still_there() {
    let (mut tree, context, api) = tree_with_no_context();
    let session = tree.new_session(None).unwrap();
    let tab = tree.session(session).unwrap().tabs()[0].id();
    let pane = tree.session(session).unwrap().tabs()[0].panes()[0].id();
    let pane_name = tree.session(session).unwrap().tabs()[0].panes()[0]
        .name()
        .to_string();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.close", vec![]),
        moment(0),
    ));
    assert_eq!(error.code, ErrorCode::BadRequest);
    // `writes-need-a-real-target.R1`: `pane.close` changes something, so
    // the message says why in plain words, not only "no context to fall
    // back on" - and still ends in a real, typeable example (task 12,
    // item 1 of R9).
    assert_eq!(
        error.message,
        format!(
            "no target given, and `pane.close` changes something: give a target, such as \
             `1:1.{pane_name}`, or run this from inside a pane"
        )
    );
    assert!(!error.candidates.is_empty());

    // Fully scoped (`session:tab.pane`), not the bare id: with no
    // context at all, an unmarked, identifier-shaped part still needs
    // a tab in scope (R2/R3) - this verification call is about whether
    // the pane still exists, not about the grammar's own scoping rules.
    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.show",
            vec![("target", json!(format!("{session}:{tab}.{pane}")))],
        ),
        moment(0),
    ));
    assert_eq!(
        value["id"],
        json!(pane.to_string()),
        "the pane must still exist"
    );
}

/// `pane.send` with no target and no context, against a one-pane
/// server running a real program: refused before anything it carries
/// (`text`) could ever be queued - `target_pane` is the first thing
/// `dispatch::pane::send` does, so a refusal there means the program
/// has received nothing, by construction, not merely by observation
/// after the fact.
#[test]
fn pane_send_with_no_target_and_no_context_is_refused_and_the_pane_has_received_nothing() {
    let (mut tree, context, api) = tree_with_no_context();
    let session = tree.new_session(None).unwrap();
    let tab = tree.session(session).unwrap().tabs()[0].id();
    let pane = tree.session(session).unwrap().tabs()[0].panes()[0].id();
    tree.start_program(
        pane,
        steg_sdk::Program::Command {
            argv: vec!["cat".to_string()],
            cwd: "/tmp".to_string(),
        },
    )
    .unwrap();
    let pane_name = tree.session(session).unwrap().tabs()[0].panes()[0]
        .name()
        .to_string();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.send", vec![("text", json!("hello"))]),
        moment(0),
    ));
    assert_eq!(error.code, ErrorCode::BadRequest);
    // `writes-need-a-real-target.R1`: `pane.send` sends input, so the
    // message says why in plain words, as `pane.close`'s own test above
    // does, and ends in a real, typeable example.
    assert_eq!(
        error.message,
        format!(
            "no target given, and `pane.send` changes something: give a target, such as \
             `1:1.{pane_name}`, or run this from inside a pane"
        )
    );
    assert!(!error.candidates.is_empty());

    // The explicit-target form of the exact same call still reaches the
    // (unrelated) `ProgramRunning`/`ProgramNotRunning` logic unaffected -
    // confirming the refusal above came from target resolution alone,
    // not from some other change to `send`'s own behaviour.
    let value = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.send",
            vec![
                ("target", json!(format!("{session}:{tab}.{pane}"))),
                ("text", json!("hello")),
            ],
        ),
        moment(0),
    ));
    assert_eq!(value, Value::Null);
}

/// The command line reads standard input into `text`; over the API a send
/// with nothing in it is a mistake, not a success.
#[test]
fn pane_send_with_neither_text_nor_a_key_is_a_bad_request() {
    let (mut tree, context, api) = fresh();

    let error = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.send", vec![]),
        moment(0),
    ));

    assert_eq!(error.code, ErrorCode::BadRequest);
}

/// `restore-layout-after-restart` R13: only a restored pane needs `--force`; an idle shell takes
/// `pane.send` as before.
#[test]
fn pane_send_is_refused_by_a_restored_shell_and_taken_by_an_idle_one() {
    let (mut tree, context, api) = fresh();
    let pane = context.default_pane.unwrap();
    tree.start_program(
        pane,
        steg_sdk::Program::Shell {
            cwd: "/tmp".to_string(),
        },
    )
    .unwrap();
    let send = |tree: &mut Tree, method: &str, pairs| {
        dispatch(
            tree,
            &mut Settings::new(),
            &api,
            &context,
            &request(method, pairs),
            moment(0),
        )
    };

    ok(send(&mut tree, "pane.send", vec![("text", json!("ls"))]));
    tree.mark_pane_restored(pane).unwrap();
    assert_eq!(
        ok(send(&mut tree, "pane.show", vec![]))["restored"],
        json!(true)
    );

    let target = json!(pane.to_string());
    for (method, pairs) in [
        ("pane.send", vec![("text", json!("ls"))]),
        (
            "api.call",
            vec![
                ("method", json!("pane.send")),
                ("target", target),
                ("key", json!("enter")),
            ],
        ),
    ] {
        let error = err(send(&mut tree, method, pairs));
        assert_eq!(error.code, ErrorCode::PaneRestored);
        assert!(error.message.contains("--force"), "{}", error.message);
    }
    ok(send(
        &mut tree,
        "pane.send",
        vec![("text", json!("ls")), ("force", json!(true))],
    ));
}
