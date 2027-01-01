//! Dispatching a request to the kernel, over the API's description
//! (TASK-1.75; doc-8 R36, R37; doc-16 R98, R101; decision-1).
//!
//! [`dispatch`] is a plain function from a [`steg_sdk::Request`] and a
//! [`Context`] to a [`steg_sdk::Response`], over a [`steg_kernel::Tree`]
//! and the server's remembered [`steg_kernel::Settings`] (R80, decision-9;
//! TASK-1.48) — no socket, no I/O, in its signature: both are already in
//! memory, and the request is already parsed. `crate::connection::handle`
//! builds a `Context` from a connection's own hello (TASK-1.51's
//! [`Context::from_hello`]) and calls this function unchanged.

mod api;
mod client;
mod event;
mod kernel_error;
mod lookup;
pub(crate) mod outcome;
mod pane;
mod server;
mod session;
mod setting;
mod tab;
mod theme;

pub(crate) use api::resolve as resolve_api_call;
pub(crate) use event::{Filter, resolve_filter, tree_snapshot};
pub(crate) use kernel_error::{map_kernel_error, not_attached};
pub(crate) use lookup::{
    any_pane_running, find_tab, panes_in_close_scope, param_bool, param_i64, param_present,
    param_str, param_u64, resolve_pane_str, resolve_tab_str, tab_mut, tab_position, target_pane,
    target_session, target_tab, wire_position_to_index,
};
pub use outcome::Outcome;
pub(crate) use pane::{find_request, start_request, title_of};
pub(crate) use server::SERVER_VERSION;
pub(crate) use theme::{answer as answer_theme, chosen as chosen_theme};

use steg_kernel::{Settings, Tree};
use steg_sdk::{
    ApiError, Description, ErrorCode, PaneId, Request, Response, SessionId, TabId, validate,
};

/// The defaults a request's target falls back to when its own `target`
/// parameter is left out (doc-2 section 4's context fallback), passed in
/// explicitly rather than read off a connection. `None` means this
/// connection has no default of that kind at all (TASK-1.45 §1) - a
/// `Context` naming a real-looking id nobody gave would be a false
/// statement, so absence is represented, not filled with a placeholder id -
/// see [`Context::none`] and `dispatch/lookup.rs`'s `target_session`/
/// `target_tab`/`target_pane`, which refuse rather than guess when a
/// default is needed and missing.
///
/// Built from a connection's own hello by [`Context::from_hello`]
/// (TASK-1.51): a CLI run inside a pane carries its own `STEG_SESSION`/
/// `STEG_TAB`/`STEG_PANE` (doc-2 section 4) back to the server on the wire
/// (`steg_sdk::ClientHello`'s own `session`/`tab`/`pane` fields), so a
/// pane's own commands act on that pane by default (AC #1). Every other
/// client (the app, a CLI run outside any pane, a plugin) has none of
/// these, and gets [`Context::none`] exactly as before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context {
    /// The session a request with no session part of its target acts on,
    /// or `None` when this connection has no session context at all.
    pub default_session: Option<SessionId>,
    /// The tab a request with no tab part of its target acts on, or `None`.
    pub default_tab: Option<TabId>,
    /// The pane a request with no pane part of its target acts on, or `None`.
    pub default_pane: Option<PaneId>,
}

impl Context {
    /// A connection with nothing to fall back on at all (TASK-1.45 §1):
    /// every target-less request, and every partial target that would need
    /// a default this connection does not have, is refused with
    /// `ErrorCode::BadRequest` (doc-2 section 4/6's own "no context" case
    /// at the CLI, enforced here too) rather than resolved against an
    /// invented value.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            default_session: None,
            default_tab: None,
            default_pane: None,
        }
    }

    /// Builds a `Context` from a connection's own hello (TASK-1.51):
    /// `session`/`tab`/`pane` are `steg_sdk::ClientHello`'s own fields of
    /// the same name, as the connecting process gave them (raw
    /// identifiers, never labels - doc-2 §4's own rule for `STEG_SESSION`/
    /// `TAB`/`PANE`). Each is parsed independently with
    /// [`SessionId`]/[`TabId`]/[`PaneId`]'s own `FromStr`; absence or a
    /// value that fails to parse degrades that one field alone to `None`,
    /// never refuses the whole handshake over it - the same "absence is
    /// represented, not guessed" rule [`Context::none`] already states,
    /// extended to "an unreadable value is absence too, not a protocol
    /// error." A stale id (naming something that has since closed) is not
    /// this function's concern either: whichever of `target_session`/
    /// `target_tab`/`target_pane` (`dispatch/lookup.rs`) actually reads it
    /// resolves it against the live tree at the point a request needs it,
    /// and answers `NoSuchTarget` there if it no longer exists - the same
    /// place every other stale or wrong target is already caught.
    #[must_use]
    pub fn from_hello(session: Option<&str>, tab: Option<&str>, pane: Option<&str>) -> Self {
        Self {
            default_session: session.and_then(|value| value.parse().ok()),
            default_tab: tab.and_then(|value| value.parse().ok()),
            default_pane: pane.and_then(|value| value.parse().ok()),
        }
    }
}

/// Every `(noun, verb)` pair this task dispatches, built from every
/// per-noun `HANDLED` — the method set this task actually matches on,
/// checked against `description().methods` both ways by this module's own
/// tests (AC #2). Used only by that test: the match in [`dispatch`] below
/// handles `server`/`event`/`client` inline, so nothing in the production
/// path reads this list.
#[cfg(test)]
fn handled() -> Vec<(&'static str, &'static str)> {
    let mut all = Vec::new();
    all.extend(session::HANDLED.iter().copied());
    all.extend(tab::HANDLED.iter().copied());
    all.extend(pane::HANDLED.iter().copied());
    all.extend(api::HANDLED.iter().copied());
    all.extend(setting::HANDLED.iter().copied());
    all.extend(theme::HANDLED.iter().copied());
    all.extend(server::HANDLED.iter().copied());
    all.extend(client::HANDLED.iter().copied());
    all.extend(NOT_YET_NOUNS.iter().copied());
    all.extend(INTERCEPTED_BEFORE_DISPATCH.iter().copied());
    all
}

/// Described, fully built methods that never reach [`dispatch`] at all:
/// `connection.rs`'s own read loop intercepts them before falling through to
/// [`Runtime::handle`][crate::runtime::Runtime::handle], because answering
/// them needs something `dispatch`'s own signature has no way to carry.
/// `pane.attach`/`pane.detach` (TASK-1.47) need a connection's own
/// `Arc<Outbound>` and its own per-connection attachment bookkeeping, both
/// created only inside `connection.rs`, after the handshake. `tab.declare
/// -size` (TASK-1.114) needs only a `ClientId` - `Context` carries session/
/// tab/pane defaults and nothing else, so `Tree::declare_size`/`Tree::
/// note_input` are just as unreachable from here, one step further back.
/// `pane.declare-size` (`a-window-to-work-in` task 28) joins it for the
/// identical reason, one pane at a time. The same structural reason
/// `event.watch` is expected to leave [`NOT_YET_NOUNS`] for this list too,
/// once its own server-side task lands. `server.stop` (TASK-1.88) joins
/// this list for the identical reason: it needs the connection's own
/// `Arc<Outbound>` (to flush its reply before anything closes) and the
/// server's `Stopper` (to actually end the accept loop), neither reachable
/// from `dispatch`'s plain `(&mut Tree, ...)` signature. `pane.wait`
/// (TASK-1.140) joins it for the same reason, needing the connection's own
/// `Arc<Outbound>` and the server's pending-wait state instead. Test-only,
/// for the same reason as [`handled`].
#[cfg(test)]
const INTERCEPTED_BEFORE_DISPATCH: &[(&str, &str)] = &[
    ("pane", "attach"),
    ("pane", "detach"),
    // TASK-1.114: `Tree::declare_size` needs a `ClientId`, which `dispatch`'s
    // own signature has no way to carry at all (`Context` holds only
    // session/tab/pane defaults) - the same structural reason `pane.attach`/
    // `pane.detach` are on this list, one step further back (they also
    // needed a connection's own `Arc<Outbound>`; this needs neither, only
    // the `ClientId` itself).
    ("tab", "declare-size"),
    // The same reason: `Tree::declare_keyboard` needs a `ClientId`.
    ("session", "declare-keyboard"),
    ("session", "declare-theme-colours"),
    // `a-window-to-work-in` task 28: the exact same reason, one pane at a
    // time, via `Tree::declare_pane_size` instead.
    ("pane", "declare-size"),
    ("server", "stop"),
    // `pane.wait` (TASK-1.140) joins this list for the identical reason:
    // answering it needs a connection's own `Arc<Outbound>` and the
    // server's pending-wait state, neither reachable from `dispatch`'s
    // plain `(&mut Tree, ...)` signature.
    ("pane", "wait"),
];

/// The nouns/methods with no served arm at all (`event.watch`) - neither
/// `server.*` (TASK-1.88: `show`/`start` are plain `HANDLED` arms in
/// [`server`], `stop` is in [`INTERCEPTED_BEFORE_DISPATCH`] instead) nor
/// `client.*` (TASK-1.141: both plain `HANDLED` arms in [`client`]) is
/// here any more. Every pair here answers `ErrorCode::NotImplementedYet`,
/// naming what it waits on. Test-only, for the same reason as [`handled`].
#[cfg(test)]
const NOT_YET_NOUNS: &[(&str, &str)] = &[("event", "watch")];

/// Builds the `ApiError` a not-yet-built method or branch answers with
/// (AC #2's second half): a distinct code naming what it waits on, never
/// an invented value.
pub(crate) fn not_implemented_yet(waiting_on: &str) -> ApiError {
    ApiError::new(
        ErrorCode::NotImplementedYet,
        format!("not implemented yet: waiting on {waiting_on}"),
    )
}

/// A `BadRequest` naming `message` — for a malformed value `validate`
/// itself cannot catch (such as `api.call`'s own `method`, checked before
/// the generic validation step runs at all; see `api::call`).
pub(crate) fn bad_request(message: impl Into<String>) -> ApiError {
    ApiError::new(ErrorCode::BadRequest, message.into())
}

/// `ErrorCode::ProgramRunning`, with the message every `pane.close`/
/// `tab.close`/`session.close` refusal in this task uses (TASK-1.76 §5):
/// a program is still running somewhere in scope and `--force` was not
/// given, so nothing was touched. The code's own doc comment, verbatim:
/// "A program is still running and `--force` was not given."
pub(crate) fn program_running() -> ApiError {
    ApiError::new(
        ErrorCode::ProgramRunning,
        "a program is still running; use --force",
    )
}

/// `server.stop`'s own refusal: it asks about sessions, not programs (doc-2 section 9).
pub(crate) fn sessions_open(count: usize) -> ApiError {
    let open = if count == 1 {
        "1 session is open".to_owned()
    } else {
        format!("{count} sessions are open")
    };
    ApiError::new(
        ErrorCode::ProgramRunning,
        format!("{open}; use --force to stop anyway"),
    )
}

/// `ErrorCode::ProgramNotRunning` (TASK-1.90): the mirror of
/// [`program_running`], used by `pane.send`'s own refusal - nothing is
/// currently running in the target pane, so there is nothing to deliver
/// bytes to.
pub(crate) fn program_not_running() -> ApiError {
    ApiError::new(
        ErrorCode::ProgramNotRunning,
        "nothing is currently running in this pane",
    )
}

/// The core of [`dispatch`] (TASK-1.46): validates, then routes to the
/// matching noun's own arm, returning the *typed* [`Outcome`] rather than
/// the `Value` it becomes. `dispatch` itself is the one public entry point
/// every existing caller keeps using unchanged; this is `pub(crate)`
/// specifically so `Runtime::close_and_dispatch` can read a close's own
/// kernel-reported cascade (`Outcome::PaneClosed`/`TabClosed`) directly,
/// rather than re-deriving it with a second read of the tree after the
/// fact - the bug a review of this task found and this split fixes.
///
/// Never called with `request.method == "api.call"`: `api.call` recurses
/// into another method entirely and returns that inner call's own
/// `Response`, which has no single `Outcome` to give back - callers that
/// might still be holding an unresolved `api.call` request (the generic
/// path in `Runtime::handle`) go through [`dispatch`] instead, which
/// resolves it first. `close_and_dispatch` and `start_and_dispatch` never
/// have this problem: both are only ever reached with an already-resolved
/// method name (`Runtime::handle` resolves `api.call` once, up front,
/// before either match arm is chosen).
///
/// # Panics
///
/// Never in practice: splitting `request.method` on `.` always succeeds
/// once `validate` has already confirmed the method is in `description`
/// (every described method's name is `{noun}.{verb}`, R101), and every
/// described method is matched by one of the per-noun `HANDLED` lists, the
/// remaining not-yet nouns, or `pane.attach`/`pane.detach`/
/// `tab.declare-size`/`server.stop`/`pane.wait`'s own arms (TASK-1.47/
/// TASK-1.114/TASK-1.88/TASK-1.140, each built but never reached this way
/// in the real system), which `mod.rs`'s own completeness test checks
/// against `description()`
/// directly. Panics instead, rather than silently misrouting, if ever
/// called with `"api.call"` itself - the one case the doc above says
/// never to pass here.
pub(crate) fn dispatch_raw(
    tree: &mut Tree,
    settings: &mut Settings,
    description: &Description,
    context: &Context,
    request: &Request,
    now: steg_kernel::Moment,
) -> Result<Outcome, ApiError> {
    debug_assert_ne!(
        request.method, "api.call",
        "dispatch_raw is never called with an unresolved api.call - dispatch resolves it first"
    );

    validate(description, request)?;

    let noun_verb = request
        .method
        .split_once('.')
        .expect("validate already confirmed this method is in the description");

    match noun_verb {
        (noun, verb) if session::HANDLED.contains(&(noun, verb)) => {
            session::dispatch(tree, context, request, verb)
        }
        (noun, verb) if tab::HANDLED.contains(&(noun, verb)) => {
            tab::dispatch(tree, context, request, verb, now)
        }
        (noun, verb) if pane::HANDLED.contains(&(noun, verb)) => {
            pane::dispatch(tree, context, request, verb, now)
        }
        (noun, verb) if api::HANDLED.contains(&(noun, verb)) => {
            api::dispatch(description, request, verb)
        }
        (noun, verb) if setting::HANDLED.contains(&(noun, verb)) => {
            setting::dispatch(settings, request, verb)
        }
        (noun, verb) if theme::HANDLED.contains(&(noun, verb)) => {
            theme::dispatch(request, verb, None)
        }
        (noun, verb) if server::HANDLED.contains(&(noun, verb)) => {
            server::dispatch(tree, now, verb)
        }
        (noun, verb) if client::HANDLED.contains(&(noun, verb)) => {
            client::dispatch(tree, request, verb)
        }
        ("server", "stop") => Err(not_implemented_yet(
            "connection.rs's own interception (TASK-1.88) - a described method, fully built, \
             but never reached through dispatch in the real system: answering it needs the \
             connection's own Arc<Outbound> (to flush its reply) and the server's Stopper (to \
             actually stop), neither reachable from this function's signature",
        )),
        // `event.watch` (TASK-1.46) is never actually routed here in
        // production: it needs a connection's own registered subscriber
        // (its `Outbound`) to reply atomically with the filter it sets,
        // which this function has no access to (`dispatch` is a plain
        // function over `&mut Tree`, no socket in its signature) -
        // `Runtime::subscribe` answers it directly, before `dispatch`
        // would ever be called with it. This arm stays only so the
        // method is still "handled" by `mod.rs`'s own completeness test
        // and so a test that calls `dispatch` directly with it (bypassing
        // `Runtime`) gets a clear refusal rather than a panic.
        ("event", _) => Err(not_implemented_yet(
            "event.watch is answered by Runtime::subscribe, not dispatch::dispatch - this \
             path is unreachable through a real connection",
        )),
        ("pane", "attach" | "detach") => Err(not_implemented_yet(
            "connection.rs's own interception (TASK-1.47) - a described method, fully built, \
             but never reached through dispatch in the real system: answering it needs a \
             connection's own Arc<Outbound> and attachment bookkeeping, which only exist in \
             connection.rs, created after the handshake",
        )),
        ("session", "declare-theme-colours") => Err(not_implemented_yet(
            "connection.rs's own interception - a described method, fully built, but never \
             reached through dispatch in the real system: answering it needs a ClientId, which \
             this function's own signature has no way to carry at all",
        )),
        ("session", "declare-keyboard") => Err(not_implemented_yet(
            "connection.rs's own interception - a described method, fully built, but never \
             reached through dispatch in the real system: answering it needs a ClientId, which \
             this function's own signature has no way to carry at all",
        )),
        ("tab", "declare-size") => Err(not_implemented_yet(
            "connection.rs's own interception (TASK-1.114) - a described method, fully built, \
             but never reached through dispatch in the real system: answering it needs a \
             ClientId, which this function's own signature has no way to carry at all",
        )),
        ("pane", "declare-size") => Err(not_implemented_yet(
            "connection.rs's own interception (a-window-to-work-in task 28) - the exact same \
             reason tab.declare-size is on this list: answering it needs a ClientId, which \
             this function's own signature has no way to carry at all",
        )),
        ("pane", "wait") => Err(not_implemented_yet(
            "connection.rs's own interception (TASK-1.140) - a described method, fully built, \
             but never reached through dispatch in the real system: answering it needs the \
             connection's own Arc<Outbound> and the server's pending-wait state, neither \
             reachable from this function's signature",
        )),
        _ => unreachable!(
            "validate already refused any method not in the description, and every \
             described method is in one of the lists above"
        ),
    }
}

/// Dispatches one request against `description`, over `tree`, with
/// `context`'s defaults for any target part left out. `settings` is the
/// server's remembered overrides (R80, decision-9; TASK-1.48) — orthogonal
/// to `tree`: a setting's target is its own name, never a session/tab/pane
/// path, so it needs no `Context` either.
#[must_use]
pub fn dispatch(
    tree: &mut Tree,
    settings: &mut Settings,
    description: &Description,
    context: &Context,
    request: &Request,
    now: steg_kernel::Moment,
) -> Response {
    if request.method == "api.call" {
        return api::call(tree, settings, description, context, request, now);
    }

    match dispatch_raw(tree, settings, description, context, request, now) {
        Ok(outcome) => Response::Ok(outcome.into_value()),
        Err(error) => Response::Error(error),
    }
}

#[cfg(test)]
mod tests {
    use super::{handled, not_implemented_yet};
    use steg_sdk::{ErrorCode, description};

    #[test]
    fn every_described_method_has_exactly_one_handler() {
        let described: Vec<String> = description()
            .methods
            .iter()
            .map(|m| m.name.dotted())
            .collect();
        let handled: Vec<String> = handled()
            .iter()
            .map(|(noun, verb)| format!("{noun}.{verb}"))
            .collect();

        let mut described_sorted = described.clone();
        described_sorted.sort();
        let mut handled_sorted = handled.clone();
        handled_sorted.sort();

        assert_eq!(
            described_sorted, handled_sorted,
            "every described method must have exactly one handler, and every handler must \
             name a described method"
        );
    }

    #[test]
    fn not_implemented_yet_names_what_it_waits_on() {
        let error = not_implemented_yet("the terminal engine (TASK-1.40)");
        assert_eq!(error.code, ErrorCode::NotImplementedYet);
        assert!(error.message.contains("the terminal engine (TASK-1.40)"));
    }

    /// `Context::from_hello` (TASK-1.51, doc-2 §4): the one place a
    /// connection's own hello becomes the defaults `dispatch/lookup.rs`'s
    /// `target_session`/`target_tab`/`target_pane` read.
    mod from_hello {
        use super::super::Context;
        use steg_sdk::{PaneId, SessionId, TabId};

        #[test]
        fn all_three_present_and_well_formed_resolve_to_the_named_ids() {
            let context = Context::from_hello(Some("1"), Some("2"), Some("3"));
            assert_eq!(context.default_session, Some(SessionId::from_raw(1)));
            assert_eq!(context.default_tab, Some(TabId::from_raw(2)));
            assert_eq!(context.default_pane, Some(PaneId::from_raw(3)));
        }

        /// A hello with no context at all (every client but a CLI run
        /// inside a pane) builds exactly `Context::none()` - not merely an
        /// equal-looking value by chance, but the identical one, since this
        /// is the input a connection with no `STEG_*` env at all actually
        /// sends.
        #[test]
        fn all_three_absent_is_context_none() {
            assert_eq!(Context::from_hello(None, None, None), Context::none());
        }

        /// One malformed field never spoils the other two: parsing is
        /// independent per field, so a corrupted or hand-edited
        /// `STEG_TAB` (say) still leaves a real `STEG_SESSION`/`STEG_PANE`
        /// usable - this is this function's own negative control, read the
        /// other way: if parsing shared any state across the three
        /// fields, this assertion is what would catch it.
        #[test]
        fn one_malformed_field_degrades_to_none_alone_the_other_two_still_resolve() {
            let context = Context::from_hello(Some("1"), Some("not-a-number"), Some("3"));
            assert_eq!(context.default_session, Some(SessionId::from_raw(1)));
            assert_eq!(context.default_tab, None);
            assert_eq!(context.default_pane, Some(PaneId::from_raw(3)));
        }
    }
}
