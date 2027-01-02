//! The window drawing the chosen terminal themes (`choose-the-terminal-colour-themes` R8 to
//! R11), in a window that draws for real, over a server that answers only when it is told to.
//! Unless a test says otherwise macOS is dark. What is looked at is the backgrounds painted:
//! the fill under a pane's terminal area, and a cell whose background is one of the sixteen.

use gpui::Hsla;
use steg_sdk::{Connection, Page, Row, RowId, WireRole, description};
use steg_ui::foundations::{self, Appearance};

use super::*;
use crate::option_key::OptionKey;
use crate::startup::{Attached, PaneAttachment};
use crate::theme_colours::{DARK_NAME, LIGHT_NAME, TerminalThemes};
use crate::window::tab_target;

/// A theme file's colours as `theme.show` answers them: a ground and a red.
fn record(ground: u32, red: u32) -> Value {
    let hex = |colour: u32| format!("#{colour:06x}");
    let mut palette = vec![hex(0x77_7777); 16];
    palette[1] = hex(red);
    json!({
        "name": "a theme", "source": "file", "usable": true, "reason": null,
        "background": hex(ground), "foreground": "#eeeeee",
        "selection_background": "#444444", "palette": palette,
    })
}

const NIGHT: (u32, u32) = (0x10_2030, 0xd0_4010);
const DAY: (u32, u32) = (0xf0_e0d0, 0x20_8040);

fn colour(value: u32) -> Hsla {
    gpui::rgb(value).into()
}

/// A row of cells whose background is the sixteen's red.
fn red_row(offset: u64) -> Row {
    let mut row = line(offset);
    for run in &mut row {
        run.style.bg = Some(steg_sdk::Rgb { r: 1, g: 2, b: 3 });
        run.style.bg_ansi = Some(1);
    }
    row
}

fn dark_red() -> Hsla {
    foundations::steg_dark(gpui::black()).ansi.red
}

/// Two panes, each showing a row with a red background.
fn red_panes() -> (Phase, FakeServer) {
    let (mut phase, server) = window();
    for id in [1, 2] {
        paint(&mut phase, id);
        let state = attachment_of(&mut phase).panes.get_mut(&pane(id));
        let screen = screen(0, vec![red_row(0)], None);
        apply_update(
            state.expect("the pane"),
            ScreenUpdate::Full { screen, seq: 1 },
        );
    }
    (phase, server)
}

impl Shown<'_> {
    /// How many backgrounds of `colour` are painted.
    fn backgrounds(&mut self, colour: Hsla) -> usize {
        self.with(|_, window, _| {
            window
                .painted_quads()
                .iter()
                .filter(|quad| quad.background.as_solid() == Some(colour))
                .count()
        })
    }

    fn chooses(&mut self, setting: &str, theme: &str) {
        self.event(TreeEvent::SettingChanged {
            name: setting.to_owned(),
            value: theme.to_owned(),
        });
    }

    /// The themes asked for and not read yet. Nothing may have been typed into a pane.
    fn asked_themes(&mut self) -> Vec<String> {
        self.with(|window, _, _| mark(&mut window.phase));
        let mut asked = Vec::new();
        loop {
            match self.server.next() {
                Sent::Typed { bytes, .. } if bytes == b"mark" => return asked,
                Sent::Call(method, params) if method == "theme.show" => {
                    asked.push(params["target"].as_str().expect("a name").to_owned());
                }
                Sent::Call(..) => {}
                typed @ Sent::Typed { .. } => panic!("{typed:?} reached a pane"),
            }
        }
    }

    /// Answers the oldest `theme.show` that [`Self::asked_themes`] read.
    fn shows(&mut self, response: Response) {
        let event = self.server.answered("theme.show", response);
        self.with(|window, _, cx| {
            window.handle_client_event(event, cx);
        });
    }

    fn shows_colours(&mut self, (ground, red): (u32, u32)) {
        self.shows(Response::Ok(record(ground, red)));
    }
}

#[gpui::test]
fn a_theme_chosen_from_outside_redraws_the_live_screen_once_its_colours_are_here(
    cx: &mut TestAppContext,
) {
    let mut shown = Shown::of(red_panes(), cx);
    shown.declared_colours();
    assert!(shown.backgrounds(dark_red()) >= 2);

    shown.chooses(DARK_NAME, "night");
    assert_eq!(shown.asked_themes(), ["night"]);
    assert!(shown.backgrounds(dark_red()) >= 2, "nothing changes yet");

    shown.shows_colours(NIGHT);
    // The ground of each of the two panes, and the row's own red in the theme's.
    assert_eq!(shown.backgrounds(colour(NIGHT.0)), 2);
    assert!(shown.backgrounds(colour(NIGHT.1)) >= 2);
    assert_eq!(shown.backgrounds(dark_red()), 0);

    shown.chooses(DARK_NAME, "steg dark");
    assert_eq!(shown.asked_themes(), [] as [&str; 0]);
    assert_eq!(shown.backgrounds(colour(NIGHT.0)), 0);
    assert!(shown.backgrounds(dark_red()) >= 2);
}

#[gpui::test]
fn a_program_is_told_the_chosen_themes_colours(cx: &mut TestAppContext) {
    let mut shown = Shown::of(red_panes(), cx);
    shown.declared_colours();

    shown.chooses(DARK_NAME, "night");
    assert_eq!(shown.declared_colours(), [] as [(String, String); 0]);
    shown.shows_colours(NIGHT);
    let told = ("#eeeeee".to_owned(), "#102030".to_owned());
    assert_eq!(shown.declared_colours(), [told]);
}

#[gpui::test]
fn which_themes_fill_the_terminal_area(cx: &mut TestAppContext) {
    let mut shown = Shown::of(red_panes(), cx);
    let dark = foundations::steg_dark(gpui::black()).bg;
    let light = foundations::steg_light(gpui::black()).bg;
    // Steg's own for the appearance fills nothing.
    assert_eq!(shown.backgrounds(dark), 0);
    // Steg light in a dark window is another theme there.
    shown.chooses(DARK_NAME, "steg light");
    assert_eq!(shown.backgrounds(light), 2);
    // A choice for light windows is nothing to a dark one.
    shown.chooses(DARK_NAME, "steg dark");
    shown.chooses(LIGHT_NAME, "steg dark");
    assert_eq!(shown.backgrounds(dark), 0);
}

/// Answers every `pane.page` sent, with rows whose background is red.
fn answer_pages(shown: &mut Shown<'_>) -> usize {
    let server = &mut shown.server;
    let answered = shown.window.update(shown.cx, |window, cx| {
        let mut answered = 0;
        loop {
            attachment_of(&mut window.phase)
                .writer
                .send_input(8, b"mark".to_vec());
            let before = answered;
            loop {
                match server.next() {
                    Sent::Typed { bytes, .. } if bytes == b"mark" => break,
                    Sent::Call(method, params) if method == "pane.page" => {
                        let first = params["offset"].as_u64().expect("a row");
                        let count = params["rows"].as_u64().expect("a count");
                        let rows = (first..first + count)
                            .map(|offset| (RowId { epoch: 0, offset }, red_row(offset)));
                        let page = Page {
                            wraps: Vec::new(),
                            rows: rows.collect(),
                        };
                        let page = serde_json::to_value(page).expect("a page serialises");
                        server.answer(&mut window.phase, "pane.page", Response::Ok(page));
                        answered += 1;
                    }
                    Sent::Call(..) => {}
                    typed @ Sent::Typed { .. } => panic!("{typed:?} reached a pane"),
                }
            }
            if answered == before {
                cx.notify();
                return answered;
            }
        }
    });
    shown.cx.run_until_parked();
    answered
}

#[gpui::test]
fn a_theme_chosen_from_outside_redraws_a_page_of_scrollback(cx: &mut TestAppContext) {
    // The live rows have no background of their own, so any red is scrollback's.
    let (mut phase, server) = two_panes_with_history([None, None]);
    attachment_of(&mut phase).sessions = both_sessions().to_vec();
    let mut shown = Shown::of((phase, server), cx);
    shown.cx.update(|window, _| window.activate_window());
    shown.press("cmd-home", false);
    assert!(answer_pages(&mut shown) > 0);
    let before = shown.backgrounds(dark_red());
    assert!(before > 0, "history is shown");

    shown.chooses(DARK_NAME, "night");
    assert_eq!(shown.asked_themes(), ["night"]);
    shown.shows_colours(NIGHT);
    assert_eq!(shown.backgrounds(colour(NIGHT.1)), before);
    assert_eq!(shown.backgrounds(dark_red()), 0);
}

#[gpui::test]
fn a_late_reply_for_an_earlier_choice_does_not_win(cx: &mut TestAppContext) {
    let mut shown = Shown::of(red_panes(), cx);
    shown.chooses(DARK_NAME, "night");
    shown.chooses(DARK_NAME, "day");
    assert_eq!(shown.asked_themes(), ["night", "day"]);
    // The later one is answered first.
    shown.server.unanswered.reverse();
    shown.shows_colours(DAY);
    shown.shows_colours(NIGHT);
    assert_eq!(shown.backgrounds(colour(DAY.0)), 2);
    assert_eq!(shown.backgrounds(colour(NIGHT.0)), 0);
}

#[gpui::test]
fn a_theme_changed_and_then_chosen_for_dark_is_drawn_new_in_a_light_window(
    cx: &mut TestAppContext,
) {
    let mut shown = Shown::of(red_panes(), cx);
    shown.with(|window, _, cx| {
        window.macos = Appearance::Light;
        cx.notify();
    });
    shown.chooses(LIGHT_NAME, "mine");
    assert_eq!(shown.asked_themes(), ["mine"]);
    shown.shows_colours(NIGHT);
    assert_eq!(shown.backgrounds(colour(NIGHT.0)), 2);

    // Its file has been edited since, and choosing it again reads it again.
    shown.chooses(DARK_NAME, "mine");
    assert_eq!(shown.asked_themes(), ["mine", "mine"]);
    shown.shows_colours(DAY);
    shown.shows_colours(DAY);
    assert_eq!(shown.backgrounds(colour(DAY.0)), 2);
    assert_eq!(shown.backgrounds(colour(NIGHT.0)), 0);
}

#[gpui::test]
fn a_server_with_no_theme_methods_gives_stegs_own(cx: &mut TestAppContext) {
    let mut shown = Shown::of(red_panes(), cx);
    shown.chooses(DARK_NAME, "night");
    assert_eq!(shown.asked_themes(), ["night"]);
    shown.shows(Response::Error(steg_sdk::ApiError::new(
        steg_sdk::ErrorCode::BadRequest,
        "no such method",
    )));
    assert!(shown.backgrounds(dark_red()) >= 2);
    assert_eq!(shown.backgrounds(colour(NIGHT.0)), 0);
}

/// The window's own thread reads the socket, which GPUI's test scheduler has to be told to
/// allow.
#[gpui::test]
fn the_first_frame_with_a_pane_is_drawn_in_the_theme_read_at_the_opening(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let mut shown = Shown::new(cx);
    let (stream, _server) = UnixStream::pair().expect("a socket pair");
    let clone = |stream: &UnixStream| stream.try_clone().expect("clone the socket");
    let themes = TerminalThemes::at_start(None, Some("night"), |_| {
        Ok::<_, std::convert::Infallible>(Ok(record(NIGHT.0, NIGHT.1)))
    });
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
            snapshot: screen(0, vec![red_row(0)], None),
            run: None,
            pane_target: "0000000a:00000001.00000001".to_owned(),
        }],
        watching: true,
        pane_records: Vec::new(),
        theme_setting: ThemeSetting::Dark,
        bar_position: None,
        terminal_font: crate::font_setting::TerminalFont::default(),
        terminal_themes: themes.expect("it cannot fail"),
        cursor_animation_enabled: true,
        program_clipboard: None,
        option_key: OptionKey::Characters,
        scrollback_lines: None,
        pending_tree_events: Vec::new(),
    };
    shown.with(|window, gpui_window, cx| {
        window.apply_startup_result(Ok(Ok(attached)), gpui_window, cx);
    });
    assert_eq!(shown.backgrounds(colour(NIGHT.0)), 1);
    assert!(shown.backgrounds(colour(NIGHT.1)) >= 1);
    assert_eq!(shown.backgrounds(dark_red()), 0);
}

/// The middle of the second row of a step, from the top of the window, as `theme.rs` has it.
const SECOND_ROW: f32 = 232.0;

impl Shown<'_> {
    /// Opens the settings with Cmd-comma and runs the row `downs` below the first.
    fn runs_setting(&mut self, downs: usize) {
        self.press("cmd-,", false);
        for _ in 0..downs {
            self.press("down", false);
        }
        self.press("enter", false);
        self.let_go("enter");
    }

    fn step_says(&mut self) -> Option<(String, usize)> {
        self.with(|window, _, _| window.phase.palette()?.shown())
    }

    fn palette_is_closed(&mut self) -> bool {
        self.with(|window, _, _| !is_open(&window.phase))
    }

    /// Every `theme.list` and `setting.set` sent and not read yet, by method, with what a set
    /// gave. Nothing may have been typed into a pane.
    fn step_calls(&mut self) -> Vec<(String, String, String)> {
        self.with(|window, _, _| mark(&mut window.phase));
        let mut calls = Vec::new();
        loop {
            match self.server.next() {
                Sent::Typed { bytes, .. } if bytes == b"mark" => return calls,
                Sent::Call(method, params) if method == "theme.list" || method == "setting.set" => {
                    let text = |name| params.get(name).and_then(Value::as_str);
                    let target = text("target").unwrap_or_default().to_owned();
                    let value = text("value").unwrap_or_default().to_owned();
                    calls.push((method, target, value));
                }
                Sent::Call(..) => {}
                typed @ Sent::Typed { .. } => panic!("{typed:?} reached a pane"),
            }
        }
    }

    fn answers_step(&mut self, method: &str, response: Response) {
        let event = self.server.answered(method, response);
        self.with(|window, _, cx| {
            window.handle_client_event(event, cx);
        });
    }
}

fn listed_themes() -> Response {
    let record = |name: &str, source: &str| json!({ "name": name, "source": source, "usable": true, "reason": null });
    Response::Ok(json!([
        record("steg dark", "builtin"),
        record("steg light", "builtin"),
        record("night", "file"),
    ]))
}

fn set_call(setting: &str, theme: &str) -> (String, String, String) {
    (
        "setting.set".to_owned(),
        setting.to_owned(),
        theme.to_owned(),
    )
}

fn list_call() -> (String, String, String) {
    ("theme.list".to_owned(), String::new(), String::new())
}

/// The step for the light windows' theme, or the dark's, with its rows drawn.
fn at_terminal_themes<'a>(is_dark: bool, cx: &'a mut TestAppContext) -> Shown<'a> {
    let mut shown = Shown::of(red_panes(), cx);
    // "Settings: Theme" and "Settings: Scrollback" are first, then the light terminal theme and
    // the dark.
    shown.runs_setting(2 + usize::from(is_dark));
    let title = if is_dark { "Dark" } else { "Light" };
    assert_eq!(shown.step_calls(), [list_call()]);
    assert_eq!(shown.step_says(), None, "no row until it is answered");
    shown.answers_step("theme.list", listed_themes());
    let title = format!("Settings: {title} terminal theme");
    assert_eq!(shown.step_says(), Some((title, 3)));
    shown
}

#[gpui::test]
fn a_terminal_theme_chosen_by_key_is_sent_and_the_panes_change(cx: &mut TestAppContext) {
    let mut shown = at_terminal_themes(true, cx);
    shown.press("down", false);
    shown.press("down", false);
    shown.press("enter", false);
    assert_eq!(shown.step_calls(), [set_call(DARK_NAME, "night")]);
    assert_eq!(shown.step_says(), None, "it waits");
    assert_eq!(shown.backgrounds(colour(NIGHT.0)), 0);
    // The server says that it is chosen, and then answers.
    shown.chooses(DARK_NAME, "night");
    assert_eq!(shown.asked_themes(), ["night"]);
    shown.answers_step("setting.set", Response::Ok(json!({})));
    assert!(shown.palette_is_closed());
    shown.shows_colours(NIGHT);
    assert_eq!(shown.backgrounds(colour(NIGHT.0)), 2);
}

#[gpui::test]
fn a_terminal_theme_chosen_by_click_is_sent_for_its_setting(cx: &mut TestAppContext) {
    let mut shown = at_terminal_themes(false, cx);
    shown.click_at(SECOND_ROW, 1);
    assert_eq!(shown.step_calls(), [set_call(LIGHT_NAME, "steg light")]);
    shown.answers_step("setting.set", Response::Ok(json!({})));
    assert!(shown.palette_is_closed());
}

#[gpui::test]
fn a_refused_terminal_theme_is_said_and_leaves_the_step_open(cx: &mut TestAppContext) {
    let mut shown = at_terminal_themes(true, cx);
    shown.press("enter", false);
    assert_eq!(shown.step_calls(), [set_call(DARK_NAME, "steg dark")]);
    let refusal = ApiError::new(ErrorCode::BadRequest, "line 1: background");
    shown.answers_step("setting.set", Response::Error(refusal));
    let title = "Settings: Dark terminal theme".to_owned();
    assert_eq!(shown.step_says(), Some((title, 3)));
}

#[gpui::test]
fn no_key_reaches_a_pane_while_a_terminal_themes_step_is_open(cx: &mut TestAppContext) {
    let mut shown = Shown::of(red_panes(), cx);
    shown.runs_setting(3);
    // Before the list, with it, and waiting on what was chosen.
    for stage in 0..3 {
        for key in ["x", "tab", "ctrl-c", "cmd-w", "cmd-t", "left"] {
            assert!(!shown.is_passed_on(key, false), "{key} {stage}");
            shown.press(key, true);
        }
        shown.with(|window, _, _| window.phase.paste(Some("y")));
        match stage {
            0 => {
                shown.press("enter", false);
                shown.let_go("enter");
                // Return chose nothing of a list with no rows.
                assert_eq!(shown.step_calls(), [list_call()]);
                shown.answers_step("theme.list", listed_themes());
            }
            1 => {
                for _ in 0..20 {
                    shown.press("backspace", false);
                    if shown.step_says().is_some_and(|said| said.1 == 3) {
                        break;
                    }
                }
                shown.press("enter", false);
                assert_eq!(shown.step_calls().len(), 1);
            }
            _ => assert_eq!(shown.step_calls(), []),
        }
    }
}
