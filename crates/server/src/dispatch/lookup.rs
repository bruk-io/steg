//! Reading a request's parameters, and resolving a target to a kernel id
//! (TASK-1.76 §7): moved out of `mod.rs`, which was starting to hold both
//! these shared, generic lookups and the routing `dispatch` function
//! itself, against `.claude/rules/rust.md`. Re-exported from `mod.rs` at
//! the same `pub(crate)` visibility, so every other module's own
//! `use super::{...}` import is unchanged.

use serde_json::Value;
use steg_kernel::{
    Pane, Session, Tab, Tree, is_old_grammar, looks_like_a_full_identifier, looks_like_a_position,
    old_grammar_has_exactly, strip_local_scheme,
};
use steg_sdk::{ApiError, PaneId, Request, SessionId, TabId};

use super::{Context, bad_request, map_kernel_error};

/// `request.params[name]` as a string, if present and a string.
pub(crate) fn param_str<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
    request.params.get(name).and_then(Value::as_str)
}

/// `request.params[name]` as a boolean, if present and a boolean.
pub(crate) fn param_bool(request: &Request, name: &str) -> Option<bool> {
    request.params.get(name).and_then(Value::as_bool)
}

/// `request.params[name]` as an integer, if present and an integer.
pub(crate) fn param_i64(request: &Request, name: &str) -> Option<i64> {
    request.params.get(name).and_then(Value::as_i64)
}

/// `request.params[name]` as a non-negative integer that fits a `u64`, if
/// present and such a value - `None` for a negative number, a float, or
/// one too large even for `u64` (TASK 04's own review finding).
///
/// Disclosed departure from the task's own wording ("an Integer-param
/// equivalent" beside `param_bool`): the brief that set this task called
/// these "the sdk's parameter readers", but they live here, in the
/// server's own `dispatch/lookup.rs`, beside `param_i64` - the sdk
/// exposes `Request`/`validate` and nothing that reads one of its
/// parameters out by name. [`param_i64`] exists for a field that is
/// itself signed; it cannot stand in for a `u64` field such as
/// [`steg_sdk::RowId`]'s `epoch`/`offset`, because `serde_json::Value::
/// as_i64` answers `None` for a JSON integer above `i64::MAX` even
/// though it is a perfectly valid `u64` - silently losing the top half
/// of that field's own range, rather than reading it. This reader is
/// `Value::as_u64` for exactly that reason: it answers `None` for a
/// negative number too, so a caller refusing `None` refuses a negative
/// value and an out-of-`u64`-range one alike, never clamping either to
/// `0`.
pub(crate) fn param_u64(request: &Request, name: &str) -> Option<u64> {
    request.params.get(name).and_then(Value::as_u64)
}

/// Whether `request.params[name]` is present at all (used for `program`,
/// an `Argv` array, and `cwd`, a `Path` string — this task only needs to
/// know whether either was given, not to read its value, since both
/// branches it guards refuse before touching the kernel).
pub(crate) fn param_present(request: &Request, name: &str) -> bool {
    request.params.contains_key(name)
}

/// `request.params["target"]`, as a string, if present — the method's one
/// positional (doc-2 section 2).
fn target_str(request: &Request) -> Option<&str> {
    param_str(request, "target")
}

/// The one session to act on when a request gives no target at all and
/// this connection's own context has none either
/// (`a-command-line-a-person-can-read` R8): (1) if the tree holds exactly
/// one session, that one; else (2) if exactly one connected client is
/// [`steg_sdk::ClientKind::App`] and that client's own [`Tree::
/// sessions_viewed`] answers exactly one session (sound in M1
/// specifically: doc-15 R87's own "the app views exactly the session each
/// window shows"), that session; else `None` - never a guess among two or
/// more candidates at either step (C1, C2).
///
/// `sessions_viewed`'s own `Result` is treated as `None` on `Err`
/// (`Error::ClientNotFound`): unreachable in practice, since `client` is
/// always an id this function just read out of `tree.clients()` itself,
/// but there is no case here worth a guess over - the conservative answer
/// ("no default") is always safe to fall back to.
fn default_session(tree: &Tree) -> Option<SessionId> {
    if let [only] = tree.sessions() {
        return Some(only.id());
    }

    let mut app_clients = tree
        .clients()
        .iter()
        .filter(|client| client.kind() == steg_sdk::ClientKind::App);
    let client = app_clients.next()?;
    if app_clients.next().is_some() {
        return None;
    }

    match tree.sessions_viewed(client.id()) {
        Ok(sessions) if sessions.len() == 1 => Some(sessions[0]),
        _ => None,
    }
}

/// One candidate per session on the server, for a refusal that could not
/// work out a default (`a-command-line-a-person-can-read` R8/R9's own
/// item 3): its full identifier, and a typed form - its label if it has
/// one, its one-based position otherwise (doc-15 R10's own position
/// order, the same `tree.sessions()` order [`tab_position`] already reads
/// at the tab level). Built here, by hand, from [`Tree::sessions`]
/// directly: unlike [`steg_kernel::Candidate`], nothing was looked up in
/// the kernel to fail, so there is no kernel-side candidate list to carry
/// forward through [`map_kernel_error`].
fn session_candidates(tree: &Tree) -> Vec<String> {
    tree.sessions()
        .iter()
        .enumerate()
        .map(|(index, session)| {
            let typed = session
                .label()
                .map(str::to_string)
                .unwrap_or_else(|| (index + 1).to_string());
            format!("{} ({typed})", session.id())
        })
        .collect()
}

/// `thing`'s own typed form (`session_candidates`'s own shape, reused
/// here): its label if it has one, its one-based position among its
/// siblings otherwise. `index` is always `0` from [`live_example`]/
/// [`live_prefix`] below (each ever reads only the *first* of whatever
/// it picks from), so this always answers `"1"` for an unlabelled thing
/// in practice - true, not a placeholder: the one being named really is
/// first.
fn label_or_position(label: Option<&str>, index: usize) -> String {
    label
        .map(str::to_string)
        .unwrap_or_else(|| (index + 1).to_string())
}

/// One real, complete target - built from the live tree, in the
/// `session:tab.pane` grammar - that would actually resolve for `kind`
/// (`"session"`, `"tab"` or `"pane"`: how far down this goes),
/// `a-command-line-a-person-can-read.R9`'s own "ends in one concrete,
/// typeable next step." `None` when the tree holds nothing to build one
/// from at all (no session yet) - never a fabricated id. Used by
/// [`missing_context`], where nothing was typed to complete - a fresh
/// example is the only kind of "next step" that applies.
fn live_example(tree: &Tree, kind: &str) -> Option<String> {
    let session = tree.sessions().first()?;
    let session_typed = label_or_position(session.label(), 0);
    if kind == "session" {
        return Some(session_typed);
    }
    let tab = session.tabs().first()?;
    let tab_typed = label_or_position(tab.label(), 0);
    if kind == "tab" {
        return Some(format!("{session_typed}:{tab_typed}"));
    }
    debug_assert_eq!(
        kind, "pane",
        "target_* only ever names one of these three kinds"
    );
    let pane = tab.panes().first()?;
    Some(format!("{session_typed}:{tab_typed}.{}", pane.name()))
}

/// The real `session` or `session:tab` prefix - built from the live
/// tree - that would complete a target missing `kind` (`"session"` or
/// `"tab"`, [`steg_kernel::Error::IncompleteTarget`]'s own two values).
/// `None` when the tree holds nothing to build one from at all. Used by
/// [`incomplete_target`], where a part *was* typed: the suggestion is a
/// prefix for *that* part, not a fresh, unrelated example.
fn live_prefix(tree: &Tree, kind: &str) -> Option<String> {
    let session = tree.sessions().first()?;
    let session_typed = label_or_position(session.label(), 0);
    if kind == "session" {
        return Some(session_typed);
    }
    debug_assert_eq!(
        kind, "tab",
        "IncompleteTarget only ever names one of these two kinds"
    );
    let tab = session.tabs().first()?;
    let tab_typed = label_or_position(tab.label(), 0);
    Some(format!("{session_typed}:{tab_typed}"))
}

/// Refused when a request gives no `target` at all, or a partial one that
/// omits a part this connection has no default for (TASK-1.45 §1): bad
/// usage (doc-2 section 6's status 2), not "matched nothing" - nothing was
/// even looked up, since there was no id to look up with.
///
/// Carries [`session_candidates`] (`a-command-line-a-person-can-read`
/// R8/R9): every call site below reaches this only after [`default_session`]
/// has already been tried and failed, so the server's own sessions are
/// always the relevant thing to show, whichever of `"session"`/`"tab"`/
/// `"pane"` `kind` names.
///
/// Two additions, both ending in one concrete, typeable next step built
/// from the live tree (`a-command-line-a-person-can-read.R9`,
/// [`live_example`]):
///
/// - When `method` is not [`may_default_target`]'s own `true`
///   (`writes-need-a-real-target.R1`), the message says *why* in plain
///   words - it changes something, so a typed target or the connection's
///   own context is needed - rather than only "no context to fall back
///   on," which reads as though a default merely failed to resolve
///   rather than being refused outright. Decided by the orchestrator,
///   2026-12-21: this is a departure from this task's own written text
///   (which predates `writes-need-a-real-target`), recorded on the pull
///   request under its own heading, not silently added. Worded per the
///   review's own first nit, second round: one clause naming what was
///   wrong, one naming what to do - "give a target ... or run this from
///   inside a pane," not three facts run together.
/// - Either way, when the tree holds enough to build one, the message
///   ends with a real example ([`live_example`]) - a session alone, a
///   session and a tab, or all three, depending on `kind`.
fn missing_context(tree: &Tree, kind: &str, method: &str) -> ApiError {
    let example = live_example(tree, kind);
    let message = if may_default_target(method) {
        let mut message =
            format!("no target given, and this connection has no {kind} context to fall back on");
        if let Some(example) = &example {
            message.push_str(&format!(" - try `{example}`"));
        }
        message
    } else {
        match &example {
            Some(example) => format!(
                "no target given, and `{method}` changes something: give a target, such as \
                 `{example}`, or run this from inside a pane"
            ),
            None => format!(
                "no target given, and `{method}` changes something: give a target, or run this \
                 from inside a pane"
            ),
        }
    };
    let mut error = bad_request(message);
    error.candidates = session_candidates(tree);
    error
}

/// Refused when a request's `target` was given, but is too short for this
/// connection's context to complete it (`resolve_tab_str`'s and
/// `resolve_pane_str`'s own fallbacks, TASK 04 §R7): a target *was* given,
/// unlike [`missing_context`]'s own case, so the message names it and says
/// what part of it is missing, rather than saying none was given at all.
/// Deliberately does not spell out the `/` a full target would use between
/// its parts: doc-2 section 4's own separator is about to change under a
/// sibling intent (`names-for-panes-nobody-named`), and a message that
/// showed one today would read as instructions for a syntax this fix has
/// no stake in.
///
/// Ends in one concrete, typeable next step, each checked directly
/// against the kernel's own shape rules rather than assumed
/// (`a-command-line-a-person-can-read.R9`; the previous parser task's own
/// three review rounds, items 4 and 5):
///
/// - `part` shaped like a full identifier ([`looks_like_a_full_identifier`])
///   already has a scope-free form that needs no `{kind}` at all: the
///   same identifier, marked with `@`, resolves from anywhere (R3). The
///   message points at it directly, naming no live-tree example - typing
///   `@{part}` is strictly more useful than one, and does not depend on
///   what else happens to exist on the server.
/// - Otherwise `part` is shaped like a position (R2/C1: the only other
///   shape that ever reaches here - checked directly against every call
///   site in `target.rs`, not assumed), which has no scope-free form at
///   all: the message says so, and completes `part` itself into one real,
///   typeable target with [`live_prefix`] when the tree holds enough to
///   build one.
///
/// Neither branch states the position/identifier/name three-way split as
/// a rule of its own (item 3 of the same reviews: a message that tried
/// and got it wrong would be worse than one that says nothing about the
/// boundary) - each simply gives the one suggestion that already follows
/// from which shape `part` actually is.
fn incomplete_target(tree: &Tree, part: &str, kind: &str) -> ApiError {
    // Review of this task's own pull request, second nit: shorter, and
    // names where the caller would actually be running from (a tab's
    // own context comes from a pane inside it, same as a session's).
    const GENERIC_SUGGESTION: &str = "give an explicit session:tab prefix, or run this from \
                                       inside a tab";

    let suggestion = if looks_like_a_full_identifier(part) {
        format!("try `@{part}` instead, which resolves from anywhere with no {kind} needed")
    } else if looks_like_a_position(part) {
        // A position is the only other shape [`looks_like_a_full_
        // identifier`] excludes that still has no scope-free form at all
        // (item 5) - but it is also the *only* shape a fresh example can
        // safely complete: R10's own invariant guarantees every session
        // has at least one tab and every tab at least one pane, so a
        // position typed by the caller always exists under whatever
        // prefix `live_prefix` picks, regardless of which real session
        // or tab that happens to be. [`steg_kernel::looks_like_a_
        // position`] only ever answers `true` for a string of nothing
        // but ASCII digits, which can never contain `/` - an
        // old-grammar part never takes this branch, so there is no
        // separate check needed to keep the two grammars from mixing.
        match live_prefix(tree, kind) {
            Some(prefix) => {
                let full = match kind {
                    "session" => format!("{prefix}:{part}"),
                    _ => format!("{prefix}.{part}"),
                };
                format!("give an explicit session:tab prefix, such as `{full}`")
            }
            None => GENERIC_SUGGESTION.to_string(),
        }
    } else {
        // A name, or an old-grammar path (`contains('/')`): neither is
        // guaranteed to exist under a prefix built from some other part
        // of the tree - `live_prefix` only ever picks the *first*
        // session/tab, which need not be the one the caller's own typed
        // name or path actually lives in (checked directly: a fixture
        // with a decoy first session and the real target in a second
        // one makes this concrete, not hypothetical). A specific but
        // wrong example is worse than a generic instruction with none
        // (item 3's own reasoning, extended here).
        GENERIC_SUGGESTION.to_string()
    };
    bad_request(format!(
        "target `{part}` has no {kind}, and this connection has no {kind} context to fall \
         back on: {suggestion}"
    ))
}

/// Every described method [`may_default_target`] answers for, paired
/// with whether a server-worked-out default may stand in for a missing
/// session/tab/part at all (`writes-need-a-real-target.R1`, replacing
/// `a-command-line-a-person-can-read.R8`): `true` when the method's own
/// effect changes nothing but the calling client's own state (a plain
/// read, or `pane.attach`/`pane.detach`/`pane.wait`/`event.watch`,
/// which each change only this connection's own relationship to the
/// server, undone by the same action again); `false` when it changes
/// the tree, a program's input, a setting or another client. The one
/// place this classification is written down - checked for
/// completeness, not correctness, by [`tests::
/// every_defaultable_method_is_classified`] below, which fails loudly
/// the day a new target-taking method is described with no entry here,
/// rather than let [`may_default_target`]'s own conservative fallback
/// (`false`, for anything not in this list at all) hide it silently.
/// `pane.resize` and `session.focus` are classified `false` even though
/// neither is built yet (`NotImplementedYet` today): so the day either
/// is, the gate already has its own answer.
pub(crate) const DEFAULTABLE_METHODS: &[(&str, bool)] = &[
    ("session.show", true),
    ("session.close", false),
    ("session.move", false),
    ("session.set", false),
    ("session.unset", false),
    ("session.focus", false),
    ("tab.list", true),
    ("tab.show", true),
    ("tab.new", false),
    ("tab.close", false),
    ("tab.move", false),
    ("tab.set", false),
    ("tab.unset", false),
    ("tab.focus", false),
    ("tab.declare-size", false),
    ("pane.declare-size", false),
    ("pane.list", true),
    ("pane.show", true),
    ("pane.split", false),
    ("pane.close", false),
    ("pane.move", false),
    ("pane.set", false),
    ("pane.unset", false),
    ("pane.focus", false),
    ("pane.resize", false),
    ("pane.swap", false),
    ("pane.send", false),
    ("pane.capture", true),
    ("pane.page", true),
    ("event.watch", true),
    ("pane.wait", true),
    ("pane.attach", true),
    ("pane.detach", true),
];

/// Whether [`default_session`] may stand in for a missing part of
/// `method`'s own target at all (`writes-need-a-real-target.R1`).
/// Answers `false` - refuse the new attempt, the conservative direction
/// the requirement itself argues for - for a method not in
/// [`DEFAULTABLE_METHODS`] at all: no `unreachable!` and no panic ever
/// reaches a live connection over a missing classification
/// (`.claude/rules/rust.md`: a panic is for a bug, not for "someone
/// forgot to update a table") - [`tests::every_defaultable_method_is_classified`]
/// is what actually enforces that nothing described goes unclassified.
fn may_default_target(method: &str) -> bool {
    DEFAULTABLE_METHODS
        .iter()
        .find(|(name, _)| *name == method)
        .is_some_and(|(_, permitted)| *permitted)
}

/// Resolves `request`'s `target` as a session, falling back to
/// `context.default_session` when it is left out - and, when that is
/// also `None` and [`may_default_target`] permits `request.method`, to
/// [`default_session`] (`writes-need-a-real-target.R1`) before finally
/// refusing.
pub(crate) fn target_session(
    tree: &Tree,
    context: &Context,
    request: &Request,
) -> Result<SessionId, ApiError> {
    match target_str(request) {
        Some(part) => resolve_session_str(tree, part),
        None => context
            .default_session
            .or_else(|| {
                may_default_target(&request.method)
                    .then(|| default_session(tree))
                    .flatten()
            })
            .ok_or_else(|| missing_context(tree, "session", &request.method)),
    }
}

/// Resolves `request`'s `target` as a tab, falling back to
/// `context.default_tab` when it is left out - and, when that is also
/// `None` and [`may_default_target`] permits `request.method`, to
/// [`default_session`]'s own current tab (`writes-need-a-real-target.R1`:
/// once a session is found this way, its current tab is never ambiguous,
/// doc-15 R85, so there is no second "exactly one" attempt at this
/// level) before finally refusing.
pub(crate) fn target_tab(
    tree: &Tree,
    context: &Context,
    request: &Request,
) -> Result<TabId, ApiError> {
    match target_str(request) {
        Some(part) => resolve_tab_str(tree, context, part),
        None => match context.default_tab {
            Some(tab) => Ok(tab),
            None => {
                let worked_out = may_default_target(&request.method)
                    .then(|| default_session(tree))
                    .flatten();
                match worked_out {
                    Some(session_id) => {
                        let session = tree.session(session_id).expect(
                            "default_session only ever answers a session id that exists in \
                             this tree",
                        );
                        Ok(session.current_tab())
                    }
                    None => Err(missing_context(tree, "tab", &request.method)),
                }
            }
        },
    }
}

/// Resolves `request`'s `target` as a pane, falling back to
/// `context.default_pane` when it is left out - and, when that is also
/// `None` and [`may_default_target`] permits `request.method`, to
/// [`default_session`]'s own current tab's current pane (same reason as
/// [`target_tab`]: doc-15 R85 makes both infallible once a session is
/// found) before finally refusing.
pub(crate) fn target_pane(
    tree: &Tree,
    context: &Context,
    request: &Request,
) -> Result<PaneId, ApiError> {
    match target_str(request) {
        Some(part) => resolve_pane_str(tree, context, part),
        None => match context.default_pane {
            Some(pane) => Ok(pane),
            None => {
                let worked_out = may_default_target(&request.method)
                    .then(|| default_session(tree))
                    .flatten();
                match worked_out {
                    Some(session_id) => {
                        let session = tree.session(session_id).expect(
                            "default_session only ever answers a session id that exists in \
                             this tree",
                        );
                        let tab = session.tab(session.current_tab()).expect(
                            "doc-15 R85: a session's own current tab always exists within it",
                        );
                        Ok(tab.current())
                    }
                    None => Err(missing_context(tree, "pane", &request.method)),
                }
            }
        },
    }
}

/// Every pane `request`'s own target covers (TASK-1.78 §5): one pane for
/// `pane.close`, a tab's panes for `tab.close`, a session's tabs' panes
/// for `session.close` - the exact three lookups each of those methods'
/// own `any_running` refusal check already needed, pulled out once here
/// so `Runtime`'s force-close wrapper and those checks share one
/// implementation rather than three copies that could drift apart. Takes
/// only `request.method`, not a separate noun parameter, so a caller never
/// has to repeat which of the three it already knows it is calling.
///
/// # Errors
///
/// Returns whatever the target itself fails to resolve with
/// (`PaneNotFound`/`TabNotFound`/`SessionNotFound`, mapped) - the same
/// error any of the three methods' own dispatch arm would give for an
/// unresolvable target.
pub(crate) fn panes_in_close_scope(
    tree: &Tree,
    context: &Context,
    request: &Request,
) -> Result<Vec<PaneId>, ApiError> {
    // No `TreeDefault` parameter to pass: `target_pane`/`target_tab`/
    // `target_session` already read `request.method` themselves
    // (`writes-need-a-real-target.R1`), and all three close methods are
    // classified `false` in `DEFAULTABLE_METHODS` - a server-worked-out
    // guess never stands in for a missing part of a close's own target.
    match request.method.as_str() {
        "pane.close" => Ok(vec![target_pane(tree, context, request)?]),
        "tab.close" => {
            let tab = target_tab(tree, context, request)?;
            Ok(find_tab(tree, tab)
                .ok_or_else(|| map_kernel_error(steg_kernel::Error::TabNotFound(tab)))?
                .panes()
                .iter()
                .map(Pane::id)
                .collect())
        }
        "session.close" => {
            let session = target_session(tree, context, request)?;
            Ok(tree
                .session(session)
                .ok_or_else(|| map_kernel_error(steg_kernel::Error::SessionNotFound(session)))?
                .tabs()
                .iter()
                .flat_map(Tab::panes)
                .map(Pane::id)
                .collect())
        }
        other => unreachable!(
            "panes_in_close_scope is only ever called for the three close methods, not {other}"
        ),
    }
}

/// Whether any of `panes` has a program running right now - the one check
/// `pane.close`/`tab.close`/`session.close`'s own refusal (without
/// `--force`) needs, over whatever [`panes_in_close_scope`] found. A pane
/// id that cannot be looked up (never expected - these are only ever ids
/// `panes_in_close_scope` itself just read straight out of the same
/// `tree`) counts as not running, not an error: this function only ever
/// answers "is there something to refuse for", and a pane that has
/// vanished has nothing to refuse.
pub(crate) fn any_pane_running(tree: &Tree, panes: &[PaneId]) -> bool {
    panes.iter().any(|&pane| {
        tree.tab_of_pane(pane)
            .and_then(|tab_id| find_tab(tree, tab_id))
            .and_then(|tab| tab.pane(pane))
            .is_some_and(|pane| {
                matches!(
                    pane.program_status(),
                    Some(steg_sdk::ProgramStatus::Running)
                )
            })
    })
}

/// Resolves a session from a target path given as a bare string. Only
/// `target_session` (below) calls this today - no method's own flag is a
/// session target, unlike `resolve_tab_str`/`resolve_pane_str`, which
/// `tab.move`'s `to` and `pane.swap`'s `with` both reach through
/// `super::resolve_tab_str`/`super::resolve_pane_str` from other modules.
fn resolve_session_str(tree: &Tree, part: &str) -> Result<SessionId, ApiError> {
    tree.resolve_session(part).map_err(map_kernel_error)
}

/// Maps the one new-grammar-specific kernel error
/// (`Error::IncompleteTarget`) to this file's own, already-established
/// "no target given" wording (`incomplete_target`, same text the old
/// grammar's own pre-check already produces) - everything else goes
/// through [`map_kernel_error`] unchanged. Review of this task's own
/// pull request: a connection with no context at all must still resolve
/// a scope-free sigil or R6's whole-server name fallback, neither of
/// which needs a session or a tab from context - deciding whether a
/// default is actually needed can no longer be done *before* calling the
/// kernel (the new grammar's own structural shape does not say, by
/// itself, whether a later scope-free attempt will succeed), so the
/// kernel is always called, with whatever context the connection
/// actually has (`None` for a part it lacks), and decides for itself,
/// after every alternative has already failed.
///
/// Takes the error's own `part` field, not a `part: &str` of its own
/// caller's (review of task 10's own pull request: this function used
/// to take the caller's raw, unstripped target text and build the
/// message from *that*, discarding the kernel's own `part` - correctly
/// stripped of a `steg://local/` wrapper, R8 - with `..`; the message
/// named the target the caller typed, scheme and all, rather than what
/// the kernel actually could not complete).
fn map_new_grammar_error(tree: &Tree, error: steg_kernel::Error) -> ApiError {
    // `if let`, not `match` - a `match` here would need a wildcard arm
    // over `steg_kernel::Error` (`wildcard_enum_match_arm`, denied:
    // rust.md's own "match your own enums without a `_` arm" extends to
    // matching another crate's enum from outside it too), and this is
    // the one variant this file ever treats differently from
    // [`map_kernel_error`]'s own, already-exhaustive match.
    if let steg_kernel::Error::IncompleteTarget { part, needs } = error {
        incomplete_target(tree, &part, needs)
    } else {
        map_kernel_error(error)
    }
}

/// Resolves a tab from a target path given as a bare string: the old
/// `/`-path grammar's own shape for a target [`is_old_grammar`] says is
/// one ([`old_grammar_has_exactly`]), or the new grammar's own
/// otherwise - [`Tree::resolve_tab_path_new`] is given the connection's
/// own `default_session` exactly as it is (`None` when the connection
/// has none), and decides for itself whether it is needed.
///
/// `is_old_grammar`/`old_grammar_has_exactly`, never this function's own
/// `contains('/')` or a segment count of its own on `part` (review of
/// task 10's own pull request, both rounds): the kernel strips a
/// `steg://local/` wrapper (R8) before deciding either question, so a
/// wrapped target - three literal `/` characters, the scheme itself -
/// is correctly read as whichever grammar its own, unwrapped payload
/// actually is, and counted by that same payload's own segments, not
/// the wrapper's. The old grammar is still live (doc-2 section 4's form
/// has no retirement date yet), so a wrapped old-grammar target is a
/// real case, not a hypothetical one. `incomplete_target` is given the
/// stripped text too (`strip_local_scheme`), so its own message reads
/// identically whether the connection sent the bare form or the wrapped
/// one.
pub(crate) fn resolve_tab_str(
    tree: &Tree,
    context: &Context,
    part: &str,
) -> Result<TabId, ApiError> {
    if is_old_grammar(part) {
        let default_session = if old_grammar_has_exactly(part, 1) {
            context
                .default_session
                .ok_or_else(|| incomplete_target(tree, strip_local_scheme(part), "session"))?
        } else {
            context.default_session.unwrap_or(SessionId::from_raw(0))
        };
        tree.resolve_tab_path(part, default_session)
            .map_err(map_kernel_error)
    } else {
        tree.resolve_tab_path_new(part, context.default_session)
            .map_err(|error| map_new_grammar_error(tree, error))
    }
}

/// Resolves a pane from a target path given as a bare string - the pane
/// equivalent of [`resolve_tab_str`], same reasons for
/// [`is_old_grammar`], [`old_grammar_has_exactly`] and
/// `incomplete_target`'s own stripped text.
pub(crate) fn resolve_pane_str(
    tree: &Tree,
    context: &Context,
    part: &str,
) -> Result<PaneId, ApiError> {
    if is_old_grammar(part) {
        let default_session =
            if old_grammar_has_exactly(part, 1) || old_grammar_has_exactly(part, 2) {
                context
                    .default_session
                    .ok_or_else(|| incomplete_target(tree, strip_local_scheme(part), "session"))?
            } else {
                context.default_session.unwrap_or(SessionId::from_raw(0))
            };
        let default_tab = if old_grammar_has_exactly(part, 1) {
            context
                .default_tab
                .ok_or_else(|| incomplete_target(tree, strip_local_scheme(part), "tab"))?
        } else {
            context.default_tab.unwrap_or(TabId::from_raw(0))
        };
        tree.resolve_pane_path(part, default_session, default_tab)
            .map_err(map_kernel_error)
    } else {
        tree.resolve_pane_path_new(part, context.default_session, context.default_tab)
            .map_err(|error| map_new_grammar_error(tree, error))
    }
}

/// The session that holds this tab, found by searching every session's
/// own tabs (`Session::tabs`/`Tab::id`, both already public) — the same
/// read-only-lookup-across-sessions shape as `Tree::tab_of_pane`, for the
/// one direction it does not cover: a tab's label can only be changed
/// through its owning `Session`, and `Tree` exposes no public way to find
/// which session that is from a bare `TabId`. Only `tab_mut` (below)
/// calls this today.
fn session_owning_tab(tree: &Tree, tab: TabId) -> Option<SessionId> {
    tree.sessions()
        .iter()
        .find(|session| session.tab(tab).is_some())
        .map(Session::id)
}

/// A read-only reference to the tab with this id, wherever it is.
pub(crate) fn find_tab(tree: &Tree, tab: TabId) -> Option<&Tab> {
    tree.sessions().iter().find_map(|session| session.tab(tab))
}

/// `tab`'s one-based position among its own session's tabs (doc-15 R10;
/// `TabRecord.position`, TASK-1.89) - found the same way
/// [`session_owning_tab`] already does for [`tab_mut`], then the index of
/// `tab` within that session's own `tabs()` order.
pub(crate) fn tab_position(tree: &Tree, tab: TabId) -> Result<usize, ApiError> {
    let session_id = session_owning_tab(tree, tab)
        .ok_or_else(|| map_kernel_error(steg_kernel::Error::TabNotFound(tab)))?;
    let session = tree
        .session(session_id)
        .expect("session_owning_tab just found this tab in this session");
    let index = session
        .tabs()
        .iter()
        .position(|t| t.id() == tab)
        .expect("session_owning_tab just confirmed this session holds this tab");
    Ok(index + 1)
}

/// A mutable reference to the tab with this id, by way of its owning
/// session.
pub(crate) fn tab_mut(tree: &mut Tree, tab: TabId) -> Result<&mut Tab, ApiError> {
    let session_id = session_owning_tab(tree, tab)
        .ok_or_else(|| map_kernel_error(steg_kernel::Error::TabNotFound(tab)))?;
    let session = tree
        .session_mut(session_id)
        .expect("session_owning_tab just found this tab in this session");
    session
        .tab_mut(tab)
        .ok_or_else(|| map_kernel_error(steg_kernel::Error::TabNotFound(tab)))
}

/// Converts doc-15 R10/R112's 1-based wire position to `Tree::move_session`/
/// `move_tab`'s 0-based index. `0` or negative is a `BadRequest`, not a
/// kernel call: the boundary this task's own plan flags as a one-line bug
/// risk, so it gets its own named function and its own tests rather than
/// being folded inline into each caller.
pub(crate) fn wire_position_to_index(position: i64) -> Result<usize, ApiError> {
    if position < 1 {
        return Err(bad_request("position must be 1 or greater"));
    }
    #[expect(
        clippy::cast_sign_loss,
        reason = "position is checked >= 1 immediately above"
    )]
    Ok((position - 1) as usize)
}

#[cfg(test)]
mod tests {
    use super::{DEFAULTABLE_METHODS, any_pane_running, param_u64, wire_position_to_index};
    use steg_sdk::{ErrorCode, PaneId, ValueKind};

    // --- `DEFAULTABLE_METHODS`'s own drift test (`writes-need-a-real-
    // target.R1`, Design: "Kept from drifting") ---------------------------

    /// Every described method whose own `target()` is a `ValueKind::Target`
    /// param that is not `required` - the same property that decides which
    /// methods ever reach `may_default_target` at all (Design, "Which
    /// methods this requirement can even reach") - must have an entry in
    /// [`DEFAULTABLE_METHODS`]. A method added with no entry fails this
    /// assertion, not a live connection: `may_default_target`'s own
    /// fallback is a silent `false`, so this is what actually keeps the
    /// table from drifting out of date with the description.
    #[test]
    fn every_defaultable_method_is_classified() {
        for method in steg_sdk::description().methods {
            let reaches_the_gate = method
                .target()
                .is_some_and(|param| param.value == ValueKind::Target && !param.required);
            if !reaches_the_gate {
                continue;
            }
            let name = method.name.dotted();
            assert!(
                DEFAULTABLE_METHODS
                    .iter()
                    .any(|(classified, _)| *classified == name),
                "{name} takes an optional ValueKind::Target param, so it reaches \
                 may_default_target, but has no entry in DEFAULTABLE_METHODS"
            );
        }
    }

    #[test]
    fn wire_position_converts_one_based_to_zero_based() {
        assert_eq!(wire_position_to_index(1), Ok(0));
        assert_eq!(wire_position_to_index(2), Ok(1));
    }

    #[test]
    fn wire_position_rejects_zero_and_negative_without_a_kernel_call() {
        assert_eq!(
            wire_position_to_index(0).unwrap_err().code,
            ErrorCode::BadRequest
        );
        assert_eq!(
            wire_position_to_index(-1).unwrap_err().code,
            ErrorCode::BadRequest
        );
    }

    /// `any_pane_running`'s own documented edge case (TASK-1.78's review,
    /// one more nit): a pane id that cannot be looked up at all counts as
    /// not running, not an error - never expected in practice (every id
    /// it is ever given comes straight from `panes_in_close_scope` over
    /// the same `tree`), but exercised directly here rather than left
    /// untested, as the review asked.
    #[test]
    fn a_pane_id_that_cannot_be_found_counts_as_not_running() {
        let tree = steg_kernel::Tree::new();
        let nonexistent = PaneId::from_raw(999_999);

        assert!(!any_pane_running(&tree, &[nonexistent]));
    }

    // --- Context::none() and the missing-context refusal (TASK-1.45 §1) --

    use super::{
        default_session, missing_context, resolve_pane_str, resolve_tab_str, session_candidates,
        target_pane, target_session, target_tab,
    };
    use crate::dispatch::Context;
    use serde_json::{Map, json};
    use steg_kernel::Tree;
    use steg_sdk::{ClientKind, Request};

    /// A tree with one real session, tab and pane - `Tree::new`'s own
    /// deterministic ids - so a test can tell "the real one" apart from
    /// `Context::none()`'s own absence.
    fn tree_with_one_of_each() -> (Tree, super::SessionId, super::TabId, super::PaneId) {
        let mut tree = Tree::new();
        let session = tree.new_session(None).unwrap();
        let tab = tree.session(session).unwrap().tabs()[0].id();
        let pane = tree.session(session).unwrap().tabs()[0].panes()[0].id();
        (tree, session, tab, pane)
    }

    fn request_with_target(target: &str) -> Request {
        let mut params = Map::new();
        params.insert("target".to_string(), json!(target));
        Request {
            method: "irrelevant.for.this.test".to_string(),
            params,
        }
    }

    fn request_with_no_target() -> Request {
        Request {
            method: "irrelevant.for.this.test".to_string(),
            params: Map::new(),
        }
    }

    /// The same shape as [`request_with_no_target`], but naming a real,
    /// permitted method (`writes-need-a-real-target.R1`:
    /// `target_session`/`target_tab`/`target_pane` now gate the
    /// tree-wide-default attempt on `request.method` itself, and
    /// `request_with_no_target`'s own placeholder name is never in
    /// `DEFAULTABLE_METHODS`, so it would never reach that attempt at
    /// all). Used only by the tests below that mean to exercise the
    /// attempt itself, not the refusal.
    fn request_with_no_target_for(method: &str) -> Request {
        Request {
            method: method.to_string(),
            params: Map::new(),
        }
    }

    /// Two sessions, not [`tree_with_one_of_each`]'s own one -
    /// `a-command-line-a-person-can-read` R8 (`default_session`) now
    /// works out a default for a target-less, no-context request against
    /// a tree with exactly one session, so this test (about the refusal
    /// that still happens with *no* default at all, the case R8 does not
    /// change) needs a tree R8's own first rule does not already answer,
    /// to still prove what it names: two sessions and no connected app
    /// client is `default_session`'s own `None` case (C1, C2).
    #[test]
    fn a_target_less_request_from_context_none_is_bad_request_for_every_part() {
        let (mut tree, _session, _tab, _pane) = tree_with_one_of_each();
        let _second_session = tree.new_session(None).unwrap();
        let context = Context::none();
        let request = request_with_no_target();

        assert_eq!(
            target_session(&tree, &context, &request).unwrap_err().code,
            ErrorCode::BadRequest
        );
        assert_eq!(
            target_tab(&tree, &context, &request).unwrap_err().code,
            ErrorCode::BadRequest
        );
        assert_eq!(
            target_pane(&tree, &context, &request).unwrap_err().code,
            ErrorCode::BadRequest
        );
    }

    /// The negative control for the test above, read the other way: a real
    /// default (not `Context::none()`) is still answered, unaffected -
    /// pins that the refusal is about *absence*, not about target-less
    /// requests in general.
    #[test]
    fn a_target_less_request_with_a_real_context_still_resolves() {
        let (tree, session, tab, pane) = tree_with_one_of_each();
        let context = Context {
            default_session: Some(session),
            default_tab: Some(tab),
            default_pane: Some(pane),
        };
        let request = request_with_no_target();

        assert_eq!(target_session(&tree, &context, &request), Ok(session));
        assert_eq!(target_tab(&tree, &context, &request), Ok(tab));
        assert_eq!(target_pane(&tree, &context, &request), Ok(pane));
    }

    // --- `default_session` (`a-command-line-a-person-can-read` R8) ------

    /// Two sessions, each with one app client viewing exactly one pane of
    /// it - the shared fixture every `default_session` test below starts
    /// from, since every case but the "exactly one session" one needs at
    /// least two to tell the two-step rule's own branches apart.
    fn tree_with_two_sessions() -> (Tree, super::SessionId, super::PaneId, super::PaneId) {
        let mut tree = Tree::new();
        let first = tree.new_session(None).unwrap();
        let first_pane = tree.session(first).unwrap().tabs()[0].panes()[0].id();
        let second = tree.new_session(None).unwrap();
        let second_pane = tree.session(second).unwrap().tabs()[0].panes()[0].id();
        (tree, first, first_pane, second_pane)
    }

    #[test]
    fn default_session_answers_the_one_session_when_the_tree_holds_exactly_one() {
        let (tree, session, _tab, _pane) = tree_with_one_of_each();

        assert_eq!(default_session(&tree), Some(session));
    }

    #[test]
    fn default_session_answers_none_with_two_sessions_and_no_connected_app_client() {
        let (tree, ..) = tree_with_two_sessions();

        assert_eq!(default_session(&tree), None);
    }

    #[test]
    fn default_session_answers_none_with_two_sessions_and_a_connected_client_that_is_not_an_app() {
        let (mut tree, ..) = tree_with_two_sessions();
        tree.connect_client(ClientKind::Cli, None);

        assert_eq!(default_session(&tree), None);
    }

    #[test]
    fn default_session_answers_the_one_session_the_one_app_client_views() {
        let (mut tree, first, first_pane, _second_pane) = tree_with_two_sessions();
        let client = tree.connect_client(ClientKind::App, None);
        tree.view_pane(client, first_pane).unwrap();

        assert_eq!(default_session(&tree), Some(first));
    }

    #[test]
    fn default_session_answers_none_when_the_one_app_client_views_zero_sessions() {
        let (mut tree, ..) = tree_with_two_sessions();
        tree.connect_client(ClientKind::App, None);

        assert_eq!(default_session(&tree), None);
    }

    /// C2: `sessions_viewed` can answer more than one session for a
    /// single client (doc-15 R86 sets no limit) - falls through to "no
    /// default," never a guess at which of the two is meant.
    #[test]
    fn default_session_answers_none_when_the_one_app_client_views_two_sessions() {
        let (mut tree, _first, first_pane, second_pane) = tree_with_two_sessions();
        let client = tree.connect_client(ClientKind::App, None);
        tree.view_pane(client, first_pane).unwrap();
        tree.view_pane(client, second_pane).unwrap();

        assert_eq!(default_session(&tree), None);
    }

    /// C1: with two or more connected app clients, there is no second-
    /// level default at all - never a guess at which app client's window
    /// is the one that matters, even if both happen to view the same
    /// single session.
    #[test]
    fn default_session_answers_none_when_two_app_clients_are_connected() {
        let (mut tree, _first, first_pane, _second_pane) = tree_with_two_sessions();
        let first_client = tree.connect_client(ClientKind::App, None);
        tree.view_pane(first_client, first_pane).unwrap();
        let second_client = tree.connect_client(ClientKind::App, None);
        tree.view_pane(second_client, first_pane).unwrap();

        assert_eq!(default_session(&tree), None);
    }

    // --- `target_session`/`target_tab`/`target_pane` reading the default
    // end to end, not only through `default_session` itself -------------

    #[test]
    fn target_session_tab_and_pane_all_read_the_one_session_default_end_to_end() {
        let (tree, session, tab, pane) = tree_with_one_of_each();
        let context = Context::none();
        // A real, permitted method name, not the placeholder: the gate
        // this attempt now runs through reads `request.method` itself
        // (`writes-need-a-real-target.R1`).
        let request = request_with_no_target_for("pane.show");

        assert_eq!(target_session(&tree, &context, &request), Ok(session));
        assert_eq!(target_tab(&tree, &context, &request), Ok(tab));
        assert_eq!(target_pane(&tree, &context, &request), Ok(pane));
    }

    #[test]
    fn target_session_tab_and_pane_all_read_the_one_app_clients_session_end_to_end() {
        let (mut tree, first, first_pane, _second_pane) = tree_with_two_sessions();
        let client = tree.connect_client(ClientKind::App, None);
        tree.view_pane(client, first_pane).unwrap();
        let tab = tree.session(first).unwrap().current_tab();
        let pane = tree.session(first).unwrap().tab(tab).unwrap().current();
        let context = Context::none();
        // A real, permitted method name - same reason as the test above.
        let request = request_with_no_target_for("pane.show");

        assert_eq!(target_session(&tree, &context, &request), Ok(first));
        assert_eq!(target_tab(&tree, &context, &request), Ok(tab));
        assert_eq!(target_pane(&tree, &context, &request), Ok(pane));
    }

    /// The reviewer's own first nit on task 06, second round: when the
    /// connection's own context and the tree-wide default disagree, the
    /// context wins. The one connected app client's own `sessions_
    /// viewed` names `first` - the tree-wide default [`default_session`]
    /// would answer, left with no context at all - but this connection's
    /// own context explicitly names the *other* session, and that is
    /// what `target_session` must answer, even for a method (`pane.show`)
    /// [`may_default_target`] permits.
    #[test]
    fn target_session_prefers_the_connections_own_context_over_the_tree_wide_default() {
        let (mut tree, first, first_pane, _second_pane) = tree_with_two_sessions();
        let client = tree.connect_client(ClientKind::App, None);
        tree.view_pane(client, first_pane).unwrap();
        let second = tree
            .sessions()
            .iter()
            .map(steg_kernel::Session::id)
            .find(|&id| id != first)
            .expect("tree_with_two_sessions makes exactly two sessions");
        let context = Context {
            default_session: Some(second),
            default_tab: None,
            default_pane: None,
        };
        let request = request_with_no_target_for("pane.show");

        // Sanity check on the fixture itself: with no context at all,
        // the tree-wide default really does answer the *other* session
        // - otherwise this test would prove nothing about which one
        // wins.
        assert_eq!(default_session(&tree), Some(first));
        assert_ne!(first, second);

        assert_eq!(target_session(&tree, &context, &request), Ok(second));
    }

    // --- `missing_context`'s own candidates ------------------------------

    #[test]
    fn session_candidates_names_each_sessions_id_and_label_or_position() {
        let mut tree = Tree::new();
        let labelled = tree.new_session(Some("work".to_string())).unwrap();
        let unlabelled = tree.new_session(None).unwrap();

        let candidates = session_candidates(&tree);

        assert_eq!(
            candidates,
            vec![format!("{labelled} (work)"), format!("{unlabelled} (2)"),]
        );
    }

    #[test]
    fn missing_context_carries_session_candidates() {
        let mut tree = Tree::new();
        tree.new_session(Some("work".to_string())).unwrap();

        // A permitted method, so the message stays the plain "no context
        // to fall back on" text - this test is about the candidates, not
        // about `writes-need-a-real-target.R1`'s own "why" wording
        // (covered separately, below).
        let error = missing_context(&tree, "session", "pane.show");

        assert_eq!(error.code, ErrorCode::BadRequest);
        assert!(!error.candidates.is_empty());
        assert_eq!(error.candidates, session_candidates(&tree));
    }

    #[test]
    fn missing_context_names_why_for_a_method_that_may_not_use_the_worked_out_default() {
        let mut tree = Tree::new();
        tree.new_session(None).unwrap();

        let error = missing_context(&tree, "pane", "pane.close");

        assert_eq!(error.code, ErrorCode::BadRequest);
        assert!(
            error.message.contains("pane.close") && error.message.contains("changes something"),
            "message should say why a refused method needs a target: {}",
            error.message
        );
    }

    #[test]
    fn missing_context_ends_in_a_real_typeable_example_when_the_tree_has_enough_to_build_one() {
        let mut tree = Tree::new();
        tree.new_session(Some("work".to_string())).unwrap();

        let error = missing_context(&tree, "session", "pane.show");

        assert!(
            error.message.contains("try `work`"),
            "message should end in a real, typeable example: {}",
            error.message
        );
    }

    #[test]
    fn a_fully_explicit_target_resolves_from_context_none_unaffected() {
        let (tree, session, tab, _pane) = tree_with_one_of_each();
        let context = Context::none();
        let full_path = format!("{session}:{tab}");

        assert_eq!(resolve_tab_str(&tree, &context, &full_path), Ok(tab));
    }

    /// The same claim, one level further: a fully explicit pane path
    /// (session, tab and pane all named) never touches either sentinel,
    /// even with no context at all.
    #[test]
    fn a_fully_explicit_pane_target_resolves_from_context_none_unaffected() {
        let (tree, session, tab, pane) = tree_with_one_of_each();
        let context = Context::none();
        let full_path = format!("{session}:{tab}.{pane}");

        assert_eq!(resolve_pane_str(&tree, &context, &full_path), Ok(pane));
    }

    /// A partial target (just the tab) that omits the session part it
    /// would need, from a connection with no session context: refused with
    /// a message naming the target it was given and the part it is
    /// missing, not the `missing_context` text for "no target given at
    /// all" (R7) - a target *was* given here.
    #[test]
    fn a_partial_tab_target_omitting_the_session_part_from_context_none_is_bad_request() {
        let (tree, _session, tab, _pane) = tree_with_one_of_each();
        let context = Context::none();
        let tab_str = tab.to_string();

        let error = resolve_tab_str(&tree, &context, &tab_str).unwrap_err();
        assert_eq!(error.code, ErrorCode::BadRequest);
        assert!(
            error.message.contains(&tab_str),
            "message should name the target given: {}",
            error.message
        );
        assert!(
            error.message.contains("session"),
            "message should name the missing part (session): {}",
            error.message
        );
        assert_ne!(
            error.message,
            "no target given, and this connection has no session context to fall back on",
            "a target was given, so this must not be missing_context's own text"
        );
    }

    /// The decision is made from the path's own shape before the kernel
    /// is ever called (no sentinel id exists to leak, by construction -
    /// confirmed here rather than only argued): a path with too many
    /// segments for a tab (three) is refused by the kernel's own
    /// `InvalidTargetPath`, never `missing_context`'s `BadRequest` about
    /// an absent default - even from a `Context::none()` connection,
    /// where naively treating "no default" as the reason for any failure
    /// would have given the wrong answer.
    #[test]
    fn a_malformed_tab_target_from_context_none_is_the_kernels_own_error_not_missing_context() {
        let (tree, session, tab, pane) = tree_with_one_of_each();
        let context = Context::none();

        let path = format!("{session}:{tab}.{pane}");
        let error = resolve_tab_str(&tree, &context, &path).unwrap_err();
        // InvalidTargetPath also maps to BadRequest (kernel_error.rs), the
        // same code missing_context uses - the code alone cannot tell
        // these apart, so the message is what actually proves this is
        // the kernel's own too-many-segments refusal (its own exact
        // Display text, `error.rs`), not missing_context's.
        assert_eq!(error.code, ErrorCode::BadRequest);
        assert_eq!(
            error.message,
            format!("{path:?} is not a valid target path")
        );
    }

    /// A pane target of one segment (a bare pane id) from a connection
    /// with no context at all - naming "tab" as what is missing (see the
    /// test's own body for why), not "session", even though both are
    /// absent here.
    #[test]
    fn a_bare_pane_target_with_no_context_at_all_is_bad_request_naming_tab() {
        // Review of this task's own pull request, decided deliberately,
        // not inherited unchanged from the old mechanism this replaced:
        // a bare pane part with no tab given is reported as needing a
        // "tab", not a "session", even when the session is *also*
        // missing - the tab is what the ordinary match and R6's own
        // fallback would actually have used; a missing session is only
        // ever the reason a tab could not be found in the first place
        // (`a_partial_pane_target_omitting_the_tab_part_from_context_
        // with_no_tab_is_bad_request`, below, already proves the same
        // "tab" answer when only the tab is missing - this is the same
        // rule, not a different one, once the session is missing too).
        let (tree, _session, _tab, pane) = tree_with_one_of_each();
        let context = Context::none();
        let pane_str = pane.to_string();

        let error = resolve_pane_str(&tree, &context, &pane_str).unwrap_err();
        assert_eq!(error.code, ErrorCode::BadRequest);
        assert!(
            error.message.contains(&pane_str),
            "message should name the target given: {}",
            error.message
        );
        assert!(
            error.message.contains("tab"),
            "message should name the missing part (tab): {}",
            error.message
        );
        assert_ne!(
            error.message,
            "no target given, and this connection has no tab context to fall back on",
            "a target was given, so this must not be missing_context's own text"
        );
    }

    /// The pane equivalent, omitting both the session and tab parts (a
    /// bare pane id) with a real `default_session` but no `default_tab` -
    /// the session resolves for real, then the tab lookup is the one that
    /// hits the missing default (`resolve_pane_str`'s own *second*
    /// fallback). Refused with a message naming the target given and the
    /// part it is missing ("tab"), not the old "no target given" text
    /// (R7).
    #[test]
    fn a_partial_pane_target_omitting_the_tab_part_from_context_with_no_tab_is_bad_request() {
        let (tree, session, _tab, pane) = tree_with_one_of_each();
        let context = Context {
            default_session: Some(session),
            default_tab: None,
            default_pane: None,
        };
        let pane_str = pane.to_string();

        let error = resolve_pane_str(&tree, &context, &pane_str).unwrap_err();
        assert_eq!(error.code, ErrorCode::BadRequest);
        assert!(
            error.message.contains(&pane_str),
            "message should name the target given: {}",
            error.message
        );
        assert!(
            error.message.contains("tab"),
            "message should name the missing part (tab): {}",
            error.message
        );
        assert_ne!(
            error.message,
            "no target given, and this connection has no tab context to fall back on",
            "a target was given, so this must not be missing_context's own text"
        );
    }

    /// The exact case the intent itself asked to keep (R7, Q5): `pane
    /// list` given a bare tab identifier, run outside a steg pane (no
    /// default session), through `target_tab` - the entry point a
    /// dispatch arm actually calls, not only the lower-level
    /// `resolve_tab_str`. Gets the new named-part message, not "no target
    /// given".
    #[test]
    fn pane_list_with_a_bare_tab_identifier_and_no_default_session_names_what_is_missing() {
        let (tree, _session, tab, _pane) = tree_with_one_of_each();
        let context = Context::none();
        let tab_str = tab.to_string();
        let mut params = Map::new();
        params.insert("target".to_string(), json!(tab_str));
        let request = Request {
            method: "pane.list".to_string(),
            params,
        };

        let error = target_tab(&tree, &context, &request).unwrap_err();
        assert_eq!(error.code, ErrorCode::BadRequest);
        assert!(
            error.message.contains(&tab_str),
            "message should name the target given: {}",
            error.message
        );
        assert!(
            error.message.contains("session"),
            "message should name the missing part (session): {}",
            error.message
        );
        assert_ne!(
            error.message,
            "no target given, and this connection has no session context to fall back on",
            "a target was given, so this must not be missing_context's own text"
        );
    }

    /// `target_tab`/`target_pane` themselves (not just the lower-level
    /// `resolve_*_str` they call) still answer a fully-explicit target
    /// correctly from a `Context::none()` connection - the same claim as
    /// the two tests above, through the entry point a dispatch arm
    /// actually calls.
    #[test]
    fn target_tab_and_target_pane_resolve_a_fully_explicit_target_from_context_none() {
        let (tree, session, tab, pane) = tree_with_one_of_each();
        let context = Context::none();

        let tab_request = request_with_target(&format!("{session}:{tab}"));
        assert_eq!(target_tab(&tree, &context, &tab_request), Ok(tab));

        let pane_request = request_with_target(&format!("{session}:{tab}.{pane}"));
        assert_eq!(target_pane(&tree, &context, &pane_request), Ok(pane));
    }

    /// A genuinely wrong, fully-explicit target from a `Context::none()`
    /// connection still gets the real kernel error about the id the caller
    /// actually typed, never the missing-context refusal - the sentinel's
    /// own remapping must not swallow a real `NoSuchTarget`.
    #[test]
    fn a_wrong_but_fully_explicit_target_from_context_none_is_a_real_not_found() {
        let (tree, session, _tab, _pane) = tree_with_one_of_each();
        let context = Context::none();
        let wrong_tab = super::TabId::from_raw(999);

        let error =
            resolve_tab_str(&tree, &context, &format!("{session}:{wrong_tab}")).unwrap_err();
        assert_eq!(error.code, ErrorCode::NoSuchTarget);
    }

    // --- `param_u64` (TASK 04's own review finding) ---------------------

    /// Reads a value `param_i64`'s own `as_i64` would answer `None` for -
    /// a `u64` above `i64::MAX` - correctly, rather than losing it: the
    /// whole reason this reader exists beside `param_i64`.
    #[test]
    fn param_u64_reads_a_value_above_i64_max_that_param_i64_cannot() {
        let mut params = Map::new();
        params.insert("offset".to_string(), json!(u64::MAX));
        let request = Request {
            method: "irrelevant.for.this.test".to_string(),
            params,
        };

        assert_eq!(param_u64(&request, "offset"), Some(u64::MAX));
        assert_eq!(
            super::param_i64(&request, "offset"),
            None,
            "param_i64 must fail to read this value - otherwise this test \
             would not be exercising param_u64's own reason to exist"
        );
    }

    #[test]
    fn param_u64_answers_none_for_a_negative_number() {
        let mut params = Map::new();
        params.insert("offset".to_string(), json!(-1));
        let request = Request {
            method: "irrelevant.for.this.test".to_string(),
            params,
        };

        assert_eq!(param_u64(&request, "offset"), None);
    }

    #[test]
    fn param_u64_answers_none_for_a_missing_or_non_integer_value() {
        let mut params = Map::new();
        params.insert("offset".to_string(), json!("not a number"));
        let request = Request {
            method: "irrelevant.for.this.test".to_string(),
            params,
        };

        assert_eq!(param_u64(&request, "offset"), None, "wrong type");
        assert_eq!(param_u64(&request, "missing"), None, "absent entirely");
    }

    #[test]
    fn param_u64_reads_an_ordinary_small_value() {
        let mut params = Map::new();
        params.insert("offset".to_string(), json!(42_u64));
        let request = Request {
            method: "irrelevant.for.this.test".to_string(),
            params,
        };

        assert_eq!(param_u64(&request, "offset"), Some(42));
    }

    // --- the new grammar's own old-vs-new split (decision 5(b)) ---------

    /// A new-grammar partial tab target (a bare tab id, no `:` at all)
    /// from a connection with no session context: refused the same way
    /// as the old grammar's own equivalent above - `tab_target_supplies_
    /// session` answers `false` for a bare part, so `incomplete_target`
    /// fires, never `missing_context`'s "no target at all" text.
    #[test]
    fn a_partial_new_grammar_tab_target_omitting_the_session_part_is_bad_request() {
        let (tree, _session, tab, _pane) = tree_with_one_of_each();
        let context = Context::none();
        let tab_str = tab.to_string();

        let error = resolve_tab_str(&tree, &context, &tab_str).unwrap_err();
        assert_eq!(error.code, ErrorCode::BadRequest);
        assert!(
            error.message.contains("session"),
            "message should name the missing part (session): {}",
            error.message
        );
    }

    /// A fully explicit new-grammar pane target (`session:tab.pane`, with
    /// `:`/`.` rather than `/`) resolves from a `Context::none()`
    /// connection just as the old grammar's own fully explicit path does
    /// above - confirming `resolve_pane_str`'s new-grammar branch reaches
    /// the kernel's new parser at all, not only the old one.
    #[test]
    fn a_fully_explicit_new_grammar_pane_target_resolves_from_context_none() {
        let (tree, session, tab, pane) = tree_with_one_of_each();
        let context = Context::none();
        let target = format!("{session}:{tab}.{pane}");

        assert_eq!(resolve_pane_str(&tree, &context, &target), Ok(pane));
    }

    /// The pane equivalent of the test above, omitting the session part
    /// only (`tab.pane`, new grammar): the kernel's own `Error::
    /// IncompleteTarget` names `"session"` for this shape (the tab part,
    /// already given, needs no default at all).
    #[test]
    fn a_partial_new_grammar_pane_target_omitting_only_the_session_part_is_bad_request() {
        let (tree, _session, tab, pane) = tree_with_one_of_each();
        let context = Context::none();
        let target = format!("{tab}.{pane}");

        let error = resolve_pane_str(&tree, &context, &target).unwrap_err();
        assert_eq!(error.code, ErrorCode::BadRequest);
        assert!(
            error.message.contains("session"),
            "message should name the missing part (session): {}",
            error.message
        );
    }
}
