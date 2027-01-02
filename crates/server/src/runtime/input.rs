//! Input and declared size (TASK-1.131 seam: "input and declared size").

use std::time::{Duration, Instant};

use steg_kernel::{Moment, SizeChanged};
use steg_sdk::{
    ApiError, ClientId, Description, ErrorCode, MAX_PAGE_ROWS, MAX_PAYLOAD, Page, PaneId, Request,
    Response, Rgb, RowId, Size, ThemeColours, validate,
};

use super::attach::map_pane_error;
use super::{Runtime, State};
use crate::dispatch::{self, Context};
use crate::pane::{CAPTURE_TIMEOUT, FIND_TIMEOUT, PAGE_TIMEOUT, SendInput};
use crate::program_input::Intake;

impl Runtime {
    /// `pane.send` (TASK-1.90, AC #1): validates and resolves the target
    /// through `dispatch::dispatch_raw`'s own pure, I/O-free arm
    /// (`dispatch::pane::send`), under the lock, then - only on success -
    /// delivers the bytes to the pane's own worker. The same shape as
    /// `start_and_dispatch`/`close_and_dispatch`/`move_and_dispatch`, for
    /// the same reason they exist: `pane.send` has no kernel-tree effect
    /// at all (unlike those three), only a `PaneHandle` effect dispatch's
    /// own `&mut Tree` signature can never reach - `dispatch_raw`'s role
    /// here is purely the validation/refusal half (target resolution,
    /// `text`-and-`key`-together, `ProgramNotRunning`).
    ///
    /// The answer says whether the pane's thread took the input, which is waited for with the
    /// lock released. A restored pane stays restored unless it was taken: one refused, dropped
    /// or not known to have been taken still needs `--force`.
    pub(super) fn send_and_dispatch(
        &self,
        description: &Description,
        context: &Context,
        request: &Request,
    ) -> Response {
        self.send_within(description, context, request, CAPTURE_TIMEOUT)
    }

    /// [`Self::send_and_dispatch`], waiting `limit` for the pane's thread.
    fn send_within(
        &self,
        description: &Description,
        context: &Context,
        request: &Request,
        limit: Duration,
    ) -> Response {
        let mut state = self.lock();
        let outcome = {
            // See `handle`'s own comment: one explicit deref so the two
            // `&mut` arguments below project to disjoint fields of a
            // plain `&mut State`.
            let state: &mut State = &mut state;
            let now = Moment::new(Instant::now().duration_since(state.clock_origin));
            dispatch::dispatch_raw(
                &mut state.tree,
                &mut state.settings,
                description,
                context,
                request,
                now,
            )
        };
        if let Err(error) = outcome {
            return Response::Error(error);
        }

        // Re-resolves the same target `dispatch_raw` just validated,
        // still under the one lock it used - cheaper than threading a
        // `PaneId` out of `Outcome`, which carries nothing for this
        // method (`Returns::Nothing`).
        let Ok(pane) = dispatch::target_pane(&state.tree, context, request) else {
            // Never in practice: `dispatch_raw` just resolved this exact
            // target successfully, under this same lock, with nothing in
            // between that could make it fail now.
            return Response::Ok(serde_json::Value::Null);
        };

        // Deliberately not `Tree::note_input`: this is the unattached,
        // one-shot path (AC #1 - "without a client attached"), and
        // `note_input`'s own `ClientNotViewingPane` precondition would
        // refuse a client that is not viewing the pane anyway. No
        // "latest client"/size reapplication happens for this call, but it
        // is input for the pane, so it ends a finished or failed status
        // (doc-14, Status) - before the bytes go, so a command they start
        // cannot have its own status ended.
        let input = match (
            dispatch::param_str(request, "text"),
            dispatch::param_str(request, "key"),
        ) {
            (Some(text), _) => SendInput::Text(text.to_owned()),
            (None, Some(key)) => SendInput::Keys(vec![key.to_owned()]),
            // `dispatch_raw` above refused this.
            (None, None) => return Response::Ok(serde_json::Value::Null),
        };
        if !state.panes.contains_key(&pane) {
            // Never in practice: see `capture_and_dispatch`'s own identical check.
            return Response::Error(ApiError::new(
                ErrorCode::NoSuchTarget,
                "this pane has no running worker to send to",
            ));
        }
        super::events::note_sent_locked(&mut state, pane);
        // Queued under the lock, so requests keep their order. It does not wait for the pane's
        // own worker thread, whatever that is doing.
        let queued = state
            .panes
            .get(&pane)
            .map(|handle| handle.queue_send(input));
        drop(state);

        match queued {
            Some(Ok(pending)) => {
                let answer = pending.wait(limit);
                if matches!(answer, Ok(Intake::Taken)) {
                    // The one error is a pane that has gone, which has no mark to end.
                    let _ = self.lock().tree.clear_pane_restored(pane);
                }
                sent_response(answer)
            }
            // Nothing was queued.
            Some(Err(error)) => Response::Error(map_pane_error(error)),
            // Looked for above, under the same lock.
            None => Response::Ok(serde_json::Value::Null),
        }
    }
}

/// What `pane.send` answers for what became of its input.
fn sent_response(answer: Result<Intake, crate::error::Error>) -> Response {
    let error = match answer {
        Ok(Intake::Taken) => return Response::Ok(serde_json::Value::Null),
        Ok(Intake::Gone) => dispatch::program_not_running(),
        Ok(Intake::TooMuchUnread) => ApiError::new(
            ErrorCode::InputNotTaken,
            "the input was not taken: too much sent to this program before is still unread",
        ),
        Err(crate::error::Error::Timeout) => ApiError::new(
            ErrorCode::TimedOut,
            "this pane did not answer in time: the input may still arrive, so check before \
             sending it again",
        ),
        Err(error) => ApiError::new(
            ErrorCode::EngineFailed,
            format!("{error}: the input may still arrive, so check before sending it again"),
        ),
    };
    Response::Error(error)
}

impl Runtime {
    /// `pane.capture` (TASK-1.139, AC #1/#2): validates and resolves the
    /// target through `dispatch::dispatch_raw`'s own pure, I/O-free arm
    /// (`dispatch::pane::capture` - target resolution only, deliberately
    /// no "must be running" refusal), clones the target's own
    /// `CaptureSender` under the same lock, then releases the lock before
    /// reading the terminal on the pane's own worker thread - the same
    /// hand-off shape `Runtime::attach_pane` already uses (resolve and
    /// clone a sender all under one lock acquisition, then call the
    /// worker unlocked), but bounded (`CAPTURE_TIMEOUT`), where attach's
    /// own wait is deliberately not: attach must answer with the pane's
    /// real screen, with no stream to recover staleness on afterward,
    /// where capture has no such constraint and AC #2 asks for a bound by
    /// name, so a pane whose worker is busy delays only its own capture.
    pub(super) fn capture_and_dispatch(
        &self,
        description: &Description,
        context: &Context,
        request: &Request,
    ) -> Response {
        let (capture_sender, scrollback, unwrap) = {
            let mut state = self.lock();
            let outcome = {
                let state: &mut State = &mut state;
                let now = Moment::new(Instant::now().duration_since(state.clock_origin));
                dispatch::dispatch_raw(
                    &mut state.tree,
                    &mut state.settings,
                    description,
                    context,
                    request,
                    now,
                )
            };
            if let Err(error) = outcome {
                return Response::Error(error);
            }

            // Re-resolves the same target `dispatch_raw` just validated,
            // still under the one lock it used - the same reasoning
            // `send_and_dispatch` gives.
            let Ok(pane) = dispatch::target_pane(&state.tree, context, request) else {
                // Never in practice: see `send_and_dispatch`'s own
                // identical comment.
                return Response::Ok(serde_json::Value::Null);
            };
            let Some(handle) = state.panes.get(&pane) else {
                // Every pane in the tree has a worker, started in the
                // same step it was minted (the same reasoning `attach_
                // pane`'s own doc gives for the identical defensive
                // check) - never in practice, not a case doc-2 names.
                return Response::Error(ApiError::new(
                    ErrorCode::NoSuchTarget,
                    "this pane has no running worker to capture",
                ));
            };
            let scrollback = dispatch::param_bool(request, "scrollback").unwrap_or(false);
            let unwrap = dispatch::param_bool(request, "unwrap").unwrap_or(false);
            (handle.capture_sender(), scrollback, unwrap)
        };

        match capture_sender.capture(scrollback, unwrap, CAPTURE_TIMEOUT) {
            Ok(text) => Response::Ok(serde_json::Value::String(text)),
            Err(error) => Response::Error(map_pane_error(error)),
        }
    }
}

impl Runtime {
    /// `pane.page` (this intent's own task 04): validates and resolves the
    /// target through `dispatch::dispatch_raw`'s own pure, I/O-free arm
    /// (`dispatch::pane::page` - target resolution only), clones the
    /// target's own `PageSender` under the same lock, then releases the
    /// lock before reading the terminal on the pane's own worker thread -
    /// the exact hand-off shape [`Runtime::capture_and_dispatch`] already
    /// uses, bounded the same way (`PAGE_TIMEOUT`, which is `CAPTURE_
    /// TIMEOUT`'s own value - see its doc for why). The `Page` the worker
    /// hands back is then passed through [`trim_page_to_budget`] before
    /// it becomes this reply (a re-review's own finding): `MAX_PAGE_ROWS`
    /// already bounded the request, but says nothing about the reply's
    /// own byte size, which a wide enough pane can still send over the
    /// wire's frame cap.
    pub(super) fn page_and_dispatch(
        &self,
        description: &Description,
        context: &Context,
        request: &Request,
    ) -> Response {
        let (page_sender, first, max_rows) = {
            let mut state = self.lock();
            let outcome = {
                let state: &mut State = &mut state;
                let now = Moment::new(Instant::now().duration_since(state.clock_origin));
                dispatch::dispatch_raw(
                    &mut state.tree,
                    &mut state.settings,
                    description,
                    context,
                    request,
                    now,
                )
            };
            if let Err(error) = outcome {
                return Response::Error(error);
            }

            // Re-resolves the same target `dispatch_raw` just validated,
            // still under the one lock it used - the same reasoning
            // `capture_and_dispatch`'s own identical comment gives.
            let Ok(pane) = dispatch::target_pane(&state.tree, context, request) else {
                // Never in practice: see `capture_and_dispatch`'s own
                // identical comment.
                return Response::Ok(serde_json::Value::Null);
            };
            let Some(handle) = state.panes.get(&pane) else {
                // Every pane in the tree has a worker, started in the same
                // step it was minted - never in practice, the same
                // defensive reasoning `capture_and_dispatch`'s own
                // identical check gives.
                return Response::Error(ApiError::new(
                    ErrorCode::NoSuchTarget,
                    "this pane has no running worker to page",
                ));
            };

            // `validate`, inside `dispatch_raw` above, already confirmed
            // `epoch`/`offset`/`rows` are present and each a JSON integer
            // (the description's own `pane.page` marks all three
            // required, and `matches_kind`'s own `ValueKind::Integer` arm
            // accepts any integer, negative or not - decode-shape only).
            // What it cannot catch is a value out of range for the field
            // it becomes (this task's own review finding): refused here
            // with `BadRequest`, naming the parameter, rather than
            // clamped to `0` and silently answered as though the request
            // had been valid - `wire_position_to_index`'s own `bad_
            // request` doc gives the identical reason: "for a malformed
            // value `validate` itself cannot catch".
            //
            // `epoch`/`offset` are read with `param_u64`, not `param_
            // i64`: `RowId`'s own fields are `u64`, and `param_i64`'s
            // `as_i64` answers `None` for a JSON integer above `i64::
            // MAX` that is nonetheless a perfectly valid `u64` - reading
            // such a value with `param_i64` would refuse (before this
            // fix, silently zero) the top half of that field's own
            // range, for a value that is not malformed at all.
            let Some(epoch) = dispatch::param_u64(request, "epoch") else {
                return Response::Error(dispatch::bad_request(
                    "epoch must be a non-negative integer that fits a u64",
                ));
            };
            let Some(offset) = dispatch::param_u64(request, "offset") else {
                return Response::Error(dispatch::bad_request(
                    "offset must be a non-negative integer that fits a u64",
                ));
            };
            // `rows` stays `i64` (via `param_i64`) rather than `param_
            // u64`: its own valid range (1..=MAX_PAGE_ROWS) sits entirely
            // inside `i64`, so there is no top-half-of-`u64` value to
            // lose here the way there is for `epoch`/`offset` - a JSON
            // integer `param_i64` cannot read (negative, or above `i64::
            // MAX`) is refused by the same range check below that refuses
            // zero, so one message covers every way `rows` can be wrong.
            let rows = dispatch::param_i64(request, "rows")
                .filter(|&rows| (1..=i64::from(MAX_PAGE_ROWS)).contains(&rows));
            let Some(rows) = rows else {
                return Response::Error(dispatch::bad_request(format!(
                    "rows must be between 1 and {MAX_PAGE_ROWS}"
                )));
            };

            let first = RowId { epoch, offset };
            let max_rows = u16::try_from(rows)
                .expect("rows is checked 1..=MAX_PAGE_ROWS above, which always fits a u16");

            (handle.page_sender(), first, max_rows)
        };

        match page_sender.page(first, max_rows, PAGE_TIMEOUT) {
            Ok(page) => match trim_page_to_budget(page) {
                Ok(page) => {
                    Response::Ok(serde_json::to_value(page).expect("a Page always serialises"))
                }
                Err(error) => Response::Error(error),
            },
            Err(error) => Response::Error(map_pane_error(error)),
        }
    }
}

impl Runtime {
    /// `pane.find`: checks the request and resolves its target under the lock, then releases
    /// it and has the pane's own worker search one part, as [`Runtime::page_and_dispatch`]
    /// does. Nothing is kept for the request after it. The answer always fits a frame: it has
    /// at most `MAX_FIND_MATCHES` matches, each of a few numbers.
    pub(super) fn find_and_dispatch(
        &self,
        description: &Description,
        context: &Context,
        request: &Request,
    ) -> Response {
        let (find_sender, text, before) = {
            let mut state = self.lock();
            let outcome = {
                let state: &mut State = &mut state;
                let now = Moment::new(Instant::now().duration_since(state.clock_origin));
                dispatch::dispatch_raw(
                    &mut state.tree,
                    &mut state.settings,
                    description,
                    context,
                    request,
                    now,
                )
            };
            if let Err(error) = outcome {
                return Response::Error(error);
            }
            // `dispatch_raw` has just accepted both of these, under this same lock.
            let pane = match dispatch::target_pane(&state.tree, context, request) {
                Ok(pane) => pane,
                Err(error) => return Response::Error(error),
            };
            let (text, before) = match dispatch::find_request(request) {
                Ok(asked) => asked,
                Err(error) => return Response::Error(error),
            };
            let Some(handle) = state.panes.get(&pane) else {
                return Response::Error(ApiError::new(
                    ErrorCode::NoSuchTarget,
                    "this pane has no running worker to search",
                ));
            };
            (handle.find_sender(), text.to_string(), before)
        };

        match find_sender.find(text, before, FIND_TIMEOUT) {
            Ok(found) => {
                Response::Ok(serde_json::to_value(found).expect("a Found always serialises"))
            }
            Err(error) => Response::Error(map_pane_error(error)),
        }
    }
}

/// Half of [`MAX_PAYLOAD`] (itself `MAX_FRAME` less the frame's own
/// 5-byte header) - the most bytes [`trim_page_to_budget`] will let a
/// `Page`'s own `rows` grow to before trimming (the re-review's own
/// finding: [`MAX_PAGE_ROWS`] bounds how many rows a *request* may ask
/// for, but says nothing about how many bytes those rows become - a
/// pane's width is unbounded, `tab.declare-size` accepts any `1..=
/// u16::MAX`, so a request within every bound `pane.page` declares can
/// still build a reply over the wire's own frame cap, which `Connection::
/// reply` currently turns into a panic rather than an error, dropping
/// the requesting client's own connection).
///
/// Margin: the other half of `MAX_PAYLOAD`, a bit over 4 MiB, is left
/// for the reply's own envelope - `Control::Reply`'s `{"type":"reply",
/// "id":...,"response":{"ok":{"rows":...}}}` wrapper, well under 100
/// bytes in practice - and for the array's own commas between rows,
/// which [`trim_page_to_budget`]'s own per-row sum does not count
/// individually. Comfortably enough margin for either, many times over.
const PAGE_REPLY_BUDGET: usize = MAX_PAYLOAD / 2;

/// Trims `page` to [`PAGE_REPLY_BUDGET`] bytes, dropping rows from the
/// end furthest from the row the caller asked to start at - never from
/// the start, and never a row out of the middle - so what is kept is
/// always a contiguous run beginning at the requested row
/// ([`Page::rows`]'s own doc names the continuation protocol this
/// leaves a client with: ask again from the last row actually returned,
/// at its own offset plus one).
///
/// Measures each row's own serialised size and sums as it goes, rather
/// than re-serialising the whole (shrinking) page at every step: one
/// pass over the rows this ends up keeping, plus at most one more for
/// the row that tips it over budget - never quadratic in the row count.
/// `page.rows` is already ordered nearest-the-requested-start-first
/// (`Terminal::page`'s own `start..end`, ascending), which is what makes
/// "drop from the end" and "keep a contiguous run from the front" the
/// same operation.
///
/// # Errors
///
/// `pane.page`'s own declared [`ErrorCode::BadRequest`] - the best fit
/// among the three it declares, not a clean one - only when the very
/// first row (the one nearest the requested start, the one a caller can
/// least afford to lose) is, on its own, already over budget: there is
/// then no contiguous run beginning at the requested row this call
/// could honestly answer with, and an empty [`Page`] would be a lie (an
/// empty page means "no rows there", not "too much to send"). Disclosed
/// gap, per this review's own instruction to pick from `pane.page`'s
/// declared errors or stop rather than add a fourth on this pass's own
/// authority: none of `BadRequest`/`NoSuchTarget`/`AmbiguousTarget`
/// actually names "the request was fine, but this pane's own content is
/// too large to send" - the request's `epoch`/`offset`/`rows` are not
/// malformed, and the target is not missing or ambiguous. `BadRequest`
/// is used because it is the only one of the three that is even
/// generically about the request/reply not going through cleanly, and
/// the message says the real reason; flagged on the pull request for
/// the requester to revisit with a dedicated code if this edge is worth
/// one of its own.
fn trim_page_to_budget(page: Page) -> Result<Page, ApiError> {
    let mut kept = Vec::with_capacity(page.rows.len());
    let mut used: usize = 0;
    for (index, row) in page.rows.into_iter().enumerate() {
        let row_bytes = serde_json::to_vec(&row)
            .expect("a (RowId, Row) always serialises")
            .len();
        if used + row_bytes > PAGE_REPLY_BUDGET {
            if index == 0 {
                return Err(dispatch::bad_request(
                    "this pane's rows are too large to send: even the first row alone is \
                     over the reply's own byte budget",
                ));
            }
            break;
        }
        used += row_bytes;
        kept.push(row);
    }
    // The entries of the dropped rows go with them. The last row kept keeps its own: the
    // row it runs on into is there to be asked for.
    let mut wraps = page.wraps;
    wraps.retain(|(id, _)| kept.last().is_some_and(|(last, _)| id <= last));
    Ok(Page { rows: kept, wraps })
}

impl Runtime {
    /// Applies a kernel [`SizeChanged`] to every pane it names (TASK-1.76
    /// §4) - the seam a later task's own `client.*` methods call directly
    /// once they declare a size or change who is latest (decision-6),
    /// rather than reapplying it themselves. Self-locking, for a caller
    /// that does not already hold this `Runtime`'s lock; [`Runtime::handle`]
    /// itself calls the already-locked [`apply_size_changed_locked`]
    /// instead, to avoid re-locking a `Mutex` it is already holding.
    pub fn apply_size_changed(&self, change: &SizeChanged) {
        let mut state = self.lock();
        apply_size_changed_locked(&mut state, change);
    }

    /// Bytes `client` sent on an attachment's own stream (TASK-1.114, AC
    /// #1): `Tree::note_input` makes `client` the new latest in `pane`'s
    /// session (R91's other half of "latest" - decision-6) and reapplies
    /// whatever size it last declared, if that now differs from the tab's
    /// current size; then the bytes themselves are handed to the pane's
    /// worker. Self-locking, the same shape as [`Runtime::arm_attachment`].
    ///
    /// Never blocks on the program: `PaneHandle::send_input` only enqueues
    /// onto the pane's own unbounded command channel (a non-blocking
    /// `mpsc::Sender::send`) - the pty write itself happens later, on the
    /// run's own writer thread (`crate::program_input`), not this one. `Tree::note_input`'s `Err`
    /// (`ClientNotFound`/`ClientNotViewingPane`) is never reached in
    /// practice - `connection.rs`'s own `stream_panes` only ever names a
    /// pane this connection's `client` is currently attached to - but is
    /// tolerated the same way `detach_pane`/`forget_attachment` already
    /// tolerate a stale pane: there is nothing sane to do about a state
    /// inconsistency here except not fail the bytes over it.
    pub(crate) fn send_input(&self, client: ClientId, pane: PaneId, bytes: Vec<u8>) {
        let mut state = self.lock();
        if let Some(change) = super::events::note_input_locked(&mut state, client, pane) {
            apply_size_changed_locked(&mut state, &change);
        }
        super::window_facts::tell_panes(&mut state);
        if let Some(handle) = state.panes.get(&pane) {
            let _ = handle.send_input(bytes);
        }
    }

    /// `tab.declare-size` (TASK-1.114, AC #2): `client` declares its own
    /// size for `tab`, in whole cells. `columns`/`rows` are already
    /// range-checked by `connection.rs` (both `1..=u16::MAX`) before this
    /// is ever called - the kernel's own `Tree::declare_size` applies
    /// whatever size it is given with no floor of its own (R100's last
    /// clause: a window may shrink a pane under R100's 20x4 floor, cropped
    /// rather than refused), so a degenerate `0` has to be refused before
    /// it ever reaches the kernel or the engine, not after.
    ///
    /// # Errors
    ///
    /// Whatever `validate`/`dispatch::target_tab`/`Tree::declare_size`
    /// refuse with (`BadRequest`, `NoSuchTarget`, `AmbiguousTarget`, or -
    /// `Tree::declare_size`'s own `ClientNotViewingTab` - `BadRequest`,
    /// via [`dispatch::map_kernel_error`]).
    pub(crate) fn declare_size(
        &self,
        description: &Description,
        context: &Context,
        request: &Request,
        client: ClientId,
        columns: u16,
        rows: u16,
    ) -> Result<(), ApiError> {
        validate(description, request)?;
        let mut state = self.lock();
        let tab = dispatch::target_tab(&state.tree, context, request)?;
        let change = state
            .tree
            .declare_size(client, tab, Size::new(columns, rows))
            .map_err(dispatch::map_kernel_error)?;
        apply_size_changed_locked(&mut state, &change);
        super::window_facts::tell_panes(&mut state);
        Ok(())
    }

    /// `session.declare-keyboard`: `client` says whether its window, showing the target
    /// session, has the keyboard.
    ///
    /// # Errors
    ///
    /// Whatever `validate`/`dispatch::target_session`/`Tree::declare_keyboard` refuse with
    /// (`BadRequest`, `NoSuchTarget`, `AmbiguousTarget` or `NotAttached`).
    pub(crate) fn declare_keyboard(
        &self,
        description: &Description,
        context: &Context,
        request: &Request,
        client: ClientId,
    ) -> Result<(), ApiError> {
        validate(description, request)?;
        let has = dispatch::param_bool(request, "keyboard").unwrap_or(false);
        let mut state = self.lock();
        let session = dispatch::target_session(&state.tree, context, request)?;
        state
            .tree
            .declare_keyboard(client, session, has)
            .map_err(dispatch::map_kernel_error)?;
        super::window_facts::tell_panes(&mut state);
        Ok(())
    }

    /// `session.declare-theme-colours`: `client` says what text and ground colour its window,
    /// showing the target session, draws with.
    ///
    /// # Errors
    ///
    /// `BadRequest` for a colour that is not `#rrggbb`, and otherwise as
    /// [`Runtime::declare_keyboard`].
    pub(crate) fn declare_theme_colours(
        &self,
        description: &Description,
        context: &Context,
        request: &Request,
        client: ClientId,
    ) -> Result<(), ApiError> {
        validate(description, request)?;
        let colour = |name: &str| {
            dispatch::param_str(request, name)
                .and_then(hex_colour)
                .ok_or_else(|| {
                    dispatch::bad_request(format!("--{name} must be a colour written #rrggbb"))
                })
        };
        let colours = ThemeColours {
            text: colour("text")?,
            background: colour("background")?,
        };
        let mut state = self.lock();
        let session = dispatch::target_session(&state.tree, context, request)?;
        state
            .tree
            .declare_theme_colours(client, session, colours)
            .map_err(dispatch::map_kernel_error)?;
        super::window_facts::tell_panes(&mut state);
        Ok(())
    }

    /// `pane.declare-size` (`a-window-to-work-in` task 28), the mirror of
    /// [`Runtime::declare_size`] above, one pane at a time: `client`
    /// declares its own size for `pane`, in whole cells, independent of
    /// its siblings and of any size declared for its tab.
    /// `columns`/`rows` are already range-checked by `connection.rs` (both
    /// `1..=u16::MAX`) before this is ever called - the kernel's own
    /// `Tree::declare_pane_size` applies whatever size it is given with no
    /// floor of its own, the same reason `declare_size` needs the same
    /// check first.
    ///
    /// # Errors
    ///
    /// Whatever `validate`/`dispatch::target_pane`/`Tree::declare_pane_size`
    /// refuse with (`BadRequest`, `NoSuchTarget`, `AmbiguousTarget`, or -
    /// `Tree::declare_pane_size`'s own `ClientNotViewingPane` - `BadRequest`,
    /// via [`dispatch::map_kernel_error`]).
    pub(crate) fn declare_pane_size(
        &self,
        description: &Description,
        context: &Context,
        request: &Request,
        client: ClientId,
        columns: u16,
        rows: u16,
    ) -> Result<(), ApiError> {
        validate(description, request)?;
        let mut state = self.lock();
        let pane = dispatch::target_pane(&state.tree, context, request)?;
        let change = state
            .tree
            .declare_pane_size(client, pane, Size::new(columns, rows))
            .map_err(dispatch::map_kernel_error)?;
        apply_size_changed_locked(&mut state, &change);
        super::window_facts::tell_panes(&mut state);
        Ok(())
    }
}

/// A colour written exactly `#rrggbb`, in either case.
fn hex_colour(written: &str) -> Option<Rgb> {
    let digits = written.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let [_, r, g, b] = value.to_be_bytes();
    Some(Rgb { r, g, b })
}

/// The core of [`Runtime::apply_size_changed`] (§4), taking an already-
/// locked `State`. `a-window-to-work-in` task 28: a leaf's own effective
/// size is `None` when it has no declaration of its own and the tab has
/// no declared size either to divide for it - nothing to resize it to, so
/// it is skipped rather than resized unconditionally.
pub(super) fn apply_size_changed_locked(state: &mut State, change: &SizeChanged) {
    for &(pane, size) in &change.panes {
        if let (Some(handle), Some(size)) = (state.panes.get(&pane), size) {
            let _ = handle.resize(size.columns(), size.rows());
        }
    }
}

/// `Runtime::handle`'s general step (§4): after any successful request,
/// reapplies every currently-sized tab's sizes to its panes - cheap
/// (empty today, since no `client` dispatch method exists to ever
/// declare one), and correct regardless of which verb just ran, since it
/// does not need to know which ones can change a layout.
pub(super) fn reapply_every_sized_tab(state: &mut State) {
    for tab in state.tree.sized_tabs() {
        if let Some(change) = state.tree.tab_sizes_now(tab) {
            apply_size_changed_locked(state, &change);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use steg_kernel::Moment;
    use steg_sdk::{CellStyle, ErrorCode, Page, Rgb, RowId, Run, Size, Underline, Wide};

    use super::{PAGE_REPLY_BUDGET, Runtime, State, sent_response, trim_page_to_budget};
    use crate::pane::SendInput;
    use crate::program_input::Intake;
    use crate::pty::RealLauncher;
    use crate::runtime::testing::{
        TEST_GRACE, TEST_TICK, fresh_state_with_one_pane, login, test_base_env, test_random,
    };
    use crate::test_support::held_pane::{HOLDING_SIZE, HoldingLauncher};

    // --- `trim_page_to_budget` (the re-review's own finding) -------------

    /// The same worst-case style `MAX_PAGE_ROWS`'s own doc measures: every
    /// field populated, so each run's serialised size is as large as one
    /// run of this `text` gets, with nothing left to vary by chance.
    fn heavy_style() -> CellStyle {
        CellStyle {
            fg: Some(Rgb {
                r: 255,
                g: 255,
                b: 255,
            }),
            bg: Some(Rgb {
                r: 255,
                g: 255,
                b: 255,
            }),
            bold: true,
            italic: true,
            faint: true,
            blink: true,
            inverse: true,
            invisible: true,
            strikethrough: true,
            overline: true,
            underline: Underline::Curly,
            underline_colour: Some(Rgb {
                r: 255,
                g: 255,
                b: 255,
            }),
            wide: Wide::Narrow,
            link: true,
            fg_ansi: Some(15),
            bg_ansi: Some(15),
            underline_ansi: Some(15),
        }
    }

    /// One row, `columns` runs of `heavy_style()`, each one character -
    /// cheap to build, and its own serialised size is `columns` times one
    /// run's own size, with no merging to account for (every run is
    /// identical, but each is still its own array element on the wire).
    fn heavy_row(epoch: u64, offset: u64, columns: usize) -> (RowId, Vec<Run>) {
        let runs = (0..columns)
            .map(|_| Run {
                text: "x".to_string(),
                style: heavy_style(),
            })
            .collect();
        (RowId { epoch, offset }, runs)
    }

    #[test]
    fn trim_page_to_budget_passes_through_an_empty_page_unchanged() {
        let page = Page {
            wraps: Vec::new(),
            rows: Vec::new(),
        };

        let trimmed = trim_page_to_budget(page).expect("an empty page is never an error");

        assert!(
            trimmed.rows.is_empty(),
            "empty means \"nothing there\", not \"too much to send\" - trimming an already- \
             empty page must not turn it into anything else"
        );
    }

    #[test]
    fn trim_page_to_budget_keeps_a_page_well_under_budget_unchanged() {
        let rows = vec![
            heavy_row(0, 0, 10),
            heavy_row(0, 1, 10),
            heavy_row(0, 2, 10),
        ];
        let page = Page {
            wraps: Vec::new(),
            rows: rows.clone(),
        };

        let trimmed = trim_page_to_budget(page).expect("well under budget is never an error");

        assert_eq!(
            trimmed.rows, rows,
            "a page that already fits must come back unchanged, not trimmed"
        );
    }

    /// Enough heavily-styled, wide rows that the full page - well within
    /// `MAX_PAGE_ROWS` worth of rows, so this is not about the row-count
    /// bound at all - still exceeds `PAGE_REPLY_BUDGET` in bytes: the
    /// scenario `MAX_PAGE_ROWS` alone cannot prevent, and the one this
    /// function exists to catch.
    #[test]
    fn trim_page_to_budget_drops_rows_from_the_end_once_over_budget() {
        let one_row_bytes = serde_json::to_vec(&heavy_row(0, 0, 300))
            .expect("a (RowId, Row) always serialises")
            .len();
        // Enough rows that the full set is well over budget, however
        // large one row's own bytes turn out to be.
        let row_count = PAGE_REPLY_BUDGET / one_row_bytes + 10;
        let rows: Vec<_> = (0..row_count as u64)
            .map(|offset| heavy_row(0, offset, 300))
            .collect();
        let total_untrimmed: usize = rows
            .iter()
            .map(|row| {
                serde_json::to_vec(row)
                    .expect("a (RowId, Row) always serialises")
                    .len()
            })
            .sum();
        assert!(
            total_untrimmed > PAGE_REPLY_BUDGET,
            "test setup bug: the untrimmed page must actually be over budget"
        );
        let wraps: Vec<_> = rows.iter().map(|(id, _)| (*id, 300)).collect();
        let page = Page {
            wraps: wraps.clone(),
            rows: rows.clone(),
        };

        let trimmed = trim_page_to_budget(page).expect("some rows still fit, so this is not Err");

        assert!(
            trimmed.rows.len() < rows.len(),
            "a page over budget must come back with fewer rows, not the same count"
        );
        assert!(
            !trimmed.rows.is_empty(),
            "some rows fit under budget, so the result must not be empty - empty means \
             \"nothing there\""
        );
        assert_eq!(
            trimmed.rows,
            rows[..trimmed.rows.len()],
            "what is kept must be the original rows' own front, in order - a contiguous run \
             beginning at the row the caller asked to start at, never a hole and never the \
             wrong end"
        );
        assert_eq!(
            trimmed.wraps,
            wraps[..trimmed.rows.len()],
            "the entries of the dropped rows go with them, and the last row kept keeps its own"
        );
        // The real reply path: `Response::Ok(serde_json::to_value(page))`
        // (`page_and_dispatch`, above), not `to_vec(&row)` row by row - so
        // this also absorbs the array's own commas between rows, which
        // the per-row sum above does not count individually.
        let as_replied = serde_json::to_vec(&serde_json::to_value(&trimmed).unwrap())
            .expect("a Page always serialises");
        assert!(
            as_replied.len() <= PAGE_REPLY_BUDGET,
            "the trimmed page, serialised the same way the reply path serialises it, must fit \
             the budget: got {} bytes",
            as_replied.len()
        );
    }

    #[test]
    fn trim_page_to_budget_errors_when_even_the_first_row_alone_is_over_budget() {
        // One row wide enough, on its own, to be over
        // `PAGE_REPLY_BUDGET` - the scenario a client reaches by
        // declaring a very wide tab (`tab.declare-size` allows up to
        // `u16::MAX` columns) and then writing heavily styled content
        // into it. Sized from one run's own marginal cost (not a whole
        // row's, which also carries the small, fixed `RowId`/array
        // overhead that would otherwise make this undercount how many
        // columns are actually needed), plus a generous buffer so the
        // row is well over budget, not merely at its edge.
        let one_run_bytes = serde_json::to_vec(&Run {
            text: "x".to_string(),
            style: heavy_style(),
        })
        .expect("a Run always serialises")
        .len();
        let columns_needed = PAGE_REPLY_BUDGET / one_run_bytes + 1000;
        let one_row = heavy_row(0, 0, columns_needed);
        let one_row_bytes = serde_json::to_vec(&one_row)
            .expect("a (RowId, Row) always serialises")
            .len();
        assert!(
            one_row_bytes > PAGE_REPLY_BUDGET,
            "test setup bug: the one row must actually be over budget on its own, got {one_row_bytes} bytes"
        );
        let page = Page {
            wraps: Vec::new(),
            rows: vec![one_row],
        };

        let error = trim_page_to_budget(page)
            .expect_err("a single row alone over budget must be an error, never an empty page");

        assert_eq!(
            error.code,
            ErrorCode::BadRequest,
            "the best fit among pane.page's own declared errors (disclosed on the pull \
             request as an imperfect one): {error:?}"
        );
    }

    #[test]
    fn apply_size_changed_resizes_only_the_panes_the_change_names() {
        let (mut state, pane) = fresh_state_with_one_pane();
        let (events_tx, _events_rx) = mpsc::channel();
        let handle = crate::pane::start(
            crate::pty::LaunchSpec {
                argv: vec!["sh".to_string(), "-c".to_string(), "sleep 1".to_string()],
                cwd: "/tmp".to_string(),
                env: test_base_env(),
                size: (80, 24),
            },
            pane,
            std::sync::Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();
        state.panes.insert(pane, handle);

        let change = steg_kernel::SizeChanged {
            tab: state.tree.sessions()[0].tabs()[0].id(),
            size: Some(Size::new(40, 10)),
            panes: vec![(pane, Some(Size::new(40, 10)))],
            viewers: Vec::new(),
        };
        super::apply_size_changed_locked(&mut state, &change);

        let screen = state.panes[&pane].snapshot().unwrap();
        assert_eq!(screen.rows.len(), 10);
    }

    /// Review finding 2: the plan's own §4 proof promised `pane.split`,
    /// `pane.resize`, `pane.close` and a swap, each driven through
    /// `Runtime::handle`, with both the terminal and the pty checked
    /// after each - and that the test would actually fail without the
    /// general step. This covers `pane.split` (both directions),
    /// `pane.close` and `pane.swap`; `pane.resize` came later and is
    /// covered in `tests/pane_declare_size.rs`.
    ///
    /// Every probe pane runs a tight polling loop (`while :; do stty
    /// size; sleep 0.05; done`), not a `SIGWINCH` trap: a signal-based
    /// first attempt at this test raced the trap's own installation
    /// against the one-time automatic resize the general step performs,
    /// which is a real, reproducible flake (recorded on this task) a
    /// polling loop inside the child does not have, since `stty size`
    /// only ever reads the pty's *current* winsize, with nothing to miss.
    ///
    /// The terminal side's row count is read via `Screen::rows.len()`;
    /// `Screen` has no column-count field at all (confirmed: an empty
    /// row is one zero-length run, carrying no width information), so
    /// the terminal's own column width is instead proven once, directly,
    /// right after the first resize, by printing exactly the expected
    /// number of characters and confirming none of them wrap to a
    /// second row - the same `Terminal::resize` call path every later
    /// step in this test also goes through, so this is not re-proven at
    /// every step, only established once.
    #[test]
    fn the_general_sizing_step_reaches_every_pane_through_split_close_and_swap() {
        use steg_sdk::{ClientKind, Request, SessionId, Size, TabId};

        let runtime = Runtime::new(
            std::sync::Arc::new(RealLauncher::default()),
            login(),
            TEST_GRACE,
            TEST_TICK,
            test_random(),
        );
        let description = steg_sdk::description();
        let no_context = crate::dispatch::Context::none();

        fn polling_program() -> Vec<&'static str> {
            vec!["sh", "-c", "while :; do stty size; sleep 0.05; done"]
        }

        /// Like `polling_program`, but prints exactly 61 `x`s once,
        /// first - used only for `first_pane`'s own program, to prove
        /// the terminal's column width directly (see this test's own
        /// module doc). It then waits for a line, so that the polling
        /// loop's output cannot scroll that one away before it is seen.
        fn polling_program_with_column_marker() -> Vec<&'static str> {
            vec![
                "sh",
                "-c",
                "printf '%s\n' \"$(printf 'x%.0s' $(seq 1 61))\"; \
                 read -r _; while :; do stty size; sleep 0.05; done",
            ]
        }

        fn screen_text(runtime: &Runtime, pane: steg_sdk::PaneId) -> String {
            let state = runtime.state.lock().unwrap();
            let screen = state.panes[&pane].snapshot().unwrap();
            screen
                .rows
                .iter()
                .map(|row| row.iter().map(|run| run.text.as_str()).collect::<String>())
                .collect::<Vec<_>>()
                .join(
                    "
",
                )
        }

        /// Polls (bounded, never a bare wait; review nit) until `pane`'s
        /// own polling loop reports exactly `(cols, rows)` - proving the
        /// pty side. There is no event to wait on instead: `PaneEvent`
        /// only ever carries `Exited`, and an event for a program's own
        /// output landing is TASK-1.46's own gap, not this task's to
        /// close, so the only alternative to polling the snapshot is
        /// blocking forever on text that may never appear.
        fn wait_for_reported_size(runtime: &Runtime, pane: steg_sdk::PaneId, expected: (u16, u16)) {
            let wanted = format!("{} {}", expected.1, expected.0);
            let start = std::time::Instant::now();
            loop {
                let text = screen_text(runtime, pane);
                if text.lines().any(|line| line.trim() == wanted) {
                    return;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(20),
                    "pane {pane} never reported pty size {wanted}; last screen: {text:?}"
                );
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        /// The terminal side's row count, directly.
        fn terminal_rows(runtime: &Runtime, pane: steg_sdk::PaneId) -> usize {
            let state = runtime.state.lock().unwrap();
            state.panes[&pane].snapshot().unwrap().rows.len()
        }

        /// Every pane `tab_sizes_now` currently reports for `tab`, read
        /// under the lock - the one source of truth every assertion
        /// below checks against, never a size this test computed itself.
        fn expected_sizes(
            runtime: &Runtime,
            tab: TabId,
        ) -> std::collections::HashMap<steg_sdk::PaneId, Size> {
            let state = runtime.state.lock().unwrap();
            state
                .tree
                .tab_sizes_now(tab)
                .expect("this test always declares a size before checking")
                .panes
                .into_iter()
                .map(|(pane, size)| {
                    (
                        pane,
                        size.expect("this test always declares a size before checking"),
                    )
                })
                .collect()
        }

        // One pane, its own session.
        let first = match runtime.handle(
            &description,
            &no_context,
            &Request {
                method: "session.new".to_string(),
                params: serde_json::json!({"program": polling_program_with_column_marker()})
                    .as_object()
                    .unwrap()
                    .clone(),
            },
        ) {
            steg_sdk::Response::Ok(value) => value,
            steg_sdk::Response::Error(error) => panic!("session.new failed: {error:?}"),
        };
        let session_id: SessionId = first["id"].as_str().unwrap().parse().unwrap();
        let (first_pane, tab_id) = {
            let state = runtime.state.lock().unwrap();
            let tab = &state.tree.session(session_id).unwrap().tabs()[0];
            (tab.panes()[0].id(), tab.id())
        };

        // Declared directly on the kernel - the only way to get a tab
        // sized at all today (no `client` dispatch method exists) - then
        // applied through the public `apply_size_changed` once, by hand,
        // exactly as a future `client.*` dispatch method would: nothing
        // about *this* first application goes through the general step,
        // since nothing has gone through `Runtime::handle` yet to trigger
        // it. Everything from here on on does.
        let initial_change = {
            let mut state = runtime.state.lock().unwrap();
            let client = state.tree.connect_client(ClientKind::App, None);
            state.tree.view_pane(client, first_pane).unwrap();
            state
                .tree
                .declare_size(client, tab_id, Size::new(61, 20))
                .unwrap()
        };
        runtime.apply_size_changed(&initial_change);

        // The terminal's own column width, proven once, before the
        // program is told to start its loop. Bounded sleep-polling, not
        // an event wait, for the same reason as `wait_for_reported_size`
        // above: no event exists for a snapshot's text changing.
        {
            let start = std::time::Instant::now();
            loop {
                let text = screen_text(&runtime, first_pane);
                if let Some(row) = text.lines().find(|l| l.starts_with('x')) {
                    assert_eq!(
                        row.trim_end(),
                        "x".repeat(61),
                        "61 columns must fit exactly"
                    );
                    break;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(20),
                    "never saw the 61-column marker row"
                );
                std::thread::sleep(Duration::from_millis(5));
            }
            let state = runtime.state.lock().unwrap();
            state.panes[&first_pane].send_input(b"\n".to_vec()).unwrap();
        }

        wait_for_reported_size(&runtime, first_pane, (61, 20));
        assert_eq!(terminal_rows(&runtime, first_pane), 20);

        let context = crate::dispatch::Context {
            default_session: Some(session_id),
            default_tab: Some(tab_id),
            default_pane: Some(first_pane),
        };

        // Split right: two panes.
        let split_right = match runtime.handle(
            &description,
            &context,
            &Request {
                method: "pane.split".to_string(),
                params: serde_json::json!({"direction": "right", "program": polling_program()})
                    .as_object()
                    .unwrap()
                    .clone(),
            },
        ) {
            steg_sdk::Response::Ok(value) => value,
            steg_sdk::Response::Error(error) => panic!("pane.split (right) failed: {error:?}"),
        };
        let second_pane: steg_sdk::PaneId = split_right["id"].as_str().unwrap().parse().unwrap();

        let expected = expected_sizes(&runtime, tab_id);
        assert_eq!(expected.len(), 2, "two panes after one split");
        for &pane in &[first_pane, second_pane] {
            let size = expected[&pane];
            wait_for_reported_size(&runtime, pane, (size.columns(), size.rows()));
            assert_eq!(terminal_rows(&runtime, pane), usize::from(size.rows()));
        }

        // Split the first pane down too: three panes.
        let split_down = match runtime.handle(
            &description,
            &crate::dispatch::Context {
                default_session: Some(session_id),
                default_tab: Some(tab_id),
                default_pane: Some(first_pane),
            },
            &Request {
                method: "pane.split".to_string(),
                params: serde_json::json!({"direction": "down", "program": polling_program()})
                    .as_object()
                    .unwrap()
                    .clone(),
            },
        ) {
            steg_sdk::Response::Ok(value) => value,
            steg_sdk::Response::Error(error) => panic!("pane.split (down) failed: {error:?}"),
        };
        let third_pane: steg_sdk::PaneId = split_down["id"].as_str().unwrap().parse().unwrap();

        let expected = expected_sizes(&runtime, tab_id);
        assert_eq!(expected.len(), 3, "three panes after the second split");
        for &pane in &[first_pane, second_pane, third_pane] {
            let size = expected[&pane];
            wait_for_reported_size(&runtime, pane, (size.columns(), size.rows()));
            assert_eq!(terminal_rows(&runtime, pane), usize::from(size.rows()));
        }

        // Close the third pane: its space returns to the first (R95).
        match runtime.handle(
            &description,
            &context,
            &Request {
                method: "pane.close".to_string(),
                params: serde_json::json!({
                    "target": third_pane.to_string(),
                    "force": true,
                })
                .as_object()
                .unwrap()
                .clone(),
            },
        ) {
            steg_sdk::Response::Ok(_) => {}
            steg_sdk::Response::Error(error) => panic!("pane.close failed: {error:?}"),
        }

        let expected = expected_sizes(&runtime, tab_id);
        assert_eq!(expected.len(), 2, "back to two panes after the close");
        for &pane in &[first_pane, second_pane] {
            let size = expected[&pane];
            wait_for_reported_size(&runtime, pane, (size.columns(), size.rows()));
            assert_eq!(terminal_rows(&runtime, pane), usize::from(size.rows()));
        }
        let before_swap = expected;

        // Swap the two remaining panes.
        match runtime.handle(
            &description,
            &context,
            &Request {
                method: "pane.swap".to_string(),
                params: serde_json::json!({"with": second_pane.to_string()})
                    .as_object()
                    .unwrap()
                    .clone(),
            },
        ) {
            steg_sdk::Response::Ok(_) => {}
            steg_sdk::Response::Error(error) => panic!("pane.swap failed: {error:?}"),
        }

        let after_swap = expected_sizes(&runtime, tab_id);
        assert_eq!(after_swap.len(), 2);
        assert_ne!(
            after_swap, before_swap,
            "the swap must actually change which pane has which size,              or this test cannot tell a correct swap from a no-op"
        );
        for &pane in &[first_pane, second_pane] {
            let size = after_swap[&pane];
            wait_for_reported_size(&runtime, pane, (size.columns(), size.rows()));
            assert_eq!(terminal_rows(&runtime, pane), usize::from(size.rows()));
        }
    }

    /// R100's own last clause: a tab shrinking through a later
    /// declaration can push a pane under the 20x4 floor, refusing
    /// nothing and cropping instead - proven through `apply_size_changed`
    /// (the public method), to show `Runtime` applies whatever the
    /// kernel computes faithfully, with no floor logic of its own that
    /// could get it wrong.
    #[test]
    fn apply_size_changed_lets_a_pane_go_under_the_floor_when_the_kernel_says_so() {
        let (mut state, pane) = fresh_state_with_one_pane();
        let (events_tx, _events_rx) = mpsc::channel();
        let handle = crate::pane::start(
            crate::pty::LaunchSpec {
                argv: vec!["sh".to_string(), "-c".to_string(), "sleep 100".to_string()],
                cwd: "/tmp".to_string(),
                env: test_base_env(),
                size: (80, 24),
            },
            pane,
            std::sync::Arc::new(RealLauncher::default()),
            events_tx,
            TEST_TICK,
            steg_sdk::DEFAULT_SCROLLBACK_LINES,
        )
        .unwrap();
        state.panes.insert(pane, handle);

        let tab_id = state.tree.sessions()[0].tabs()[0].id();
        let client = state.tree.connect_client(steg_sdk::ClientKind::App, None);
        state.tree.view_pane(client, pane).unwrap();
        // Below R100's 20x4 floor on purpose - `declare_size` allows this
        // "when a window grows smaller" (R100's own last clause), and
        // `tab_sizes_now` reports exactly that, unclamped.
        let change = state
            .tree
            .declare_size(client, tab_id, Size::new(5, 1))
            .unwrap();
        assert_eq!(change.panes, vec![(pane, Some(Size::new(5, 1)))]);

        super::apply_size_changed_locked(&mut state, &change);

        let screen = state.panes[&pane].snapshot().unwrap();
        assert_eq!(
            screen.rows.len(),
            1,
            "the terminal was cropped, not refused"
        );
    }

    /// AC #2: `capture_and_dispatch` releases `Runtime`'s state lock
    /// before waiting on the pane's own worker, so a pane whose worker is
    /// busy delays only its own capture, never an unrelated request on a
    /// healthy pane - modelled directly on `runtime::attach::tests::
    /// attach_pane_on_a_busy_panes_own_worker_does_not_stall_an_
    /// unrelated_requests_lock`, with the busy pane's worker held the
    /// same way.
    ///
    /// Negative control, run by hand against this exact test (not
    /// committed as a toggle): editing `capture_and_dispatch` to call
    /// `CaptureSender::capture` while still holding `state`'s lock (never
    /// releasing it first) made the assertion below fail (the unrelated
    /// `pane.capture` on the healthy pane did not answer within its
    /// bound) - recorded on the task; reverted before this test was
    /// committed.
    #[test]
    fn capture_and_dispatch_on_a_busy_panes_own_worker_does_not_stall_an_unrelated_requests_lock() {
        use std::sync::Arc;
        use std::thread;

        use steg_sdk::Request;

        let launcher = Arc::new(HoldingLauncher::default());
        let runtime = Arc::new(Runtime::new(
            Arc::clone(&launcher) as _,
            login(),
            TEST_GRACE,
            TEST_TICK,
            test_random(),
        ));
        let description = steg_sdk::description();
        let context = crate::dispatch::Context::none();

        let busy_session = match runtime.handle(
            &description,
            &context,
            &Request {
                method: "session.new".to_string(),
                params: serde_json::json!({"program": ["sh", "-c", "exec sleep 100"]})
                    .as_object()
                    .unwrap()
                    .clone(),
            },
        ) {
            steg_sdk::Response::Ok(value) => value,
            steg_sdk::Response::Error(error) => panic!("session.new failed: {error:?}"),
        };
        let busy_session_id: steg_sdk::SessionId =
            busy_session["id"].as_str().unwrap().parse().unwrap();

        let other_session = match runtime.handle(
            &description,
            &context,
            &Request {
                method: "session.new".to_string(),
                params: serde_json::json!({"program": ["sh", "-c", "exec sleep 100"]})
                    .as_object()
                    .unwrap()
                    .clone(),
            },
        ) {
            steg_sdk::Response::Ok(value) => value,
            steg_sdk::Response::Error(error) => panic!("session.new failed: {error:?}"),
        };
        let other_target = {
            let state = runtime.state.lock().unwrap();
            let other_session_id: steg_sdk::SessionId =
                other_session["id"].as_str().unwrap().parse().unwrap();
            let tab = &state.tree.session(other_session_id).unwrap().tabs()[0];
            let pane = tab.panes()[0].id();
            format!("{other_session_id}:{}.{pane}", tab.id())
        };

        let (busy_pane, busy_target) = {
            let state = runtime.state.lock().unwrap();
            let tab = &state.tree.session(busy_session_id).unwrap().tabs()[0];
            let pane = tab.panes()[0].id();
            (pane, format!("{busy_session_id}:{}.{pane}", tab.id()))
        };

        {
            let state = runtime.state.lock().unwrap();
            let (cols, rows) = HOLDING_SIZE;
            state.panes[&busy_pane].resize(cols, rows).unwrap();
        }
        launcher.wait_until_held();

        // The held pane's own capture, on its own thread.
        let stuck_runtime = Arc::clone(&runtime);
        let stuck_description = description.clone();
        let stuck_context = context;
        let stuck_request = Request {
            method: "pane.capture".to_string(),
            params: serde_json::json!({"target": busy_target})
                .as_object()
                .unwrap()
                .clone(),
        };
        thread::spawn(move || {
            let _ = stuck_runtime.handle(&stuck_description, &stuck_context, &stuck_request);
        });

        // The real check: an unrelated `pane.capture`, on the healthy
        // pane, run on its own thread so a real bug (the lock held
        // across the wait) hangs this thread, not the test's own,
        // answered through a bounded `recv_timeout`.
        let capture_request = Request {
            method: "pane.capture".to_string(),
            params: serde_json::json!({"target": other_target})
                .as_object()
                .unwrap()
                .clone(),
        };
        let (capture_tx, capture_rx) = mpsc::channel();
        let capture_runtime = Arc::clone(&runtime);
        let capture_description = description.clone();
        let capture_context = context;
        thread::spawn(move || {
            let response =
                capture_runtime.handle(&capture_description, &capture_context, &capture_request);
            let _ = capture_tx.send(response);
        });
        let response = capture_rx
            .recv_timeout(Duration::from_secs(2))
            .unwrap_or_else(|_| {
                panic!(
                    "an unrelated pane.capture must answer within a bound even while a \
                     different pane's own worker is stuck"
                )
            });
        assert!(
            matches!(response, steg_sdk::Response::Ok(_)),
            "{response:?}"
        );
        launcher.let_go();
    }

    // --- `pane.send` ------------------------------------------------------

    /// R17: the program can end between the check of the request and the write.
    #[test]
    fn a_send_whose_program_has_gone_by_the_write_says_nothing_is_running() {
        let response = sent_response(Ok(Intake::Gone));

        let steg_sdk::Response::Error(error) = response else {
            panic!("expected a refusal, got {response:?}")
        };
        assert_eq!(error.code, ErrorCode::ProgramNotRunning);
    }

    /// R18: a pane's thread that goes without answering may have taken the input.
    #[test]
    fn a_send_that_is_never_answered_says_the_input_may_still_arrive() {
        let response = sent_response(Err(crate::error::Error::PaneGone));

        let steg_sdk::Response::Error(error) = response else {
            panic!("expected a failure, got {response:?}")
        };
        assert_eq!(error.code, ErrorCode::EngineFailed);
        assert!(
            error.message.contains("may still arrive"),
            "{}",
            error.message
        );
    }

    /// The status `pane` has at `now`.
    fn status(state: &State, pane: steg_sdk::PaneId, now: Moment) -> Option<steg_sdk::Status> {
        state
            .tree
            .sessions()
            .iter()
            .flat_map(|session| session.tabs())
            .flat_map(|tab| tab.panes())
            .find(|found| found.id() == pane)
            .and_then(|found| found.status(now))
    }

    /// R18 and the lock: a send to a pane whose thread is held waits without the state lock, and
    /// gives up saying the input may still arrive.
    #[test]
    fn a_send_a_held_pane_does_not_answer_says_the_input_may_still_arrive_and_holds_no_lock() {
        use std::sync::Arc;
        use std::thread;

        use steg_sdk::{Request, Response, SessionId};

        let launcher = Arc::new(HoldingLauncher::default());
        let runtime = Arc::new(Runtime::new(
            Arc::clone(&launcher) as _,
            login(),
            TEST_GRACE,
            TEST_TICK,
            test_random(),
        ));
        let call = |method: &str, params: serde_json::Value| {
            runtime.handle(
                &steg_sdk::description(),
                &crate::dispatch::Context::none(),
                &Request {
                    method: method.to_string(),
                    params: params.as_object().unwrap().clone(),
                },
            )
        };
        // A shell pane, so that it can be given a status for a send to end.
        let Response::Ok(session) = call("session.new", serde_json::json!({})) else {
            panic!("session.new failed")
        };
        let session: SessionId = session["id"].as_str().unwrap().parse().unwrap();
        let (pane, target) = {
            let state = runtime.state.lock().unwrap();
            let tab = &state.tree.session(session).unwrap().tabs()[0];
            let pane = tab.panes()[0].id();
            (pane, format!("{session}:{}.{pane}", tab.id()))
        };
        let (cols, rows) = HOLDING_SIZE;
        runtime.state.lock().unwrap().panes[&pane]
            .resize(cols, rows)
            .unwrap();
        launcher.wait_until_held();

        // The send, on a thread of its own, with a limit long enough for the lock to be asked for
        // while it waits.
        let send = |limit: Duration| {
            let runtime = Arc::clone(&runtime);
            let target = target.clone();
            let (answer_tx, answer) = mpsc::channel();
            thread::spawn(move || {
                let response = runtime.send_within(
                    &steg_sdk::description(),
                    &crate::dispatch::Context::none(),
                    &Request {
                        method: "pane.send".to_string(),
                        params: serde_json::json!({"target": target, "text": "x"})
                            .as_object()
                            .unwrap()
                            .clone(),
                    },
                    limit,
                );
                let _ = answer_tx.send(response);
            });
            answer
        };

        let short = send(Duration::from_millis(100))
            .recv_timeout(Duration::from_secs(10))
            .expect("a send with a short limit ends");
        let Response::Error(error) = short else {
            panic!("expected the send to give up, got {short:?}")
        };
        assert_eq!(error.code, ErrorCode::TimedOut);
        assert!(
            error.message.contains("may still arrive"),
            "{}",
            error.message
        );

        // A send ends a finished status in the same hold of the lock as it queues its input, so
        // once the status is seen to have ended, under that lock, the second send has queued.
        let now = Moment::new(Duration::ZERO);
        {
            let mut state = runtime.state.lock().unwrap();
            state.tree.note_command_output_started(pane).unwrap();
            state.tree.note_command_ended(pane, Some(0), now).unwrap();
            assert!(status(&state, pane, now).is_some());
        }
        let long = send(Duration::from_secs(60));
        let (listed_tx, listed) = mpsc::channel();
        let other = Arc::clone(&runtime);
        thread::spawn(move || {
            while status(&other.state.lock().unwrap(), pane, now).is_some() {
                thread::yield_now();
            }
            let response = other.handle(
                &steg_sdk::description(),
                &crate::dispatch::Context::none(),
                &Request {
                    method: "session.list".to_string(),
                    params: serde_json::Map::new(),
                },
            );
            let _ = listed_tx.send(response);
        });
        let listed = listed.recv_timeout(Duration::from_secs(10));
        let waiting = long.try_recv();
        launcher.let_go();

        let response = listed.expect("a waiting send holds the state lock");
        assert!(
            matches!(waiting, Err(mpsc::TryRecvError::Empty)),
            "the send did not wait for the held pane: {waiting:?}"
        );
        assert!(matches!(response, Response::Ok(_)), "{response:?}");
    }

    // --- restored panes (`restore-layout-after-restart` R11, R13) --------

    fn request(method: &str, params: serde_json::Value) -> steg_sdk::Request {
        steg_sdk::Request {
            method: method.to_string(),
            params: params.as_object().unwrap().clone(),
        }
    }

    /// A runtime with one pane running `cat`, marked restored: the runtime, its pane and the
    /// target naming it.
    fn runtime_with_a_restored_pane() -> (Runtime, steg_sdk::PaneId, String) {
        runtime_with_a_restored_pane_running(&["cat"])
    }

    /// [`runtime_with_a_restored_pane`], with `program` in the pane.
    fn runtime_with_a_restored_pane_running(
        program: &[&str],
    ) -> (Runtime, steg_sdk::PaneId, String) {
        let runtime = Runtime::new(
            std::sync::Arc::new(RealLauncher::default()),
            login(),
            TEST_GRACE,
            TEST_TICK,
            test_random(),
        );
        ok(
            &runtime,
            "session.new",
            serde_json::json!({"program": program}),
        );
        let mut state = runtime.state.lock().unwrap();
        let session = &state.tree.sessions()[0];
        let tab = &session.tabs()[0];
        let pane = tab.panes()[0].id();
        let target = format!("{}:{}.{pane}", session.id(), tab.id());
        state.tree.mark_pane_restored(pane).unwrap();
        drop(state);
        (runtime, pane, target)
    }

    fn call(runtime: &Runtime, method: &str, params: serde_json::Value) -> steg_sdk::Response {
        runtime.handle(
            &steg_sdk::description(),
            &crate::dispatch::Context::none(),
            &request(method, params),
        )
    }

    fn ok(runtime: &Runtime, method: &str, params: serde_json::Value) -> serde_json::Value {
        match call(runtime, method, params) {
            steg_sdk::Response::Ok(value) => value,
            steg_sdk::Response::Error(error) => panic!("{method} failed: {error:?}"),
        }
    }

    /// The pane's screen, once it shows `wanted`.
    fn screen_showing(runtime: &Runtime, target: &str, wanted: &str) -> String {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            let screen = ok(
                runtime,
                "pane.capture",
                serde_json::json!({"target": target}),
            );
            let screen = screen.as_str().unwrap().to_string();
            if screen.contains(wanted) {
                return screen;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "{wanted:?} never appeared: {screen:?}"
            );
            std::thread::yield_now();
        }
    }

    #[test]
    fn pane_send_and_api_call_to_a_restored_pane_are_refused_and_nothing_arrives() {
        let (runtime, _, target) = runtime_with_a_restored_pane();

        for (method, params) in [
            (
                "pane.send",
                serde_json::json!({"target": target, "text": "refused-send\n"}),
            ),
            (
                "api.call",
                serde_json::json!(
                    {"method": "pane.send", "target": target, "text": "refused-call\n"}
                ),
            ),
        ] {
            let steg_sdk::Response::Error(error) = call(&runtime, method, params) else {
                panic!("{method} to a restored pane must be refused");
            };
            assert_eq!(error.code, ErrorCode::PaneRestored);
            assert!(error.message.contains("restored"), "{}", error.message);
            assert!(error.message.contains("--force"), "{}", error.message);
            let status = steg_sdk::description()
                .errors
                .iter()
                .find(|record| record.code == error.code)
                .map(|record| record.exit_status);
            assert_eq!(status, Some(1));
        }

        // What was refused would be on the screen ahead of this, which is sent after it.
        ok(
            &runtime,
            "pane.send",
            serde_json::json!({"target": target, "text": "forced\n", "force": true}),
        );
        let screen = screen_showing(&runtime, &target, "forced");
        assert!(!screen.contains("refused"), "{screen:?}");
    }

    #[test]
    fn a_forced_send_ends_the_restored_mark() {
        let (runtime, _, target) = runtime_with_a_restored_pane();
        let shown = || ok(&runtime, "pane.show", serde_json::json!({"target": target}));
        assert_eq!(shown()["restored"], true);

        ok(
            &runtime,
            "pane.send",
            serde_json::json!({"target": target, "text": "a", "force": true}),
        );

        assert_eq!(shown()["restored"], false);
        ok(
            &runtime,
            "pane.send",
            serde_json::json!({"target": target, "text": "b"}),
        );
    }

    #[test]
    fn a_dropped_send_leaves_the_pane_restored() {
        // Raw mode, because a terminal in its ordinary mode throws input away instead of
        // holding it.
        let (runtime, pane, target) = runtime_with_a_restored_pane_running(&[
            "sh",
            "-c",
            "stty raw -echo; printf READY; exec sleep 100",
        ]);
        screen_showing(&runtime, &target, "READY");
        // All the server holds, queued past `pane.send`, which would end the mark.
        let filled = runtime.state.lock().unwrap().panes[&pane]
            .queue_send(SendInput::Text("x".repeat(64 * 1024 * 1024)))
            .unwrap();
        assert_eq!(filled.wait(Duration::from_secs(30)).unwrap(), Intake::Taken);

        let steg_sdk::Response::Error(error) = call(
            &runtime,
            "pane.send",
            serde_json::json!({"target": target, "text": "more", "force": true}),
        ) else {
            panic!("expected the input to be refused");
        };

        assert_eq!(error.code, ErrorCode::InputNotTaken);
        let shown = ok(&runtime, "pane.show", serde_json::json!({"target": target}));
        assert_eq!(shown["restored"], true);
        let steg_sdk::Response::Error(unforced) = call(
            &runtime,
            "pane.send",
            serde_json::json!({"target": target, "text": "more"}),
        ) else {
            panic!("expected a restored pane to refuse an unforced send");
        };
        assert_eq!(unforced.code, ErrorCode::PaneRestored);
    }

    #[test]
    fn a_send_that_gave_up_leaves_the_pane_restored() {
        let launcher = std::sync::Arc::new(HoldingLauncher::default());
        let runtime = Runtime::new(
            std::sync::Arc::clone(&launcher) as _,
            login(),
            TEST_GRACE,
            TEST_TICK,
            test_random(),
        );
        ok(&runtime, "session.new", serde_json::json!({}));
        let (pane, target) = {
            let mut state = runtime.state.lock().unwrap();
            let session = &state.tree.sessions()[0];
            let tab = &session.tabs()[0];
            let pane = tab.panes()[0].id();
            let target = format!("{}:{}.{pane}", session.id(), tab.id());
            state.tree.mark_pane_restored(pane).unwrap();
            (pane, target)
        };
        let (cols, rows) = HOLDING_SIZE;
        runtime.state.lock().unwrap().panes[&pane]
            .resize(cols, rows)
            .unwrap();
        launcher.wait_until_held();

        let response = runtime.send_within(
            &steg_sdk::description(),
            &crate::dispatch::Context::none(),
            &request(
                "pane.send",
                serde_json::json!({"target": target, "text": "x", "force": true}),
            ),
            Duration::from_millis(100),
        );
        launcher.let_go();

        let steg_sdk::Response::Error(error) = response else {
            panic!("expected the send to give up, got {response:?}");
        };
        assert_eq!(error.code, ErrorCode::TimedOut);
        let shown = ok(&runtime, "pane.show", serde_json::json!({"target": target}));
        assert_eq!(shown["restored"], true);
    }

    #[test]
    fn typing_on_an_attachment_ends_the_restored_mark() {
        let (runtime, pane, target) = runtime_with_a_restored_pane();
        let client = {
            let mut state = runtime.state.lock().unwrap();
            let client = state.tree.connect_client(steg_sdk::ClientKind::App, None);
            state.tree.view_pane(client, pane).unwrap();
            client
        };

        runtime.send_input(client, pane, b"typed\n".to_vec());

        let shown = ok(&runtime, "pane.show", serde_json::json!({"target": target}));
        assert_eq!(shown["restored"], false);
        screen_showing(&runtime, &target, "typed");
        ok(
            &runtime,
            "pane.send",
            serde_json::json!({"target": target, "text": "after"}),
        );
    }
}
