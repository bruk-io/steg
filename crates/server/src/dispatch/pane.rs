//! The `pane` noun's dispatch arms (doc-2 section 8).

use steg_kernel::{Error, Moment, Pane, Tree};
use steg_sdk::{
    ApiError, Direction, ErrorCode, FindPosition, MAX_FIND_TEXT, PaneKind, PaneRecord, Program,
    ProgramStatus, Request, RowId, Size,
};

use super::outcome::Outcome;
use super::{
    Context, bad_request, find_tab, map_kernel_error, param_bool, param_present, param_str,
    param_u64, resolve_pane_str, target_pane, target_tab,
};

/// Every `pane.*` method this module matches on, checked against
/// `description().methods` by `mod.rs`'s own completeness test.
pub(super) const HANDLED: &[(&str, &str)] = &[
    ("pane", "list"),
    ("pane", "show"),
    ("pane", "split"),
    ("pane", "close"),
    ("pane", "start"),
    ("pane", "move"),
    ("pane", "set"),
    ("pane", "unset"),
    ("pane", "focus"),
    ("pane", "resize"),
    ("pane", "swap"),
    ("pane", "send"),
    ("pane", "capture"),
    ("pane", "page"),
    ("pane", "find"),
];

pub(super) fn dispatch(
    tree: &mut Tree,
    context: &Context,
    request: &Request,
    verb: &str,
    now: Moment,
) -> Result<Outcome, ApiError> {
    match verb {
        "list" => list(tree, context, request, now),
        "show" => show(tree, context, request, now),
        "split" => split(tree, context, request),
        "close" => close(tree, context, request),
        "start" => start(tree, context, request),
        "move" => move_(tree, context, request),
        "set" => set(tree, context, request),
        "unset" => unset(tree, context, request),
        "focus" => focus(tree, context, request),
        "resize" => resize(tree, context, request),
        "swap" => swap(tree, context, request),
        "send" => send(tree, context, request),
        "capture" => capture(tree, context, request),
        "page" => page(tree, context, request),
        "find" => find(tree, context, request),
        _ => unreachable!("HANDLED names every verb this match covers"),
    }
}

/// The description's four direction words, parsed back to
/// [`Direction`] — `validate` already restricted a present `direction` to
/// this closed set, so the fallback arm is unreachable, not a possible
/// `BadRequest`.
fn parse_direction(word: &str) -> Direction {
    match word {
        "left" => Direction::Left,
        "right" => Direction::Right,
        "up" => Direction::Up,
        "down" => Direction::Down,
        _ => unreachable!("validate already restricted direction to this closed set"),
    }
}

/// Builds the `PaneRecord` for `pane`, in the tab `tab_id` names, as of
/// `now` (AC #2; TASK-1.89) - pure, since `Program`/`ProgramStatus`/
/// `Status` already live on the kernel's own `Pane`
/// (`crates/kernel/src/pane.rs`), not behind a `PaneHandle`. `size` is
/// `None` whenever the tab holds no declared size yet (R91) -
/// `pane_size` below reads `Tree::tab_layout`/`Tab::size` the same way
/// `tab::record_for` reads `tab_layout` for `TabRecord.layout`.
pub(super) fn record_for(
    tree: &Tree,
    tab_id: steg_sdk::TabId,
    pane: &Pane,
    now: Moment,
) -> PaneRecord {
    PaneRecord {
        id: pane.id(),
        label: pane.label().map(str::to_string),
        title: title_of(tree, pane),
        kind: pane.kind(),
        cwd: pane.cwd().unwrap_or_default().to_string(),
        program: pane.program().map(program_text).unwrap_or_default(),
        exit_code: match pane.program_status() {
            Some(ProgramStatus::Ended { exit_code }) => Some(exit_code),
            _ => None,
        },
        program_status: pane.program_status().map(status_text),
        status: pane.status(now),
        size: pane_size(tree, tab_id, pane.id()),
        name: pane.name().to_string(),
        // Needs the live panes, which this is not given: `Runtime` fills it in.
        blocks_close: None,
        restored: Some(pane.restored()),
        scrollback_limit: u32::try_from(pane.scrollback_limit()).ok(),
    }
}

/// What a pane is showing: what is in front in it, or else its own program, a login shell by its
/// name ("zsh"). A record and `pane.title_changed` both say this, so the two agree.
pub(crate) fn title_of(tree: &Tree, pane: &Pane) -> Option<String> {
    let own = |program: &Program| match program {
        Program::Shell { .. } => tree.shell_name().to_owned(),
        Program::Command { .. } => program_text(program),
    };
    pane.title()
        .map(str::to_owned)
        .or_else(|| pane.program().map(own))
}

/// A pane's own effective terminal size in whole cells
/// (`a-window-to-work-in` task 28): its own declared size
/// (`Tree::declare_pane_size`) when a client has declared one directly,
/// else its ratio share of its tab's own declared size when that exists,
/// else `None` - reads `Tree::tab_sizes_now`'s own per-leaf resolution
/// directly, rather than re-deriving the ratio-only half of it here a
/// second time (this function's own pre-task-28 shape, which bypassed a
/// pane's own declaration entirely - found and fixed while building this
/// task, since `pane.show`/`pane.list` are exactly how a client reads
/// back the size it just declared).
fn pane_size(tree: &Tree, tab_id: steg_sdk::TabId, pane_id: steg_sdk::PaneId) -> Option<Size> {
    tree.tab_sizes_now(tab_id)?
        .panes
        .into_iter()
        .find(|(id, _)| *id == pane_id)
        .and_then(|(_, size)| size)
}

/// `pane.show` (AC #2): one pane, in full, through [`record_for`].
fn show(
    tree: &Tree,
    context: &Context,
    request: &Request,
    now: Moment,
) -> Result<Outcome, ApiError> {
    let id = target_pane(tree, context, request)?;
    let tab_id = tree
        .tab_of_pane(id)
        .ok_or_else(|| map_kernel_error(Error::PaneNotFound(id)))?;
    let pane = find_tab(tree, tab_id)
        .and_then(|tab| tab.pane(id))
        .ok_or_else(|| map_kernel_error(Error::PaneNotFound(id)))?;

    Ok(Outcome::PaneRecord(record_for(tree, tab_id, pane, now)))
}

/// `pane.list` (AC #1): every pane of a tab, in R112's order, each through
/// [`record_for`].
fn list(
    tree: &Tree,
    context: &Context,
    request: &Request,
    now: Moment,
) -> Result<Outcome, ApiError> {
    let tab_id = target_tab(tree, context, request)?;
    let tab = find_tab(tree, tab_id).ok_or_else(|| map_kernel_error(Error::TabNotFound(tab_id)))?;
    let records = tab
        .panes()
        .iter()
        .map(|pane| record_for(tree, tab_id, pane, now))
        .collect();
    Ok(Outcome::PaneRecords(records))
}

/// `pane.show`'s `program` field, as a short word a person reads: the
/// kind (`Program` itself only ever means one of these two things; no
/// wildcard arm, so a third kind fails this to build, same reasoning
/// `Pane::kind`'s own doc gives), never the whole `Program` value's debug
/// form. "shell" is how a client tells a login shell from a command
/// (`crates/app/src/closing.rs`); which shell it is, [`title_of`] says.
fn program_text(program: &Program) -> String {
    match program {
        Program::Shell { .. } => "shell".to_string(),
        Program::Command { argv, .. } => argv.join(" "),
    }
}

/// `pane.show`'s `status` field, as a plain word - `ProgramStatus`'s own
/// serde form is a tagged JSON shape (`"running"` or `{"ended":{...}}`),
/// not the plain `ValueKind::Text` the description declares, so this is
/// its own, smaller rendering rather than reusing serde here.
fn status_text(status: ProgramStatus) -> String {
    match status {
        ProgramStatus::Running => "running".to_string(),
        ProgramStatus::Ended { .. } => "ended".to_string(),
    }
}

fn split(tree: &mut Tree, context: &Context, request: &Request) -> Result<Outcome, ApiError> {
    let target = target_pane(tree, context, request)?;

    let direction = param_str(request, "direction").map_or(Direction::Right, parse_direction);
    let focus = param_bool(request, "focus").unwrap_or(true);

    let tab_id = tree
        .tab_of_pane(target)
        .ok_or_else(|| map_kernel_error(Error::PaneNotFound(target)))?;
    // Captured before `split_pane` unconditionally makes the new pane
    // current in its tab (R115), so a `--no-focus` call can put it back.
    let tab = find_tab(tree, tab_id).expect("tab_of_pane just found this tab");
    let (previous_current, previous_fill) = (tab.current(), tab.fill());

    let new_pane = tree
        .split_pane(target, direction, PaneKind::Terminal)
        .map_err(map_kernel_error)?;

    if let Some(label) = param_str(request, "label") {
        let labelled = tree
            .set_pane_label(new_pane, Some(label.to_string()))
            .map_err(map_kernel_error);
        if let Err(error) = labelled {
            // A rejected label (doc-2 section 4: the widened bans in
            // `label.rs`, or a collision with another pane's current name,
            // R7) must not leave the split half-done - the pane this call
            // minted is closed again, and the tab's current pane restored
            // to what it was before the split, so the caller's
            // `BadRequest` is paired with a tree that looks exactly as it
            // did before this call, not with a pane nobody asked to keep.
            tree.close_pane(new_pane)
                .expect("the pane this call just split is still in the tree");
            tree.set_tab_current_pane(tab_id, previous_current)
                .expect("the tab this call just split from still holds its previous pane");
            if let Some(filled) = previous_fill {
                tree.fill_pane(filled)
                    .expect("the filled pane was in the tree before this split");
            }
            return Err(error);
        }
    }

    if !focus {
        tree.set_tab_current_pane(tab_id, previous_current)
            .map_err(map_kernel_error)?;
    }

    Ok(Outcome::Pane(new_pane))
}

/// `pane.close`: closes the pane, touching nothing else. The refusal this
/// arm used to run itself (while the pane's own program is running and
/// `--force` was not given, `ErrorCode::ProgramRunning`) moved to
/// `Runtime::close_and_dispatch` (closing-an-idle-pane/02) - the only
/// place `pane.close`/`tab.close`/`session.close` are ever reached from,
/// and the only one with a live `PaneHandle` to ask a shell pane whether
/// it has a foreground job (R1/R2): this function's own signature, like
/// `send`'s below, has no way to reach one at all. By the time this runs,
/// either `--force` was given or `close_and_dispatch`'s own check has
/// already let the close through - the kernel's own tree has no notion of
/// a still-running OS process either way, only of a pane that exists or
/// does not. Actually ending a running program is still
/// `Runtime::close_and_dispatch`'s own job (TASK-1.78 §5), and it happens
/// *after* this call returns, not before - once the kernel has reported
/// what the close removed, under the same lock, the caller pops that
/// pane's handle and asks it to end, outside the lock.
fn close(tree: &mut Tree, context: &Context, request: &Request) -> Result<Outcome, ApiError> {
    let id = target_pane(tree, context, request)?;
    let closed = tree.close_pane(id).map_err(map_kernel_error)?;
    Ok(Outcome::PaneClosed(closed))
}

/// `pane.move`: moves `pane` into another tab, by `--direction`'s own
/// default when none is given (doc-2 section 8 names no direction field
/// for this method). If `pane` was its own tab's last, `move_pane_to_tab`
/// cascades the same way `close_pane` does (R94) - closing the source tab
/// and, if that tab was the session's last, the source session too.
/// `Outcome::PaneMoved` carries that cascade out so `Runtime`'s own
/// `move_and_dispatch` can emit `tab.closed`/`session.closed` from it,
/// same reason and same shape as `pane.close`/`tab.close` (TASK-1.46,
/// found one review round later on this method).
fn move_(tree: &mut Tree, context: &Context, request: &Request) -> Result<Outcome, ApiError> {
    let pane = target_pane(tree, context, request)?;
    let to = param_str(request, "to").ok_or_else(|| bad_request("needs to"))?;
    let target_tab = super::resolve_tab_str(tree, context, to)?;
    // The description carries no direction for `pane.move` (doc-2 section
    // 8: only `target` and `to`); `Tree::move_pane_to_tab` needs one to
    // place the pane within the target tab. `Direction::Right` is this
    // dispatch's own default - appending at the end of the target tab -
    // documented here since the description gives no way for a caller to
    // ask for anything else.
    let moved = tree
        .move_pane_to_tab(pane, target_tab, Direction::Right)
        .map_err(map_kernel_error)?;
    Ok(Outcome::PaneMoved(moved))
}

fn set(tree: &mut Tree, context: &Context, request: &Request) -> Result<Outcome, ApiError> {
    let id = target_pane(tree, context, request)?;
    if let Some(label) = param_str(request, "label") {
        tree.set_pane_label(id, Some(label.to_string()))
            .map_err(map_kernel_error)?;
    }
    if let Some(zoomed) = param_bool(request, "zoomed") {
        if zoomed {
            tree.fill_pane(id).map_err(map_kernel_error)?;
        } else {
            unfill(tree, id)?;
        }
    }
    Ok(Outcome::Nothing)
}

fn unset(tree: &mut Tree, context: &Context, request: &Request) -> Result<Outcome, ApiError> {
    let id = target_pane(tree, context, request)?;
    if param_bool(request, "label") == Some(true) {
        tree.set_pane_label(id, None).map_err(map_kernel_error)?;
    }
    if param_bool(request, "zoomed") == Some(true) {
        unfill(tree, id)?;
    }
    if param_bool(request, "status") == Some(true) {
        tree.acknowledge_pane(id).map_err(map_kernel_error)?;
    }
    Ok(Outcome::Nothing)
}

/// Clears a pane's fill, given only the pane (not its tab) — `Tree::unfill_pane`
/// takes a `TabId`, so this looks the tab up first (`Tree::tab_of_pane`).
fn unfill(tree: &mut Tree, pane: steg_sdk::PaneId) -> Result<(), ApiError> {
    let tab_id = tree
        .tab_of_pane(pane)
        .ok_or_else(|| map_kernel_error(Error::PaneNotFound(pane)))?;
    tree.unfill_pane(tab_id).map_err(map_kernel_error)
}

/// `pane.resize`: moves the border on `direction`'s side of the pane by `by` cells of its tab's
/// own size, which stops at the smallest pane rather than failing.
fn resize(tree: &mut Tree, context: &Context, request: &Request) -> Result<Outcome, ApiError> {
    let pane = target_pane(tree, context, request)?;
    let direction = param_str(request, "direction")
        .map(parse_direction)
        .ok_or_else(|| bad_request("needs direction"))?;
    let by = request
        .params
        .get("by")
        .and_then(serde_json::Value::as_i64)
        .ok_or_else(|| bad_request("needs by, a whole number of cells"))?;
    tree.resize_pane_by(pane, direction, by)
        .map_err(map_kernel_error)?;
    Ok(Outcome::Nothing)
}

fn focus(tree: &mut Tree, context: &Context, request: &Request) -> Result<Outcome, ApiError> {
    let pane = target_pane(tree, context, request)?;
    match param_str(request, "direction") {
        Some(word) => {
            let direction = parse_direction(word);
            let wrap = param_bool(request, "wrap").unwrap_or(false);
            // doc-2 section 4: at the edge, with nothing to wrap to
            // either, focus does not move and this still exits 0 - never
            // an error, so `FocusMove::Edge` is not matched separately.
            tree.focus_direction(pane, direction, wrap)
                .map_err(map_kernel_error)?;
        }
        None => {
            tree.focus_pane(pane).map_err(map_kernel_error)?;
        }
    }
    Ok(Outcome::Nothing)
}

fn swap(tree: &mut Tree, context: &Context, request: &Request) -> Result<Outcome, ApiError> {
    let pane = target_pane(tree, context, request)?;
    let with = param_str(request, "with").ok_or_else(|| bad_request("needs with"))?;
    let other = resolve_pane_str(tree, context, with)?;
    tree.swap_panes(pane, other).map_err(map_kernel_error)?;
    Ok(Outcome::Nothing)
}

/// `pane.send`'s pure, I/O-free half (TASK-1.90, AC #1): resolves the
/// target, refuses `text` and `key` given together (doc-2: "`--text`
/// together with `--key` is bad usage") and neither given, and refuses
/// `ErrorCode::ProgramNotRunning` when nothing is running in the target
/// (doc-2: "`pane send` refuses a pane with no running program, with
/// status 1") - the same shape `close`'s own `ProgramRunning` refusal
/// already uses, over the same `any_pane_running` helper. The real
/// delivery - building the bytes from `text`/`key` and handing them to
/// the pane's own worker - is `Runtime::send_and_dispatch`'s job
/// (`crates/server/src/runtime/input.rs`): this function's own
/// signature, like every other dispatch arm's, has no way to reach a
/// `PaneHandle` at all (TASK-1.89's own finding, still true).
///
/// A restored pane is refused with `ErrorCode::PaneRestored` unless `force` is given
/// (`restore-layout-after-restart` R13).
fn send(tree: &Tree, context: &Context, request: &Request) -> Result<Outcome, ApiError> {
    let pane = target_pane(tree, context, request)?;
    match (param_str(request, "text"), param_str(request, "key")) {
        (Some(_), Some(_)) => return Err(bad_request("send either text or a key, not both")),
        (None, None) => return Err(bad_request("nothing to send: give text or a key")),
        (Some(_), None) | (None, Some(_)) => {}
    }
    if !super::any_pane_running(tree, &[pane]) {
        return Err(super::program_not_running());
    }
    let restored = tree
        .tab_of_pane(pane)
        .and_then(|tab| find_tab(tree, tab))
        .and_then(|tab| tab.pane(pane))
        .is_some_and(Pane::restored);
    if restored && !param_bool(request, "force").unwrap_or(false) {
        return Err(ApiError::new(
            ErrorCode::PaneRestored,
            "the pane was restored, and the program that was in it before has ended: \
             nothing was sent; use --force to send anyway",
        ));
    }
    Ok(Outcome::Nothing)
}

/// `pane.capture`'s pure, I/O-free half (TASK-1.139): resolves the
/// target, nothing else. Deliberately **no** `any_pane_running` check,
/// unlike `send`'s own refusal above: doc-2 section 6 is explicit that a
/// pane whose program has already ended still has a screen and
/// scrollback that can be captured - the method's own description
/// (`crates/sdk/src/description/methods/pane.rs`) already reflects this,
/// with no `ProgramNotRunning` in its `errors:` list. The real work -
/// reading the terminal on the pane's own worker thread and rendering it
/// to text - is `Runtime::capture_and_dispatch`'s job
/// (`crates/server/src/runtime/input.rs`), the same structural reason
/// `send`'s own doc gives: this function's signature has no way to reach
/// a `PaneHandle` at all. Its own `Outcome::Nothing` is discarded by that
/// wrapper, exactly as `send`'s is - a caller that reaches `dispatch::
/// dispatch` directly for `"pane.capture"` (bypassing `Runtime`) answers
/// `Null`, never the real text, the same "built, but only reachable
/// through `Runtime` for its real effect" status `pane.attach`/`pane.
/// detach`/`tab.declare-size` already have.
fn capture(tree: &Tree, context: &Context, request: &Request) -> Result<Outcome, ApiError> {
    target_pane(tree, context, request)?;
    Ok(Outcome::Nothing)
}

/// `pane.page`'s pure, I/O-free half (this intent's own task 04): resolves
/// the target, nothing else - the real read needs a `PaneHandle` this
/// function's signature can't reach, the same structural reason
/// [`capture`]'s own doc gives above. Its own `Outcome::Nothing` is
/// discarded by `Runtime::page_and_dispatch`
/// (`crates/server/src/runtime/input.rs`), exactly as `capture`'s is.
fn page(tree: &Tree, context: &Context, request: &Request) -> Result<Outcome, ApiError> {
    target_pane(tree, context, request)?;
    Ok(Outcome::Nothing)
}

/// `pane.start`'s half that needs no pane: the target, and that the run is a number.
/// `Runtime::run_again` does the rest, and does not come here.
fn start(tree: &Tree, context: &Context, request: &Request) -> Result<Outcome, ApiError> {
    target_pane(tree, context, request)?;
    start_request(request)?;
    Ok(Outcome::Nothing)
}

/// The run a `pane.start` request names, if it names one.
///
/// # Errors
///
/// [`ErrorCode::BadRequest`](steg_sdk::ErrorCode::BadRequest) for a number no run can have.
pub(crate) fn start_request(request: &Request) -> Result<Option<u64>, ApiError> {
    if !param_present(request, "run") {
        return Ok(None);
    }
    match param_u64(request, "run") {
        Some(run) if run > 0 => Ok(Some(run)),
        _ => Err(bad_request(
            "run must be 1 or more: runs are counted from 1",
        )),
    }
}

/// `pane.find`'s half that needs no pane: the target, and that what is asked is well formed.
/// `Runtime::find_and_dispatch` does the search, as `page_and_dispatch` does the reading.
fn find(tree: &Tree, context: &Context, request: &Request) -> Result<Outcome, ApiError> {
    target_pane(tree, context, request)?;
    find_request(request)?;
    Ok(Outcome::Nothing)
}

/// What a `pane.find` request asks: the text, and where to search before.
///
/// # Errors
///
/// [`ErrorCode::BadRequest`](steg_sdk::ErrorCode::BadRequest) for a text that is empty or too
/// long, a position with a part missing, or a number out of range.
pub(crate) fn find_request(request: &Request) -> Result<(&str, Option<FindPosition>), ApiError> {
    let text = param_str(request, "text").unwrap_or_default();
    // Stops counting at the limit: the text can be as long as a frame.
    let length = text.chars().take(MAX_FIND_TEXT + 1).count();
    if length == 0 || length > MAX_FIND_TEXT {
        return Err(bad_request(format!(
            "text must be between 1 and {MAX_FIND_TEXT} characters"
        )));
    }
    let given = ["epoch", "offset", "column"].map(|name| param_present(request, name));
    if given == [false; 3] {
        return Ok((text, None));
    }
    if given != [true; 3] {
        return Err(bad_request(
            "epoch, offset and column name one position: give all three or none",
        ));
    }
    let number = |name: &str| {
        param_u64(request, name).ok_or_else(|| {
            bad_request(format!(
                "{name} must be a non-negative integer that fits a u64"
            ))
        })
    };
    let row = RowId {
        epoch: number("epoch")?,
        offset: number("offset")?,
    };
    let column = u16::try_from(number("column")?)
        .map_err(|_| bad_request(format!("column must be between 0 and {}", u16::MAX)))?;
    Ok((text, Some(FindPosition { row, column })))
}
