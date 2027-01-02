//! "Settings: Copy from programs…" (`turn-off-programs-copying-to-the-clipboard` R6, R7): the row,
//! its step, a change from outside, and a server that has not said. What the row and its choices
//! say at the far end is tested in `palette.rs`.

use steg_sdk::{Connection, WireRole, description};

use super::*;
use crate::clipboard_setting::ClipboardSetting;
use crate::option_key::OptionKey;
use crate::startup::Attached;
use crate::window::tab_target;

const ROW: &str = "Settings: Copy from programs";

fn step() -> Option<(String, usize)> {
    Some((ROW.to_owned(), 2))
}

impl Shown<'_> {
    fn copying_is(&mut self, value: &str) {
        self.event(TreeEvent::SettingChanged {
            name: "program-clipboard".to_owned(),
            value: value.to_owned(),
        });
    }

    fn copying(&mut self) -> Option<ClipboardSetting> {
        self.with(|window, _, _| window.phase.program_clipboard())
    }

    fn open_copying(&mut self) {
        self.press("cmd-shift-p", false);
        self.commit(ROW);
        self.press("enter", false);
        self.let_go("enter");
    }

    fn copying_at(&mut self) -> Option<(String, usize)> {
        self.with(|window, _, _| window.phase.palette()?.shown())
    }

    /// Every `setting.set` sent and not read yet.
    fn copying_sent(&mut self) -> Vec<Map<String, Value>> {
        self.with(|window, _, _| mark(&mut window.phase));
        let mut sent = Vec::new();
        loop {
            match self.server.next() {
                Sent::Call(method, params) if method == "setting.set" => sent.push(params),
                Sent::Call(..) => {}
                Sent::Typed { .. } => return sent,
            }
        }
    }

    fn answer_copying(&mut self, response: Response) {
        let event = self.server.answered("setting.set", response);
        self.with(|window, _, cx| {
            window.handle_client_event(event, cx);
        });
    }
}

fn set_to(value: &str) -> Map<String, Value> {
    Map::from_iter([
        ("target".to_owned(), json!("program-clipboard")),
        ("value".to_owned(), json!(value)),
    ])
}

#[gpui::test]
fn each_choice_is_sent_once_and_only_the_server_says_what_is_in_force(cx: &mut TestAppContext) {
    for (downs, value) in [(0, "on"), (1, "off")] {
        let mut shown = Shown::new(cx);
        shown.copying_sent();
        shown.open_copying();
        assert_eq!(shown.copying_at(), step());
        for _ in 0..downs {
            shown.press("down", false);
        }
        shown.press("enter", false);
        shown.press("enter", false);
        assert_eq!(shown.copying_sent(), [set_to(value)]);
        assert_eq!(shown.copying_at(), None, "it waits");
        shown.answer_copying(done());
        assert!(shown.with(|window, _, _| !is_open(&window.phase)));
        assert_eq!(shown.copying(), None, "a reply says nothing of the value");
    }
}

#[gpui::test]
fn what_matches_neither_lists_none_and_backspace_and_escape_leave(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.open_copying();
    shown.commit("x");
    assert_eq!(shown.copying_at(), Some((format!("{ROW} x"), 0)));
    shown.press("backspace", false);
    assert_eq!(shown.copying_at(), step());
    shown.press("backspace", false);
    assert_eq!(shown.typed().as_deref(), Some(">"));
    shown.press("escape", false);
    shown.let_go("escape");
    shown.open_copying();
    shown.press("escape", false);
    assert!(shown.with(|window, _, _| !is_open(&window.phase)));
}

#[gpui::test]
fn a_change_from_outside_is_followed_with_the_palette_open(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.press("cmd-shift-p", false);
    for (value, expected) in [
        ("off", Some(ClipboardSetting::Off)),
        ("on", Some(ClipboardSetting::On)),
        ("ask", None),
    ] {
        shown.copying_is(value);
        assert_eq!(shown.copying(), expected);
        assert!(shown.with(|window, _, _| is_open(&window.phase)));
    }
}

#[gpui::test]
fn a_server_that_does_not_know_the_setting_is_said_to_need_to_be_newer(cx: &mut TestAppContext) {
    for refusal in [refused, gone] {
        let mut shown = Shown::new(cx);
        shown.copying_sent();
        shown.open_copying();
        shown.press("down", false);
        shown.press("enter", false);
        assert_eq!(shown.copying_sent(), [set_to("off")]);
        shown.answer_copying(refusal());
        assert_eq!(shown.copying_at(), step());
        assert_eq!(shown.copying(), None);
    }
}

#[gpui::test]
fn it_is_chosen_with_no_session_open(cx: &mut TestAppContext) {
    let mut shown = Shown::of(first_session_ended(&[session_record(2, 2)]), cx);
    shown.event(TreeEvent::SessionClosed { id: session(2) });
    shown.event(TreeEvent::SessionClosed { id: session(1) });
    shown.open_copying();
    assert_eq!(shown.copying_at(), step());
}

#[gpui::test]
fn a_new_attach_without_the_value_drops_the_old_one(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let mut shown = Shown::new(cx);
    shown.copying_is("off");
    shown.with(|window, _, cx| {
        window.handle_client_event(ClientEvent::Disconnected, cx);
    });
    let (stream, _server) = UnixStream::pair().expect("a socket pair");
    let clone = |stream: &UnixStream| stream.try_clone().expect("clone the socket");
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
        panes: Vec::new(),
        watching: true,
        pane_records: Vec::new(),
        theme_setting: ThemeSetting::Dark,
        bar_position: None,
        terminal_font: crate::font_setting::TerminalFont::default(),
        terminal_themes: crate::theme_colours::TerminalThemes::default(),
        cursor_animation_enabled: true,
        program_clipboard: None,
        option_key: OptionKey::Alt,
        scrollback_lines: None,
        pending_tree_events: Vec::new(),
    };
    shown.with(|window, gpui_window, cx| {
        window.apply_startup_result(Ok(Ok(attached)), gpui_window, cx);
    });
    assert_eq!(shown.copying(), None);
}
