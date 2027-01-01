//! The window following the server's font settings
//! (`choose-the-terminal-font-and-text-size` R4). In a window that draws for real, over a server
//! that answers only when it is told to.

use gpui::{Pixels, px, size};
use steg_sdk::{Connection, Incoming, SettingRecord, WireRole, description};

use super::*;
use crate::font_setting::TerminalFont;
use crate::option_key::OptionKey;
use crate::startup::{Attached, PaneAttachment};
use crate::theme_setting::ThemeSetting;
use crate::window::reconciliation_cycle_tests::sample_attached;
use crate::window::tab_target;

impl Shown<'_> {
    fn setting_is(&mut self, name: &str, value: &str) {
        self.event(TreeEvent::SettingChanged {
            name: name.to_owned(),
            value: value.to_owned(),
        });
    }

    /// The text size and line height the window and each of its panes draw with.
    fn drawn_with(&mut self) -> (Pixels, Pixels) {
        self.with(|window, _, _| {
            let attachment = attachment_of(&mut window.phase);
            let whole = &attachment.metrics;
            for state in attachment.panes.values() {
                assert_eq!(state.metrics.font_size, whole.font_size);
                assert_eq!(state.metrics.line_height, whole.line_height);
                assert_eq!(state.metrics.cell_width, whole.cell_width);
            }
            (whole.font_size, whole.line_height)
        })
    }
}

#[gpui::test]
fn setting_changed_changes_what_an_open_window_draws_with(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.setting_is("font-size", "18");
    assert_eq!(shown.drawn_with(), (px(18.0), px(28.0)));
    shown.setting_is("line-height", "40");
    assert_eq!(shown.drawn_with(), (px(18.0), px(40.0)));
    shown.setting_is("line-height", "auto");
    // `unset` sends the default.
    shown.setting_is("font-size", "13");
    assert_eq!(shown.drawn_with(), (px(13.0), px(20.0)));
}

/// R9, for a window opened when the text is already too large for its pane. The window's own
/// thread reads the socket, which GPUI's test scheduler has to be told to allow.
#[gpui::test]
fn a_window_opened_too_small_for_its_text_keeps_the_panes_size(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let mut shown = Shown::new(cx);
    shown.cx.simulate_resize(size(px(400.0), px(300.0)));
    let (stream, mut server) = UnixStream::pair().expect("a socket pair");
    server
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("set a read timeout");
    let clone = |stream: &UnixStream| stream.try_clone().expect("clone the socket");
    let snapshot = sample_attached(7).snapshot;
    let kept = (snapshot.size.columns(), snapshot.size.rows());
    let largest = SettingRecord {
        name: "font-size".to_owned(),
        value: "72".to_owned(),
        default: "13".to_owned(),
    };
    let attached = Attached {
        shutdown_handle: clone(&stream),
        write_handle: clone(&stream),
        stream,
        connection: Connection::new(WireRole::Client, description()),
        tab_target: tab_target(session(1), TabId::from_raw(1)),
        sessions: both_sessions().to_vec(),
        session_id: session(1),
        tab_id: TabId::from_raw(1),
        current_pane: pane(1),
        layout: Layout::Pane(pane(1)),
        zoomed: None,
        panes: vec![PaneAttachment {
            pane_id: pane(1),
            stream_id: 7,
            snapshot,
            run: None,
            pane_target: "pane".to_owned(),
        }],
        watching: true,
        pane_records: Vec::new(),
        theme_setting: ThemeSetting::Dark,
        cursor_animation_enabled: true,
        option_key: OptionKey::Alt,
        terminal_font: TerminalFont::from_records(&[largest]),
        pending_tree_events: Vec::new(),
    };
    shown.with(|window, gpui_window, cx| {
        window.apply_startup_result(Ok(Ok(attached)), gpui_window, cx);
    });

    let mut connection = Connection::new(WireRole::Server, description());
    connection.open_stream(7);
    let declared = loop {
        if let Some(Incoming::Request { request, .. }) = connection.poll() {
            if request.method == "pane.declare-size" {
                break request.params;
            }
            continue;
        }
        let mut buf = [0_u8; 65536];
        let n = server.read(&mut buf).expect("read what the window sent");
        assert_ne!(n, 0, "the connection closed with no size declared");
        connection.receive(&buf[..n]);
    };
    assert_eq!(declared["columns"], json!(kept.0));
    assert_eq!(declared["rows"], json!(kept.1));
}
