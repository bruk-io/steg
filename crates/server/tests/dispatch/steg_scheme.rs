//! Reproduces the defect the orchestrator found reviewing task
//! `names-for-panes-nobody-named/10-steg-local-scheme`'s own pull
//! request: `crates/server/src/dispatch/lookup.rs`'s `resolve_tab_str`
//! and `resolve_pane_str` decide a target's grammar by looking for `/`
//! in the *raw*, unstripped string - so a `steg://local/`-wrapped target
//! (three literal `/` characters, the scheme itself) always takes their
//! old-grammar arm, which synthesises a default session/tab from
//! `.unwrap_or(SessionId::from_raw(0))`/`.unwrap_or(TabId::from_raw(0))`
//! instead of passing the connection's real, possibly-`None` context
//! through to the kernel. R8's own words ("accepted ... wherever a
//! target is") mean a wrapped target must behave exactly as its bare
//! equivalent does - this file proves it does not, for a connection
//! with no session/tab context at all, where the divergence is
//! reachable (every *scoped* or *sigil-marked* form is unaffected: an
//! explicit part, or a scope-free sigil, never consults the default at
//! all, so the bug never has anything to bite).
//!
//! `connection.rs::parse_target_pane_id`'s own fifth entry point (the
//! `pane.detach` cleanup fallback) has the same root cause but needs a
//! real connection's own `pane_streams`, which this binary's lightweight
//! `dispatch()` harness does not model - that one is
//! `pane_detach_steg_scheme_target.rs`, a real-socket test beside
//! `pane_detach_new_grammar_target.rs`.

use serde_json::json;
use steg_kernel::{Settings, Tree};
use steg_sdk::{Description, ErrorCode};
use steg_server::{Context, dispatch};

use crate::fixtures::{err, moment, ok, request};

/// A tree with a decoy session consuming raw ids `0` through `2`
/// (`Tree::new`'s own deterministic, zero-based counter: a session's
/// `new_session` call mints its own id, its first tab's, and that tab's
/// first pane's, in one call), so the *real* session and tab under test
/// below are never `SessionId::from_raw(0)` or `TabId::from_raw(0)` -
/// the exact ids `resolve_tab_str`/`resolve_pane_str`'s own buggy
/// default synthesises. Without the decoy, the real session here would
/// itself mint as id `0` (`Tree::new`'s first call ever), which would
/// make the bug's wrong synthesised default *accidentally* resolve to
/// the right session and mask this file's own divergence.
fn tree_with_no_context_and_a_non_zero_session_and_tab() -> (
    Tree,
    Context,
    Description,
    steg_sdk::SessionId,
    steg_sdk::TabId,
    steg_sdk::PaneId,
) {
    let mut tree = Tree::new();
    let _decoy = tree.new_session(None).unwrap();
    let session = tree.new_session(None).unwrap();
    let tab = tree.session(session).unwrap().tabs()[0].id();
    let pane = tree.session(session).unwrap().tab(tab).unwrap().panes()[0].id();
    (
        tree,
        Context::none(),
        steg_sdk::description(),
        session,
        tab,
        pane,
    )
}

/// A bare pane name, with no context at all, resolves through R6's
/// whole-server fallback (`crates/server/tests/dispatch/pane.rs`'s own
/// `pane_show_resolves_a_bare_name_with_no_context_at_all` already
/// proves the unwrapped form) - a `steg://local/`-wrapped one must
/// resolve to the exact same pane, not fail at the connection's own
/// grammar-detection layer before the kernel is even asked.
#[test]
fn pane_show_resolves_a_wrapped_bare_name_with_no_context_the_same_as_unwrapped() {
    let (mut tree, context, api, _session, _tab, pane) =
        tree_with_no_context_and_a_non_zero_session_and_tab();
    tree.set_pane_label(pane, Some("quirky-hopper".to_string()))
        .unwrap();

    let bare = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!("quirky-hopper"))]),
        moment(0),
    ));
    let wrapped = ok(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.show",
            vec![("target", json!("steg://local/quirky-hopper"))],
        ),
        moment(0),
    ));

    assert_eq!(bare["id"], json!(pane.to_string()));
    assert_eq!(
        wrapped, bare,
        "a steg://local/ target must resolve exactly as its bare equivalent does"
    );
}

/// A bare position has no whole-server fallback at all
/// (`crates/server/tests/dispatch/pane.rs`'s own
/// `pane_show_with_a_bare_position_and_no_context_at_all_names_the_missing_tab`
/// already proves the unwrapped form fails, naming `"tab"`) - the
/// wrapped form must fail exactly the same way, not succeed against a
/// synthesised session it was never asked for.
#[test]
fn pane_show_refuses_a_wrapped_bare_position_with_no_context_the_same_as_unwrapped() {
    let (mut tree, context, api, ..) = tree_with_no_context_and_a_non_zero_session_and_tab();

    let bare = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!("2"))]),
        moment(0),
    ));
    let wrapped = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!("steg://local/2"))]),
        moment(0),
    ));

    assert_eq!(bare.code, ErrorCode::BadRequest);
    // The decoy session is the tree's own first (position `1`), so
    // `incomplete_target`'s own live-tree suggestion (task 12, items 1
    // and 5 of R9) is built from it.
    assert_eq!(
        bare.message,
        "target `2` has no tab, and this connection has no tab context to fall back on: give \
         an explicit session:tab prefix, such as `1:1.2`"
    );
    assert_eq!(
        wrapped.code, bare.code,
        "a steg://local/ target must be refused exactly as its bare equivalent is"
    );
    assert_eq!(wrapped.message, bare.message);
}

/// A tab target has no whole-server fallback of any kind (R6 is a pane-
/// only mechanism) - a bare tab name with no session in context is
/// refused needing `"session"` either way, bare or wrapped. "Resolves
/// as the unwrapped form does" for a tab target means refused the same
/// way, since that is the only correct behaviour unwrapped already has.
#[test]
fn tab_show_refuses_a_wrapped_bare_name_with_no_context_the_same_as_unwrapped() {
    let (mut tree, context, api, session, tab, _pane) =
        tree_with_no_context_and_a_non_zero_session_and_tab();
    tree.session_mut(session)
        .unwrap()
        .tab_mut(tab)
        .unwrap()
        .set_label(Some("logs".to_string()))
        .unwrap();

    let bare = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("tab.show", vec![("target", json!("logs"))]),
        moment(0),
    ));
    let wrapped = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("tab.show", vec![("target", json!("steg://local/logs"))]),
        moment(0),
    ));

    assert_eq!(bare.code, ErrorCode::BadRequest);
    // No specific example: `logs` is a name, and the tree's own first
    // session (the decoy, position `1`) is not the one it actually
    // lives in - completing it onto that prefix would name something
    // that does not exist, so the message stays generic (checked
    // directly against this exact fixture, not assumed).
    assert_eq!(
        bare.message,
        "target `logs` has no session, and this connection has no session context to fall \
         back on: give an explicit session:tab prefix, or run this from a connection that \
         already has one"
    );
    assert_eq!(
        wrapped.code, bare.code,
        "a steg://local/ target must be refused exactly as its bare equivalent is"
    );
    assert_eq!(wrapped.message, bare.message);
}

/// The same pair, for a tab target's own bare position.
#[test]
fn tab_show_refuses_a_wrapped_bare_position_with_no_context_the_same_as_unwrapped() {
    let (mut tree, context, api, ..) = tree_with_no_context_and_a_non_zero_session_and_tab();

    let bare = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("tab.show", vec![("target", json!("1"))]),
        moment(0),
    ));
    let wrapped = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("tab.show", vec![("target", json!("steg://local/1"))]),
        moment(0),
    ));

    assert_eq!(bare.code, ErrorCode::BadRequest);
    // The decoy session is the tree's own first (position `1`).
    assert_eq!(
        bare.message,
        "target `1` has no session, and this connection has no session context to fall back \
         on: give an explicit session:tab prefix, such as `1:1`"
    );
    assert_eq!(
        wrapped.code, bare.code,
        "a steg://local/ target must be refused exactly as its bare equivalent is"
    );
    assert_eq!(wrapped.message, bare.message);
}

// --- a wrapped *old-grammar* target (second round of review on this
// same task's pull request: the old, `/`-joined grammar is still live -
// doc-2 section 4's form has no retirement date yet - so a caller can
// still wrap one in `steg://local/`, and it must behave exactly as its
// bare equivalent does, the same guarantee the tests above already
// prove for a wrapped *new*-grammar target) -----------------------

/// `resolve_pane_str`'s own `segments_exactly` (now `steg_kernel::
/// old_grammar_has_exactly`) used to count a wrapped target's three
/// literal `/` characters along with its own payload's: `steg://
/// local/logs/quirky-hopper` (tab `logs`, pane `quirky-hopper`, old
/// grammar, session omitted - exactly two segments) was misread as
/// having far more than two, so the "is a default needed" check came
/// back false and a synthesised session (`SessionId::from_raw(0)`) was
/// used instead of correctly refusing - exactly the shape of defect
/// `is_old_grammar` already fixed for the branch choice itself, one
/// level deeper, inside the branch it chooses.
#[test]
fn pane_show_refuses_a_wrapped_old_grammar_target_with_no_context_the_same_as_unwrapped() {
    let (mut tree, context, api, session, tab, pane) =
        tree_with_no_context_and_a_non_zero_session_and_tab();
    tree.session_mut(session)
        .unwrap()
        .tab_mut(tab)
        .unwrap()
        .set_label(Some("logs".to_string()))
        .unwrap();
    tree.set_pane_label(pane, Some("quirky-hopper".to_string()))
        .unwrap();

    let bare = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request("pane.show", vec![("target", json!("logs/quirky-hopper"))]),
        moment(0),
    ));
    let wrapped = err(dispatch(
        &mut tree,
        &mut Settings::new(),
        &api,
        &context,
        &request(
            "pane.show",
            vec![("target", json!("steg://local/logs/quirky-hopper"))],
        ),
        moment(0),
    ));

    assert_eq!(bare.code, ErrorCode::BadRequest);
    // No specific example: an old-grammar part (`contains('/')`) never
    // gets a new-grammar-prefixed completion - the two grammars would
    // mix into a string neither parses correctly - so the message stays
    // generic.
    assert_eq!(
        bare.message,
        "target `logs/quirky-hopper` has no session, and this connection has no session \
         context to fall back on: give an explicit session:tab prefix, or run this from a \
         connection that already has one"
    );
    assert_eq!(
        wrapped.code, bare.code,
        "a steg://local/-wrapped *old-grammar* target must be refused exactly as its bare \
         equivalent is"
    );
    assert_eq!(wrapped.message, bare.message);
}
