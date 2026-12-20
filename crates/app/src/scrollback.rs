//! Fetched scrollback rows, held by their own absolute row identity (doc-9 R15) - no
//! `gpui::Window` anywhere in this module (`.claude/rules/app.md`: "what can be decided
//! without a window is a plain function tested without one"), so it is testable with no
//! window at all, the same way `client.rs`'s own tests already run `Writer`/`Client`
//! against a real socket. Task 05 (a-terminal-to-use-every-day,
//! 05-app-scrollback-request-path) built the request path and the state a reply fills,
//! with `offset` always `0`; this task (08-app-scroll-view) gives it its view half: a
//! real, non-zero `offset`, the decision of which rows the window should draw for it
//! (`rows_to_draw`), when to ask for more (`fetch_decision`), the bound on how much this
//! struct ever holds (`MAX_HELD_ROWS`, evicted from the oldest end), and what an epoch
//! change (a resize) does to all of it (`end_epoch`).
//!
//! **The one piece this module cannot do on its own: the very first page's own starting
//! `RowId`.** `Terminal::oldest_row`'s own doc (`crates/kernel/src/terminal.rs`) calls
//! itself "the way a caller bootstraps into absolute addressing without already knowing a
//! valid id" - but that method is never dispatched over the wire (`crates/server/src/
//! dispatch/pane.rs`'s `page` arm only resolves the target; `crates/server/src/runtime/
//! input.rs`'s `page_and_dispatch` reads `epoch`/`offset` straight from the request's own
//! params, supplied by the caller, never computed from `oldest_row` on the app's behalf).
//! `pane.attach`'s snapshot (`steg_sdk::Screen`, `PaneAttached`) carries no row identity
//! either, unlike the wire protocol's own earlier design: `docs/decisions/decision-2 -
//! stegs-wire-protocol.md` section 3 specifies `rows_ever` on every snapshot and update
//! for exactly this - "a page request says which rows it wants and the answer says which
//! rows it got" - and the implemented `Screen`/`ScreenUpdate` do not carry it. Without a
//! client-visible anchor, this module can still *continue* a fetch once it holds one row
//! (`fetch_decision` walks backward from `self.rows`'s own oldest key), but has no way to
//! mint the first one; `fetch_decision` returns `None` for that case rather than guessing
//! (`RowId { epoch: 0, offset: 0 }` is wrong twice over - it is the live screen's own top
//! in a fresh pane, and always refused once anything has scrolled off or any resize has
//! ended epoch `0`, the two cases that matter most). This is reported on this task's own
//! pull request as a protocol gap, not solved here by inventing a server-side addition
//! C3 did not ask for.

use std::collections::BTreeMap;

use steg_sdk::{MAX_PAGE_ROWS, Page, Row, RowId};

use crate::client::Writer;

/// The most rows this struct ever holds at once, evicted from the oldest end (the end
/// furthest from the live screen) once exceeded - never from the newest end, which must
/// stay exactly adjacent to the live screen's own top for [`Scrollback::rows_to_draw`]'s
/// own splicing to stay correct (module doc). Generous headroom for any real window (tens
/// of rows of scrollback, not thousands, within view at once) while still bounding memory
/// for a person who leaves a pane scrolled far back: a round number comfortably above any
/// realistic `visible_rows`, not a measurement of one.
const MAX_HELD_ROWS: usize = 4096;

/// What continuing a page request needs to know, once a reply is in hand (doc on
/// [`Page::rows`](steg_sdk::Page), `crates/sdk/src/screen.rs`): a short, non-empty page
/// never means the end on its own - only an empty one does, and a caller must never
/// mistake one for the other. Carries what a caller needs to ask again, so nothing outside
/// this module has to re-derive "the last row's own offset, plus one" from a [`RowId`] by
/// hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PageOutcome {
    /// More rows may exist: ask again from here, in the same epoch.
    AskAgain(RowId),
    /// Nothing was there at all - the rows asked for are already gone, or scrollback is
    /// exhausted at that end. The only outcome that means stop asking.
    Exhausted,
}

/// Fetched scrollback rows, keyed by their own absolute identity rather than by where a
/// reply placed them (doc-9 R15), and the current scroll offset: `0` is always exactly
/// the live screen; a caller (`window.rs`) moves it with [`Scrollback::scroll_by`] and
/// resets it with [`Scrollback::reset`]/[`Scrollback::end_epoch`].
pub(crate) struct Scrollback {
    rows: BTreeMap<RowId, Row>,
    offset: u64,
    /// At most one `pane.page` request outstanding at a time (module doc on the request
    /// path; this task's own reviewer finding: `ClientEvent::Page` carries no id of its
    /// own to match a reply against several outstanding requests, so the one guarantee
    /// that keeps a reply unambiguous is never sending a second request before the first
    /// one answers). Set by [`Scrollback::begin_fetch`], cleared by
    /// [`Scrollback::apply_page`] or [`Scrollback::fail_fetch`] - whichever the one
    /// outstanding request's own reply turns out to be.
    in_flight: bool,
    /// Set once a page request comes back empty (`PageOutcome::Exhausted`): nothing
    /// earlier than what this struct already holds exists any more, so
    /// [`Scrollback::fetch_decision`] stops asking rather than repeating the same empty
    /// request on every further scroll. Cleared by [`Scrollback::end_epoch`] - a fresh
    /// epoch has its own history, not yet known to be exhausted anywhere.
    exhausted: bool,
}

impl Scrollback {
    /// Starts with nothing fetched, at offset `0`.
    pub(crate) fn new() -> Self {
        Self {
            rows: BTreeMap::new(),
            offset: 0,
            in_flight: false,
            exhausted: false,
        }
    }

    /// Asks the server for a page, through `writer`'s own page-request path
    /// ([`Writer::page`]) - this module's only caller of it. Takes no `self`: nothing
    /// about a request depends on what this struct has fetched so far, only on which row
    /// to start from and how many to ask for, both named by the caller.
    pub(crate) fn request_page(writer: &mut Writer, first: RowId, max_rows: u16) {
        writer.page(first, max_rows);
    }

    /// Marks a request in flight, before `writer.page` is actually called (`window.rs`'s
    /// own call site calls this first, same order `Scrollback::request_page`'s own doc
    /// already describes callers following) - so the one-at-a-time rule
    /// (`Scrollback::in_flight`'s own doc) holds from the moment the request is decided
    /// on, not from whenever its reply happens to land.
    pub(crate) fn begin_fetch(&mut self) {
        self.in_flight = true;
    }

    /// Clears the in-flight flag after a `pane.page` call answered with a refusal
    /// (`ClientEvent::Page(Err(_))`) rather than a page - leaves `exhausted` untouched,
    /// since a refusal (a malformed request, this app's own bug, say) is not the
    /// protocol's own "nothing there" signal an empty `Page` is, and does not mean trying
    /// again later is pointless the way that does.
    pub(crate) fn fail_fetch(&mut self) {
        self.in_flight = false;
    }

    /// Folds a page reply in, keyed by each row's own absolute identity - overwriting
    /// whatever this struct already held for that id rather than ever duplicating a row
    /// (asking again for rows already held, such as a short page's own continuation
    /// request landing on an identity this struct already has, is harmless here). Returns
    /// what to do next (module doc on [`PageOutcome`]): this is the one place that turns
    /// "fewer rows than asked for" into a decision, so no caller has to compare `page.
    /// rows.len()` against the `max_rows` it asked for, or mistake a short page for the
    /// end.
    pub(crate) fn apply_page(&mut self, page: Page) -> PageOutcome {
        self.in_flight = false;
        let Some((last_id, _)) = page.rows.last() else {
            self.exhausted = true;
            return PageOutcome::Exhausted;
        };
        let next = RowId {
            epoch: last_id.epoch,
            offset: last_id.offset + 1,
        };
        for (id, row) in page.rows {
            self.rows.insert(id, row);
        }
        // Evicted from the oldest end only (module doc on `MAX_HELD_ROWS`): a `BTreeMap`
        // orders by `RowId` ascending, so its own smallest key is always the row furthest
        // from the live screen - never the newest end `rows_to_draw`'s own splicing
        // depends on staying exactly adjacent to it.
        while self.rows.len() > MAX_HELD_ROWS {
            let Some(oldest) = self.rows.keys().next().copied() else {
                break;
            };
            self.rows.remove(&oldest);
        }
        PageOutcome::AskAgain(next)
    }

    /// The row this struct holds for `id`, if any - test code only: `rows_to_draw` reads
    /// `self.rows` directly rather than looking rows up one id at a time, so this never
    /// gained a production caller; kept as the one way a test checks exactly which rows
    /// this struct is holding (eviction, a later page landing, and the like) without
    /// reaching into a private field.
    #[cfg(test)]
    pub(crate) fn row(&self, id: RowId) -> Option<&Row> {
        self.rows.get(&id)
    }

    /// The current scroll offset: `0` is the live screen, otherwise how many rows back
    /// this struct's own held rows have scrolled the view.
    pub(crate) fn offset(&self) -> u64 {
        self.offset
    }

    /// Returns the view to the live screen - R3's own "typing a key or pasting returns
    /// the view to the live screen first" and "scrolling down past the bottom ... returns
    /// to the live screen too". Keeps whatever rows are already held: the same epoch, the
    /// same server-side identity, cheap to show again the next time the person scrolls
    /// back (unlike [`Scrollback::end_epoch`], which must drop them).
    pub(crate) fn reset(&mut self) {
        self.offset = 0;
    }

    /// What an epoch change (a column-count resize) does to this struct (this task's own
    /// reviewer decision 2): returns to the live screen *and* drops every row this struct
    /// held, since none of them can be trusted to still sit where their own `RowId` says -
    /// an id from an ended epoch is answered as gone by the server itself
    /// (`crates/kernel/src/terminal.rs`'s own `RowId` doc), and `rows_to_draw`'s splicing
    /// would otherwise draw an ended epoch's rows as if they were still contiguous with
    /// the resized screen. The simplest honest behaviour this task's own notes name,
    /// chosen over trying to reconcile old rows against a new size: nothing in this app's
    /// design maps one epoch's row onto another's position (the kernel does not either -
    /// that is exactly why a column-count change ends the epoch instead of reflowing
    /// every issued id). `exhausted` is cleared too: a fresh epoch has its own history,
    /// not yet known to hold nothing further back.
    pub(crate) fn end_epoch(&mut self) {
        self.offset = 0;
        self.rows.clear();
        self.in_flight = false;
        self.exhausted = false;
    }

    /// Moves the offset by `delta_rows` (positive further back into scrollback, negative
    /// toward the live screen - `window.rs`'s own wheel handler, confirmed against
    /// `gpui`'s own pinned-commit `terminal_view` crate: a positive `ScrollDelta` pixel
    /// `y` scrolls `Scroll::Delta` positive, i.e. back into history), clamped to `[0,
    /// self.rows.len()]`: never further back than what is actually held (reviewer
    /// decision 4 - this is what keeps the view showing something sensible while a page
    /// fetch is in flight, rather than a blank row or a panic: the view simply stops
    /// moving at the edge of what is held until the fetch lands and the next scroll can
    /// move further). Returns whether the offset actually changed, so a caller knows
    /// whether a repaint is owed.
    pub(crate) fn scroll_by(&mut self, delta_rows: i64) -> bool {
        let held = u64::try_from(self.rows.len()).unwrap_or(u64::MAX);
        let new_offset = if delta_rows >= 0 {
            self.offset
                .saturating_add(delta_rows.unsigned_abs())
                .min(held)
        } else {
            self.offset.saturating_sub(delta_rows.unsigned_abs())
        };
        let changed = new_offset != self.offset;
        self.offset = new_offset;
        changed
    }

    /// Whether, and what, to fetch next, given `visible_rows` (`metrics.visible_rows`) -
    /// a plain decision with no `Writer` in sight (`app.md`: "what can be decided without
    /// a window is a plain function tested without one"; this is the "requesting more
    /// through `request_page` as the offset approaches what is already fetched" half of
    /// Task 08's own brief). `window.rs`'s thin shell does the actual I/O: calls
    /// [`Scrollback::begin_fetch`] then [`Scrollback::request_page`] when this returns
    /// `Some`.
    ///
    /// Prefetches a screenful before the view would actually run out (`self.offset +
    /// visible_rows >= held`), not only once it is exactly at the edge, so scrolling the
    /// last row already held does not have to wait on a round trip before showing
    /// anything past it. Never while a request is already in flight, and never once this
    /// struct has learned there is nothing further back (both `Scrollback`'s own fields,
    /// module doc). Returns `None` with nothing held yet at all - this struct's own
    /// documented gap (module doc): a bare `RowId` is not guessable from nothing, so this
    /// never invents one.
    pub(crate) fn fetch_decision(&self, visible_rows: u16) -> Option<(RowId, u16)> {
        if self.in_flight || self.exhausted {
            return None;
        }
        let held = u64::try_from(self.rows.len()).unwrap_or(u64::MAX);
        if self.offset + u64::from(visible_rows) < held {
            return None;
        }
        let oldest = *self.rows.keys().next()?;
        if oldest.offset == 0 {
            // Nothing earlier can exist in this epoch either - the same "stop asking"
            // this struct would otherwise only learn from a real, empty reply.
            return None;
        }
        let max_rows = u64::from(MAX_PAGE_ROWS).min(oldest.offset);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "max_rows is bounded above by MAX_PAGE_ROWS, a u16, so it always fits \
                      back into one"
        )]
        let max_rows = max_rows as u16;
        Some((
            RowId {
                epoch: oldest.epoch,
                offset: oldest.offset - u64::from(max_rows),
            },
            max_rows,
        ))
    }

    /// Which rows the window should draw right now (Task 08's own brief): the live
    /// screen's own rows, unchanged, at offset `0`; otherwise this struct's own held rows,
    /// newest first, spliced in front of however much of `live` is still visible past
    /// them. Takes no `Writer` and makes no request of its own - purely a read of `self`
    /// and the two row sets a caller already has (R3's own test: "the app's model, given
    /// rows behind the live screen, draws them in place of the current screen with no
    /// call to the writer").
    ///
    /// Clamps the offset to however many rows are actually held, the same bound
    /// [`Scrollback::scroll_by`] already enforces when moving it - defensive here too,
    /// since rows can shrink from under an already-set offset (`MAX_HELD_ROWS`'s own
    /// eviction). Never pads with a blank row to reach `visible_rows`: fewer rows than
    /// asked for simply means `paint_grid` draws fewer, the same "crops, never pads" rule
    /// its own module doc already states for a window taller than the grid.
    pub(crate) fn rows_to_draw(&self, live: &[Row], visible_rows: u16) -> Vec<Row> {
        if self.offset == 0 {
            return live.to_vec();
        }
        let held: Vec<&Row> = self.rows.values().collect();
        let h = u64::try_from(held.len()).unwrap_or(u64::MAX);
        let offset = self.offset.min(h);
        let start = h - offset;
        let mut out = Vec::with_capacity(usize::from(visible_rows));
        for position in start..start.saturating_add(u64::from(visible_rows)) {
            let row = if position < h {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "position < h, and h came from held.len(), a usize, so it \
                              always fits back into one"
                )]
                let index = position as usize;
                held[index].clone()
            } else {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "position >= h here, and the subtraction's own result indexes \
                              live, a plain Vec, so it always fits a usize"
                )]
                let live_index = (position - h) as usize;
                let Some(row) = live.get(live_index) else {
                    break;
                };
                row.clone()
            };
            out.push(row);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write as _};
    use std::os::unix::net::UnixStream;
    use std::time::{Duration, Instant};

    use futures::channel::mpsc::UnboundedReceiver;
    use serde_json::Value;
    use steg_sdk::{CellStyle, Connection, Incoming, Response, Run, Underline, Wide, WireRole};

    use super::*;
    use crate::client::{Client, ClientEvent, pending_pages};

    fn style() -> CellStyle {
        CellStyle {
            fg: None,
            bg: None,
            bold: false,
            italic: false,
            faint: false,
            blink: false,
            inverse: false,
            invisible: false,
            strikethrough: false,
            overline: false,
            underline: Underline::None,
            underline_colour: None,
            wide: Wide::Narrow,
            link: false,
        }
    }

    fn sample_row(text: &str) -> Row {
        vec![Run {
            text: text.to_owned(),
            style: style(),
        }]
    }

    // --- `apply_page`: pure logic, no socket (testing.md: "most logic should be pure, so
    // most tests are cheap unit tests with plain inputs") ---------------------------------

    #[test]
    fn apply_page_of_a_non_empty_reply_says_to_ask_again_from_just_past_the_last_row() {
        let mut scrollback = Scrollback::new();
        let page = Page {
            rows: vec![
                (
                    RowId {
                        epoch: 3,
                        offset: 10,
                    },
                    sample_row("ten"),
                ),
                (
                    RowId {
                        epoch: 3,
                        offset: 11,
                    },
                    sample_row("eleven"),
                ),
            ],
        };

        let outcome = scrollback.apply_page(page);

        assert_eq!(
            outcome,
            PageOutcome::AskAgain(RowId {
                epoch: 3,
                offset: 12
            })
        );
        assert_eq!(
            scrollback.row(RowId {
                epoch: 3,
                offset: 10
            }),
            Some(&sample_row("ten"))
        );
        assert_eq!(
            scrollback.row(RowId {
                epoch: 3,
                offset: 11
            }),
            Some(&sample_row("eleven"))
        );
        assert_eq!(
            scrollback.offset(),
            0,
            "task.md: offset stays 0 until Task 08"
        );
    }

    #[test]
    fn apply_page_of_an_empty_reply_is_exhausted_not_ask_again() {
        let mut scrollback = Scrollback::new();

        let outcome = scrollback.apply_page(Page { rows: Vec::new() });

        assert_eq!(
            outcome,
            PageOutcome::Exhausted,
            "an empty page is the only outcome that means stop asking (Page's own doc)"
        );
    }

    #[test]
    fn apply_page_keeps_earlier_rows_once_a_later_page_lands() {
        let mut scrollback = Scrollback::new();
        scrollback.apply_page(Page {
            rows: vec![(
                RowId {
                    epoch: 0,
                    offset: 0,
                },
                sample_row("first"),
            )],
        });

        scrollback.apply_page(Page {
            rows: vec![(
                RowId {
                    epoch: 0,
                    offset: 1,
                },
                sample_row("second"),
            )],
        });

        assert_eq!(
            scrollback.row(RowId {
                epoch: 0,
                offset: 0
            }),
            Some(&sample_row("first")),
            "a later page must not displace what an earlier one already fetched"
        );
        assert_eq!(
            scrollback.row(RowId {
                epoch: 0,
                offset: 1
            }),
            Some(&sample_row("second"))
        );
    }

    // --- `request_page` against a real test server, over a real socket, with no window
    // (task.md's own words) ----------------------------------------------------------------

    /// A real socket pair standing in for the server (testing-rust.md: a real socket in
    /// one process is cheap and is not a double), with both a real writer thread
    /// (`Writer`) and a real reader thread (`Client::start`) wired to the one
    /// `PendingPages` each takes a clone of - the same harness `client.rs`'s own
    /// `start_writer_and_client` builds, duplicated here since it is private to that
    /// module's own tests (the same reason this file already duplicates `style`/
    /// `sample_row` rather than sharing them).
    fn start_harness(
        stream: u32,
    ) -> (
        UnixStream,
        Connection,
        Client,
        Writer,
        UnboundedReceiver<ClientEvent>,
    ) {
        let (server_side, app_side) = UnixStream::pair().expect("a socket pair");
        server_side
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set a read timeout");
        let reader_handle = app_side.try_clone().expect("clone for the reader");
        let shutdown_handle = app_side.try_clone().expect("clone for shutdown");

        let mut reader_connection = Connection::new(WireRole::Client, steg_sdk::description());
        reader_connection.open_stream(stream);
        let mut writer_connection = Connection::new(WireRole::Client, steg_sdk::description());
        writer_connection.open_stream(stream);

        let (events, receiver) = futures::channel::mpsc::unbounded();
        let pages = pending_pages();
        let client = Client::start(
            reader_handle,
            reader_connection,
            shutdown_handle,
            events.clone(),
            pages.clone(),
        );
        let writer = Writer::new(
            app_side,
            writer_connection,
            stream,
            "sess/tab-1".to_owned(),
            "sess/tab-1/pane-1".to_owned(),
            events,
            pages,
        );

        let mut server_connection = Connection::new(WireRole::Server, steg_sdk::description());
        server_connection.open_stream(stream);
        (server_side, server_connection, client, writer, receiver)
    }

    /// Reads from `server_side` until a `pane.page` request decodes, and answers it with
    /// `page` - bounded, no sleep, the same shape `crates/server/tests/pane_page.rs`'s own
    /// `call_and_read_reply` uses. Returns the request's own `epoch`/`offset`/`rows`
    /// params, read back as plain values, so a caller can assert exactly what a
    /// continuation request asked for.
    fn answer_next_page_request(
        server_side: &mut UnixStream,
        server_connection: &mut Connection,
        page: &Page,
    ) -> (u64, u64, u16) {
        server_side
            .set_read_timeout(Some(Duration::from_millis(50)))
            .expect("set a short read timeout");
        let deadline = Instant::now() + Duration::from_secs(2);
        let (id, epoch, offset, rows) = loop {
            if let Some(Incoming::Request { id, request }) = server_connection.poll() {
                assert_eq!(request.method, "pane.page");
                let epoch = request
                    .params
                    .get("epoch")
                    .and_then(Value::as_u64)
                    .expect("epoch is a u64");
                let offset = request
                    .params
                    .get("offset")
                    .and_then(Value::as_u64)
                    .expect("offset is a u64");
                let rows = request
                    .params
                    .get("rows")
                    .and_then(Value::as_u64)
                    .and_then(|rows| u16::try_from(rows).ok())
                    .expect("rows is a u16");
                break (id, epoch, offset, rows);
            }
            assert!(
                Instant::now() < deadline,
                "no request arrived within the bound"
            );
            let mut buf = [0_u8; 65536];
            match server_side.read(&mut buf) {
                Ok(0) => panic!("the writer's own handle closed with nothing to read"),
                Ok(n) => server_connection.receive(&buf[..n]),
                Err(err)
                    if err.kind() == std::io::ErrorKind::WouldBlock
                        || err.kind() == std::io::ErrorKind::TimedOut => {}
                Err(err) => panic!("read failed: {err}"),
            }
        };
        let reply_bytes = Connection::reply(
            id,
            Response::Ok(serde_json::to_value(page).expect("Page always serialises")),
        );
        server_side
            .write_all(&reply_bytes)
            .expect("write the reply");
        (epoch, offset, rows)
    }

    /// Polls `events` for the next one, bounded - the same shape `client.rs`'s own
    /// `wait_for_event` uses, duplicated here for the same reason this file's other test
    /// helpers already are.
    fn wait_for_page(events: &mut UnboundedReceiver<ClientEvent>) -> Page {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if let Ok(event) = events.try_recv() {
                let ClientEvent::Page(Ok(page)) = event else {
                    panic!("expected a successful Page event, got {event:?}");
                };
                return page;
            }
            assert!(
                Instant::now() < deadline,
                "no event arrived within the bound"
            );
        }
    }

    #[test]
    fn a_requested_pages_rows_land_in_the_struct_keyed_by_their_own_row_id() {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_harness(7);
        let mut scrollback = Scrollback::new();

        let first = RowId {
            epoch: 0,
            offset: 0,
        };
        Scrollback::request_page(&mut writer, first, 10);

        let server_reply = Page {
            rows: vec![
                (
                    RowId {
                        epoch: 0,
                        offset: 0,
                    },
                    sample_row("hello"),
                ),
                (
                    RowId {
                        epoch: 0,
                        offset: 1,
                    },
                    sample_row("world"),
                ),
            ],
        };
        let (epoch, offset, rows) =
            answer_next_page_request(&mut server_side, &mut server_connection, &server_reply);
        assert_eq!((epoch, offset, rows), (0, 0, 10));

        let page = wait_for_page(&mut events);
        let outcome = scrollback.apply_page(page);

        assert_eq!(
            scrollback.row(RowId {
                epoch: 0,
                offset: 0
            }),
            Some(&sample_row("hello")),
            "the requested page's own rows must land in the struct"
        );
        assert_eq!(
            scrollback.row(RowId {
                epoch: 0,
                offset: 1
            }),
            Some(&sample_row("world"))
        );
        assert_eq!(
            outcome,
            PageOutcome::AskAgain(RowId {
                epoch: 0,
                offset: 2
            })
        );
    }

    /// The continuation protocol `Page`'s own doc names, proven through a real
    /// continuation request on the wire, not only through `apply_page`'s own math: a short
    /// page (fewer rows than asked for, simulating the server's own byte-budget trim) is
    /// followed by a second request landing at exactly the last row's own offset plus one,
    /// with no gap and no repeat of a row already held, and its own rows are distinct,
    /// contiguous identities, not a re-fetch of the first page's own rows.
    #[test]
    fn a_short_pages_continuation_request_lands_right_after_the_last_row_with_no_gap_and_no_repeat()
    {
        let (mut server_side, mut server_connection, _client, mut writer, mut events) =
            start_harness(7);
        let mut scrollback = Scrollback::new();

        let first = RowId {
            epoch: 3,
            offset: 10,
        };
        Scrollback::request_page(&mut writer, first, 5);

        // Fewer rows than the 5 asked for - the server trimming a reply to fit the wire
        // (`Page`'s own doc), simulated here rather than actually built wide enough to
        // overflow a real frame.
        let first_reply = Page {
            rows: vec![
                (
                    RowId {
                        epoch: 3,
                        offset: 10,
                    },
                    sample_row("ten"),
                ),
                (
                    RowId {
                        epoch: 3,
                        offset: 11,
                    },
                    sample_row("eleven"),
                ),
            ],
        };
        let (epoch, offset, rows) =
            answer_next_page_request(&mut server_side, &mut server_connection, &first_reply);
        assert_eq!((epoch, offset, rows), (3, 10, 5));

        let page = wait_for_page(&mut events);
        let PageOutcome::AskAgain(next) = scrollback.apply_page(page) else {
            panic!("a non-empty page must say to ask again, never exhausted");
        };
        assert_eq!(
            next,
            RowId {
                epoch: 3,
                offset: 12
            },
            "no gap: the continuation must start right after the last row actually returned"
        );

        Scrollback::request_page(&mut writer, next, 5);
        let second_reply = Page {
            rows: vec![
                (
                    RowId {
                        epoch: 3,
                        offset: 12,
                    },
                    sample_row("twelve"),
                ),
                (
                    RowId {
                        epoch: 3,
                        offset: 13,
                    },
                    sample_row("thirteen"),
                ),
            ],
        };
        let (epoch, offset, rows) =
            answer_next_page_request(&mut server_side, &mut server_connection, &second_reply);
        assert_eq!(
            (epoch, offset, rows),
            (3, 12, 5),
            "the continuation request's own wire params must name exactly `next`, not a \
             gap and not a repeat of offset 11"
        );

        let page = wait_for_page(&mut events);
        scrollback.apply_page(page);

        // Every row from both pages is present, by its own exact identity, with no row
        // fetched twice standing in for another (a repeat would overwrite a *different*
        // row's own content under the wrong id, which these four distinct assertions
        // would catch).
        assert_eq!(
            scrollback.row(RowId {
                epoch: 3,
                offset: 10
            }),
            Some(&sample_row("ten"))
        );
        assert_eq!(
            scrollback.row(RowId {
                epoch: 3,
                offset: 11
            }),
            Some(&sample_row("eleven"))
        );
        assert_eq!(
            scrollback.row(RowId {
                epoch: 3,
                offset: 12
            }),
            Some(&sample_row("twelve"))
        );
        assert_eq!(
            scrollback.row(RowId {
                epoch: 3,
                offset: 13
            }),
            Some(&sample_row("thirteen"))
        );
    }

    // --- Task 08: the view half - offset, splicing, the fetch decision, the bound and
    // --- the epoch reset, all pure and none of it touching a `Writer` --------------------

    /// Seeds a `Scrollback` with `count` rows, by calling `apply_page` directly - the same
    /// "a real socket is cheap, but this struct's own decision logic needs none of it"
    /// reasoning `apply_page_of_a_non_empty_reply_...`'s own tests above already use.
    /// Each row's own text names its *local* index within the batch (`"row 0"`, `"row
    /// 1"`, ...), not its absolute `RowId` offset, so a test reads back which row a draw
    /// picked without caring where in the epoch this batch started; the `RowId`s
    /// themselves start at `start_offset` and run upward, immediately adjacent to a live
    /// screen that would sit right after the last one.
    fn seeded_from(start_offset: u64, count: u64) -> Scrollback {
        let mut scrollback = Scrollback::new();
        let rows = (0..count)
            .map(|index| {
                (
                    RowId {
                        epoch: 0,
                        offset: start_offset + index,
                    },
                    sample_row(&format!("row {index}")),
                )
            })
            .collect();
        scrollback.apply_page(Page { rows });
        scrollback
    }

    /// [`seeded_from`] starting well clear of offset `0` - the common case, where there
    /// is real history behind what is held and `fetch_decision` has further to go. The
    /// one test that cares about the true start of an epoch's history builds that
    /// directly with `seeded_from(0, ...)` instead.
    fn seeded(count: u64) -> Scrollback {
        seeded_from(1000, count)
    }

    fn live_rows(count: u16) -> Vec<Row> {
        (0..count)
            .map(|index| sample_row(&format!("live {index}")))
            .collect()
    }

    #[test]
    fn reset_returns_a_moved_offset_to_zero_and_keeps_the_held_rows() {
        let mut scrollback = seeded(5);
        scrollback.scroll_by(3);
        assert_eq!(scrollback.offset(), 3);

        scrollback.reset();

        assert_eq!(
            scrollback.offset(),
            0,
            "R3: a key or a paste returns to the live screen"
        );
        assert_eq!(
            scrollback.row(RowId {
                epoch: 0,
                offset: 1000
            }),
            Some(&sample_row("row 0")),
            "reset keeps whatever was already held - only end_epoch drops it"
        );
    }

    #[test]
    fn new_output_arriving_while_scrolled_back_does_not_move_the_offset() {
        // R3: "New output arriving while the view is scrolled back does not move it."
        // `Scrollback` has no way to see a `Model` update at all - nothing in this struct
        // reacts to one - so this is really a statement about `window.rs`'s own wiring
        // (`ClientEvent::Update` never touches `scrollback`), proved here the only way a
        // window-less test can: scrolling back, then applying a *page*, the one event
        // this struct does react to, and confirming it alone never moves `offset` either.
        let mut scrollback = seeded(5);
        scrollback.scroll_by(2);
        assert_eq!(scrollback.offset(), 2);

        scrollback.apply_page(Page {
            rows: vec![(
                RowId {
                    epoch: 0,
                    offset: 1005,
                },
                sample_row("row 5"),
            )],
        });

        assert_eq!(
            scrollback.offset(),
            2,
            "a fetched page must never itself move the offset"
        );
    }

    #[test]
    fn end_epoch_returns_to_live_and_drops_every_held_row() {
        let mut scrollback = seeded(5);
        scrollback.scroll_by(3);

        scrollback.end_epoch();

        assert_eq!(scrollback.offset(), 0);
        assert_eq!(
            scrollback.row(RowId {
                epoch: 0,
                offset: 1000
            }),
            None,
            "a resize ends the epoch every held row's own id belonged to - none of them \
             can be trusted any more, so end_epoch must drop them all"
        );
    }

    #[test]
    fn end_epoch_clears_exhausted_so_the_new_epoch_can_be_asked_about() {
        let mut scrollback = seeded(1);
        scrollback.apply_page(Page { rows: Vec::new() }); // learns "nothing earlier"
        assert_eq!(
            scrollback.fetch_decision(80),
            None,
            "control: exhausted must actually suppress a fetch before end_epoch is asked \
             to clear it, or this test would not be exercising end_epoch at all"
        );

        scrollback.end_epoch();
        // Re-seed after the epoch reset - end_epoch dropped every row, so `fetch_decision`
        // has no oldest row to answer from, the same documented gap as a fresh `Scrollback`.
        scrollback.apply_page(Page {
            rows: vec![(
                RowId {
                    epoch: 1,
                    offset: 50,
                },
                sample_row("row 50"),
            )],
        });
        scrollback.scroll_by(200);

        assert!(
            scrollback.fetch_decision(80).is_some(),
            "a fresh epoch must be askable about again, not stuck exhausted from the one \
             that ended"
        );
    }

    #[test]
    fn scroll_by_moves_the_offset_in_either_direction() {
        let mut scrollback = seeded(10);

        assert!(scrollback.scroll_by(4));
        assert_eq!(scrollback.offset(), 4);

        assert!(scrollback.scroll_by(-1));
        assert_eq!(scrollback.offset(), 3);
    }

    #[test]
    fn scroll_by_clamps_at_zero_rather_than_underflowing() {
        let mut scrollback = seeded(10);
        scrollback.scroll_by(2);

        let changed = scrollback.scroll_by(-100);

        assert!(changed);
        assert_eq!(scrollback.offset(), 0);
    }

    #[test]
    fn scroll_by_clamps_at_however_many_rows_are_actually_held() {
        let mut scrollback = seeded(5);

        let changed = scrollback.scroll_by(1000);

        assert_eq!(
            scrollback.offset(),
            5,
            "R3: how far back the view can go is bounded by what is actually held"
        );
        assert!(changed, "it still moved, just not as far as asked");

        let changed_again = scrollback.scroll_by(1000);
        assert!(
            !changed_again,
            "already at the held bound - a second push past it must report no change"
        );
    }

    #[test]
    fn fetch_decision_is_none_with_nothing_held_yet() {
        // The module's own documented gap: with no row's own identity known at all, there
        // is no valid `RowId` to start a first request from.
        let scrollback = Scrollback::new();

        assert_eq!(scrollback.fetch_decision(80), None);
    }

    #[test]
    fn fetch_decision_is_none_while_far_from_the_held_edge() {
        let mut scrollback = seeded(500);
        scrollback.scroll_by(10);

        assert_eq!(
            scrollback.fetch_decision(80),
            None,
            "offset (10) + visible_rows (80) is nowhere near held (500) yet"
        );
    }

    #[test]
    fn fetch_decision_asks_backward_from_the_oldest_held_row_once_near_the_edge() {
        let mut scrollback = seeded(50);
        scrollback.scroll_by(1000); // clamps to 50, exactly at the held edge

        let (first, max_rows) = scrollback
            .fetch_decision(80)
            .expect("at the held edge, more should be requested");

        // seeded starts at offset 1000 (seeded_from's own doc) - the oldest held row is
        // RowId { epoch: 0, offset: 1000 }, with plenty of real history behind it, so
        // this asks for a full MAX_PAGE_ROWS chunk landing exactly adjacent to it, no
        // gap and no overlap with what is already held.
        assert_eq!(
            max_rows, MAX_PAGE_ROWS,
            "a full chunk - there is plenty of room behind 1000"
        );
        assert_eq!(
            first,
            RowId {
                epoch: 0,
                offset: 1000 - u64::from(MAX_PAGE_ROWS),
            },
            "starts exactly MAX_PAGE_ROWS before the oldest held row - no gap, no overlap"
        );
    }

    #[test]
    fn fetch_decision_never_fires_a_second_request_while_one_is_in_flight() {
        let mut scrollback = seeded(50);
        scrollback.scroll_by(1000);
        scrollback.begin_fetch();

        assert_eq!(
            scrollback.fetch_decision(80),
            None,
            "the control for this: without begin_fetch, the line above already proves a \
             request is offered (fetch_decision_asks_backward_from_the_oldest_held_row_\
             once_near_the_edge); begin_fetch alone is what suppresses it here"
        );
    }

    #[test]
    fn apply_page_clears_in_flight_so_a_further_fetch_can_be_asked_for() {
        let mut scrollback = seeded(50);
        scrollback.scroll_by(1000);
        scrollback.begin_fetch();
        assert_eq!(
            scrollback.fetch_decision(80),
            None,
            "control: still in flight"
        );

        scrollback.apply_page(Page {
            rows: vec![(
                RowId {
                    epoch: 0,
                    offset: 999,
                },
                sample_row("row 999"),
            )],
        });

        assert!(
            scrollback.fetch_decision(80).is_some(),
            "a landed reply must clear in_flight, whatever it answered with"
        );
    }

    #[test]
    fn fail_fetch_clears_in_flight_without_marking_exhausted() {
        let mut scrollback = seeded(50);
        scrollback.scroll_by(1000);
        scrollback.begin_fetch();

        scrollback.fail_fetch();

        assert!(
            scrollback.fetch_decision(80).is_some(),
            "a refusal is retryable - it must clear in_flight the same way a real reply \
             does, not leave this struct stuck believing a request is still outstanding"
        );
    }

    #[test]
    fn fetch_decision_stops_once_a_reply_comes_back_empty() {
        let mut scrollback = seeded(50);
        scrollback.scroll_by(1000);

        scrollback.apply_page(Page { rows: Vec::new() });

        assert_eq!(
            scrollback.fetch_decision(80),
            None,
            "an empty reply means nothing earlier exists - fetch_decision must stop \
             asking, not repeat the same request every further scroll"
        );
    }

    #[test]
    fn fetch_decision_is_none_once_the_oldest_held_row_is_already_offset_zero() {
        let mut scrollback = seeded_from(0, 5); // oldest held row is epoch 0, offset 0
        scrollback.scroll_by(1000);

        assert_eq!(
            scrollback.fetch_decision(80),
            None,
            "offset 0 is the very start of the epoch - nothing earlier can exist, so \
             there is nothing left to ask for even though apply_page was never told so"
        );
    }

    #[test]
    fn apply_page_evicts_the_oldest_rows_once_the_held_bound_is_exceeded() {
        let mut scrollback = Scrollback::new();
        let rows = (0..u64::try_from(MAX_HELD_ROWS).expect("MAX_HELD_ROWS fits a u64") + 10)
            .map(|offset| (RowId { epoch: 0, offset }, sample_row("x")))
            .collect();

        scrollback.apply_page(Page { rows });

        assert_eq!(
            scrollback.row(RowId {
                epoch: 0,
                offset: 0
            }),
            None,
            "the oldest ten rows must have been evicted to stay at the bound"
        );
        assert_eq!(
            scrollback.row(RowId {
                epoch: 0,
                offset: 9
            }),
            None,
            "control: confirms the eviction actually removed a contiguous run from the \
             oldest end, not just row 0 alone"
        );
        assert!(
            scrollback
                .row(RowId {
                    epoch: 0,
                    offset: u64::try_from(MAX_HELD_ROWS).expect("fits") + 9,
                })
                .is_some(),
            "the newest row, right up against the live screen, must never be evicted"
        );
    }

    #[test]
    fn rows_to_draw_at_offset_zero_is_exactly_the_live_rows_unchanged() {
        let scrollback = seeded(5);
        let live = live_rows(24);

        let drawn = scrollback.rows_to_draw(&live, 24);

        assert_eq!(
            drawn, live,
            "R3: the live screen's own rows, in place, at offset 0"
        );
    }

    #[test]
    fn rows_to_draw_splices_the_newest_held_rows_in_front_of_the_live_screen() {
        let mut scrollback = seeded(5); // row 0..row 4, adjacent to a 24-row live screen
        scrollback.scroll_by(2);
        let live = live_rows(24);

        let drawn = scrollback.rows_to_draw(&live, 24);

        assert_eq!(
            drawn.len(),
            24,
            "still a full screen's worth, cropped the same as live"
        );
        assert_eq!(
            drawn[0],
            sample_row("row 3"),
            "the two newest held rows (3, 4) go on top, oldest of the two first"
        );
        assert_eq!(drawn[1], sample_row("row 4"));
        assert_eq!(
            drawn[2],
            sample_row("live 0"),
            "the rest of the window is the live screen's own top, unchanged"
        );
        assert_eq!(drawn[23], sample_row("live 21"));
    }

    #[test]
    fn rows_to_draw_past_visible_rows_of_offset_is_entirely_scrollback_with_no_live_row_at_all() {
        let mut scrollback = seeded(50);
        scrollback.scroll_by(30); // offset (30) > visible_rows (24): no live row fits at all
        let live = live_rows(24);

        let drawn = scrollback.rows_to_draw(&live, 24);

        assert_eq!(drawn.len(), 24);
        assert_eq!(
            drawn[0],
            sample_row("row 20"),
            "window starts at held.len() - offset"
        );
        assert_eq!(drawn[23], sample_row("row 43"));
        assert!(
            !drawn.contains(&sample_row("live 0")),
            "far enough back that no live row should appear in the drawn window at all"
        );
    }

    #[test]
    fn rows_to_draw_crops_rather_than_pads_once_both_held_and_live_run_out() {
        // Fewer rows exist, in total, than `visible_rows` asks for (a short pane early in
        // a session, say): the window must crop to whatever actually exists rather than
        // padding the remainder with a blank row.
        let mut scrollback = seeded(3);
        scrollback.scroll_by(3); // the held edge: offset == held, same as scroll_by's own clamp
        let live = live_rows(5);

        let drawn = scrollback.rows_to_draw(&live, 24);

        assert_eq!(
            drawn,
            vec![
                sample_row("row 0"),
                sample_row("row 1"),
                sample_row("row 2"),
                sample_row("live 0"),
                sample_row("live 1"),
                sample_row("live 2"),
                sample_row("live 3"),
                sample_row("live 4"),
            ],
            "exactly the 3 held rows plus all 5 live rows - 8 total, never padded to 24"
        );
    }
}
