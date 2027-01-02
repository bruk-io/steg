//! Choosing the theme (R61), and the window following the server's setting (R60). In a window that
//! draws and dispatches for real, over a server that answers only when it is told to. Unless a test
//! says otherwise macOS is dark.

use steg_sdk::{Connection, WireRole, description};
use steg_ui::foundations::Appearance;

use super::*;
use crate::layout::pane_rectangles;
use crate::option_key::OptionKey;
use crate::startup::Attached;
use crate::window::tab_target;

const DARK: Appearance = Appearance::Dark;
const LIGHT: Appearance = Appearance::Light;

/// The middle of the second row, from the top of the window.
const SECOND_ROW: f32 = 232.0;

/// A way to choose dark, and its name.
type Way = (&'static str, fn(&mut Shown<'_>));

fn set_to(value: &str) -> Sent {
    let params = [
        ("target".to_owned(), json!("appearance")),
        ("value".to_owned(), json!(value)),
    ];
    Sent::Call("setting.set".to_owned(), Map::from_iter(params))
}

fn step() -> Option<(String, usize)> {
    Some(("Settings: Theme".to_owned(), 3))
}

impl Shown<'_> {
    /// Whether the panes are drawn light or dark. The fill of the current one is white at 10% in
    /// the dark, and white in the light (R59).
    fn drawn(&mut self) -> Appearance {
        let current =
            self.with(|window, _, _| current_pane_for_display(attachment_of(&mut window.phase)));
        self.with(|_, window, _| {
            let content =
                tabs::pane_area(window.viewport_size(), crate::bar_setting::BarPosition::Top);
            let scale = window.scale_factor();
            let whole = window.viewport_size().scale(scale);
            let rectangles = pane_rectangles(&side_by_side(), content);
            let pane = rectangles.iter().find(|(id, _)| *id == current);
            let at = pane.expect("the current pane").1.center().scale(scale);
            let quads = window.painted_quads();
            let mut fills = quads
                .iter()
                .filter(|quad| quad.bounds.size != whole && quad.bounds.contains(&at))
                .filter_map(|quad| quad.background.as_solid())
                .filter(|fill| fill.a > 0.0);
            let fill = fills.next().expect("the pane has a fill");
            if fill.a > 0.5 { LIGHT } else { DARK }
        })
    }

    fn theme_is(&mut self, value: &str) {
        self.event(TreeEvent::SettingChanged {
            name: "appearance".to_owned(),
            value: value.to_owned(),
        });
    }

    fn setting(&mut self) -> ThemeSetting {
        self.with(|window, _, _| window.theme_setting)
    }

    fn macos_is(&mut self, appearance: Appearance) {
        self.with(|window, _, cx| {
            window.macos = appearance;
            cx.notify();
        });
    }

    fn run_theme(&mut self) {
        self.press("cmd-,", false);
        assert_eq!(self.typed().as_deref(), Some(">settings"));
        self.press("enter", false);
        self.let_go("enter");
    }

    fn at(&mut self) -> Option<(String, usize)> {
        self.with(|window, _, _| window.phase.palette()?.shown())
    }

    fn is_closed(&mut self) -> bool {
        self.with(|window, _, _| !is_open(&window.phase))
    }

    /// Every theme sent and not read yet. Nothing may have been typed into a pane.
    fn themes(&mut self) -> Vec<Sent> {
        self.with(|window, _, _| mark(&mut window.phase));
        let mut themes = Vec::new();
        loop {
            match self.server.next() {
                Sent::Typed { bytes, .. } if bytes == b"mark" => return themes,
                Sent::Call(method, params) if method == "setting.set" => {
                    themes.push(Sent::Call(method, params));
                }
                Sent::Call(..) => {}
                typed @ Sent::Typed { .. } => panic!("{typed:?} reached a pane"),
            }
        }
    }

    /// Answers the oldest `setting.set` that [`Self::themes`] read, as the window hears it.
    fn answer_theme(&mut self, response: Response) {
        let event = self.server.answered("setting.set", response);
        self.with(|window, _, cx| {
            window.handle_client_event(event, cx);
        });
    }
}

fn at_the_theme_step(cx: &mut TestAppContext) -> Shown<'_> {
    let mut shown = Shown::new(cx);
    shown.run_theme();
    assert_eq!(shown.at(), step());
    shown
}

#[gpui::test]
fn the_window_is_drawn_as_the_server_says_and_as_macos_only_when_it_says_so(
    cx: &mut TestAppContext,
) {
    let mut shown = Shown::new(cx);
    assert_eq!(shown.drawn(), DARK);
    shown.theme_is("light");
    assert_eq!(shown.drawn(), LIGHT);
    // Pinned, whatever macOS does.
    for macos in [LIGHT, DARK] {
        for (value, expected) in [("light", LIGHT), ("dark", DARK)] {
            shown.theme_is(value);
            shown.macos_is(macos);
            assert_eq!(shown.drawn(), expected);
        }
    }
    // `unset` sends the default, and a newer server may send a value not known here.
    for value in ["system", "sepia"] {
        shown.theme_is("light");
        shown.theme_is(value);
        for macos in [LIGHT, DARK] {
            shown.macos_is(macos);
            assert_eq!(shown.drawn(), macos);
        }
    }
    shown.event(TreeEvent::SettingChanged {
        name: "font".to_owned(),
        value: "light".to_owned(),
    });
    assert_eq!(shown.drawn(), DARK);
}

#[gpui::test]
fn it_outlives_the_connection(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.theme_is("light");
    shown.with(|window, _, cx| {
        window.handle_client_event(ClientEvent::Disconnected, cx);
    });
    assert_eq!(shown.setting(), ThemeSetting::Light);
}

/// What was read as the window opened, and then the change that came while it did. The window's own
/// thread reads the socket, which GPUI's test scheduler has to be told to allow.
#[gpui::test]
fn a_change_during_the_opening_is_applied_after_the_value_read(cx: &mut TestAppContext) {
    for (events, expected) in [
        (vec![], ThemeSetting::Dark),
        (vec!["light"], ThemeSetting::Light),
        (vec!["light", "system"], ThemeSetting::FollowsMacos),
    ] {
        cx.executor().allow_parking();
        let mut shown = Shown::new(cx);
        let (stream, _server) = UnixStream::pair().expect("a socket pair");
        let clone = |stream: &UnixStream| stream.try_clone().expect("clone the socket");
        let events = events.into_iter().map(|value| {
            ClientEvent::Tree(TreeEvent::SettingChanged {
                name: "appearance".to_owned(),
                value: value.to_owned(),
            })
        });
        // The last says that all before it have been heard.
        let last = ClientEvent::Tree(TreeEvent::SessionClosed { id: session(1) });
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
            pending_tree_events: events.chain([last]).collect(),
        };
        shown.with(|window, gpui_window, cx| {
            window.apply_startup_result(Ok(Ok(attached)), gpui_window, cx);
            assert_eq!(window.theme_setting, ThemeSetting::Dark);
            assert_eq!(window.phase.option_key(), OptionKey::Alt);
        });
        let deadline = Instant::now() + Duration::from_secs(5);
        while shown.with(|window, _, _| {
            matches!(
                attachment_of(&mut window.phase).reconciliation,
                Reconciliation::Idle
            )
        }) {
            assert!(Instant::now() < deadline, "the events never arrived");
            std::thread::yield_now();
        }
        assert_eq!(shown.setting(), expected);
    }
}

#[gpui::test]
fn a_theme_chosen_by_key_or_by_click_is_sent_once_and_drawn_once_answered(cx: &mut TestAppContext) {
    let ways: [Way; 4] = [
        ("arrows", |shown| {
            shown.press("down", false);
            shown.press("enter", false);
        }),
        ("typing", |shown| {
            shown.press("d", false);
            shown.commit("ar");
            shown.press("enter", false);
        }),
        ("a click", |shown| shown.click_at(SECOND_ROW, 1)),
        ("a double click", |shown| {
            shown.click_at(SECOND_ROW, 1);
            shown.click_at(SECOND_ROW, 2);
        }),
    ];
    for (name, way) in ways {
        let mut shown = at_the_theme_step(cx);
        shown.macos_is(LIGHT);
        way(&mut shown);
        // Again before the answer, held and pressed anew, and another theme.
        shown.press("enter", true);
        shown.let_go("enter");
        shown.press("enter", false);
        shown.press("down", false);
        shown.press("enter", false);
        shown.click_at(SECOND_ROW, 1);
        shown.press("cmd-,", false);
        assert_eq!(shown.at(), None, "{name}: it waits");
        assert!(!shown.is_closed(), "{name}");
        assert_eq!(shown.themes(), [set_to("dark")], "{name}");
        assert_eq!(shown.setting(), ThemeSetting::FollowsMacos, "{name}");

        // No event comes with it, as from a server that sends none.
        shown.answer_theme(done());
        assert!(shown.is_closed(), "{name}");
        assert_eq!(shown.drawn(), DARK, "{name}");
        // The Return is still down.
        shown.press("enter", true);
        shown.assert_nothing_reached_a_pane();
        shown.assert_the_next_key_reaches_the_pane();
    }
}

#[gpui::test]
fn following_macos_again_is_asked_for_as_a_value(cx: &mut TestAppContext) {
    let mut shown = at_the_theme_step(cx);
    shown.theme_is("light");
    shown.press("enter", false);
    assert_eq!(shown.themes(), [set_to("system")]);
    shown.answer_theme(done());
    assert_eq!(shown.drawn(), DARK);
}

#[gpui::test]
fn a_refused_theme_changes_nothing_and_leaves_the_palette_open(cx: &mut TestAppContext) {
    for refusal in [refused, gone] {
        let mut shown = at_the_theme_step(cx);
        shown.press("l", false);
        shown.press("i", false);
        shown.press("enter", false);
        assert_eq!(shown.themes(), [set_to("light")]);
        shown.answer_theme(refusal());
        let still = Some(("Settings: Theme li".to_owned(), 1));
        assert_eq!(shown.at(), still);
        assert_eq!(shown.setting(), ThemeSetting::FollowsMacos);
    }
}

/// Another client's change came between the request and its answer, and is the later of the two as
/// far as can be told.
#[gpui::test]
fn an_event_between_the_request_and_its_answer_stands(cx: &mut TestAppContext) {
    let mut shown = at_the_theme_step(cx);
    shown.press("down", false);
    shown.press("enter", false);
    assert_eq!(shown.themes(), [set_to("dark")]);
    shown.theme_is("dark");
    shown.theme_is("light");
    shown.answer_theme(done());
    assert!(shown.is_closed());
    assert_eq!(shown.drawn(), LIGHT);
}

/// With no event for either, each answer counts when it comes. One before the request does not.
#[gpui::test]
fn an_answer_counts_after_escape_too(cx: &mut TestAppContext) {
    let mut shown = at_the_theme_step(cx);
    shown.theme_is("dark");
    shown.press("down", false);
    shown.press("down", false);
    shown.press("enter", false);
    shown.press("escape", false);
    shown.let_go("escape");
    assert!(shown.is_closed());
    assert_eq!(shown.themes(), [set_to("light")]);
    // Another is asked for meanwhile.
    shown.run_theme();
    shown.press("down", false);
    shown.press("enter", false);
    assert_eq!(shown.themes(), [set_to("dark")]);
    shown.answer_theme(done());
    assert!(!shown.is_closed(), "it waits for its own");
    assert_eq!(shown.setting(), ThemeSetting::Light);
    shown.answer_theme(done());
    assert!(shown.is_closed());
    assert_eq!(shown.drawn(), DARK);
}

#[gpui::test]
fn a_change_from_outside_during_the_step_is_drawn_and_leaves_it_open(cx: &mut TestAppContext) {
    let mut shown = at_the_theme_step(cx);
    shown.press("down", false);
    shown.theme_is("light");
    assert_eq!(shown.at(), step());
    assert_eq!(shown.setting(), ThemeSetting::Light);
    // What was selected still is.
    shown.press("enter", false);
    assert_eq!(shown.themes(), [set_to("dark")]);
}

#[gpui::test]
fn it_works_with_no_session_open(cx: &mut TestAppContext) {
    let mut shown = Shown::of(first_session_ended(&[session_record(2, 2)]), cx);
    shown.run_theme();
    assert_eq!(shown.at(), step());
    shown.press("l", false);
    shown.press("i", false);
    shown.press("enter", false);
    while shown.server.next() != set_to("light") {}
    shown.answer_theme(done());
    assert!(shown.is_closed());
    assert_eq!(shown.setting(), ThemeSetting::Light);
}

#[gpui::test]
fn no_key_at_the_settings_or_the_step_reaches_a_pane(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    // Held, it opens nothing.
    shown.press("cmd-,", true);
    assert!(shown.is_closed());
    shown.run_theme();
    for is_waiting in [false, true] {
        for key in ["x", "tab", "ctrl-c", "cmd-w", "cmd-t", "left"] {
            assert!(!shown.is_passed_on(key, false), "{key}");
            shown.press(key, true);
        }
        assert_eq!(shown.is_passed_on("`", false), !is_waiting);
        shown.with(|window, _, _| window.phase.paste(Some("x")));
        if !is_waiting {
            shown.press("cmd-,", false);
            assert_eq!(shown.typed().as_deref(), Some(">settings"));
            shown.press("enter", false);
            shown.let_go("enter");
            shown.press("enter", false);
        }
    }
    assert_eq!(shown.themes(), [set_to("system")]);
}

#[gpui::test]
fn the_colours_drawn_with_are_declared_again_when_the_theme_changes(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.declared_colours();

    shown.macos_is(Appearance::Light);
    let light = shown.declared_colours();
    assert_eq!(light, [declared(Appearance::Light)]);

    // Another frame in the same theme says nothing.
    shown.with(|_, window, _| window.refresh());
    assert_eq!(shown.declared_colours(), [] as [(String, String); 0]);

    shown.theme_is("dark");
    assert_eq!(shown.declared_colours(), [declared(Appearance::Dark)]);
}

/// The text and ground colour of "steg light" and "steg dark", as the server is told them: `fg`
/// and `bg` of each in `crates/ui/src/foundations/generated.rs`.
fn declared(appearance: Appearance) -> (String, String) {
    let (text, ground) = match appearance {
        Appearance::Light => ("#1b1a1f", "#ffffff"),
        Appearance::Dark => ("#ecebee", "#1c1b21"),
    };
    (text.to_owned(), ground.to_owned())
}

impl Shown<'_> {
    /// The colours declared since this was last asked.
    pub(super) fn declared_colours(&mut self) -> Vec<(String, String)> {
        self.cx.run_until_parked();
        self.with(|window, _, _| mark(&mut window.phase));
        let mut said = Vec::new();
        loop {
            match self.server.next() {
                Sent::Call(method, params) if method == "session.declare-theme-colours" => {
                    let written = |name| params[name].as_str().unwrap().to_owned();
                    said.push((written("text"), written("background")));
                }
                Sent::Call(..) => {}
                Sent::Typed { .. } => return said,
            }
        }
    }
}
