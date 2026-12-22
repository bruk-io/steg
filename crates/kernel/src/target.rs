//! Resolving a session, a tab or a pane from a target's written form
//! (doc-15 R10; doc-2 section 4).
//!
//! The written form itself crosses the API as a plain `String` (doc-2
//! section 2: a method's target parameter is the positional, mechanically)
//! — there is no new sdk shape to define for it (doc-16 R105). The four
//! match kinds and their order are behaviour, not a shape decoded off the
//! wire, so they stay here. [`Candidate`] stays kernel-side for the same
//! reason `Error::SessionNotFound(SessionId)` does: mapping a kernel error
//! to a wire shape is the API description's job (TASK-1.43), not this
//! module's — `Candidate::id` is already the id's `Display` form, which is
//! what doc-2 section 6's `--json` contract calls a "full identifier", so
//! nothing is lost carrying it as a `String` now.
//!
//! A left-out leading part (doc-2 section 4: "A part left out comes from
//! the context") is not resolved here either. The context variables
//! (`STEG_SESSION`, `STEG_TAB`, `STEG_PANE`) "carry identifiers, never
//! labels", so filling one in is a plain lookup a caller can do itself,
//! with no matching and no ambiguity. [`Tree::resolve_tab_path`] and
//! [`Tree::resolve_pane_path`] take the caller's default id for any level
//! it chooses not to spell out, rather than reading a "current" tab or
//! pane the kernel tracks itself — so this module has no dependency on
//! focus (TASK-1.37).

use steg_sdk::{ClientId, PaneId, SessionId, TabId};

use crate::client::Client;
use crate::error::Error;
use crate::pane::Pane;
use crate::session::Session;
use crate::tab::Tab;
use crate::tree::Tree;

/// One candidate shown when a target's part did not resolve to exactly
/// one thing: its full identifier and its label, if it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// The candidate's full identifier, in its `Display` form.
    pub id: String,
    /// The candidate's label, if it has one.
    pub label: Option<String>,
}

/// What matching one part of a target against a set of candidates came to.
#[derive(Debug)]
enum Resolution<Id> {
    /// Exactly one candidate matched.
    Found(Id),
    /// Nothing matched, at any of the four kinds. Carries every candidate
    /// at this level, so a caller can show what it could have meant.
    NotFound(Vec<Candidate>),
    /// More than one candidate matched, at the first kind that matched at
    /// all. Carries only the candidates that matched.
    Ambiguous(Vec<Candidate>),
}

/// Matches one part of a target against a list of candidates, in the
/// order doc-15 R10 fixes: a full identifier, then a label (ignoring
/// case), then a one-based position, then an identifier suffix of four or
/// more characters — stopping at the first kind that matches.
///
/// "Stopping at the first kind that matches" means the first kind that
/// yields one *or more* candidates, not the first kind that yields
/// exactly one: R10 also says "An ambiguous target is an error, never a
/// guess", so a kind with more than one match stops the search as
/// ambiguous rather than falling through to a later kind in search of a
/// single answer.
///
/// Identifiers are matched case-sensitively, both as a full identifier and
/// as a suffix: the spec grants case-insensitivity only to labels (R10;
/// doc-2 section 4). A label is folded through [`crate::label::
/// eq_ignoring_case`], the one comparison `Tree::set_pane_label`'s own
/// uniqueness check (R7) also calls, so the two cannot drift apart.
///
/// `_old`: this is the `/`-path grammar's own matcher (doc-2 section 4 as
/// it reads before `names-for-panes-nobody-named`), kept textually intact
/// so a target containing `/` keeps resolving exactly as it does today
/// while the new, `:`/`.`-separated grammar (`resolve_new`, below) is
/// built beside it. Deleted outright, not edited, once nothing in the
/// repository emits `/` any more (a later task in that same intent).
fn resolve_old<'a, T: 'a, Id>(
    part: &str,
    items: impl IntoIterator<Item = &'a T>,
    id_of: impl Fn(&T) -> Id,
    label_of: impl Fn(&T) -> Option<&str>,
) -> Resolution<Id>
where
    Id: std::fmt::Display,
{
    let items: Vec<&T> = items.into_iter().collect();
    // `matched` is a slice of `&T`, so `.iter()` yields `&&T`; `id_of` and
    // `label_of` both take `&T`, so each call derefs once.
    let candidates_of = |matched: &[&T]| -> Vec<Candidate> {
        matched
            .iter()
            .map(|item| Candidate {
                id: id_of(*item).to_string(),
                label: label_of(*item).map(str::to_string),
            })
            .collect()
    };

    // Kind 1: a full identifier.
    let by_id: Vec<&T> = items
        .iter()
        .copied()
        .filter(|item| id_of(item).to_string() == part)
        .collect();
    match by_id.len() {
        0 => {}
        1 => return Resolution::Found(id_of(by_id[0])),
        _ => return Resolution::Ambiguous(candidates_of(&by_id)),
    }

    // Kind 2: a label, ignoring case.
    let by_label: Vec<&T> = items
        .iter()
        .copied()
        .filter(|item| {
            label_of(item).is_some_and(|label| crate::label::eq_ignoring_case(label, part))
        })
        .collect();
    match by_label.len() {
        0 => {}
        1 => return Resolution::Found(id_of(by_label[0])),
        _ => return Resolution::Ambiguous(candidates_of(&by_label)),
    }

    // Kind 3: a one-based position, in `items`' own order. For a session
    // this is `Tree::sessions()`'s order and for a tab `Session::tabs()`'s
    // (both already ordered, R8); for a pane this is `Tab::panes()`'s
    // order, which R112 fixes as the layout tree's leaves left to right, a
    // split's first child before its second.
    if let Ok(position) = part.parse::<usize>()
        && position >= 1
        && let Some(item) = items.get(position - 1)
    {
        return Resolution::Found(id_of(item));
    }

    // Kind 4: an identifier suffix of four or more characters.
    if part.len() >= 4 {
        let by_suffix: Vec<&T> = items
            .iter()
            .copied()
            .filter(|item| id_of(item).to_string().ends_with(part))
            .collect();
        match by_suffix.len() {
            0 => {}
            1 => return Resolution::Found(id_of(by_suffix[0])),
            _ => return Resolution::Ambiguous(candidates_of(&by_suffix)),
        }
    }

    Resolution::NotFound(candidates_of(&items))
}

/// Matches one part of a target against a list of candidates, the
/// tmux-style grammar's own order (`names-for-panes-nobody-named` R2):
/// a full identifier, then a name (a label, or - wherever the candidates
/// are panes - a pane's generated name, through `name_of` rather than
/// [`resolve_old`]'s own `label_of`) ignoring case, then a one-based
/// position - tried only when the whole part is ASCII digits *and* fewer
/// than eight characters long. There is no fourth kind: an identifier
/// suffix is not tried at all.
///
/// Built fresh, not copied from [`resolve_old`] - kind 1 and kind 2 keep
/// the same matching logic (so an id or a name that resolves today still
/// does), but kind 3's guard is new and kind 4 is simply absent rather
/// than removed after the fact. The guard is this requirement's own
/// point: `steg_sdk::ids`'s `format_raw` pads every identifier to at
/// least eight hex digits, so a fresh server's first ten things mint as
/// `"00000000"` through `"00000009"` - eight characters, every one a
/// decimal digit. Without the length guard, such a string would be asked
/// to be both "still a full id" and "a position" at once, which cannot
/// both be true; the guard resolves that the only way both of the
/// intent's own rules can hold where they can both hold: eight or more
/// characters is tried only as an id or a name, never as a position,
/// regardless of whether it happens to be all digits.
///
/// A match on `Candidate::label` shows `name_of`'s own value - a pane's
/// current name (label or generated) rather than strictly its label, so a
/// generated-only pane still shows something recognisable among the
/// candidates a `NotFound`/`Ambiguous` error lists.
fn resolve_new<'a, T: 'a, Id>(
    part: &str,
    items: impl IntoIterator<Item = &'a T>,
    id_of: impl Fn(&T) -> Id,
    name_of: impl Fn(&T) -> Option<&str>,
) -> Resolution<Id>
where
    Id: std::fmt::Display,
{
    let items: Vec<&T> = items.into_iter().collect();
    let candidates_of = |matched: &[&T]| -> Vec<Candidate> {
        matched
            .iter()
            .map(|item| Candidate {
                id: id_of(*item).to_string(),
                label: name_of(*item).map(str::to_string),
            })
            .collect()
    };

    // Kind 1: a full identifier.
    let by_id: Vec<&T> = items
        .iter()
        .copied()
        .filter(|item| id_of(item).to_string() == part)
        .collect();
    match by_id.len() {
        0 => {}
        1 => return Resolution::Found(id_of(by_id[0])),
        _ => return Resolution::Ambiguous(candidates_of(&by_id)),
    }

    // Kind 2: a name (a label, or a pane's generated name), ignoring case.
    let by_name: Vec<&T> = items
        .iter()
        .copied()
        .filter(|item| name_of(item).is_some_and(|name| crate::label::eq_ignoring_case(name, part)))
        .collect();
    match by_name.len() {
        0 => {}
        1 => return Resolution::Found(id_of(by_name[0])),
        _ => return Resolution::Ambiguous(candidates_of(&by_name)),
    }

    // Kind 3: a one-based position, in `items`' own order - only when the
    // whole part is under eight characters (R2's own guard, built in from
    // the start). `usize::from_str` already refuses anything that is not
    // plain ASCII digits (no sign, no whitespace), so the length check
    // alone is the only addition this kind needs over `resolve_old`'s own.
    if part.len() < 8
        && let Ok(position) = part.parse::<usize>()
        && position >= 1
        && let Some(item) = items.get(position - 1)
    {
        return Resolution::Found(id_of(item));
    }

    // No kind 4: the suffix kind does not exist in this matcher.
    Resolution::NotFound(candidates_of(&items))
}

fn to_result<Id>(part: &str, resolution: Resolution<Id>) -> Result<Id, Error> {
    match resolution {
        Resolution::Found(id) => Ok(id),
        Resolution::NotFound(candidates) => Err(Error::TargetNotFound {
            part: part.to_string(),
            candidates,
        }),
        Resolution::Ambiguous(candidates) => Err(Error::TargetAmbiguous {
            part: part.to_string(),
            candidates,
        }),
    }
}

/// Splits a target path on `/`, rejecting anything that cannot be a valid
/// path of up to `max` parts: more than `max`, or an empty part (`"a//b"`,
/// `"/a"`, `"a/"`, `""`) — bad usage (doc-2 section 6's status 2), never
/// "matched nothing" (status 3), because an empty part can never come
/// from a real id, label, position or suffix. `str::split` always yields
/// at least one part, even on `""` (which splits to `[""]`), so there is
/// no "no parts at all" case to check separately from the empty-part one.
///
/// `_old`: the `/`-path grammar's own splitting, kept beside
/// [`resolve_old`] for the same reason.
fn split_path_old(path: &str, max: usize) -> Result<Vec<&str>, Error> {
    let parts: Vec<&str> = path.split('/').collect();
    if parts.len() > max || parts.iter().any(|part| part.is_empty()) {
        return Err(Error::InvalidTargetPath(path.to_string()));
    }
    Ok(parts)
}

/// Strips a `steg://local/` scheme wrapper from a whole target string, if
/// present (`names-for-panes-nobody-named` R8) - called first, before
/// anything else, in each of the four public entry points below that a
/// whole target string first arrives at
/// ([`Tree::resolve_session`], [`Tree::resolve_client`],
/// [`Tree::resolve_tab_path`], [`Tree::resolve_pane_path`]), so
/// `steg://local/@1a2b` and `@1a2b` are the same input past this point.
///
/// Placed ahead of each entry point's own old-vs-new-grammar dispatch
/// (the `contains('/')` check), not inside the new-grammar side of it: the
/// scheme's own text is three `/` characters wide, so a wrapped target
/// would otherwise be misread as the old, `/`-joined grammar before ever
/// reaching the dispatch that is supposed to tell the two apart. This is
/// still correctly described as acting only on the new-grammar branch (R8's
/// own words: a `steg://`-wrapped target is never old-grammar) in effect,
/// not in placement: no real old-grammar target can start with this exact,
/// reserved prefix (`split_path_old` refuses an empty segment, and
/// `label::validate` bans `:` in a label, so nothing a label-bearing old
/// target could legitimately be starts with `steg:`), so stripping it
/// unconditionally, first, is a true no-op for every existing target and
/// changes nothing about how any of them resolve.
///
/// A target with no such prefix is returned unchanged. A malformed scheme
/// (`steg://other-host/...`, `steg:/local/...`) does not match this exact,
/// literal prefix and is left as the literal text it is, read by whichever
/// grammar it then falls into - almost always `NotFound`, never a
/// dedicated rejection: R8's own words reserve only the one host, `local`.
///
/// `pub`, re-exported from the crate root, the same narrow way
/// [`is_old_grammar`] and [`old_grammar_has_exactly`] already cross the
/// kernel/server boundary (review of task 10's own pull request, second
/// round): `crates/server/src/dispatch/lookup.rs`'s `resolve_tab_str`/
/// `resolve_pane_str` call this to build an `IncompleteTarget` refusal's
/// own message from the same text the kernel itself would have resolved
/// against - the target's own part, not the wrapper around it - so that
/// message reads identically whether the connection sent the bare form or
/// the wrapped one.
pub fn strip_local_scheme(s: &str) -> &str {
    s.strip_prefix("steg://local/").unwrap_or(s)
}

impl Tree {
    /// Resolves a session from its own part of a target: the `/`-path
    /// grammar's doc-15 R10 for a part containing `/`, the tmux-style
    /// grammar's R2 otherwise (`names-for-panes-nobody-named`) - a session
    /// target is never split into more than one part, under either
    /// grammar, so the whole given string is always "the session's own
    /// part." A `steg://local/` wrapper (R8) is stripped first, by
    /// [`strip_local_scheme`], before either grammar ever sees `part`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidTargetPath`] (new grammar only) if `part`
    /// contains `:` or `.` - the table's own "a lone `.2` on a session
    /// command is bad usage." Returns [`Error::TargetNotFound`] if `part`
    /// matches no session, or [`Error::TargetAmbiguous`] if it matches
    /// more than one.
    pub fn resolve_session(&self, part: &str) -> Result<SessionId, Error> {
        let part = strip_local_scheme(part);
        if part.contains('/') {
            return to_result(
                part,
                resolve_old(part, self.sessions(), Session::id, Session::label),
            );
        }
        if let Some(hex) = part.strip_prefix('@') {
            return self.resolve_session_by_id(hex);
        }
        if part.contains(':') || part.contains('.') {
            return Err(Error::InvalidTargetPath(part.to_string()));
        }
        to_result(
            part,
            resolve_new(part, self.sessions(), Session::id, Session::label),
        )
    }

    /// Resolves a session by its full raw identifier, typed with its
    /// leading zeros optionally dropped
    /// (`names-for-panes-nobody-named` R3): [`SessionId`]'s own `FromStr`
    /// already accepts any width, and the search is always scope-free
    /// (over the whole tree) - a session has no prefix of its own for an
    /// explicit scope to narrow it to.
    ///
    /// # Errors
    ///
    /// Returns [`Error::TargetNotFound`] (empty candidates) if `hex` does
    /// not parse as a session id, or no session on the server has it.
    /// Never [`Error::TargetAmbiguous`]: two sessions cannot share a raw
    /// id.
    fn resolve_session_by_id(&self, hex: &str) -> Result<SessionId, Error> {
        let Ok(raw) = hex.parse::<SessionId>() else {
            return Err(sigil_not_found(hex));
        };
        self.sessions()
            .iter()
            .map(Session::id)
            .find(|id| *id == raw)
            .ok_or_else(|| sigil_not_found(hex))
    }

    /// Resolves a client from its own part of a target - mirrors
    /// [`Tree::resolve_session`] exactly (R11: a client goes through the
    /// same ordered match as everyone else, with no generated name of its
    /// own), over [`Tree::clients`] instead of [`Tree::sessions`]. A
    /// client target is never path-shaped either way (an id, a label and
    /// a position never contain `/`), so every client resolution goes
    /// through the new matcher from this task onward - this is the whole
    /// of what delivers R11, with no code of its own. A `steg://local/`
    /// wrapper (R8) is stripped first, by [`strip_local_scheme`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidTargetPath`] (new grammar only) if `part`
    /// contains `:` or `.`. Returns [`Error::TargetNotFound`] if `part`
    /// matches no client, or [`Error::TargetAmbiguous`] if it matches more
    /// than one.
    pub fn resolve_client(&self, part: &str) -> Result<ClientId, Error> {
        let part = strip_local_scheme(part);
        if part.contains('/') {
            return to_result(
                part,
                resolve_old(part, self.clients(), Client::id, Client::label),
            );
        }
        if let Some(hex) = part.strip_prefix('@') {
            return self.resolve_client_by_id(hex);
        }
        if part.contains(':') || part.contains('.') {
            return Err(Error::InvalidTargetPath(part.to_string()));
        }
        to_result(
            part,
            resolve_new(part, self.clients(), Client::id, Client::label),
        )
    }

    /// Resolves a client by its full raw identifier - the client
    /// equivalent of [`Tree::resolve_session_by_id`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::TargetNotFound`] (empty candidates) if `hex` does
    /// not parse as a client id, or no client on the server has it.
    fn resolve_client_by_id(&self, hex: &str) -> Result<ClientId, Error> {
        let Ok(raw) = hex.parse::<ClientId>() else {
            return Err(sigil_not_found(hex));
        };
        self.clients()
            .iter()
            .map(Client::id)
            .find(|id| *id == raw)
            .ok_or_else(|| sigil_not_found(hex))
    }

    /// Resolves a tab from a target path: the old `/`-path grammar
    /// (doc-2 section 4) for a path containing `/`, the tmux-style
    /// grammar (`names-for-panes-nobody-named` R1, R2) otherwise - the
    /// `/`-check runs first and is the whole of how the two are told
    /// apart (the earlier label-rules task's own widened bans already
    /// mean no real label's text can take either path by accident).
    /// `default_session` is used when the session part is left out. A
    /// `steg://local/` wrapper (R8) is stripped first, by
    /// [`strip_local_scheme`], ahead of the `/`-check above - its own
    /// three slashes would otherwise be misread as the old grammar.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidTargetPath`] if `path` is malformed under
    /// whichever grammar it is read as; [`Error::SessionNotFound`] if an
    /// explicit session part, or `default_session`, names no session in
    /// the tree; or whatever the tab part's own match returns.
    pub fn resolve_tab_path(&self, path: &str, default_session: SessionId) -> Result<TabId, Error> {
        let path = strip_local_scheme(path);
        if path.contains('/') {
            self.resolve_tab_path_old(path, default_session)
        } else {
            self.resolve_tab_path_new(path, Some(default_session))
        }
    }

    /// Resolves a pane from a target path - the pane equivalent of
    /// [`Tree::resolve_tab_path`], same disambiguation, same `steg://local/`
    /// stripping (R8) ahead of it. `default_session` and `default_tab` are
    /// used for parts left out.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidTargetPath`] if `path` is malformed under
    /// whichever grammar it is read as; [`Error::SessionNotFound`] or
    /// [`Error::TabNotFound`] if an explicit part, or a default, names
    /// nothing in the tree; or whatever the pane part's own match returns.
    pub fn resolve_pane_path(
        &self,
        path: &str,
        default_session: SessionId,
        default_tab: TabId,
    ) -> Result<PaneId, Error> {
        let path = strip_local_scheme(path);
        if path.contains('/') {
            self.resolve_pane_path_old(path, default_session, default_tab)
        } else {
            self.resolve_pane_path_new(path, Some(default_session), Some(default_tab))
        }
    }

    /// The `/`-path grammar's own `resolve_tab_path` (doc-2 section 4, as
    /// it reads before `names-for-panes-nobody-named`), copied aside
    /// unchanged - `pub(crate)`, called only by [`Tree::resolve_tab_path`]
    /// above once `path` is known to contain `/`. Deleted outright, not
    /// edited, once nothing in the repository emits `/` any more.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidTargetPath`] if `path` has no parts, more
    /// than two, or an empty one; [`Error::SessionNotFound`] if an
    /// explicit session part, or `default_session`, names no session in
    /// the tree; or whatever [`Session::resolve_tab`] returns for the tab
    /// part.
    pub(crate) fn resolve_tab_path_old(
        &self,
        path: &str,
        default_session: SessionId,
    ) -> Result<TabId, Error> {
        let parts = split_path_old(path, 2)?;
        let (session_part, tab_part) = match parts.as_slice() {
            [tab] => (None, *tab),
            [session, tab] => (Some(*session), *tab),
            _ => unreachable!("split_path_old(path, 2) returns one or two parts"),
        };

        let session_id = match session_part {
            Some(part) => self.resolve_session(part)?,
            None => default_session,
        };
        let session = self
            .session(session_id)
            .ok_or(Error::SessionNotFound(session_id))?;

        session.resolve_tab(tab_part)
    }

    /// The `/`-path grammar's own `resolve_pane_path`, copied aside
    /// unchanged - the pane equivalent of [`Tree::resolve_tab_path_old`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidTargetPath`] if `path` has no parts, more
    /// than three, or an empty one; [`Error::SessionNotFound`] or
    /// [`Error::TabNotFound`] if an explicit part, or a default, names
    /// nothing in the tree; or whatever [`Tab::resolve_pane`] returns for
    /// the pane part.
    pub(crate) fn resolve_pane_path_old(
        &self,
        path: &str,
        default_session: SessionId,
        default_tab: TabId,
    ) -> Result<PaneId, Error> {
        let parts = split_path_old(path, 3)?;
        let (session_part, tab_part, pane_part) = match parts.as_slice() {
            [pane] => (None, None, *pane),
            [tab, pane] => (None, Some(*tab), *pane),
            [session, tab, pane] => (Some(*session), Some(*tab), *pane),
            _ => unreachable!("split_path_old(path, 3) returns one to three parts"),
        };

        let session_id = match session_part {
            Some(part) => self.resolve_session(part)?,
            None => default_session,
        };
        let session = self
            .session(session_id)
            .ok_or(Error::SessionNotFound(session_id))?;

        let tab_id = match tab_part {
            Some(part) => session.resolve_tab(part)?,
            None => default_tab,
        };
        let tab = session.tab(tab_id).ok_or(Error::TabNotFound(tab_id))?;

        tab.resolve_pane(pane_part)
    }

    /// The tmux-style grammar's own `resolve_tab_path`
    /// (`names-for-panes-nobody-named` R1, R2): `[session:]tab`, split by
    /// [`split_tab_new`] - the one place this splitting is written.
    ///
    /// A sigil-marked tab part (R3) with no session part given at all is
    /// scope-free, searched by raw id across [`Tree::all_tabs`], ignoring
    /// `default_session` entirely; with a session part given (explicit,
    /// or itself sigil-marked), the session must resolve first, and the
    /// sigil is then searched only inside *that* session's own tabs, not
    /// the whole tree (decision 1, 2026-12-21: a sigil behind an explicit
    /// prefix resolves within it, never alongside it).
    ///
    /// `default_session` is `None` exactly when the caller's own context
    /// has no session to fall back on (review of this task's own pull
    /// request: a connection with no context at all must still resolve a
    /// scope-free target - a bare sigil above, or R6's own name fallback
    /// in [`Tree::resolve_pane_path_new`] - so the decision of whether a
    /// default is actually *needed* has to be made here, by the kernel,
    /// after every scope-free alternative has already been tried, never
    /// pre-empted by a caller before this is even asked).
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidTargetPath`] if the tab part is empty, or
    /// contains `:` or `.`; [`Error::IncompleteTarget`] if a session part
    /// was left out and `default_session` is `None`; [`Error::
    /// SessionNotFound`] if an explicit session part, or `default_session`,
    /// names no session in the tree; or whatever the tab part's own match
    /// (by id, by sigil, or against that session's own tabs) returns.
    pub fn resolve_tab_path_new(
        &self,
        path: &str,
        default_session: Option<SessionId>,
    ) -> Result<TabId, Error> {
        let path = strip_local_scheme(path);
        let (session_part, tab_part) = split_tab_new(path)?;

        if let Some(hex) = tab_part.strip_prefix('@')
            && session_part.is_none()
        {
            return tab_by_id(self.all_tabs(), hex);
        }

        let session_id = match session_part {
            Some(part) => self.resolve_session(part)?,
            None => default_session.ok_or_else(|| Error::IncompleteTarget {
                part: path.to_string(),
                needs: "session",
            })?,
        };
        let session = self
            .session(session_id)
            .ok_or(Error::SessionNotFound(session_id))?;

        resolve_tab_within(session, tab_part)
    }

    /// The tmux-style grammar's own `resolve_pane_path`:
    /// `[session:][tab.]pane`, split by [`split_pane_new`] - the pane
    /// equivalent of [`Tree::resolve_tab_path_new`], one level deeper: a
    /// sigil-marked pane part (R3) is scope-free, over [`Tree::
    /// all_panes`], only when *neither* a session part *nor* a tab part
    /// was given at all; either one given forces the ordinary chain to
    /// resolve first (using `default_session`/`default_tab` only for
    /// whichever part was itself left out), and the sigil is then
    /// searched only inside the tab that chain resolved to (decision 1,
    /// 2026-12-21, as above).
    ///
    /// For an unmarked pane part, when the ordinary, tab-scoped attempt
    /// can be tried and answers `NotFound`, or cannot even be tried at
    /// all (no tab to scope to), this reaches for [`Tree::
    /// resolve_pane_by_name_anywhere`] (R6) instead - under the exact
    /// same "no prefix given at all" condition the sigil above uses (a
    /// bare pane part, or one with only an empty leading `.`), and only
    /// when the part could ever actually *be* a name: not all-ASCII-digits
    /// (a position) and not shaped like a full identifier - eight or more
    /// hexadecimal digits, [`crate::label::looks_like_a_full_identifier`],
    /// the same test [`crate::label::validate`] itself refuses a label
    /// for (review, second round: an unmarked identifier-shaped part such
    /// as `"0000000d"` is still scoped, same as any other unmarked part -
    /// R3's scope-free reading is for the *marked* `@`-prefixed form
    /// only, a decision named again below). Neither a position nor an
    /// identifier-shaped part ever searches the whole server, since no
    /// label or generated name can ever have either shape - this never
    /// blocks a legitimate lookup. When the scoped attempt *was* tried
    /// and also failed, R6's own fallback failing too returns that
    /// *original* tab-scoped `NotFound`, not a new one with the
    /// fallback's own (always empty) candidates - decision 2, 2026-12-21:
    /// the candidate list stays scoped.
    ///
    /// **Decision, 2026-12-21, second round of review: an unmarked part
    /// shaped like a full identifier stays scoped - requiring a tab, like
    /// any other unmarked part - rather than widening it to resolve
    /// scope-free across the whole server the way the marked `@` form
    /// does.** The alternative not taken: letting an unmarked full
    /// identifier resolve server-wide too, which would go beyond R2 and
    /// R3 as this spec states them and would need its own requirement -
    /// carried forward as a follow-up for the discoverability task (R9),
    /// whose own added help sentence should point a person at the `@`
    /// form instead of silently widening what an unmarked part does.
    ///
    /// `default_session`/`default_tab` are each `None` exactly when the
    /// caller's own context has nothing to fall back on for that level -
    /// see [`Tree::resolve_tab_path_new`]'s own doc for why that decision
    /// belongs here: a connection with no context at all must still
    /// resolve a scope-free sigil or a bare name (R6), which need no
    /// default at all, so refusing before even trying either would be
    /// wrong. Only once neither a sigil nor R6's fallback applies, or
    /// both have already been tried and failed, does a genuinely missing
    /// default turn into [`Error::IncompleteTarget`] - naming `"tab"`
    /// whenever the pane part's own tab was left out (the ordinary match
    /// and R6's own fallback both need a tab to search within or scope
    /// to, in that order; a missing session is only ever the *reason* a
    /// tab could not be found, never named ahead of it), or `"session"`
    /// when an explicit tab part was given but the session it lives in
    /// was not.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidTargetPath`] if the pane part is empty or
    /// contains `:` or `.`, or if an explicit tab part contains `:`;
    /// [`Error::IncompleteTarget`] as described above; [`Error::
    /// SessionNotFound`] or [`Error::TabNotFound`] if an explicit part
    /// names nothing in the tree; or whatever the pane part's own match
    /// (by id, by sigil, against that tab's own panes, or R6's own
    /// whole-server name fallback) returns.
    pub fn resolve_pane_path_new(
        &self,
        path: &str,
        default_session: Option<SessionId>,
        default_tab: Option<TabId>,
    ) -> Result<PaneId, Error> {
        let path = strip_local_scheme(path);
        let (session_part, tab_part, pane_part) = split_pane_new(path)?;
        // R3 and R6 share this exact condition: "nothing at all before
        // the pane's own part" - no session part, no tab part (which
        // `split_pane_new` already normalises an empty leading `.` into).
        let no_prefix_at_all = session_part.is_none() && tab_part.is_none();

        if let Some(hex) = pane_part.strip_prefix('@')
            && no_prefix_at_all
        {
            return pane_by_id(self.all_panes(), hex);
        }

        let eligible_for_r6_fallback = no_prefix_at_all
            && !pane_part.chars().all(|c| c.is_ascii_digit())
            && !crate::label::looks_like_a_full_identifier(pane_part);

        // R2 (a-marked-id-stays-within-its-own-prefix): a session part was given
        // explicitly and the tab part was not - the caller's own context
        // (`default_tab`) is never consulted; the named session itself is the
        // whole of the scope.
        if let Some(part) = session_part
            && tab_part.is_none()
        {
            let session_id = self.resolve_session(part)?;
            let session = self
                .session(session_id)
                .ok_or(Error::SessionNotFound(session_id))?;
            return resolve_pane_within_session(session, pane_part);
        }

        // Resolve as much of a scope as an explicit part, or the
        // connection's own context, actually gives - `None` below means
        // "nothing to scope with," not "refused"; an explicit part that
        // fails to resolve still propagates its own real error (`?`)
        // rather than being folded into "no scope."
        let session_id = match session_part {
            Some(part) => Some(self.resolve_session(part)?),
            None => default_session,
        };
        let tab = match session_id {
            None => None,
            Some(session_id) => {
                let session = self
                    .session(session_id)
                    .ok_or(Error::SessionNotFound(session_id))?;
                let tab_id = match tab_part {
                    Some(part) => Some(resolve_tab_within(session, part)?),
                    None => default_tab,
                };
                match tab_id {
                    None => None,
                    Some(tab_id) => Some(session.tab(tab_id).ok_or(Error::TabNotFound(tab_id))?),
                }
            }
        };

        if let Some(hex) = pane_part.strip_prefix('@') {
            return match tab {
                Some(tab) => pane_by_id(tab.panes(), hex),
                None => Err(incomplete_pane_target(path, tab_part)),
            };
        }

        if let Some(tab) = tab {
            let scoped = to_result(
                pane_part,
                resolve_new(pane_part, tab.panes(), Pane::id, |pane| {
                    Some(Pane::name(pane))
                }),
            );
            return if eligible_for_r6_fallback
                && matches!(scoped, Err(Error::TargetNotFound { .. }))
            {
                self.resolve_pane_by_name_anywhere(pane_part).or(scoped)
            } else {
                scoped
            };
        }

        if eligible_for_r6_fallback {
            return self.resolve_pane_by_name_anywhere(pane_part);
        }

        Err(incomplete_pane_target(path, tab_part))
    }

    /// Finds a pane by its current name (`names-for-panes-nobody-named`
    /// R6: a label, or - with no label - the generated name
    /// [`Pane::name`] already gives; never the wider reserved pool
    /// `a-panes-generated-name-stays-its-own` adds, which is about what a
    /// name *reserves*, not what it *resolves to* - that child spec's
    /// own C1 leaves this exact default in place), searched across the
    /// whole server ([`Tree::all_panes`]), not only a context-supplied
    /// tab. R4's own uniqueness guarantee - at any moment, no two panes
    /// share a current name - is what makes a single, unscoped search
    /// here safe.
    ///
    /// # Errors
    ///
    /// Returns [`Error::TargetNotFound`] if no pane's current name
    /// matches `part`, ignoring case - carrying every pane actually
    /// searched as its own candidates (task 12,
    /// `names-for-panes-nobody-named`: honest about what a whole-server
    /// search really walked, not a hardcoded empty list regardless of
    /// how many panes exist). Returns [`Error::TargetAmbiguous`] if more
    /// than one does - which the uniqueness guarantee above should make
    /// unreachable in practice; answered correctly rather than guessed
    /// if it is ever actually broken.
    pub(crate) fn resolve_pane_by_name_anywhere(&self, part: &str) -> Result<PaneId, Error> {
        let matches: Vec<&Pane> = self
            .all_panes()
            .filter(|pane| crate::label::eq_ignoring_case(pane.name(), part))
            .collect();
        match matches.len() {
            // Task 12, item 2: every other `NotFound` in this module
            // reports the candidates it actually searched (`resolve_new`/
            // `resolve_old`'s own `NotFound(candidates_of(&items))`), not
            // a count true only of the matches found - this search is no
            // different, so its own "0" stops meaning "nothing exists"
            // when the truth is "many panes exist, none had this name."
            0 => Err(Error::TargetNotFound {
                part: part.to_string(),
                candidates: self
                    .all_panes()
                    .map(|pane| Candidate {
                        id: pane.id().to_string(),
                        label: Some(pane.name().to_string()),
                    })
                    .collect(),
            }),
            1 => Ok(matches[0].id()),
            _ => Err(Error::TargetAmbiguous {
                part: part.to_string(),
                candidates: matches
                    .iter()
                    .map(|pane| Candidate {
                        id: pane.id().to_string(),
                        label: Some(pane.name().to_string()),
                    })
                    .collect(),
            }),
        }
    }
}

/// Splits a new-grammar tab target into its optional session part and its
/// tab part (`names-for-panes-nobody-named` R1: `[session:]tab`), with the
/// empty-leading-separator normalisation (a bare leading `:` is the same
/// as no `:` at all) applied once, here - the one place this splitting is
/// written, so [`Tree::resolve_tab_path_new`] is the one place the
/// decision of whether a session default is actually needed is made too.
///
/// # Errors
///
/// Returns [`Error::InvalidTargetPath`] if the tab part (whatever remains
/// after any session part is removed) is empty, or contains `:` or `.`.
fn split_tab_new(part: &str) -> Result<(Option<&str>, &str), Error> {
    let (session, tab) = match part.split_once(':') {
        Some((before, after)) => (
            if before.is_empty() {
                None
            } else {
                Some(before)
            },
            after,
        ),
        None => (None, part),
    };
    if tab.is_empty() || tab.contains(':') || tab.contains('.') {
        return Err(Error::InvalidTargetPath(part.to_string()));
    }
    Ok((session, tab))
}

/// Splits a new-grammar pane target into its optional session part, its
/// optional tab part, and its pane part
/// (`names-for-panes-nobody-named` R1: `[session:][tab.]pane`) - splits on
/// the first `:` first, then splits what follows that on the first `.`,
/// exactly as the task's own text states, with the same empty-leading-
/// separator normalisation [`split_tab_new`] gives. The one place this
/// splitting is written, so [`Tree::resolve_pane_path_new`] is the one
/// place the decision of whether a session or a tab default is actually
/// needed is made too.
///
/// # Errors
///
/// Returns [`Error::InvalidTargetPath`] if the pane part is empty, or
/// contains `:` or `.`; or if an explicit tab part itself still contains
/// a `:` (two colons before the first dot - `"work:2:3.1"`; it can never
/// contain a `.`, since it is itself the text *before* the first `.`).
fn split_pane_new(part: &str) -> Result<(Option<&str>, Option<&str>, &str), Error> {
    let (session, rest) = match part.split_once(':') {
        Some((before, after)) => (
            if before.is_empty() {
                None
            } else {
                Some(before)
            },
            after,
        ),
        None => (None, part),
    };
    let (tab, pane) = match rest.split_once('.') {
        Some((before, after)) => (
            if before.is_empty() {
                None
            } else {
                Some(before)
            },
            after,
        ),
        None => (None, rest),
    };
    if pane.is_empty() || pane.contains(':') || pane.contains('.') {
        return Err(Error::InvalidTargetPath(part.to_string()));
    }
    if tab.is_some_and(|t| t.contains(':')) {
        return Err(Error::InvalidTargetPath(part.to_string()));
    }
    Ok((session, tab, pane))
}

/// [`split_pane_new`]'s own pane part, alone - the one piece of a new-
/// grammar target `crates/server/src/connection.rs::parse_target_pane_id`
/// needs (`names-for-panes-nobody-named` task 13): that fallback, used
/// only once a pane has already closed and the tree can no longer
/// resolve it, has no session or tab to look anything up against either
/// way, so it has no use for the session/tab parts `split_pane_new`
/// itself also splits out. A thin `pub` wrapper, crossing the
/// kernel/server boundary the same way [`Tree`]'s own public resolver
/// methods already do, rather than making the private splitter itself
/// part of the kernel's public surface.
///
/// Strips a `steg://local/` wrapper first (R8), the same as every other
/// entry point a whole target string first arrives at - so the caller
/// strips nothing itself (review of task 10's own pull request: before
/// this, `parse_target_pane_id` read its own raw target text to decide
/// old-vs-new grammar, so a wrapped target's own three literal `/`
/// characters sent it down the old-grammar path instead of ever
/// reaching here at all; [`is_old_grammar`] is that fix, this function's
/// own stripping is the other half of it).
///
/// # Errors
///
/// Returns [`Error::InvalidTargetPath`] exactly when [`split_pane_new`]
/// does, for the same reasons.
pub fn pane_part_new(path: &str) -> Result<&str, Error> {
    let path = strip_local_scheme(path);
    split_pane_new(path).map(|(_session, _tab, pane)| pane)
}

/// Whether `target` is read by the old, `/`-joined grammar (doc-2
/// section 4 as it reads before `names-for-panes-nobody-named`) rather
/// than the tmux-style one - after stripping a `steg://local/` wrapper
/// first (R8), so a wrapped target, whose own scheme is three literal
/// `/` characters, is never mistaken for the old grammar merely because
/// of them.
///
/// `pub`, re-exported from the crate root, the same narrow way
/// [`pane_part_new`] and [`crate::label::looks_like_a_full_identifier`]
/// already cross the kernel/server boundary (review of task 10's own
/// pull request): the kernel is the only place that knows a target's
/// grammar, so `crates/server/src/dispatch/lookup.rs`'s
/// `resolve_tab_str`/`resolve_pane_str` and `crates/server/src/
/// connection.rs::parse_target_pane_id` each call this in place of their
/// own `contains('/')` check on the target's raw text, rather than keep
/// a second copy of the rule.
#[must_use]
pub fn is_old_grammar(target: &str) -> bool {
    strip_local_scheme(target).contains('/')
}

/// Whether `target`, after stripping a `steg://local/` wrapper first (R8,
/// the same as [`is_old_grammar`]), has exactly `n` `/`-separated
/// segments, none of them empty - the old, `/`-path grammar's own
/// structural shape (doc-2 section 4 as it reads before
/// `names-for-panes-nobody-named`).
///
/// `pub`, re-exported from the crate root, beside [`is_old_grammar`]
/// (review of task 10's own pull request, second round): `crates/
/// server/src/dispatch/lookup.rs`'s `resolve_tab_str`/`resolve_pane_str`
/// call this, once they are already inside the old-grammar branch
/// [`is_old_grammar`] sent them to, to decide whether a default session
/// or tab this connection might lack would actually be read - the exact
/// question a private `segments_exactly` used to answer there, on the
/// target's own raw, unstripped text. That was the same shape of defect
/// [`is_old_grammar`] itself fixes for the branch choice: the old-grammar
/// form is still live (doc-2 section 4's own form has no retirement date
/// yet), so a caller can still wrap one in `steg://local/`, and a wrapped
/// one must count the same number of segments its bare equivalent does,
/// not the wrapper's own three slashes plus that number.
#[must_use]
pub fn old_grammar_has_exactly(target: &str, n: usize) -> bool {
    let parts: Vec<&str> = strip_local_scheme(target).split('/').collect();
    parts.len() == n && parts.iter().all(|segment| !segment.is_empty())
}

/// The refusal every sigil lookup (R3) gives on a parse failure or on no
/// match: `NotFound`, never `InvalidTargetPath` (a bad hex string after
/// `@`, or an id nothing on the server has, is "no such id," not
/// malformed syntax) and never `Ambiguous` (two things cannot share a raw
/// id, so there is no case to write for it). `hex` is the text after the
/// sigil, re-prefixed with `@` for the error's own `part` field, so a
/// candidate list (always empty here) and the text that failed still
/// read as what was actually typed.
fn sigil_not_found(hex: &str) -> Error {
    Error::TargetNotFound {
        part: format!("@{hex}"),
        candidates: Vec::new(),
    }
}

/// Resolves a tab by its full raw identifier (R3) among `tabs` -
/// `self.all_tabs()` for a scope-free lookup, or one session's own
/// `tabs()` when a sigil is reached behind an explicit prefix (decision
/// 1, 2026-12-21) - the caller decides scope; this function only
/// searches whichever collection it is given.
///
/// # Errors
///
/// Returns [`Error::TargetNotFound`] if `hex` does not parse as a tab id,
/// or no tab in `tabs` has it.
fn tab_by_id<'a>(tabs: impl IntoIterator<Item = &'a Tab>, hex: &str) -> Result<TabId, Error> {
    let Ok(raw) = hex.parse::<TabId>() else {
        return Err(sigil_not_found(hex));
    };
    tabs.into_iter()
        .map(Tab::id)
        .find(|id| *id == raw)
        .ok_or_else(|| sigil_not_found(hex))
}

/// Resolves a pane by its full raw identifier (R3) among `panes` - the
/// pane equivalent of [`tab_by_id`].
///
/// # Errors
///
/// Returns [`Error::TargetNotFound`] if `hex` does not parse as a pane
/// id, or no pane in `panes` has it.
fn pane_by_id<'a>(panes: impl IntoIterator<Item = &'a Pane>, hex: &str) -> Result<PaneId, Error> {
    let Ok(raw) = hex.parse::<PaneId>() else {
        return Err(sigil_not_found(hex));
    };
    panes
        .into_iter()
        .map(Pane::id)
        .find(|id| *id == raw)
        .ok_or_else(|| sigil_not_found(hex))
}

/// Resolves a tab part against `session`'s own tabs, under the new
/// grammar - used by [`Tree::resolve_pane_path_new`] for its own tab
/// part, which may itself carry the `@` sigil (`work:@2.1`) independently
/// of whether the pane part does, and by [`Tree::resolve_tab_path_new`]
/// once a session part (explicit or default) is already known. A
/// sigil-marked part here is always scoped to `session.tabs()`, never the
/// whole tree - this function is only ever reached once a session is
/// already resolved, which is itself the "explicit prefix" decision 1
/// (2026-12-21) scopes a sigil to.
///
/// # Errors
///
/// Returns [`Error::TargetNotFound`] if a sigil's hex does not parse, or
/// names nothing in `session`; or whatever the ordinary match against
/// `session.tabs()` returns.
fn resolve_tab_within(session: &Session, part: &str) -> Result<TabId, Error> {
    if let Some(hex) = part.strip_prefix('@') {
        return tab_by_id(session.tabs(), hex);
    }
    to_result(part, resolve_new(part, session.tabs(), Tab::id, Tab::label))
}

/// Resolves a pane part against one session's own tabs, flattened
/// together - the session-only-prefix shape R2 adds
/// (`a-marked-id-stays-within-its-own-prefix`): `session_part` was given
/// explicitly and `tab_part` was not, so the caller's own context is
/// never consulted and the named session itself is the whole of the
/// scope. Checked in the same order every other pane part already is -
/// identifier-shaped before the all-ASCII-digit position guard, so the
/// two can never overlap (`names-for-panes-nobody-named.R2`'s own length
/// guard, unchanged).
///
/// # Errors
///
/// Returns [`Error::TargetNotFound`] (empty candidates) if a sigil's hex
/// does not parse, or names no pane of this session, or an unmarked
/// identifier-shaped part names no pane of it, or no pane of it has the
/// given name; [`Error::TargetAmbiguous`] if more than one pane of it
/// shares the given name; or [`Error::IncompleteTarget`] (naming `"tab"`)
/// if the part is a position - a session-only prefix never supplies the
/// one tab a position needs to be counted within.
fn resolve_pane_within_session(session: &Session, part: &str) -> Result<PaneId, Error> {
    let panes = || session.tabs().iter().flat_map(Tab::panes);

    if let Some(hex) = part.strip_prefix('@') {
        return pane_by_id(panes(), hex);
    }

    if crate::label::looks_like_a_full_identifier(part) {
        return panes()
            .find(|pane| pane.id().to_string() == part)
            .map(Pane::id)
            .ok_or_else(|| Error::TargetNotFound {
                part: part.to_string(),
                candidates: Vec::new(),
            });
    }

    if crate::label::looks_like_a_position(part) {
        return Err(Error::IncompleteTarget {
            part: part.to_string(),
            needs: "tab",
        });
    }

    let matches: Vec<&Pane> = panes()
        .filter(|pane| crate::label::eq_ignoring_case(pane.name(), part))
        .collect();
    match matches.len() {
        0 => Err(Error::TargetNotFound {
            part: part.to_string(),
            candidates: Vec::new(),
        }),
        1 => Ok(matches[0].id()),
        _ => Err(Error::TargetAmbiguous {
            part: part.to_string(),
            candidates: matches
                .iter()
                .map(|pane| Candidate {
                    id: pane.id().to_string(),
                    label: Some(pane.name().to_string()),
                })
                .collect(),
        }),
    }
}

/// Builds [`Error::IncompleteTarget`] for [`Tree::resolve_pane_path_new`]'s
/// own two "nothing left to try" exits (review of this task's own pull
/// request): naming `"tab"` whenever the pane part's own tab was left
/// out - the ordinary match and R6's own fallback both need a tab to
/// search within or scope to, so a missing tab is what actually blocks
/// either of them, and a missing session is only ever the *reason* a tab
/// could not be resolved, never named ahead of it - or `"session"` when
/// an explicit tab part was given but the session it lives in was not.
fn incomplete_pane_target(path: &str, tab_part: Option<&str>) -> Error {
    Error::IncompleteTarget {
        part: path.to_string(),
        needs: if tab_part.is_none() { "tab" } else { "session" },
    }
}

impl Session {
    /// Resolves a tab from its own part of a target, among this
    /// session's tabs (doc-15 R10).
    ///
    /// # Errors
    ///
    /// Returns [`Error::TargetNotFound`] if `part` matches no tab in this
    /// session, or [`Error::TargetAmbiguous`] if it matches more than one.
    pub fn resolve_tab(&self, part: &str) -> Result<TabId, Error> {
        to_result(part, resolve_old(part, self.tabs(), Tab::id, Tab::label))
    }
}

impl Tab {
    /// Resolves a pane from its own part of a target, among this tab's
    /// panes (doc-15 R10; position is R112's leaf order).
    ///
    /// # Errors
    ///
    /// Returns [`Error::TargetNotFound`] if `part` matches no pane in this
    /// tab, or [`Error::TargetAmbiguous`] if it matches more than one.
    pub fn resolve_pane(&self, part: &str) -> Result<PaneId, Error> {
        to_result(part, resolve_old(part, self.panes(), Pane::id, Pane::label))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Resolution, is_old_grammar, old_grammar_has_exactly, resolve_new, resolve_old,
        split_path_old, strip_local_scheme,
    };
    use crate::error::Error;
    use crate::tree::Tree;
    use std::fmt;

    /// A minimal candidate for testing `resolve` directly, without
    /// building a `Session`, `Tab` or `Pane`: an id (a bare string, so
    /// tests can use whatever shape of "identifier" a case needs) and an
    /// optional label.
    struct Item {
        id: &'static str,
        label: Option<&'static str>,
    }

    #[derive(Debug)]
    struct ItemId(&'static str);

    impl fmt::Display for ItemId {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{}", self.0)
        }
    }

    fn id_of(item: &Item) -> ItemId {
        ItemId(item.id)
    }

    fn label_of(item: &Item) -> Option<&str> {
        item.label
    }

    fn found<T>(resolution: Resolution<T>) -> T {
        match resolution {
            Resolution::Found(id) => id,
            Resolution::NotFound(candidates) => {
                panic!("expected a match, got NotFound({candidates:?})")
            }
            Resolution::Ambiguous(candidates) => {
                panic!("expected a match, got Ambiguous({candidates:?})")
            }
        }
    }

    #[test]
    fn resolve_matches_a_full_identifier_before_any_other_kind() {
        let items = [
            Item {
                id: "00000001",
                label: Some("00000001"), // same text as another item's id
            },
            Item {
                id: "00000002",
                label: None,
            },
        ];

        let id = found(resolve_old("00000002", &items, id_of, label_of));

        assert_eq!(id.0, "00000002");
    }

    #[test]
    fn resolve_matches_a_label_case_insensitively_when_no_identifier_matches() {
        let items = [
            Item {
                id: "00000001",
                label: Some("Logs"),
            },
            Item {
                id: "00000002",
                label: Some("errors"),
            },
        ];

        let id = found(resolve_old("logs", &items, id_of, label_of));

        assert_eq!(id.0, "00000001");
    }

    #[test]
    fn resolve_matches_by_one_based_position_when_no_identifier_or_label_matches() {
        let items = [
            Item {
                id: "00000001",
                label: None,
            },
            Item {
                id: "00000002",
                label: None,
            },
        ];

        let id = found(resolve_old("2", &items, id_of, label_of));

        assert_eq!(id.0, "00000002");
    }

    #[test]
    fn resolve_matches_an_identifier_suffix_of_four_or_more_characters() {
        let items = [
            Item {
                id: "0000abcd",
                label: None,
            },
            Item {
                id: "00001234",
                label: None,
            },
        ];

        let id = found(resolve_old("abcd", &items, id_of, label_of));

        assert_eq!(id.0, "0000abcd");
    }

    #[test]
    fn resolve_reports_ambiguous_when_the_suffix_kind_matches_more_than_one() {
        let items = [
            Item {
                id: "10001234",
                label: None,
            },
            Item {
                id: "20001234",
                label: None,
            },
            Item {
                id: "00005678",
                label: None,
            },
        ];

        // Both of the first two ids end in "1234"; the third does not, so
        // it must not be in the result (nothing "later" is tried past an
        // ambiguous match, but the third item is a distractor at the same
        // kind, and must still be left out).
        match resolve_old("1234", &items, id_of, label_of) {
            Resolution::Ambiguous(candidates) => {
                assert_eq!(candidates.len(), 2);
                assert!(candidates.iter().any(|c| c.id == "10001234"));
                assert!(candidates.iter().any(|c| c.id == "20001234"));
            }
            other @ (Resolution::Found(_) | Resolution::NotFound(_)) => {
                panic!("expected Ambiguous, got a different resolution: {other:?}")
            }
        }
    }

    #[test]
    fn resolve_never_tries_a_suffix_shorter_than_four_characters() {
        let items = [Item {
            id: "0000abc",
            label: None,
        }];

        // "abc" is a three-character suffix of the only item's id, but is
        // too short to try as a suffix (kind four needs four or more) and
        // does not parse as a position either, so it is not found.
        match resolve_old("abc", &items, id_of, label_of) {
            Resolution::NotFound(candidates) => assert_eq!(candidates.len(), 1),
            other @ (Resolution::Found(_) | Resolution::Ambiguous(_)) => {
                panic!("expected NotFound, got a different resolution: {other:?}")
            }
        }
    }

    #[test]
    fn resolve_stops_at_label_even_when_an_ambiguous_label_match_would_also_match_by_suffix() {
        // Two items share the label "work", which is itself a valid
        // four-character suffix of a third item's id. If kind four (the
        // suffix) were ever reached, "work" would also match that third
        // item uniquely — but R10's label kind has already found two
        // matches by then, and stops the search as ambiguous rather than
        // falling through looking for the single suffix match.
        let items = [
            Item {
                id: "00000001",
                label: Some("work"),
            },
            Item {
                id: "00000002",
                label: Some("work"),
            },
            Item {
                id: "0000work",
                label: None,
            },
        ];

        match resolve_old("work", &items, id_of, label_of) {
            Resolution::Ambiguous(candidates) => assert_eq!(candidates.len(), 2),
            other @ (Resolution::Found(_) | Resolution::NotFound(_)) => {
                panic!("expected Ambiguous, got a different resolution: {other:?}")
            }
        }
    }

    #[test]
    fn resolve_reports_not_found_with_every_candidate_when_nothing_matches() {
        let items = [
            Item {
                id: "00000001",
                label: Some("logs"),
            },
            Item {
                id: "00000002",
                label: None,
            },
        ];

        match resolve_old("nonsense", &items, id_of, label_of) {
            Resolution::NotFound(candidates) => {
                assert_eq!(candidates.len(), 2);
                assert!(candidates.iter().any(|c| c.id == "00000001"));
                assert!(candidates.iter().any(|c| c.id == "00000002"));
            }
            other @ (Resolution::Found(_) | Resolution::Ambiguous(_)) => {
                panic!("expected NotFound, got a different resolution: {other:?}")
            }
        }
    }

    #[test]
    fn resolve_reports_ambiguous_with_only_the_matched_candidates_when_more_than_one_matches() {
        let items = [
            Item {
                id: "00000001",
                label: Some("logs"),
            },
            Item {
                id: "00000002",
                label: Some("logs"),
            },
            Item {
                id: "00000003",
                label: Some("errors"),
            },
        ];

        match resolve_old("logs", &items, id_of, label_of) {
            Resolution::Ambiguous(candidates) => {
                assert_eq!(candidates.len(), 2);
                assert!(
                    candidates
                        .iter()
                        .all(|c| c.label == Some("logs".to_string()))
                );
            }
            other @ (Resolution::Found(_) | Resolution::NotFound(_)) => {
                panic!("expected Ambiguous, got a different resolution: {other:?}")
            }
        }
    }

    // --- resolve_new (names-for-panes-nobody-named R2) -------------------
    //
    // Built fresh, not called through `Tree` yet (that is the next step in
    // this task) - these tests drive the per-part matcher directly, the
    // same `Item`/`ItemId`/`id_of`/`label_of` fixture `resolve_old`'s own
    // tests above already use, so kind 1 and kind 2's unchanged logic
    // needs no new fixture.

    #[test]
    fn resolve_new_matches_a_full_identifier_before_any_other_kind() {
        let items = [
            Item {
                id: "00000001",
                label: Some("00000001"), // same text as another item's id
            },
            Item {
                id: "00000002",
                label: None,
            },
        ];

        let id = found(resolve_new("00000002", &items, id_of, label_of));

        assert_eq!(id.0, "00000002");
    }

    #[test]
    fn resolve_new_matches_a_name_case_insensitively_when_no_identifier_matches() {
        let items = [
            Item {
                id: "00000001",
                label: Some("Logs"),
            },
            Item {
                id: "00000002",
                label: Some("errors"),
            },
        ];

        let id = found(resolve_new("logs", &items, id_of, label_of));

        assert_eq!(id.0, "00000001");
    }

    #[test]
    fn resolve_new_matches_by_position_when_the_part_is_under_eight_characters() {
        let items = [
            Item {
                id: "00000001",
                label: None,
            },
            Item {
                id: "00000002",
                label: None,
            },
        ];

        // "1234567" is seven characters: still a position.
        let id = found(resolve_new("2", &items, id_of, label_of));
        assert_eq!(id.0, "00000002");
    }

    #[test]
    fn resolve_new_never_tries_a_position_for_a_part_of_eight_or_more_characters() {
        // The R2/C1 case this requirement exists for: a fresh server's
        // first ten things mint as "00000000".."00000009" - eight
        // characters, every one a decimal digit, which could be read as
        // either a full id or (wrongly, without the guard) a position.
        // Neither item here is actually named "2", so if the guard did not
        // hold, position 2 (the second item) would be found; instead this
        // must be `NotFound`, proving the eight-character string was never
        // tried as a position at all.
        let items = [
            Item {
                id: "00000001",
                label: None,
            },
            Item {
                id: "00000002",
                label: None,
            },
        ];

        match resolve_new("00000009", &items, id_of, label_of) {
            Resolution::NotFound(_) => {}
            other @ (Resolution::Found(_) | Resolution::Ambiguous(_)) => {
                panic!("expected NotFound (never a position), got {other:?}")
            }
        }
    }

    #[test]
    fn resolve_new_matches_an_eight_character_part_as_a_full_identifier_when_one_matches() {
        // The other half of the same guard: an eight-character part is
        // still tried as kind 1 (and kind 2) - it is only kind 3 (position)
        // that is skipped for it.
        let items = [
            Item {
                id: "00000009",
                label: None,
            },
            Item {
                id: "00000002",
                label: None,
            },
        ];

        let id = found(resolve_new("00000009", &items, id_of, label_of));

        assert_eq!(id.0, "00000009");
    }

    #[test]
    fn resolve_new_has_no_fourth_kind_a_suffix_never_matches() {
        let items = [Item {
            id: "0000abcd",
            label: None,
        }];

        // "abcd" was `resolve_old`'s own suffix-kind example (four
        // characters, matching kind 4) - there is no kind 4 here, so it is
        // not a position (not all-digit) and not found at all.
        match resolve_new("abcd", &items, id_of, label_of) {
            Resolution::NotFound(candidates) => assert_eq!(candidates.len(), 1),
            other @ (Resolution::Found(_) | Resolution::Ambiguous(_)) => {
                panic!("expected NotFound, got a different resolution: {other:?}")
            }
        }
    }

    #[test]
    fn resolve_new_stops_at_name_before_ever_trying_position_even_when_they_point_elsewhere() {
        let items = [
            Item {
                id: "00000001",
                label: Some("2"), // never reachable as a label (all-digit
                                  // labels are refused by `label::
                                  // validate`), but this fixture builds
                                  // `Item`s directly, bypassing that
                                  // refusal, so the matcher's own order is
                                  // what is under test here, not the ban.
            },
            Item {
                id: "00000002",
                label: None,
            },
        ];

        // If kind 2 did not stop the search, "2" would also match kind 3
        // (position 2, the second item) - but kind 2 finds exactly one
        // name match first and returns it.
        let id = found(resolve_new("2", &items, id_of, label_of));

        assert_eq!(id.0, "00000001");
    }

    #[test]
    fn split_path_rejects_a_path_with_more_parts_than_the_maximum() {
        assert_eq!(
            split_path_old("a/b/c/d", 3),
            Err(Error::InvalidTargetPath("a/b/c/d".to_string()))
        );
    }

    #[test]
    fn split_path_rejects_an_empty_segment() {
        assert_eq!(
            split_path_old("a//b", 3),
            Err(Error::InvalidTargetPath("a//b".to_string()))
        );
        assert_eq!(
            split_path_old("/a", 3),
            Err(Error::InvalidTargetPath("/a".to_string()))
        );
        assert_eq!(
            split_path_old("a/", 3),
            Err(Error::InvalidTargetPath("a/".to_string()))
        );
        assert_eq!(
            split_path_old("", 3),
            Err(Error::InvalidTargetPath(String::new()))
        );
    }

    #[test]
    fn split_path_accepts_up_to_the_maximum_number_of_parts() {
        assert_eq!(split_path_old("a/b/c", 3), Ok(vec!["a", "b", "c"]));
        assert_eq!(split_path_old("pane", 3), Ok(vec!["pane"]));
    }

    #[test]
    fn tree_resolve_session_resolves_by_label_and_errors_when_ambiguous() {
        let mut tree = Tree::new();
        let first = tree.new_session(Some("work".to_string())).unwrap();
        let _second = tree.new_session(Some("play".to_string())).unwrap();

        assert_eq!(tree.resolve_session("work").unwrap(), first);
        assert_eq!(
            tree.resolve_session("nonsense"),
            Err(Error::TargetNotFound {
                part: "nonsense".to_string(),
                candidates: vec![
                    super::Candidate {
                        id: first.to_string(),
                        label: Some("work".to_string()),
                    },
                    super::Candidate {
                        id: tree.sessions()[1].id().to_string(),
                        label: Some("play".to_string()),
                    },
                ],
            })
        );
    }

    #[test]
    fn tree_resolve_client_resolves_by_full_id() {
        use steg_sdk::ClientKind;

        let mut tree = Tree::new();
        let first = tree.connect_client(ClientKind::App, None);
        let _second = tree.connect_client(ClientKind::Cli, None);

        assert_eq!(tree.resolve_client(&first.to_string()).unwrap(), first);
    }

    #[test]
    fn tree_resolve_client_resolves_by_label_ignoring_case() {
        use steg_sdk::ClientKind;

        let mut tree = Tree::new();
        let labelled = tree.connect_client(ClientKind::App, Some("work".to_string()));
        let _other = tree.connect_client(ClientKind::Cli, None);

        assert_eq!(tree.resolve_client("WORK").unwrap(), labelled);
    }

    #[test]
    fn tree_resolve_client_resolves_by_one_based_position() {
        use steg_sdk::ClientKind;

        let mut tree = Tree::new();
        let first = tree.connect_client(ClientKind::App, None);
        let second = tree.connect_client(ClientKind::Cli, None);

        assert_eq!(tree.resolve_client("1").unwrap(), first);
        assert_eq!(tree.resolve_client("2").unwrap(), second);
    }

    #[test]
    fn tree_resolve_client_no_longer_resolves_by_identifier_suffix() {
        // R11 (`names-for-panes-nobody-named`): the suffix kind is gone
        // for a client target, the moment this task's own code exists - a
        // client target is never path-shaped (an id, a label or a
        // position never contains `/`), so every client resolution goes
        // through `resolve_new` unconditionally, which has no suffix
        // kind at all. This is the regression evidence: the exact suffix
        // that `resolve_old`'s own kind 4 would have matched (this
        // module's test fixture used four characters, the suffix kind's
        // own minimum) no longer resolves a client, through the public
        // `Tree::resolve_client` entry point.
        use steg_sdk::ClientKind;

        let mut tree = Tree::new();
        let first = tree.connect_client(ClientKind::App, None);
        let _second = tree.connect_client(ClientKind::Cli, None);
        let suffix = &first.to_string()[4..];

        match tree.resolve_client(suffix) {
            Err(Error::TargetNotFound { .. }) => {}
            other => panic!("expected a suffix to no longer resolve (NotFound), got {other:?}"),
        }
    }

    #[test]
    fn tree_resolve_client_errors_when_ambiguous_and_when_not_found() {
        use steg_sdk::ClientKind;

        let mut tree = Tree::new();
        let first = tree.connect_client(ClientKind::App, Some("work".to_string()));
        let second = tree.connect_client(ClientKind::Cli, Some("work".to_string()));

        assert_eq!(
            tree.resolve_client("work"),
            Err(Error::TargetAmbiguous {
                part: "work".to_string(),
                candidates: vec![
                    super::Candidate {
                        id: first.to_string(),
                        label: Some("work".to_string()),
                    },
                    super::Candidate {
                        id: second.to_string(),
                        label: Some("work".to_string()),
                    },
                ],
            })
        );

        assert_eq!(
            tree.resolve_client("nonsense"),
            Err(Error::TargetNotFound {
                part: "nonsense".to_string(),
                candidates: vec![
                    super::Candidate {
                        id: first.to_string(),
                        label: Some("work".to_string()),
                    },
                    super::Candidate {
                        id: second.to_string(),
                        label: Some("work".to_string()),
                    },
                ],
            })
        );
    }

    #[test]
    fn session_resolve_tab_and_tab_resolve_pane_use_the_same_order() {
        let mut tree = Tree::new();
        let session_id = tree.new_session(None).unwrap();
        let second_tab = tree.new_tab(session_id, Some("logs".to_string())).unwrap();
        let session = tree.session(session_id).unwrap();

        assert_eq!(session.resolve_tab("logs").unwrap(), second_tab);
        assert_eq!(session.resolve_tab("2").unwrap(), second_tab);

        let tab = session.tab(second_tab).unwrap();
        let pane_id = tab.panes()[0].id();
        assert_eq!(tab.resolve_pane("1").unwrap(), pane_id);
    }

    #[test]
    fn resolve_tab_path_falls_back_to_the_default_session_when_the_session_part_is_left_out() {
        let mut tree = Tree::new();
        let session_id = tree.new_session(None).unwrap();
        let tab_id = tree.new_tab(session_id, Some("logs".to_string())).unwrap();

        assert_eq!(tree.resolve_tab_path("logs", session_id).unwrap(), tab_id);
    }

    #[test]
    fn resolve_tab_path_uses_an_explicit_session_part_over_the_default() {
        let mut tree = Tree::new();
        let other_session = tree.new_session(Some("other".to_string())).unwrap();
        let session_id = tree.new_session(Some("work".to_string())).unwrap();
        let tab_id = tree.new_tab(session_id, Some("logs".to_string())).unwrap();

        assert_eq!(
            tree.resolve_tab_path("work/logs", other_session).unwrap(),
            tab_id
        );
    }

    #[test]
    fn resolve_pane_path_falls_back_to_the_given_defaults_when_parts_are_left_out() {
        let mut tree = Tree::new();
        let session_id = tree.new_session(None).unwrap();
        let tab_id = tree.new_tab(session_id, None).unwrap();
        let first_pane = tree
            .session(session_id)
            .unwrap()
            .tab(tab_id)
            .unwrap()
            .panes()[0]
            .id();
        let pane_id = tree
            .split_pane(
                first_pane,
                steg_sdk::Direction::Right,
                steg_sdk::PaneKind::Terminal,
            )
            .unwrap();
        tree.session_mut(session_id)
            .unwrap()
            .tab_mut(tab_id)
            .unwrap()
            .pane_mut(pane_id)
            .unwrap()
            .set_label(Some("logs".to_string()))
            .unwrap();

        assert_eq!(
            tree.resolve_pane_path("logs", session_id, tab_id).unwrap(),
            pane_id
        );
    }

    #[test]
    fn resolve_pane_path_rejects_a_path_with_the_wrong_number_of_segments() {
        // `split_path` rejects the path before any id is looked up, so
        // the default session and tab given here need not exist.
        let tree = Tree::new();
        let dummy_session = steg_sdk::SessionId::from_raw(0);
        let dummy_tab = steg_sdk::TabId::from_raw(0);

        assert_eq!(
            tree.resolve_pane_path("a/b/c/d", dummy_session, dummy_tab),
            Err(Error::InvalidTargetPath("a/b/c/d".to_string()))
        );
    }

    // --- the old-vs-new split itself (this task's own regression) -------

    #[test]
    fn every_existing_slash_shaped_target_still_resolves_exactly_as_today() {
        // The task's own required regression test: with the old path
        // copied aside, untouched, every `/`-shaped target that resolved
        // before this task must still resolve to the same thing, through
        // the public entry points (not `_old` directly - this is what
        // actually proves the dispatching wrapper routes a
        // `/`-containing string to the old path, not merely that the
        // renamed function still works alone).
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let logs = tree.new_tab(work, Some("logs".to_string())).unwrap();
        let pane = tree.session(work).unwrap().tab(logs).unwrap().panes()[0].id();

        assert_eq!(tree.resolve_session("work").unwrap(), work);
        assert_eq!(tree.resolve_tab_path("work/logs", work).unwrap(), logs);
        assert_eq!(
            tree.resolve_pane_path("work/logs/1", work, logs).unwrap(),
            pane
        );

        // A client's own full id - never path-shaped either way (see this
        // module's own doc comment), unaffected by anything this task
        // adds, included here for completeness.
        use steg_sdk::ClientKind;
        let client = tree.connect_client(ClientKind::App, None);
        assert_eq!(tree.resolve_client(&client.to_string()).unwrap(), client);
    }

    #[test]
    fn a_target_containing_both_a_slash_and_a_colon_is_read_as_old_grammar() {
        // `work/2:1`: the `/`-check runs first, so this is read as one
        // `/`-separated path whose "tab" segment happens to be the
        // literal text "2:1" - today's own, unchanged `Session::
        // resolve_tab` simply fails to match anything named that
        // (`TargetNotFound`), never `InvalidTargetPath`, which only the
        // *new* grammar's own tab-part check could raise for an embedded
        // `:`. Nobody types this; nothing in the repository ever will
        // (the migration task's own job) - this proves it falls out of
        // the unchanged old path with no new case to handle, exactly as
        // this task's plan says.
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();

        match tree.resolve_tab_path("work/2:1", work) {
            Err(Error::TargetNotFound { part, .. }) => assert_eq!(part, "2:1"),
            other => panic!(
                "expected TargetNotFound for the old grammar's own tab segment, got {other:?}"
            ),
        }
    }

    // --- the `@` sigil (names-for-panes-nobody-named R3) -----------------

    #[test]
    fn a_sigil_marked_session_is_found_by_raw_id() {
        let mut tree = Tree::new();
        let _work = tree.new_session(Some("work".to_string())).unwrap();
        let play = tree.new_session(Some("play".to_string())).unwrap();

        let sigil = format!("@{:x}", play.into_raw());

        assert_eq!(tree.resolve_session(&sigil).unwrap(), play);
    }

    #[test]
    fn a_sigil_marked_client_is_found_by_raw_id() {
        use steg_sdk::ClientKind;
        let mut tree = Tree::new();
        let first = tree.connect_client(ClientKind::App, None);
        let _second = tree.connect_client(ClientKind::Cli, None);

        let sigil = format!("@{:x}", first.into_raw());

        assert_eq!(tree.resolve_client(&sigil).unwrap(), first);
    }

    #[test]
    fn a_sigil_marked_tab_with_no_prefix_is_found_anywhere_on_the_server_ignoring_context() {
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let work_tab = tree.session(work).unwrap().tabs()[0].id();
        let play = tree.new_session(Some("play".to_string())).unwrap();
        let play_tab = tree.session(play).unwrap().tabs()[0].id();

        let sigil = format!("@{:x}", play_tab.into_raw());

        // Context defaults to `work`'s own tab - the bare sigil must
        // still find `play_tab`, ignoring that default entirely.
        assert_eq!(tree.resolve_tab_path(&sigil, work).unwrap(), play_tab);
        let _ = work_tab;
    }

    #[test]
    fn a_sigil_marked_pane_with_no_prefix_is_found_anywhere_on_the_server_ignoring_context() {
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let work_tab = tree.session(work).unwrap().tabs()[0].id();
        let play = tree.new_session(Some("play".to_string())).unwrap();
        let play_tab = tree.session(play).unwrap().tabs()[0].id();
        let play_pane = tree.session(play).unwrap().tab(play_tab).unwrap().panes()[0].id();

        let sigil = format!("@{:x}", play_pane.into_raw());

        assert_eq!(
            tree.resolve_pane_path(&sigil, work, work_tab).unwrap(),
            play_pane
        );
    }

    #[test]
    fn a_malformed_sigil_is_not_found_never_invalid_target_path() {
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let work_tab = tree.session(work).unwrap().tabs()[0].id();

        for part in ["@zz", "@", "@-1"] {
            match tree.resolve_session(part) {
                Err(Error::TargetNotFound { .. }) => {}
                other => panic!("expected NotFound for {part:?}, got {other:?}"),
            }
            match tree.resolve_tab_path(part, work) {
                Err(Error::TargetNotFound { .. }) => {}
                other => panic!("expected NotFound for {part:?} (as a tab), got {other:?}"),
            }
            match tree.resolve_pane_path(part, work, work_tab) {
                Err(Error::TargetNotFound { .. }) => {}
                other => panic!("expected NotFound for {part:?} (as a pane), got {other:?}"),
            }
        }
    }

    /// Task 12, item 1: `@zz` (not valid hex), a bare `@` (nothing after
    /// the sigil) and `@-1` (a sign is never a hex digit) all fail to
    /// parse at all - the message says so, not the ordinary "matches
    /// nothing among 0 candidate(s)" a real, failed *search* gives (the
    /// sibling test right below proves that text is still exactly right
    /// for a sigil that *does* parse).
    #[test]
    fn a_malformed_sigil_says_the_identifier_could_not_be_read_not_merely_that_nothing_matched() {
        let mut tree = Tree::new();
        tree.new_session(Some("work".to_string())).unwrap();

        for part in ["@zz", "@", "@-1"] {
            let error = tree.resolve_session(part).unwrap_err();
            assert_eq!(
                error.to_string(),
                format!(
                    "the text after '@' in `{part}` is not hexadecimal, so it cannot be read \
                     as an identifier"
                )
            );
        }
    }

    /// The negative control, read the other way: a sigil whose own hex
    /// *does* parse, but names no session on the server, still gets the
    /// ordinary "matches nothing" text - the distinction is about whether
    /// parsing failed, not about the sigil form in general.
    #[test]
    fn a_sigil_of_valid_hex_that_matches_nothing_still_reports_the_ordinary_not_found_text() {
        let mut tree = Tree::new();
        tree.new_session(Some("work".to_string())).unwrap();

        let error = tree.resolve_session("@00000099").unwrap_err();
        assert_eq!(
            error.to_string(),
            "\"@00000099\" matches nothing among 0 candidate(s)"
        );
    }

    // --- a sigil behind an explicit prefix (decision 1, 2026-12-21) ------
    //
    // Overturning this plan's own first draft (which read a sigil as
    // scope-free regardless of any explicit prefix): a prefix must
    // itself resolve, *and* the thing the sigil names must be inside
    // what it resolved to - never found "anyway" just because the sigil
    // alone would have found it somewhere else on the server.

    #[test]
    fn a_sigil_marked_pane_behind_a_correct_explicit_session_and_tab_succeeds() {
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let logs = tree.new_tab(work, Some("logs".to_string())).unwrap();
        let default_tab = tree.session(work).unwrap().tabs()[0].id();
        let pane = tree.session(work).unwrap().tab(logs).unwrap().panes()[0].id();

        let target = format!("work:logs.@{:x}", pane.into_raw());

        assert_eq!(
            tree.resolve_pane_path(&target, work, default_tab).unwrap(),
            pane
        );
    }

    #[test]
    fn a_sigil_marked_pane_behind_a_correct_session_but_a_different_tab_is_not_found() {
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let _logs = tree.new_tab(work, Some("logs".to_string())).unwrap();
        let default_tab = tree.session(work).unwrap().tabs()[0].id();
        // `elsewhere_pane` is in `default_tab`, not `logs` - the sigil
        // alone would find it anywhere on the server, but the explicit
        // `logs` prefix above narrows the search to inside it.
        let elsewhere_pane = tree
            .session(work)
            .unwrap()
            .tab(default_tab)
            .unwrap()
            .panes()[0]
            .id();

        let target = format!("work:logs.@{:x}", elsewhere_pane.into_raw());

        match tree.resolve_pane_path(&target, work, default_tab) {
            Err(Error::TargetNotFound { .. }) => {}
            other => {
                panic!("expected NotFound (the pane is really in a different tab), got {other:?}")
            }
        }
    }

    #[test]
    fn a_sigil_marked_tab_behind_a_correct_session_but_a_different_session_is_not_found() {
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let play = tree.new_session(Some("play".to_string())).unwrap();
        let play_tab = tree.session(play).unwrap().tabs()[0].id();

        let target = format!("work:@{:x}", play_tab.into_raw());

        match tree.resolve_tab_path(&target, work) {
            Err(Error::TargetNotFound { .. }) => {}
            other => panic!(
                "expected NotFound (the tab is really in a different session), got {other:?}"
            ),
        }
    }

    #[test]
    fn a_sigil_marked_tab_behind_a_session_that_does_not_exist_fails_there() {
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let work_tab = tree.session(work).unwrap().tabs()[0].id();

        let target = format!("ghost:@{:x}", work_tab.into_raw());

        // "ghost" names no session, so `self.resolve_session("ghost")`
        // itself answers `TargetNotFound` (not `SessionNotFound`, which
        // is only ever raised once a session id has already resolved but
        // a lookup for it then fails) - the point under test is that this
        // refusal happens at all, before the sigil is ever tried, not
        // which of the kernel's two "no such session" variants it is.
        match tree.resolve_tab_path(&target, work) {
            Err(Error::TargetNotFound { part, .. }) => assert_eq!(part, "ghost"),
            other => panic!(
                "expected the bogus session to be refused before the sigil is ever tried, got {other:?}"
            ),
        }
    }

    #[test]
    fn a_sigil_marked_pane_behind_a_session_that_does_not_exist_fails_there() {
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let work_tab = tree.session(work).unwrap().tabs()[0].id();
        let pane = tree.session(work).unwrap().tab(work_tab).unwrap().panes()[0].id();

        // The sigil alone (`@pane`) would find `pane` immediately - the
        // bogus explicit "ghost" session must still be refused first,
        // never silently ignored in favour of the scope-free lookup.
        let target = format!("ghost:{work_tab}.@{:x}", pane.into_raw());

        match tree.resolve_pane_path(&target, work, work_tab) {
            Err(Error::TargetNotFound { part, .. }) => assert_eq!(part, "ghost"),
            other => panic!(
                "expected the bogus session to be refused before the sigil is ever tried, got {other:?}"
            ),
        }
    }

    // --- the bare-name fallback (names-for-panes-nobody-named R6) -------

    #[test]
    fn a_bare_pane_name_is_found_anywhere_on_the_server() {
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let work_tab = tree.session(work).unwrap().tabs()[0].id();
        let play = tree.new_session(Some("play".to_string())).unwrap();
        let play_tab = tree.session(play).unwrap().tabs()[0].id();
        let labelled_pane = tree.session(play).unwrap().tab(play_tab).unwrap().panes()[0].id();
        tree.session_mut(play)
            .unwrap()
            .tab_mut(play_tab)
            .unwrap()
            .pane_mut(labelled_pane)
            .unwrap()
            .set_label(Some("quirky-hopper".to_string()))
            .unwrap();

        assert_eq!(
            tree.resolve_pane_path("quirky-hopper", work, work_tab)
                .unwrap(),
            labelled_pane
        );
    }

    #[test]
    fn an_explicit_tab_prefix_narrows_the_name_search_and_does_not_fall_back() {
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let logs = tree.new_tab(work, Some("logs".to_string())).unwrap();
        // "quirky-hopper" is really in `work`'s own *first* (default)
        // tab, not `logs`.
        let default_tab = tree.session(work).unwrap().tabs()[0].id();
        let pane = tree
            .session(work)
            .unwrap()
            .tab(default_tab)
            .unwrap()
            .panes()[0]
            .id();
        tree.session_mut(work)
            .unwrap()
            .tab_mut(default_tab)
            .unwrap()
            .pane_mut(pane)
            .unwrap()
            .set_label(Some("quirky-hopper".to_string()))
            .unwrap();

        match tree.resolve_pane_path("work:logs.quirky-hopper", work, default_tab) {
            Err(Error::TargetNotFound { .. }) => {}
            other => panic!(
                "expected NotFound (quirky-hopper is really in a different tab), got {other:?}"
            ),
        }

        // The bare name, with no prefix at all, still finds it (C3: only
        // an explicit prefix narrows; nothing before the name's own part
        // searches the whole server).
        assert_eq!(
            tree.resolve_pane_path("quirky-hopper", work, default_tab)
                .unwrap(),
            pane
        );
        let _ = logs;
    }

    #[test]
    fn an_empty_leading_dot_reads_the_same_as_a_bare_name() {
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let work_tab = tree.session(work).unwrap().tabs()[0].id();
        let play = tree.new_session(Some("play".to_string())).unwrap();
        let play_tab = tree.session(play).unwrap().tabs()[0].id();
        let pane = tree.session(play).unwrap().tab(play_tab).unwrap().panes()[0].id();
        tree.session_mut(play)
            .unwrap()
            .tab_mut(play_tab)
            .unwrap()
            .pane_mut(pane)
            .unwrap()
            .set_label(Some("quirky-hopper".to_string()))
            .unwrap();

        assert_eq!(
            tree.resolve_pane_path(".quirky-hopper", work, work_tab)
                .unwrap(),
            pane
        );
    }

    #[test]
    fn resolve_pane_path_never_tries_the_r6_fallback_for_an_all_digit_part() {
        // No real pane can ever have an all-digit current name
        // (`label::validate` bans an all-digit label, and `name::mint`
        // never produces one), so this forces one directly, bypassing
        // the mint, to prove the exclusion really lives in the caller
        // (`resolve_pane_path_new` skips the fallback outright for a
        // digit-shaped part), not merely that nothing was ever there to
        // find.
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let work_tab = tree.session(work).unwrap().tabs()[0].id();
        let play = tree.new_session(Some("play".to_string())).unwrap();
        let play_tab = tree.session(play).unwrap().tabs()[0].id();
        let digit_named = tree.session(play).unwrap().tab(play_tab).unwrap().panes()[0].id();
        tree.session_mut(play)
            .unwrap()
            .tab_mut(play_tab)
            .unwrap()
            .pane_mut(digit_named)
            .unwrap()
            .set_generated_name("7".to_string());

        // `resolve_pane_by_name_anywhere` itself has no digit exclusion
        // at all - it would find this pane if ever asked.
        assert_eq!(
            tree.resolve_pane_by_name_anywhere("7").unwrap(),
            digit_named
        );

        // But the caller never asks it for a bare, all-digit pane part:
        // "7" is tried only as a position in `work`'s own default tab
        // (which has no seventh pane), never as a name search of the
        // whole server - if the fallback ever ran here, it would
        // succeed (as the assertion above just proved), so `NotFound`
        // below is what shows it never ran.
        match tree.resolve_pane_path("7", work, work_tab) {
            Err(Error::TargetNotFound { .. }) => {}
            other => {
                panic!("expected NotFound from the ordinary position attempt alone, got {other:?}")
            }
        }
    }

    // --- a connection with no context at all (review of this task's own
    // pull request: R3 and R6 must not be refused before the kernel is
    // even asked, since a scope-free sigil or a bare name needs no
    // session or tab from context at all) -------------------------------

    #[test]
    fn a_sigil_marked_pane_with_no_prefix_resolves_with_no_context_at_all() {
        let mut tree = Tree::new();
        let _work = tree.new_session(Some("work".to_string())).unwrap();
        let play = tree.new_session(Some("play".to_string())).unwrap();
        let play_tab = tree.session(play).unwrap().tabs()[0].id();
        let play_pane = tree.session(play).unwrap().tab(play_tab).unwrap().panes()[0].id();

        let sigil = format!("@{:x}", play_pane.into_raw());

        assert_eq!(
            tree.resolve_pane_path_new(&sigil, None, None).unwrap(),
            play_pane
        );
    }

    #[test]
    fn a_sigil_marked_tab_with_no_prefix_resolves_with_no_context_at_all() {
        let mut tree = Tree::new();
        let play = tree.new_session(Some("play".to_string())).unwrap();
        let play_tab = tree.session(play).unwrap().tabs()[0].id();

        let sigil = format!("@{:x}", play_tab.into_raw());

        assert_eq!(tree.resolve_tab_path_new(&sigil, None).unwrap(), play_tab);
    }

    #[test]
    fn a_bare_pane_name_resolves_with_no_context_at_all() {
        let mut tree = Tree::new();
        let play = tree.new_session(Some("play".to_string())).unwrap();
        let play_tab = tree.session(play).unwrap().tabs()[0].id();
        let pane = tree.session(play).unwrap().tab(play_tab).unwrap().panes()[0].id();
        tree.set_pane_label(pane, Some("quirky-hopper".to_string()))
            .unwrap();

        assert_eq!(
            tree.resolve_pane_path_new("quirky-hopper", None, None)
                .unwrap(),
            pane
        );
    }

    #[test]
    fn a_bare_name_that_matches_nothing_is_not_found_not_incomplete_even_with_no_context() {
        let tree = Tree::new();

        match tree.resolve_pane_path_new("nonsense", None, None) {
            Err(Error::TargetNotFound { .. }) => {}
            other => panic!("expected TargetNotFound (not IncompleteTarget), got {other:?}"),
        }
    }

    #[test]
    fn a_bare_position_still_needs_a_tab_with_no_context_at_all() {
        // Unlike a name, a position has no whole-server fallback (R6 is
        // never tried for an all-digit part) - this one genuinely has
        // nothing left to try once there is no tab to scope it to.
        let tree = Tree::new();

        match tree.resolve_pane_path_new("2", None, None) {
            Err(Error::IncompleteTarget { part, needs }) => {
                assert_eq!(part, "2");
                assert_eq!(needs, "tab");
            }
            other => panic!("expected IncompleteTarget naming \"tab\", got {other:?}"),
        }
    }

    #[test]
    fn an_explicit_tab_part_with_no_session_in_context_needs_a_session() {
        // The reverse case: a tab *was* given, so there is nothing left
        // unresolved about which tab to search - only which session it
        // lives in.
        let tree = Tree::new();

        match tree.resolve_pane_path_new("2.1", None, None) {
            Err(Error::IncompleteTarget { part, needs }) => {
                assert_eq!(part, "2.1");
                assert_eq!(needs, "session");
            }
            other => panic!("expected IncompleteTarget naming \"session\", got {other:?}"),
        }
    }

    #[test]
    fn a_bare_tab_name_still_needs_a_session_with_no_context_at_all() {
        // Tabs have no R6-equivalent fallback (Q6: generated names are
        // panes only) - an ordinary tab name always needs a session.
        let tree = Tree::new();

        match tree.resolve_tab_path_new("logs", None) {
            Err(Error::IncompleteTarget { part, needs }) => {
                assert_eq!(part, "logs");
                assert_eq!(needs, "session");
            }
            other => panic!("expected IncompleteTarget naming \"session\", got {other:?}"),
        }
    }

    #[test]
    fn a_malformed_target_reaches_invalid_target_path_regardless_of_context() {
        // `a::b` - the pane part ends up containing a `:` - must refuse
        // as `InvalidTargetPath` before any context decision is even
        // reached, with no context and with a real one alike.
        let mut tree = Tree::new();
        let work = tree.new_session(None).unwrap();
        let work_tab = tree.session(work).unwrap().tabs()[0].id();

        assert_eq!(
            tree.resolve_pane_path_new("a::b", None, None),
            Err(Error::InvalidTargetPath("a::b".to_string()))
        );
        assert_eq!(
            tree.resolve_pane_path_new("a::b", Some(work), Some(work_tab)),
            Err(Error::InvalidTargetPath("a::b".to_string()))
        );
    }

    #[test]
    fn every_context_optional_case_behaves_as_before_when_context_is_present() {
        // The regression this whole change must not break: every one of
        // the no-context cases above still resolves, or still fails the
        // same way, once a real session and tab are given instead of
        // `None` - `Tree::resolve_pane_path`/`resolve_tab_path` (the
        // concrete-`SessionId`/`TabId` convenience wrapper every other
        // test in this module already uses) wrap theirs in `Some` before
        // calling straight through to these same functions.
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let work_tab = tree.session(work).unwrap().tabs()[0].id();
        let pane = tree.session(work).unwrap().tab(work_tab).unwrap().panes()[0].id();

        assert_eq!(tree.resolve_pane_path("1", work, work_tab).unwrap(), pane);
        match tree.resolve_pane_path("nonsense", work, work_tab) {
            Err(Error::TargetNotFound { part, candidates }) => {
                assert_eq!(part, "nonsense");
                assert_eq!(candidates.len(), 1);
                assert_eq!(candidates[0].id, pane.to_string());
            }
            other => panic!("expected TargetNotFound, got {other:?}"),
        }
    }

    // --- resolve_pane_by_name_anywhere's own Ambiguous branch (review of
    // this task's own pull request) --------------------------------------

    #[test]
    fn resolve_pane_by_name_anywhere_answers_ambiguous_if_the_uniqueness_guarantee_is_ever_broken()
    {
        // R4/R7's own uniqueness guarantee should make two panes sharing
        // a current name unreachable in practice - forced here directly,
        // bypassing both the mint and the label-collision check (neither
        // of which this function itself enforces), to prove the
        // `Ambiguous` arm answers correctly rather than guessing if that
        // guarantee is ever actually broken.
        let mut tree = Tree::new();
        let work = tree.new_session(None).unwrap();
        let work_tab = tree.session(work).unwrap().tabs()[0].id();
        let first = tree.session(work).unwrap().tab(work_tab).unwrap().panes()[0].id();
        let second = tree
            .split_pane(
                first,
                steg_sdk::Direction::Right,
                steg_sdk::PaneKind::Terminal,
            )
            .unwrap();
        tree.session_mut(work)
            .unwrap()
            .tab_mut(work_tab)
            .unwrap()
            .pane_mut(first)
            .unwrap()
            .set_generated_name("quirky-hopper".to_string());
        tree.session_mut(work)
            .unwrap()
            .tab_mut(work_tab)
            .unwrap()
            .pane_mut(second)
            .unwrap()
            .set_generated_name("quirky-hopper".to_string());

        match tree.resolve_pane_by_name_anywhere("quirky-hopper") {
            Err(Error::TargetAmbiguous { part, candidates }) => {
                assert_eq!(part, "quirky-hopper");
                assert_eq!(candidates.len(), 2);
            }
            other => panic!("expected TargetAmbiguous, got {other:?}"),
        }
    }

    // --- an unmarked identifier-shaped part stays scoped (review, second
    // round): R3's scope-free reading is for the *marked* `@` form only -
    // an unmarked part of eight or more hex digits (`"0000000d"`, every
    // bit as identifier-shaped as an all-decimal `"00000004"`) must never
    // reach R6's whole-server name search, since no label or generated
    // name can ever have that shape either. -----------------------------

    /// Splits `pane` repeatedly, in the same tab, until one of the new
    /// panes this mints has an id containing a hexadecimal *letter* -
    /// `Ids`'s shared counter starts at 0, so a fresh tree's first ten
    /// things are all-decimal; a letter first appears at raw value
    /// `10` (`0x0a`). Minting for real, rather than constructing a
    /// `PaneId` directly, so the returned id actually names something in
    /// `tree` - the found/not-found tests below need a real pane, not a
    /// fabricated id that happens to look right.
    fn split_until_a_hex_letter_pane_id(
        tree: &mut Tree,
        pane: steg_sdk::PaneId,
    ) -> steg_sdk::PaneId {
        for _ in 0..32 {
            let new_id = tree
                .split_pane(
                    pane,
                    steg_sdk::Direction::Right,
                    steg_sdk::PaneKind::Terminal,
                )
                .unwrap();
            if new_id
                .to_string()
                .chars()
                .any(|c| c.is_ascii_hexdigit() && !c.is_ascii_digit())
            {
                return new_id;
            }
        }
        panic!("32 splits minted no hex-letter id - Ids's own counter must have changed shape");
    }

    /// A session with two tabs: `home` (its own first, default tab, one
    /// plain pane) and `logs` (a second tab, with one all-decimal pane
    /// and one hex-letter pane, both minted for real). Returns `(tree,
    /// session, home_tab, home_pane, logs_tab, logs_decimal_pane,
    /// logs_hex_pane)`.
    fn tree_with_decimal_and_hex_letter_panes() -> (
        Tree,
        steg_sdk::SessionId,
        steg_sdk::TabId,
        steg_sdk::PaneId,
        steg_sdk::TabId,
        steg_sdk::PaneId,
        steg_sdk::PaneId,
    ) {
        let mut tree = Tree::new();
        let session = tree.new_session(None).unwrap();
        let home_tab = tree.session(session).unwrap().tabs()[0].id();
        let home_pane = tree
            .session(session)
            .unwrap()
            .tab(home_tab)
            .unwrap()
            .panes()[0]
            .id();
        let logs_tab = tree.new_tab(session, Some("logs".to_string())).unwrap();
        let logs_decimal_pane = tree
            .session(session)
            .unwrap()
            .tab(logs_tab)
            .unwrap()
            .panes()[0]
            .id();
        let logs_hex_pane = split_until_a_hex_letter_pane_id(&mut tree, logs_decimal_pane);
        (
            tree,
            session,
            home_tab,
            home_pane,
            logs_tab,
            logs_decimal_pane,
            logs_hex_pane,
        )
    }

    #[test]
    fn both_identifier_shapes_need_a_tab_with_no_context_at_all() {
        let (tree, _session, _home_tab, _home_pane, _logs_tab, decimal_pane, hex_pane) =
            tree_with_decimal_and_hex_letter_panes();

        for pane in [decimal_pane, hex_pane] {
            let part = pane.to_string();
            match tree.resolve_pane_path_new(&part, None, None) {
                Err(Error::IncompleteTarget { part: got, needs }) => {
                    assert_eq!(got, part);
                    assert_eq!(needs, "tab");
                }
                other => {
                    panic!("expected IncompleteTarget naming \"tab\" for {part:?}, got {other:?}")
                }
            }
        }
    }

    #[test]
    fn both_identifier_shapes_need_a_tab_with_a_session_but_no_tab_in_context() {
        let (tree, session, _home_tab, _home_pane, _logs_tab, decimal_pane, hex_pane) =
            tree_with_decimal_and_hex_letter_panes();

        for pane in [decimal_pane, hex_pane] {
            let part = pane.to_string();
            match tree.resolve_pane_path_new(&part, Some(session), None) {
                Err(Error::IncompleteTarget { part: got, needs }) => {
                    assert_eq!(got, part);
                    assert_eq!(needs, "tab");
                }
                other => {
                    panic!("expected IncompleteTarget naming \"tab\" for {part:?}, got {other:?}")
                }
            }
        }
    }

    #[test]
    fn both_identifier_shapes_are_found_when_the_pane_is_in_the_scoped_tab() {
        let (tree, session, _home_tab, _home_pane, logs_tab, decimal_pane, hex_pane) =
            tree_with_decimal_and_hex_letter_panes();

        for pane in [decimal_pane, hex_pane] {
            let part = pane.to_string();
            assert_eq!(
                tree.resolve_pane_path_new(&part, Some(session), Some(logs_tab))
                    .unwrap(),
                pane,
                "part {part:?}"
            );
        }
    }

    #[test]
    fn both_identifier_shapes_are_truthfully_not_found_when_the_pane_is_in_another_tab() {
        // The bug this fix closes: before it, the hex-letter shape
        // (`!chars().all(ascii_digit)`) was wrongly eligible for R6's
        // whole-server search, so it reported "matches nothing among 0
        // candidate(s)" - the *name* search's own, always-empty
        // candidate list - instead of the *scoped* search's real one
        // (`home`'s own single pane, below). Both shapes must now agree:
        // scoped, and honest about what was actually searched.
        let (tree, session, home_tab, home_pane, _logs_tab, decimal_pane, hex_pane) =
            tree_with_decimal_and_hex_letter_panes();

        for pane in [decimal_pane, hex_pane] {
            let part = pane.to_string();
            match tree.resolve_pane_path_new(&part, Some(session), Some(home_tab)) {
                Err(Error::TargetNotFound {
                    part: got,
                    candidates,
                }) => {
                    assert_eq!(got, part);
                    assert_eq!(
                        candidates.len(),
                        1,
                        "part {part:?} should report home's own one pane as the only candidate \
                         actually searched, never the name search's own (always empty) one"
                    );
                    assert_eq!(candidates[0].id, home_pane.to_string());
                }
                other => {
                    panic!("expected TargetNotFound scoped to home, got {other:?} for {part:?}")
                }
            }
        }
    }

    #[test]
    fn a_seven_character_hex_letter_part_is_not_identifier_shaped_and_honestly_not_found() {
        // Seven characters, including a letter: not all-digit (not a
        // position) and not eight long (not identifier-shaped) - still
        // eligible for R6's name search, which honestly finds nothing,
        // since nothing is named this.
        let tree = Tree::new();

        match tree.resolve_pane_path_new("abcdef1", None, None) {
            Err(Error::TargetNotFound { part, candidates }) => {
                assert_eq!(part, "abcdef1");
                assert_eq!(candidates, Vec::new());
            }
            other => panic!("expected TargetNotFound (the name search ran), got {other:?}"),
        }
    }

    #[test]
    fn looks_like_a_full_identifier_matches_label_validates_own_boundary() {
        // The one function both `label::validate` and this eligibility
        // check now share - proven directly against the same boundary
        // `label.rs`'s own tests already prove for `validate`.
        assert!(!crate::label::looks_like_a_full_identifier("deadbee")); // 7
        assert!(crate::label::looks_like_a_full_identifier("deadbeef")); // 8
        assert!(crate::label::looks_like_a_full_identifier("deadbeef0")); // 9
        assert!(!crate::label::looks_like_a_full_identifier("0000000g")); // not hex
    }

    // --- R2 (a-marked-id-stays-within-its-own-prefix): a session-only
    // prefix on a pane target never consults the caller's own context,
    // for any kind of pane part it can hold -----------------------------

    /// A session `work` with two tabs - `home` (its own first, default
    /// tab, one plain pane) and `logs` (a second tab holding the pane
    /// every test below tracks, called `target`, left unlabelled so
    /// `Pane::name` is its own generated name) - beside a sibling session
    /// `other`, with one tab of its own. Returns `(tree, work, home_tab,
    /// logs_tab, target, other, other_tab)`.
    fn tree_with_a_session_only_prefix_target() -> (
        Tree,
        steg_sdk::SessionId,
        steg_sdk::TabId,
        steg_sdk::TabId,
        steg_sdk::PaneId,
        steg_sdk::SessionId,
        steg_sdk::TabId,
    ) {
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let home_tab = tree.session(work).unwrap().tabs()[0].id();
        let logs_tab = tree.new_tab(work, Some("logs".to_string())).unwrap();
        let target = tree.session(work).unwrap().tab(logs_tab).unwrap().panes()[0].id();
        let other = tree.new_session(Some("other".to_string())).unwrap();
        let other_tab = tree.session(other).unwrap().tabs()[0].id();
        (tree, work, home_tab, logs_tab, target, other, other_tab)
    }

    /// The four pane-part kinds a session-only prefix can carry - a
    /// marked identifier, `target`'s own generated name, its full id
    /// string unmarked, and a position - the same four kinds R2's own
    /// table names, in order.
    fn four_pane_part_kinds(
        tree: &Tree,
        work: steg_sdk::SessionId,
        logs_tab: steg_sdk::TabId,
        target: steg_sdk::PaneId,
    ) -> [String; 4] {
        let name = tree
            .session(work)
            .unwrap()
            .tab(logs_tab)
            .unwrap()
            .pane(target)
            .unwrap()
            .name()
            .to_string();
        [
            format!("@{:x}", target.into_raw()),
            name,
            target.to_string(),
            "1".to_string(),
        ]
    }

    /// Asserts all four pane-part kinds against `work:<part>`, under one
    /// context shape: the first three `Found(target)`, the fourth
    /// `Error::IncompleteTarget` naming `"tab"` - independently, per
    /// kind, so one kind's failure does not hide another's.
    fn assert_a_session_only_prefix_ignores_context(
        tree: &Tree,
        work: steg_sdk::SessionId,
        logs_tab: steg_sdk::TabId,
        target: steg_sdk::PaneId,
        default_session: Option<steg_sdk::SessionId>,
        default_tab: Option<steg_sdk::TabId>,
    ) {
        for part in four_pane_part_kinds(tree, work, logs_tab, target) {
            let path = format!("work:{part}");
            let result = tree.resolve_pane_path_new(&path, default_session, default_tab);
            if part == "1" {
                match result {
                    Err(Error::IncompleteTarget { part: got, needs }) => {
                        assert_eq!(got, part);
                        assert_eq!(needs, "tab");
                    }
                    other => panic!(
                        "expected IncompleteTarget naming \"tab\" for {path:?}, got {other:?}"
                    ),
                }
            } else {
                assert_eq!(result.unwrap(), target, "path {path:?}");
            }
        }
    }

    #[test]
    fn a_session_only_prefix_ignores_context_when_the_context_tab_holds_the_pane() {
        let (tree, work, _home_tab, logs_tab, target, _other, _other_tab) =
            tree_with_a_session_only_prefix_target();
        assert_a_session_only_prefix_ignores_context(
            &tree,
            work,
            logs_tab,
            target,
            Some(work),
            Some(logs_tab),
        );
    }

    #[test]
    fn a_session_only_prefix_ignores_context_when_the_context_tab_is_a_different_one() {
        let (tree, work, home_tab, logs_tab, target, _other, _other_tab) =
            tree_with_a_session_only_prefix_target();
        assert_a_session_only_prefix_ignores_context(
            &tree,
            work,
            logs_tab,
            target,
            Some(work),
            Some(home_tab),
        );
    }

    #[test]
    fn a_session_only_prefix_ignores_context_when_the_context_tab_belongs_to_another_session() {
        let (tree, work, _home_tab, logs_tab, target, other, other_tab) =
            tree_with_a_session_only_prefix_target();
        assert_a_session_only_prefix_ignores_context(
            &tree,
            work,
            logs_tab,
            target,
            Some(other),
            Some(other_tab),
        );
    }

    #[test]
    fn a_session_only_prefix_ignores_context_when_there_is_no_context_at_all() {
        let (tree, work, _home_tab, logs_tab, target, _other, _other_tab) =
            tree_with_a_session_only_prefix_target();
        assert_a_session_only_prefix_ignores_context(&tree, work, logs_tab, target, None, None);
    }

    #[test]
    fn a_session_only_prefix_name_and_identifier_searches_report_honest_not_found_and_ambiguous() {
        let (mut tree, work, home_tab, logs_tab, target, _other, _other_tab) =
            tree_with_a_session_only_prefix_target();

        match tree.resolve_pane_path_new("work:nonsense", Some(work), Some(logs_tab)) {
            Err(Error::TargetNotFound { part, candidates }) => {
                assert_eq!(part, "nonsense");
                assert_eq!(candidates, Vec::new());
            }
            other => panic!("expected TargetNotFound, got {other:?}"),
        }

        // Forced directly, bypassing both the mint and the label-collision
        // check (neither of which `resolve_pane_within_session` itself
        // enforces) - the same way
        // `resolve_pane_by_name_anywhere_answers_ambiguous_if_the_
        // uniqueness_guarantee_is_ever_broken` already forces its own
        // collision, above.
        let target_name = tree
            .session(work)
            .unwrap()
            .tab(logs_tab)
            .unwrap()
            .pane(target)
            .unwrap()
            .name()
            .to_string();
        let home_pane = tree.session(work).unwrap().tab(home_tab).unwrap().panes()[0].id();
        tree.session_mut(work)
            .unwrap()
            .tab_mut(home_tab)
            .unwrap()
            .pane_mut(home_pane)
            .unwrap()
            .set_generated_name(target_name.clone());

        let ambiguous_target = format!("work:{target_name}");
        match tree.resolve_pane_path_new(&ambiguous_target, Some(work), Some(logs_tab)) {
            Err(Error::TargetAmbiguous { part, candidates }) => {
                assert_eq!(part, target_name);
                assert_eq!(candidates.len(), 2);
            }
            other => panic!("expected TargetAmbiguous, got {other:?}"),
        }

        // "0000000a" (raw 10): identifier-shaped, and named by nothing -
        // the fixture above mints only raw ids 0 through 7.
        match tree.resolve_pane_path_new("work:0000000a", Some(work), Some(logs_tab)) {
            Err(Error::TargetNotFound { part, candidates }) => {
                assert_eq!(part, "0000000a");
                assert_eq!(candidates, Vec::new());
            }
            other => panic!("expected TargetNotFound, got {other:?}"),
        }
    }

    #[test]
    fn a_session_only_prefix_with_an_empty_leading_tab_separator_reads_the_same_as_no_separator() {
        let (tree, work, _home_tab, logs_tab, _target, _other, _other_tab) =
            tree_with_a_session_only_prefix_target();

        match tree.resolve_pane_path_new("work:.1", Some(work), Some(logs_tab)) {
            Err(Error::IncompleteTarget { part, needs }) => {
                assert_eq!(part, "1");
                assert_eq!(needs, "tab");
            }
            other => panic!("expected IncompleteTarget naming \"tab\", got {other:?}"),
        }
    }

    // --- R8: `steg://local/` (`names-for-panes-nobody-named` task 10) ---

    /// One tree exercising every row of the partial-target table (Q11,
    /// `intent/names-for-panes-nobody-named/spec.md`): session `work` (the
    /// only session, so also session position 1); its first tab left
    /// unlabelled (tab position 1 of `work`); a second tab `logs` (tab
    /// position 2); `logs`'s own first pane labelled `quirky-hopper` (pane
    /// position 1 of `logs`) - the one pane five of the nine rows below
    /// each reach a different way, by label, never by whatever name
    /// `DefaultRandom` would otherwise have minted it (`name.rs`'s own
    /// word lists have no "hopper" noun at all, so this label can never
    /// collide with a generated one here). A client labelled `primary`
    /// stands in for the tenth, non-table round trip this task's own
    /// "through each of the four entry points at least once" still needs,
    /// since no row of the table is a client target.
    fn tree_for_the_partial_target_table() -> (
        Tree,
        steg_sdk::SessionId,
        steg_sdk::TabId,
        steg_sdk::TabId,
        steg_sdk::PaneId,
        steg_sdk::ClientId,
    ) {
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let home_tab = tree.session(work).unwrap().tabs()[0].id();
        let logs_tab = tree.new_tab(work, Some("logs".to_string())).unwrap();
        let pane = tree.session(work).unwrap().tab(logs_tab).unwrap().panes()[0].id();
        tree.session_mut(work)
            .unwrap()
            .tab_mut(logs_tab)
            .unwrap()
            .pane_mut(pane)
            .unwrap()
            .set_label(Some("quirky-hopper".to_string()))
            .unwrap();
        let client = tree.connect_client(steg_sdk::ClientKind::Cli, Some("primary".to_string()));
        (tree, work, home_tab, logs_tab, pane, client)
    }

    /// A second tree, kept separate from the one above, for the one row
    /// (a pane position in the *current* tab) that needs a second pane at
    /// position 2 of a tab the other fixture has no spare slot for
    /// without disturbing the ids every other row's assertions depend on.
    fn tree_with_a_second_pane_at_position_two()
    -> (Tree, steg_sdk::SessionId, steg_sdk::TabId, steg_sdk::PaneId) {
        let mut tree = Tree::new();
        let work = tree.new_session(Some("work".to_string())).unwrap();
        let home_tab = tree.session(work).unwrap().tabs()[0].id();
        let first_pane = tree.session(work).unwrap().tab(home_tab).unwrap().panes()[0].id();
        let second_pane = tree
            .split_pane(
                first_pane,
                steg_sdk::Direction::Right,
                steg_sdk::PaneKind::Terminal,
            )
            .unwrap();
        (tree, work, home_tab, second_pane)
    }

    /// Row 1: `work`, a session, full stop - through [`Tree::
    /// resolve_session`].
    #[test]
    fn steg_scheme_round_trips_a_session_target() {
        let (tree, work, ..) = tree_for_the_partial_target_table();

        assert_eq!(tree.resolve_session("steg://local/work").unwrap(), work);
        assert_eq!(
            tree.resolve_session("steg://local/work").unwrap(),
            tree.resolve_session("work").unwrap()
        );
    }

    /// Row 2: `logs` or `2`, the tab, in the current session (context) -
    /// through [`Tree::resolve_tab_path`].
    #[test]
    fn steg_scheme_round_trips_a_tab_target_by_name_or_position() {
        let (tree, work, _home_tab, logs_tab, ..) = tree_for_the_partial_target_table();

        for bare in ["logs", "2"] {
            let wrapped = format!("steg://local/{bare}");
            assert_eq!(tree.resolve_tab_path(&wrapped, work).unwrap(), logs_tab);
            assert_eq!(
                tree.resolve_tab_path(&wrapped, work).unwrap(),
                tree.resolve_tab_path(bare, work).unwrap()
            );
        }
    }

    /// Row 3: `:2`, the same as `2` - through [`Tree::resolve_tab_path`].
    #[test]
    fn steg_scheme_round_trips_a_tab_target_with_an_empty_leading_separator() {
        let (tree, work, _home_tab, logs_tab, ..) = tree_for_the_partial_target_table();
        let wrapped = "steg://local/:2";

        assert_eq!(tree.resolve_tab_path(wrapped, work).unwrap(), logs_tab);
        assert_eq!(
            tree.resolve_tab_path(wrapped, work).unwrap(),
            tree.resolve_tab_path(":2", work).unwrap()
        );
    }

    /// Row 4: `work:logs`, session `work`, tab `logs`, both explicit -
    /// through [`Tree::resolve_tab_path`]. The default given is never
    /// consulted (an explicit session part is given), so it need not even
    /// exist - the same reasoning `resolve_pane_path_rejects_a_path_with_
    /// the_wrong_number_of_segments`, above, already relies on.
    #[test]
    fn steg_scheme_round_trips_a_fully_explicit_tab_target() {
        let (tree, _work, _home_tab, logs_tab, ..) = tree_for_the_partial_target_table();
        let never_consulted = steg_sdk::SessionId::from_raw(999);
        let wrapped = "steg://local/work:logs";

        assert_eq!(
            tree.resolve_tab_path(wrapped, never_consulted).unwrap(),
            logs_tab
        );
        assert_eq!(
            tree.resolve_tab_path(wrapped, never_consulted).unwrap(),
            tree.resolve_tab_path("work:logs", never_consulted).unwrap()
        );
    }

    /// Row 5: `quirky-hopper`, the pane named that, anywhere on the server
    /// (R6) - through [`Tree::resolve_pane_path`]. The given defaults are
    /// real (`work`/`home_tab`), not dummies: the ordinary, scoped attempt
    /// against them is still tried first and fails honestly, which is what
    /// lets the fallback this row actually proves run at all - a default
    /// that does not exist would fail with `SessionNotFound` before ever
    /// reaching it.
    #[test]
    fn steg_scheme_round_trips_a_bare_pane_name_anywhere_on_the_server() {
        let (tree, work, home_tab, _logs_tab, pane, _client) = tree_for_the_partial_target_table();
        let wrapped = "steg://local/quirky-hopper";

        assert_eq!(
            tree.resolve_pane_path(wrapped, work, home_tab).unwrap(),
            pane
        );
        assert_eq!(
            tree.resolve_pane_path(wrapped, work, home_tab).unwrap(),
            tree.resolve_pane_path("quirky-hopper", work, home_tab)
                .unwrap()
        );
    }

    /// Row 6: `2` or `.2`, pane position 2 in the current tab (context) -
    /// through [`Tree::resolve_pane_path`].
    #[test]
    fn steg_scheme_round_trips_a_pane_position_in_the_current_tab() {
        let (tree, work, home_tab, second_pane) = tree_with_a_second_pane_at_position_two();

        for bare in ["2", ".2"] {
            let wrapped = format!("steg://local/{bare}");
            assert_eq!(
                tree.resolve_pane_path(&wrapped, work, home_tab).unwrap(),
                second_pane
            );
            assert_eq!(
                tree.resolve_pane_path(&wrapped, work, home_tab).unwrap(),
                tree.resolve_pane_path(bare, work, home_tab).unwrap()
            );
        }
    }

    /// Row 7: `2.1`, tab 2 (current session, context), pane 1 of it -
    /// through [`Tree::resolve_pane_path`]. The tab part is explicit, so
    /// the default tab given is never consulted and need not exist.
    #[test]
    fn steg_scheme_round_trips_a_tab_and_pane_position_pair() {
        let (tree, work, _home_tab, _logs_tab, pane, _client) = tree_for_the_partial_target_table();
        let never_consulted = steg_sdk::TabId::from_raw(999);
        let wrapped = "steg://local/2.1";

        assert_eq!(
            tree.resolve_pane_path(wrapped, work, never_consulted)
                .unwrap(),
            pane
        );
        assert_eq!(
            tree.resolve_pane_path(wrapped, work, never_consulted)
                .unwrap(),
            tree.resolve_pane_path("2.1", work, never_consulted)
                .unwrap()
        );
    }

    /// Row 8: `1:2.1`, session 1, tab 2, pane 1, fully explicit - through
    /// [`Tree::resolve_pane_path`]. Both defaults given are never
    /// consulted and need not exist.
    #[test]
    fn steg_scheme_round_trips_a_fully_explicit_pane_target_by_position() {
        let (tree, _work, _home_tab, _logs_tab, pane, _client) =
            tree_for_the_partial_target_table();
        let never_consulted_session = steg_sdk::SessionId::from_raw(999);
        let never_consulted_tab = steg_sdk::TabId::from_raw(999);
        let wrapped = "steg://local/1:2.1";

        assert_eq!(
            tree.resolve_pane_path(wrapped, never_consulted_session, never_consulted_tab)
                .unwrap(),
            pane
        );
        assert_eq!(
            tree.resolve_pane_path(wrapped, never_consulted_session, never_consulted_tab)
                .unwrap(),
            tree.resolve_pane_path("1:2.1", never_consulted_session, never_consulted_tab)
                .unwrap()
        );
    }

    /// Row 9: `work:logs.quirky-hopper`, session `work`, tab `logs`, the
    /// pane named that *within* it - through [`Tree::resolve_pane_path`].
    /// Both defaults given are never consulted and need not exist.
    #[test]
    fn steg_scheme_round_trips_a_fully_explicit_pane_target_by_name() {
        let (tree, _work, _home_tab, _logs_tab, pane, _client) =
            tree_for_the_partial_target_table();
        let never_consulted_session = steg_sdk::SessionId::from_raw(999);
        let never_consulted_tab = steg_sdk::TabId::from_raw(999);
        let wrapped = "steg://local/work:logs.quirky-hopper";

        assert_eq!(
            tree.resolve_pane_path(wrapped, never_consulted_session, never_consulted_tab)
                .unwrap(),
            pane
        );
        assert_eq!(
            tree.resolve_pane_path(wrapped, never_consulted_session, never_consulted_tab)
                .unwrap(),
            tree.resolve_pane_path(
                "work:logs.quirky-hopper",
                never_consulted_session,
                never_consulted_tab
            )
            .unwrap()
        );
    }

    /// Not one of the table's own nine rows - a client target, through
    /// [`Tree::resolve_client`], the fourth entry point the table itself
    /// never reaches (R11: a client is named like anything else, with no
    /// generated name of its own).
    #[test]
    fn steg_scheme_round_trips_a_client_target() {
        let (tree, .., client) = tree_for_the_partial_target_table();
        let wrapped = "steg://local/primary";

        assert_eq!(tree.resolve_client(wrapped).unwrap(), client);
        assert_eq!(
            tree.resolve_client(wrapped).unwrap(),
            tree.resolve_client("primary").unwrap()
        );
    }

    /// A target with no `steg://local/` prefix at all is completely
    /// unaffected: the strip is a no-op, for a target under either
    /// grammar, an already-sigil-marked one, and the empty string.
    #[test]
    fn strip_local_scheme_is_a_no_op_with_no_prefix() {
        for s in [
            "work",
            "work:logs.quirky-hopper",
            "1:2.1",
            "@1a2b",
            "work/logs",
            "",
        ] {
            assert_eq!(strip_local_scheme(s), s);
        }
    }

    /// A malformed scheme - the wrong host, or one slash short of
    /// `steg://` - is read as literal target text, not specially
    /// rejected: R8's own words reserve only the one host, `local`, and
    /// name no dedicated error for anything else. Tried through [`Tree::
    /// resolve_session`]; the same literal-prefix check gates all four
    /// entry points identically, so one is enough to prove the shape.
    #[test]
    fn a_malformed_scheme_is_read_as_literal_target_text_not_specially_rejected() {
        let (tree, ..) = tree_for_the_partial_target_table();

        for malformed in ["steg://other-host/work", "steg:/local/work"] {
            match tree.resolve_session(malformed) {
                Err(Error::TargetNotFound { part, .. }) => assert_eq!(part, malformed),
                other => panic!(
                    "expected a malformed scheme to be read as literal text and fail \
                     NotFound, got {other:?}"
                ),
            }
        }
    }

    /// [`is_old_grammar`] (`crates/server/src/dispatch/lookup.rs`'s
    /// `resolve_tab_str`/`resolve_pane_str`, and `crates/server/src/
    /// connection.rs::parse_target_pane_id`, each call this in place of
    /// their own `contains('/')` check, review of task 10's own pull
    /// request): old-grammar unwrapped; new-grammar unwrapped; the same
    /// new-grammar target wrapped (the whole point - the scheme's own
    /// three `/` characters must not flip this); and a wrapped payload
    /// that itself contains `/`, read as old grammar too.
    ///
    /// That last case is always either malformed, or a genuine old-
    /// grammar target someone wrapped anyway: R8's own words wrap "the
    /// same tmux-style string R1 through R3 define", which never
    /// contains `/`, but the old, `/`-joined grammar (doc-2 section 4)
    /// is still live, so nothing stops a caller from wrapping one of
    /// *those* instead. **Correction, review of this task's own pull
    /// request, second round**: an earlier version of this comment said
    /// nothing downstream treated this differently because of it -
    /// false. `resolve_tab_str`/`resolve_pane_str`'s own `segments_
    /// exactly` counted the wrapper's three slashes along with the
    /// payload's own, so a wrapped old-grammar target (e.g.
    /// `steg://local/logs/quirky-hopper`) was misread as having far
    /// more segments than its bare equivalent, and resolved with a
    /// synthesised default instead of correctly requiring one. Fixed by
    /// [`old_grammar_has_exactly`], which strips first, the same as
    /// this function does.
    #[test]
    fn is_old_grammar_strips_the_scheme_before_checking_for_a_slash() {
        assert!(is_old_grammar("work/logs"));
        assert!(!is_old_grammar("work:logs.pane"));
        assert!(!is_old_grammar("steg://local/work:logs.pane"));
        assert!(is_old_grammar("steg://local/a/b"));
    }

    /// [`old_grammar_has_exactly`]: the wrapped and bare forms of the
    /// same old-grammar target count the same number of segments - the
    /// defect this function itself fixes (review of task 10's own pull
    /// request, second round): a wrapped target's three literal `/`
    /// characters must not be counted alongside its own payload's.
    #[test]
    fn old_grammar_has_exactly_strips_the_scheme_before_counting_segments() {
        assert!(old_grammar_has_exactly("logs/quirky-hopper", 2));
        assert!(old_grammar_has_exactly(
            "steg://local/logs/quirky-hopper",
            2
        ));
        assert!(!old_grammar_has_exactly(
            "steg://local/logs/quirky-hopper",
            1
        ));
        assert!(!old_grammar_has_exactly("work/logs/quirky-hopper", 2));
        // "/b" is two `/`-split parts (`["", "b"]`), the right count but
        // with an empty one - never a real target, refused the same way
        // `segments_exactly` always did.
        assert!(!old_grammar_has_exactly("/b", 2));
    }
}
