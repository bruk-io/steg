//! The window following the server's font settings
//! (`choose-the-terminal-font-and-text-size` R4). In a window that draws for real, over a server
//! that answers only when it is told to.

use gpui::{Pixels, px, size};
use steg_sdk::{Connection, Incoming, SettingRecord, WireRole, description};
use steg_ui::foundations;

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

/// R4 for the other three. The test platform has no installed family, so a chosen family is
/// refused and a chosen fallback skipped. What is made of installed ones is covered over fake
/// answers in `metrics.rs`.
#[gpui::test]
fn setting_changed_changes_the_family_ligatures_and_fallbacks(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    // The settings the window measured with, and what it draws with.
    let drawn = |shown: &mut Shown<'_>| {
        shown.with(|window, _, _| {
            let attachment = attachment_of(&mut window.phase);
            let whole = &attachment.metrics;
            for state in attachment.panes.values() {
                assert_eq!(state.metrics.family, whole.family);
                assert_eq!(state.metrics.ligatures, whole.ligatures);
                assert_eq!(state.metrics.fallbacks, whole.fallbacks);
            }
            let chosen = &attachment.measured_with;
            (
                chosen.family().map(str::to_owned),
                chosen.fallbacks().to_vec(),
                whole.family.to_string(),
                whole.ligatures,
                whole.fallbacks.to_vec(),
            )
        })
    };
    let (.., before, ligatures, _) = drawn(&mut shown);
    assert!(!ligatures);

    shown.setting_is("font", "Not Installed");
    shown.setting_is("ligatures", "on");
    shown.setting_is("font-fallbacks", "Nowhere");
    let own = foundations::FONT_TERMINAL
        .iter()
        .map(|name| (*name).to_owned());
    let own: Vec<String> = own.filter(|name| *name != before).collect();
    let (family, fallbacks, kept, ligatures, order) = drawn(&mut shown);
    assert_eq!(family.as_deref(), Some("Not Installed"));
    assert_eq!(fallbacks, ["Nowhere"]);
    assert_eq!((kept, ligatures), (before, true));
    assert_eq!(order, own);

    shown.setting_is("font", "auto");
    shown.setting_is("ligatures", "off");
    shown.setting_is("font-fallbacks", "");
    let (family, fallbacks, _, ligatures, _) = drawn(&mut shown);
    assert_eq!((family, ligatures), (None, false));
    assert!(fallbacks.is_empty());
}

/// Opens a window at the largest text size on a tab of one pane, too small for it, and gives
/// the sizes it declares, up to and including the pane's and whatever was sent with it, with the
/// size the server has the pane at.
fn declared_on_opening_too_small(cx: &mut TestAppContext) -> (Vec<(String, Value)>, (u16, u16)) {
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
        bar_position: None,
        cursor_animation_enabled: true,
        program_clipboard: None,
        option_key: OptionKey::Alt,
        scrollback_lines: None,
        terminal_font: TerminalFont::from_records(&[largest]),
        terminal_themes: crate::theme_colours::TerminalThemes::default(),
        pending_tree_events: Vec::new(),
    };
    shown.with(|window, gpui_window, cx| {
        window.apply_startup_result(Ok(Ok(attached)), gpui_window, cx);
    });

    let mut connection = Connection::new(WireRole::Server, description());
    connection.open_stream(7);
    let mut declared = Vec::new();
    // Startup sends all it has to say at once: after the first of it, the rest is read until
    // the socket has been quiet for a while.
    loop {
        while let Some(incoming) = connection.poll() {
            if let Incoming::Request { request, .. } = incoming
                && request.method.ends_with(".declare-size")
            {
                declared.push((request.method, request.params.into()));
            }
        }
        if !declared.is_empty() {
            server
                .set_read_timeout(Some(Duration::from_millis(500)))
                .expect("set a read timeout");
        }
        let mut buf = [0_u8; 65536];
        match server.read(&mut buf) {
            Ok(0) => panic!("the connection closed"),
            Ok(n) => connection.receive(&buf[..n]),
            Err(_) if !declared.is_empty() => break,
            Err(error) => panic!("no size declared: {error}"),
        }
    }
    (declared, kept)
}

/// R9, for a window opened when the text is already too large for its pane. The window's own
/// thread reads the socket, which GPUI's test scheduler has to be told to allow.
#[gpui::test]
fn a_window_opened_too_small_for_its_text_keeps_the_panes_size(cx: &mut TestAppContext) {
    let (declared, kept) = declared_on_opening_too_small(cx);
    let (method, params) = &declared[0];
    assert_eq!(method, "pane.declare-size");
    assert_eq!(params["columns"], json!(kept.0));
    assert_eq!(params["rows"], json!(kept.1));
}

/// R9: the server would give the pane its share of a tab's size once no window shows it.
#[gpui::test]
fn a_window_opened_too_small_for_its_text_tells_the_tab_no_size(cx: &mut TestAppContext) {
    let (declared, _) = declared_on_opening_too_small(cx);
    let methods: Vec<_> = declared.iter().map(|(method, _)| method.as_str()).collect();
    assert_eq!(methods, ["pane.declare-size"]);
}

fn call(method: &str, value: Option<&str>) -> Sent {
    let mut params = Map::from_iter([("target".to_owned(), json!("font-size"))]);
    if let Some(value) = value {
        params.insert("value".to_owned(), json!(value));
    }
    Sent::Call(method.to_owned(), params)
}

impl Shown<'_> {
    /// Every setting call sent and not read yet. Nothing may have been typed into a pane.
    fn setting_calls(&mut self) -> Vec<Sent> {
        self.with(|window, _, _| mark(&mut window.phase));
        let mut calls = Vec::new();
        loop {
            match self.server.next() {
                Sent::Typed { bytes, .. } if bytes == b"mark" => return calls,
                Sent::Call(method, params) if method.starts_with("setting.") => {
                    calls.push(Sent::Call(method, params));
                }
                Sent::Call(..) => {}
                typed @ Sent::Typed { .. } => panic!("{typed:?} reached a pane"),
            }
        }
    }
}

/// R11: nothing but `font-size` is unset.
#[gpui::test]
fn cmd_0_unsets_the_text_size_and_nothing_else(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.setting_is("font-size", "18");
    shown.press("cmd-0", false);
    assert_eq!(shown.setting_calls(), [call("setting.unset", None)]);
}

/// R10: the window counts from what it has sent, and a held key steps.
#[gpui::test]
fn the_size_keys_send_the_size_from_the_one_in_force(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-=", false);
    shown.press("cmd-=", true);
    shown.press("cmd-+", false);
    shown.press("cmd--", false);
    let sets = ["14", "15", "16", "15"].map(|size| call("setting.set", Some(size)));
    assert_eq!(shown.setting_calls(), sets);
}

/// R10: neither the palette nor the size keys leak to a program, and the palette sends nothing.
#[gpui::test]
fn with_the_palette_open_the_size_keys_do_nothing(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-shift-p", false);
    for key in ["cmd-=", "cmd-+", "cmd--", "cmd-0"] {
        shown.press(key, false);
    }
    assert_eq!(shown.setting_calls(), []);
    assert!(shown.with(|window, _, _| is_open(&window.phase)));
}

#[gpui::test]
fn a_size_key_closes_the_find_field(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-f", false);
    shown.let_go("cmd-f");
    assert!(shown.with(|window, _, _| window.phase.find().is_some()));
    shown.press("cmd-=", false);
    assert!(shown.with(|window, _, _| window.phase.find().is_none()));
    assert_eq!(shown.setting_calls(), [call("setting.set", Some("14"))]);
}

/// R14.
#[gpui::test]
fn choosing_a_size_action_in_the_palette_runs_it_and_closes_the_palette(cx: &mut TestAppContext) {
    let rows = [
        ("text: larger", call("setting.set", Some("14"))),
        ("text: smaller", call("setting.set", Some("12"))),
        ("text: default", call("setting.unset", None)),
    ];
    for (typed, sent) in rows {
        let mut shown = Shown::new(cx);
        shown.press("cmd-shift-p", false);
        shown.with(|window, _, _| {
            window.phase.press_palette_key(Key::Text(typed.to_owned()));
        });
        shown.press("enter", false);
        assert!(
            !shown.with(|window, _, _| is_open(&window.phase)),
            "{typed}"
        );
        assert_eq!(shown.setting_calls(), [sent], "{typed}");
    }
}
