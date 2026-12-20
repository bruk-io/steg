//! Fetched scrollback rows, held by their own absolute row identity (doc-9 R15) - no
//! `gpui::Window` anywhere in this module (`.claude/rules/app.md`: "what can be decided
//! without a window is a plain function tested without one"), so it is testable with no
//! window at all, the same way `client.rs`'s own tests already run `Writer`/`Client`
//! against a real socket. This task (a-terminal-to-use-every-day,
//! 05-app-scrollback-request-path) builds the request path and the state a reply fills;
//! nothing outside this module's own `#[cfg(test)]` block calls any of it yet - wiring it
//! into a view, and ever setting `offset` to anything but `0`, is Task 08's own job
//! (08-app-scroll-view).

use std::collections::BTreeMap;

use steg_sdk::{Page, Row, RowId};

use crate::client::Writer;

/// What continuing a page request needs to know, once a reply is in hand (doc on
/// [`Page::rows`](steg_sdk::Page), `crates/sdk/src/screen.rs`): a short, non-empty page
/// never means the end on its own - only an empty one does, and a caller must never
/// mistake one for the other. Carries what a caller needs to ask again, so nothing outside
/// this module has to re-derive "the last row's own offset, plus one" from a [`RowId`] by
/// hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "wired into the window by Task 08")
)]
pub(crate) enum PageOutcome {
    /// More rows may exist: ask again from here, in the same epoch.
    AskAgain(RowId),
    /// Nothing was there at all - the rows asked for are already gone, or scrollback is
    /// exhausted at that end. The only outcome that means stop asking.
    Exhausted,
}

/// Fetched scrollback rows, keyed by their own absolute identity rather than by where a
/// reply placed them (doc-9 R15), and the current scroll offset - always `0` after this
/// task: nothing here ever sets it to anything else (Task 08's own job, task.md's own
/// words).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "wired into the window by Task 08")
)]
pub(crate) struct Scrollback {
    rows: BTreeMap<RowId, Row>,
    offset: u64,
}

impl Scrollback {
    /// Starts with nothing fetched, at offset `0`.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "wired into the window by Task 08")
    )]
    pub(crate) fn new() -> Self {
        Self {
            rows: BTreeMap::new(),
            offset: 0,
        }
    }

    /// Asks the server for a page, through `writer`'s own page-request path
    /// ([`Writer::page`]) - this module's only caller of it. Takes no `self`: nothing
    /// about a request depends on what this struct has fetched so far, only on which row
    /// to start from and how many to ask for, both named by the caller.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "wired into the window by Task 08")
    )]
    pub(crate) fn request_page(writer: &mut Writer, first: RowId, max_rows: u16) {
        writer.page(first, max_rows);
    }

    /// Folds a page reply in, keyed by each row's own absolute identity - overwriting
    /// whatever this struct already held for that id rather than ever duplicating a row
    /// (asking again for rows already held, such as a short page's own continuation
    /// request landing on an identity this struct already has, is harmless here). Returns
    /// what to do next (module doc on [`PageOutcome`]): this is the one place that turns
    /// "fewer rows than asked for" into a decision, so no caller has to compare `page.
    /// rows.len()` against the `max_rows` it asked for, or mistake a short page for the
    /// end.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "wired into the window by Task 08")
    )]
    pub(crate) fn apply_page(&mut self, page: Page) -> PageOutcome {
        let Some((last_id, _)) = page.rows.last() else {
            return PageOutcome::Exhausted;
        };
        let next = RowId {
            epoch: last_id.epoch,
            offset: last_id.offset + 1,
        };
        for (id, row) in page.rows {
            self.rows.insert(id, row);
        }
        PageOutcome::AskAgain(next)
    }

    /// The row this struct holds for `id`, if any - what a scroll view (Task 08) reads to
    /// draw one line of scrollback.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "wired into the window by Task 08")
    )]
    pub(crate) fn row(&self, id: RowId) -> Option<&Row> {
        self.rows.get(&id)
    }

    /// The current scroll offset - always `0` after this task (module doc).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "wired into the window by Task 08")
    )]
    pub(crate) fn offset(&self) -> u64 {
        self.offset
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
}
