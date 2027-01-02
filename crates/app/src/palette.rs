//! The command palette, and what is decided about it without a window: what a key means to it,
//! what is typed, which panes or actions it lists and in what order, and which is selected.
//!
//! The design: `Organisms.dc.html` ("Command palette"), `Tokens.dc.html` ("Rules: palette") and
//! `App.dc.html` (`{{pal.on}}`, and `onKey` for the arrows, which stop at the ends). It says a row
//! is found by its title, session, tab or folder. The first character typed chooses what is listed:
//! ">" the actions, "?" these three modes themselves, and anything else the panes.
//!
//! The list of panes is what the server said since the palette was opened, and does not follow later
//! changes. `window.rs` sends the calls [`Palette::next_question`] asks for, and is where
//! everything typed is kept from a pane while one is open.
//!
//! It is also where the window asks before it closes something that is running, or ends a session
//! ([`Palette::ask`], `States.dc.html`, card 05). Its two answers then take the place of the list,
//! and nothing can be typed. The words are `closing.rs`'s.
//!
//! And it is where a colour is chosen for the open session ([`Palette::ask_colour`],
//! `Organisms.dc.html`, "follow-up step"), and the theme of every window
//! ([`Palette::ask_theme`], `App.dc.html`, `app.pal.step === 'theme'`). Where the mock closes at
//! once, this waits for the server, so that a refusal is seen.
//!
//! The terminal themes of light and of dark windows are chosen at a step shaped as the theme's
//! too ([`Palette::ask_terminal_theme`]), whose rows are what `theme.list` answers.
//!
//! Every other setting with a fixed list of choices has one step shaped as the theme's
//! ([`Palette::ask_setting`], [`Choices`]). `scrollback-lines` has one too, where a number can be
//! typed ([`Palette::ask_scrollback`]).

use std::cell::Cell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, ClickEvent, IntoElement, Keystroke, Modifiers, Pixels, ScrollHandle, Size, Window,
    point, size,
};
use steg_sdk::{
    ApiError, Colour, ErrorCode, PaneId, PaneRecord, SessionId, SessionRecord, Status, TabId,
    TabRecord, ThemeRecord, TreeEvent,
};
use steg_ui::atoms::group_label;
use steg_ui::atoms::status::Motion;
use steg_ui::foundations::{Appearance, Theme};
use steg_ui::molecules::{empty_result, palette_input, palette_row};
use steg_ui::organisms;

use crate::actions::{Action, TABLE};
use crate::bar_setting::{self, BarPosition};
use crate::client::CallTag;
use crate::clipboard_setting::{self, ClipboardSetting};
use crate::closing::{Closing, Found, Reading, Target};
use crate::option_key::{self, OptionKey};
use crate::pointer::{Pointer, PointerChange, watched};
use crate::scrollback_setting;
use crate::theme_colours;
use crate::theme_setting::ThemeSetting;
use crate::window::CURSOR_ANIMATION;
use crate::{caption, sessions, tabs};

/// What the palette's input says while it is empty (`App.dc.html`, `pal.placeholder`).
const PLACEHOLDER: &str = "Go to a session, tab or pane";

/// The keys that open it, as the empty window shows them.
pub(crate) const KEYS: &str = "\u{2318}P";

/// What is typed first to list the actions.
const ACTIONS: char = '>';

/// What Cmd-comma types after that (`App.dc.html`, "Settings (Cmd+,)").
const SETTINGS: &str = "settings";

/// What is typed first to list the modes.
const HELP: char = '?';

/// What the palette can list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    GoTo,
    Actions,
    Help,
}

/// One mode in the list of them.
struct ModeRow {
    mode: Mode,
    title: &'static str,
    keys: Option<&'static str>,
    hint: &'static str,
}

/// `States.dc.html`, card 06, and `App.dc.html` (`q.charAt(0) === '?'`), which alone has a key
/// beside the first.
const MODES: [ModeRow; 3] = [
    ModeRow {
        mode: Mode::GoTo,
        title: PLACEHOLDER,
        keys: Some(KEYS),
        hint: "type nothing first",
    },
    ModeRow {
        mode: Mode::Actions,
        title: "Run an action",
        keys: Some("\u{21e7}\u{2318}P"),
        hint: "type > first",
    },
    ModeRow {
        mode: Mode::Help,
        title: "This list",
        keys: None,
        hint: "type ? first",
    },
];

/// What `keystroke` means to the palette if it is one that opens it, and starts an open one
/// afresh. None is in `actions.rs`: they act on nothing behind the palette.
pub(crate) fn opened_by(keystroke: &Keystroke) -> Option<Key> {
    let is_command = keystroke.modifiers == Modifiers::command();
    match keystroke.key.as_str() {
        "p" if is_command => Some(Key::Clear),
        "p" if keystroke.modifiers == Modifiers::command_shift() => Some(Key::Actions),
        "," if is_command => Some(Key::Settings),
        _ => None,
    }
}

/// What a key means while the palette is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Key {
    Text(String),
    Backspace,
    Up,
    Down,
    Choose,
    Close,
    Paste,
    /// Lists the panes, with nothing typed.
    Clear,
    /// Lists the actions, with nothing typed after the ">".
    Actions,
    /// Lists the settings, which are actions too.
    Settings,
    /// Ends what an input method is composing, and nothing else.
    EndComposition,
    /// The input method's: it gives back text, or starts composing. The only one to pass on.
    ForInputMethod,
    /// Nothing, but it is still taken: passed on, it could come back as text.
    Nothing,
}

/// What `keystroke` means to an open palette. `is_held` is a key repeating: only text,
/// Backspace and the arrows do anything again.
pub(crate) fn meaning(keystroke: &Keystroke, is_held: bool, is_composing: bool) -> Key {
    let modifiers = keystroke.modifiers;
    let is_plain =
        !(modifiers.control || modifiers.alt || modifiers.platform || modifiers.function);
    let once = |key| if is_held { Key::Nothing } else { key };
    if let Some(key) = opened_by(keystroke) {
        return once(key);
    }
    match keystroke.key.as_str() {
        "escape" if is_composing => Key::EndComposition,
        "escape" => once(Key::Close),
        "v" if modifiers == Modifiers::command() => once(Key::Paste),
        _ if modifiers.control || modifiers.platform || modifiers.function => Key::Nothing,
        _ if is_composing && types_text(keystroke) => Key::ForInputMethod,
        _ if is_composing => Key::Nothing,
        "backspace" if is_plain => Key::Backspace,
        "up" if is_plain => Key::Up,
        "down" if is_plain => Key::Down,
        "enter" if is_plain => once(Key::Choose),
        _ if types_text(keystroke) => {
            let text = keystroke.key_char.clone().unwrap_or_default();
            // An accent may be a dead key, which only the input method can tell. Nothing else in
            // ASCII ever is.
            if text.chars().all(|c| c.is_ascii() && !ACCENTS.contains(c)) {
                Key::Text(text)
            } else {
                Key::ForInputMethod
            }
        }
        _ => Key::Nothing,
    }
}

/// The accents a dead key can stand for that are in ASCII.
const ACCENTS: &str = "`^~'\"";

fn types_text(keystroke: &Keystroke) -> bool {
    keystroke
        .key_char
        .as_ref()
        .is_some_and(|text| !text.is_empty() && !text.chars().any(char::is_control))
}

/// A question the palette's list is read with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Question {
    /// `tab.list` of a session.
    Tabs(SessionId),
    /// `pane.list` of a tab.
    Panes(SessionId, TabId),
}

/// One pane in the list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    pub(crate) pane: PaneId,
    pub(crate) tab: TabId,
    pub(crate) session: SessionId,
    pub(crate) title: String,
    session_name: String,
    tab_name: String,
    pub(crate) folder: String,
    pub(crate) status: Option<Status>,
}

impl Row {
    /// "session · tab".
    pub(crate) fn place(&self) -> String {
        format!("{} \u{b7} {}", self.session_name, self.tab_name)
    }

    /// Whether any of what it says has `wanted`, which is in lower case, in it.
    fn matches(&self, wanted: &str) -> bool {
        [
            &self.title,
            &self.session_name,
            &self.tab_name,
            &self.folder,
        ]
        .iter()
        .any(|text| text.to_lowercase().contains(wanted))
    }
}

/// What is listed: the panes that need someone, and the others under a heading of their own.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Listing {
    pub(crate) needs_you: Vec<Row>,
    pub(crate) others: Vec<Row>,
}

impl Listing {
    pub(crate) fn rows(&self) -> impl Iterator<Item = &Row> {
        self.needs_you.iter().chain(&self.others)
    }
}

/// What a row stands for, and so what choosing it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    /// Go to it.
    Pane(PaneId),
    /// Do it.
    Action(Action),
    /// List what it does.
    Mode(Mode),
    /// Answer what is asked.
    Answer(Answer),
    /// Give it to the session.
    Colour(Colour),
    /// Set it on the server.
    Theme(ThemeSetting),
    /// Have new panes keep this many lines of history.
    Scrollback(usize),
    /// Set the setting the step is of to this value.
    Value(&'static str),
    /// Give the setting the step is of the theme at this place in what the server listed.
    TerminalTheme(usize),
}

/// An answer to whether to close something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answer {
    Keep,
    CloseAnyway,
}

/// How long a question must have been drawn before anything answers it. What was pressed before
/// that was not pressed in answer to it: macOS may still have it queued behind the drawing, and
/// says nothing here of when it was pressed. It is shorter than anyone takes to read and react.
const UNREAD: Duration = Duration::from_millis(200);

/// Whether to close something.
struct Asking {
    closing: Closing,
    found: Found,
    /// When it was first drawn.
    drawn: Cell<Option<Instant>>,
    /// Whether the last press of the pointer was made in answer to it.
    is_pressed: bool,
}

/// The colours in the order listed, with their names.
const COLOURS: [(Colour, &str); 5] = [
    (Colour::Violet, "Violet"),
    (Colour::Pink, "Pink"),
    (Colour::Orange, "Orange"),
    (Colour::Blue, "Blue"),
    (Colour::Green, "Green"),
];

/// What the step that chooses a colour is called in the input (`App.dc.html`, `pal.chip`).
const SET_COLOUR: &str = "Session: Set colour";

/// The same of the step that chooses a theme (`App.dc.html`, `app.pal.step === 'theme'`).
const SET_THEME: &str = "Settings: Theme";

/// The same of the steps that choose a terminal theme: the names of their actions.
const SET_LIGHT_TERMINAL_THEME: &str = "Settings: Light terminal theme";
const SET_DARK_TERMINAL_THEME: &str = "Settings: Dark terminal theme";

/// The themes the server has to choose from, once it has said.
enum Themes {
    /// `theme.list` is still to be sent.
    Unasked,
    /// The server has not answered this call.
    Asked(CallTag),
    /// The names of those that can be used, in the server's order.
    Read(Vec<String>),
    /// The server would not list them, and this says why.
    Refused(&'static str),
}

impl Themes {
    /// What `theme.list` answered.
    fn read(result: &Result<serde_json::Value, ApiError>) -> Self {
        let value = match result.as_ref().map_err(|error| error.code) {
            Ok(value) => value,
            // An older server does not know the method.
            Err(ErrorCode::BadRequest | ErrorCode::NoSuchTarget) => {
                return Self::Refused("needs a newer server");
            }
            Err(_) => return Self::Refused("could not list them"),
        };
        match serde_json::from_value::<Vec<ThemeRecord>>(value.clone()) {
            Ok(records) => {
                let usable = records.into_iter().filter(|record| record.usable);
                Self::Read(usable.map(|record| record.name).collect())
            }
            Err(_) => Self::Refused("could not list them"),
        }
    }
}

/// Choosing the terminal theme of windows in one appearance. Which it is now is the window's to
/// know.
struct ThemeChoosing {
    appearance: Appearance,
    themes: Themes,
    sent: Sent,
}

/// A setting with a fixed list of choices, as its step shows it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Choices {
    /// What the server calls the setting.
    pub(crate) name: &'static str,
    /// What the step is called in the input.
    pub(crate) title: &'static str,
    /// Each row's title, and the value it sets.
    pub(crate) rows: &'static [(&'static str, &'static str)],
    /// What to try when nothing typed matches a row.
    pub(crate) hint: &'static str,
}

/// What the server's settings with a step of their own are now.
#[derive(Debug, Clone, Copy)]
pub(crate) struct InForce<'a> {
    pub(crate) theme: ThemeSetting,
    /// `None` until the server has said.
    pub(crate) program_clipboard: Option<ClipboardSetting>,
    pub(crate) option_key: OptionKey,
    pub(crate) cursor_animation_enabled: bool,
    /// The terminal theme chosen for light windows, by name.
    pub(crate) light_terminal_theme: &'a str,
    /// The same for dark ones.
    pub(crate) dark_terminal_theme: &'a str,
    pub(crate) bar_position: BarPosition,
}

impl<'a> InForce<'a> {
    /// The terminal theme chosen for windows in `appearance`.
    fn terminal_theme(self, appearance: Appearance) -> &'a str {
        match appearance {
            Appearance::Light => self.light_terminal_theme,
            Appearance::Dark => self.dark_terminal_theme,
        }
    }

    /// The value of the setting `name`, as the server writes it, if it is one of [`Choices`].
    fn value(self, name: &str) -> &'static str {
        match name {
            clipboard_setting::NAME => self.program_clipboard.map_or("", ClipboardSetting::to_wire),
            option_key::NAME => self.option_key.to_wire(),
            CURSOR_ANIMATION if self.cursor_animation_enabled => "on",
            CURSOR_ANIMATION => "off",
            bar_setting::NAME => self.bar_position.to_wire(),
            _ => "",
        }
    }
}

/// Choosing a colour for `session`, which is `current` now.
struct Colouring {
    session: SessionId,
    current: Colour,
    sent: Sent,
}

/// What has become of the colour or the theme chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sent {
    /// None has been, yet.
    Not,
    /// The server has not answered this call.
    Waiting(CallTag),
    /// The server would not, and this says why.
    Refused(&'static str),
}

/// What the palette does once the server has answered about what was chosen at a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answered {
    /// It is done, or there is no such session any more.
    Close,
    /// It says why not, and another can be chosen.
    Stay,
}

/// What is asked in place of the list of panes, actions or modes.
enum Step {
    Close(Asking),
    Colour(Colouring),
    /// Choosing a theme. Which it is now is the window's to know.
    Theme(Sent),
    /// Choosing how many lines of history a new pane keeps.
    Scrollback(Sent),
    /// Choosing a value of a setting. Which it is now is the window's to know, too.
    Setting(&'static Choices, Sent),
    TerminalTheme(ThemeChoosing),
}

impl Step {
    /// What has become of what was chosen, at a step that sends it and waits.
    fn sent(&self) -> Option<Sent> {
        match self {
            Self::Colour(colouring) => Some(colouring.sent),
            Self::Theme(sent) | Self::Scrollback(sent) | Self::Setting(_, sent) => Some(*sent),
            Self::TerminalTheme(choosing) => Some(choosing.sent),
            Self::Close(_) => None,
        }
    }

    fn sent_mut(&mut self) -> Option<&mut Sent> {
        match self {
            Self::Colour(colouring) => Some(&mut colouring.sent),
            Self::Theme(sent) | Self::Scrollback(sent) | Self::Setting(_, sent) => Some(sent),
            Self::TerminalTheme(choosing) => Some(&mut choosing.sent),
            Self::Close(_) => None,
        }
    }
}

/// What is in the list, by what is typed first.
enum Listed {
    Panes(Listing),
    Actions(Vec<ActionRow>),
    /// The modes, which nothing typed narrows either.
    Modes,
    /// The answers to a question, which nothing typed narrows.
    Answers([Answer; 2]),
    Colours(Vec<ColourRow>),
    Themes(Vec<ThemeSetting>),
    /// The rows of the scrollback step, each a number of lines.
    Scrollback(Vec<usize>),
    /// The rows of a setting's step: each a title and a value.
    Values(Vec<(&'static str, &'static str)>),
    /// The rows of a terminal theme's step: each its place in what the server listed, and its
    /// name.
    TerminalThemes(Vec<(usize, String)>),
}

/// One action in the list.
struct ActionRow {
    title: &'static str,
    keys: Option<String>,
    action: Action,
}

/// One colour in the list.
struct ColourRow {
    colour: Colour,
    title: &'static str,
    is_current: bool,
}

impl Listed {
    /// What each row stands for, in the order drawn.
    fn choices(&self) -> Vec<Choice> {
        match self {
            Self::Panes(listing) => listing.rows().map(|row| Choice::Pane(row.pane)).collect(),
            Self::Actions(rows) => rows.iter().map(|row| Choice::Action(row.action)).collect(),
            Self::Modes => MODES.iter().map(|row| Choice::Mode(row.mode)).collect(),
            Self::Answers(answers) => answers.map(Choice::Answer).to_vec(),
            Self::Colours(rows) => rows.iter().map(|row| Choice::Colour(row.colour)).collect(),
            Self::Themes(rows) => rows.iter().copied().map(Choice::Theme).collect(),
            Self::Scrollback(rows) => rows.iter().copied().map(Choice::Scrollback).collect(),
            Self::Values(rows) => rows.iter().map(|(_, value)| Choice::Value(value)).collect(),
            Self::TerminalThemes(rows) => rows
                .iter()
                .map(|(place, _)| Choice::TerminalTheme(*place))
                .collect(),
        }
    }

    /// Which item of the drawn list to scroll to for the row at `place`. Each heading is an item
    /// too, and the first row brings the one over it.
    fn item(&self, place: usize) -> usize {
        match self {
            Self::Panes(_) if place == 0 => 0,
            Self::Panes(listing) => {
                let needs_you = listing.needs_you.len();
                place + 1 + usize::from(needs_you > 0 && place >= needs_you)
            }
            Self::Actions(_)
            | Self::Modes
            | Self::Answers(_)
            | Self::Colours(_)
            | Self::Themes(_)
            | Self::Scrollback(_)
            | Self::Values(_)
            | Self::TerminalThemes(_) => place,
        }
    }
}

/// A session's tabs, once read, and each one's panes, once read.
struct Tabs {
    session: SessionId,
    tabs: Vec<TabRecord>,
    panes: HashMap<TabId, Vec<PaneRecord>>,
}

/// An open palette.
pub(crate) struct Palette {
    typed: String,
    /// The row selected by an arrow key. Until one is pressed it is whichever comes first.
    selected: Option<Choice>,
    sessions: Vec<SessionRecord>,
    /// The panes last used in this window, the latest first, as it was opened.
    recent: Vec<PaneId>,
    /// The pane the window was in as it was opened.
    current: Option<PaneId>,
    /// The home folder, written as `~`.
    home: Option<String>,
    /// Whether a pane fills the window's tab, as drawn.
    is_filled: bool,
    /// Where the bar is. `None` with a server that does not have the setting, which lists
    /// nothing that would set it.
    bar: Option<BarPosition>,
    /// The lines of history a new pane keeps. `None` until the server has said.
    scrollback: Option<usize>,
    read: Vec<Tabs>,
    /// What is still to be asked, and what has been and is not answered.
    questions: VecDeque<Question>,
    asked: HashMap<CallTag, Question>,
    /// What is asked in place of the list, if anything is.
    step: Option<Step>,
    scroll: ScrollHandle,
}

impl Palette {
    pub(crate) fn new(
        sessions: Vec<SessionRecord>,
        recent: Vec<PaneId>,
        current: Option<PaneId>,
        home: Option<String>,
    ) -> Self {
        Self {
            typed: String::new(),
            selected: None,
            questions: sessions
                .iter()
                .map(|session| Question::Tabs(session.id))
                .collect(),
            sessions,
            recent,
            current,
            home,
            is_filled: false,
            bar: None,
            scrollback: None,
            read: Vec::new(),
            asked: HashMap::new(),
            step: None,
            scroll: ScrollHandle::new(),
        }
    }

    /// A pane fills the window's tab, or none does: what [`Action`] to fill or restore is
    /// called by.
    pub(crate) fn set_filled(&mut self, is_filled: bool) {
        self.is_filled = is_filled;
    }

    /// The server's bar is at `bar`, or it has no such setting.
    pub(crate) fn set_bar(&mut self, bar: Option<BarPosition>) {
        self.bar = bar;
    }

    /// A new pane keeps `lines` of history, or the server has not said.
    pub(crate) fn set_scrollback(&mut self, lines: Option<usize>) {
        self.scrollback = lines;
    }

    /// What the scrollback's row says at its far end: nothing until the server has said.
    pub(crate) fn scrollback_words(&self) -> String {
        let words = self.scrollback.map(scrollback_setting::words);
        words.unwrap_or_default()
    }

    /// Whether `action` is one to list, whatever is typed: of the bar's, only the move that
    /// would move it, and none without the setting.
    fn offers(&self, action: Action) -> bool {
        if let Action::MoveBar(to) = action {
            return self.bar.is_some_and(|at| at != to);
        }
        action != Action::SetBarPosition || self.bar.is_some()
    }

    /// Asks whether to close what `closing` names, of which `found` is known. It is asked until
    /// the palette lists something instead.
    pub(crate) fn ask(&mut self, closing: Closing, found: Found) {
        self.step = Some(Step::Close(Asking {
            closing,
            found,
            drawn: Cell::new(None),
            is_pressed: false,
        }));
        self.selected = None;
    }

    /// Asks which colour `session` is to have, until the palette lists something else instead.
    pub(crate) fn ask_colour(&mut self, session: SessionId, current: Colour) {
        self.step = Some(Step::Colour(Colouring {
            session,
            current,
            sent: Sent::Not,
        }));
        self.retype(String::new());
    }

    /// Asks what the theme is to be, until the palette lists something else instead.
    pub(crate) fn ask_theme(&mut self) {
        self.step = Some(Step::Theme(Sent::Not));
        self.retype(String::new());
    }

    /// Asks how many lines of history a new pane is to keep, until the palette lists something
    /// else instead.
    pub(crate) fn ask_scrollback(&mut self) {
        self.step = Some(Step::Scrollback(Sent::Not));
        self.retype(String::new());
    }

    /// Asks what the setting `choices` is of is to be, until the palette lists something else
    /// instead.
    pub(crate) fn ask_setting(&mut self, choices: &'static Choices) {
        self.step = Some(Step::Setting(choices, Sent::Not));
        self.retype(String::new());
    }

    /// Asks which terminal theme windows in `appearance` are to have, until the palette lists
    /// something else instead. Nothing is listed until the server has said which there are.
    pub(crate) fn ask_terminal_theme(&mut self, appearance: Appearance) {
        self.step = Some(Step::TerminalTheme(ThemeChoosing {
            appearance,
            themes: Themes::Unasked,
            sent: Sent::Not,
        }));
        self.retype(String::new());
    }

    /// Whether `theme.list` is to be sent.
    pub(crate) fn wants_themes(&self) -> bool {
        self.theme_choosing()
            .is_some_and(|choosing| matches!(choosing.themes, Themes::Unasked))
    }

    /// `theme.list` was sent as the call `tag`.
    pub(crate) fn themes_asked(&mut self, tag: CallTag) {
        if let Some(Step::TerminalTheme(choosing)) = &mut self.step {
            choosing.themes = Themes::Asked(tag);
        }
    }

    /// The setting the theme at `place` is listed for, and its name.
    pub(crate) fn terminal_theme(&self, place: usize) -> Option<(&'static str, &str)> {
        let choosing = self.theme_choosing()?;
        let Themes::Read(names) = &choosing.themes else {
            return None;
        };
        let setting = match choosing.appearance {
            Appearance::Light => theme_colours::LIGHT_NAME,
            Appearance::Dark => theme_colours::DARK_NAME,
        };
        Some((setting, names.get(place)?))
    }

    fn theme_choosing(&self) -> Option<&ThemeChoosing> {
        match &self.step {
            Some(Step::TerminalTheme(choosing)) => Some(choosing),
            Some(
                Step::Close(_)
                | Step::Colour(_)
                | Step::Theme(_)
                | Step::Scrollback(_)
                | Step::Setting(..),
            )
            | None => None,
        }
    }

    /// The setting a value is being chosen for, by its name.
    pub(crate) fn setting_to_set(&self) -> Option<&'static str> {
        match self.step {
            Some(Step::Setting(choices, _)) => Some(choices.name),
            Some(
                Step::Close(_)
                | Step::Colour(_)
                | Step::Theme(_)
                | Step::Scrollback(_)
                | Step::TerminalTheme(_),
            )
            | None => None,
        }
    }

    fn asking(&self) -> Option<&Asking> {
        match &self.step {
            Some(Step::Close(asking)) => Some(asking),
            Some(
                Step::Colour(_)
                | Step::Theme(_)
                | Step::Scrollback(_)
                | Step::Setting(..)
                | Step::TerminalTheme(_),
            )
            | None => None,
        }
    }

    fn asking_mut(&mut self) -> Option<&mut Asking> {
        match &mut self.step {
            Some(Step::Close(asking)) => Some(asking),
            Some(
                Step::Colour(_)
                | Step::Theme(_)
                | Step::Scrollback(_)
                | Step::Setting(..)
                | Step::TerminalTheme(_),
            )
            | None => None,
        }
    }

    fn colouring(&self) -> Option<&Colouring> {
        match &self.step {
            Some(Step::Colour(colouring)) => Some(colouring),
            Some(
                Step::Close(_)
                | Step::Theme(_)
                | Step::Scrollback(_)
                | Step::Setting(..)
                | Step::TerminalTheme(_),
            )
            | None => None,
        }
    }

    fn colouring_mut(&mut self) -> Option<&mut Colouring> {
        match &mut self.step {
            Some(Step::Colour(colouring)) => Some(colouring),
            Some(
                Step::Close(_)
                | Step::Theme(_)
                | Step::Scrollback(_)
                | Step::Setting(..)
                | Step::TerminalTheme(_),
            )
            | None => None,
        }
    }

    /// The session a colour is being chosen for.
    pub(crate) fn session_to_colour(&self) -> Option<SessionId> {
        self.colouring().map(|colouring| colouring.session)
    }

    /// The colour or the theme chosen was sent as the call `tag`. Until that is answered nothing is
    /// typed, selected or chosen.
    pub(crate) fn choice_sent(&mut self, tag: CallTag) {
        if let Some(sent) = self.step.as_mut().and_then(Step::sent_mut) {
            *sent = Sent::Waiting(tag);
        }
    }

    /// Takes the answer to the call `tag`, if it is about the colour or the theme chosen.
    pub(crate) fn choice_answered(
        &mut self,
        tag: CallTag,
        result: &Result<serde_json::Value, ApiError>,
    ) -> Option<Answered> {
        let step = self.step.as_mut()?;
        if step.sent() != Some(Sent::Waiting(tag)) {
            return None;
        }
        let words = match result.as_ref().map_err(|error| error.code) {
            Ok(_) => return Some(Answered::Close),
            // Of a theme, the server does not know the setting.
            Err(ErrorCode::NoSuchTarget) if matches!(step, Step::Colour(_)) => {
                return Some(Answered::Close);
            }
            // A listed theme's file can have gone or broken since.
            Err(ErrorCode::BadRequest) if matches!(step, Step::TerminalTheme(_)) => {
                "could not set it"
            }
            // Every word sent is one it lists, so it is the parameter that is not known.
            Err(ErrorCode::BadRequest | ErrorCode::NoSuchTarget) => "needs a newer server",
            Err(_) => "could not set it",
        };
        *step.sent_mut()? = Sent::Refused(words);
        Some(Answered::Stay)
    }

    /// What has become of what was chosen, at a step that sends it and waits.
    fn sent(&self) -> Option<Sent> {
        self.step.as_ref().and_then(Step::sent)
    }

    /// Whether it waits for the server to say that what was chosen is set.
    fn is_waiting(&self) -> bool {
        matches!(self.sent(), Some(Sent::Waiting(_)))
    }

    /// Whether text goes anywhere in it.
    pub(crate) fn takes_text(&self) -> bool {
        self.asking().is_none() && !self.is_waiting()
    }

    /// Whether `event` ends what it asks about.
    pub(crate) fn is_moot(&self, event: &TreeEvent) -> bool {
        match &self.step {
            Some(Step::Close(asking)) => asking.closing.target.is_closed_by(event),
            Some(Step::Colour(colouring)) => Target::Session(colouring.session).is_closed_by(event),
            Some(
                Step::Theme(_) | Step::Scrollback(_) | Step::Setting(..) | Step::TerminalTheme(_),
            )
            | None => false,
        }
    }

    /// `session` has `colour` now. Returns whether that is drawn.
    pub(crate) fn session_changed(&mut self, session: SessionId, colour: Colour) -> bool {
        match self.colouring_mut() {
            Some(colouring) if colouring.session == session => {
                colouring.current = colour;
                true
            }
            _ => false,
        }
    }

    /// What is to be closed and whether by force, once that has been confirmed. Nothing is asked
    /// any more.
    pub(crate) fn confirm(&mut self) -> Option<(Closing, bool)> {
        let Some(Step::Close(asking)) = self.step.take_if(|step| matches!(step, Step::Close(_)))
        else {
            return None;
        };
        let is_forced = asking.found.running().is_forced();
        Some((asking.closing, is_forced))
    }

    /// It is being drawn, at `now`.
    pub(crate) fn is_drawn(&self, now: Instant) {
        if let Some(asking) = self.asking()
            && asking.drawn.get().is_none()
        {
            asking.drawn.set(Some(now));
        }
    }

    /// Whether what is pressed at `now` is for it. For a question, only once it can have been
    /// seen ([`UNREAD`]).
    pub(crate) fn hears(&self, now: Instant) -> bool {
        self.asking().is_none_or(|asking| {
            let drawn = asking.drawn.get();
            drawn.is_some_and(|drawn| now.saturating_duration_since(drawn) >= UNREAD)
        })
    }

    /// The pointer's button goes down at `now`. A click is counted from its press: one that began
    /// before the question could be seen does not answer it, however late it ends, and neither
    /// does the rest of a double click.
    pub(crate) fn pressed(&mut self, now: Instant, click_count: usize) {
        let is_heard = self.hears(now) && click_count <= 1;
        if let Some(asking) = self.asking_mut() {
            asking.is_pressed = is_heard;
        }
    }

    /// Whether a click that ends now is for it.
    pub(crate) fn hears_click(&self) -> bool {
        self.asking().is_none_or(|asking| asking.is_pressed)
    }

    /// What is being read of the session it is asked whether to end.
    fn reading(&self) -> Option<&Reading> {
        match &self.asking()?.found {
            Found::Session(reading) => Some(reading),
            Found::Read(_) => None,
        }
    }

    fn reading_mut(&mut self) -> Option<&mut Reading> {
        match &mut self.asking_mut()?.found {
            Found::Session(reading) => Some(reading),
            Found::Read(_) => None,
        }
    }

    /// The next thing to ask the server, unless `limit` are already unanswered. While a question
    /// is in place of the list, only what that one needs.
    pub(crate) fn next_question(&mut self, limit: usize) -> Option<Question> {
        let unanswered = self.asked.len() + self.reading().map_or(0, Reading::unanswered);
        if unanswered >= limit {
            return None;
        }
        if self.step.is_some() {
            return self.reading_mut()?.next_question();
        }
        self.questions.pop_front()
    }

    /// The question [`Self::next_question`] just gave was sent as the call `tag`.
    pub(crate) fn asked(&mut self, tag: CallTag, question: Question) {
        match self.reading_mut() {
            Some(reading) => reading.asked(tag, question),
            None => {
                self.asked.insert(tag, question);
            }
        }
    }

    /// Takes the answer to the call `tag`, if it is one of this palette's. One that was refused or
    /// cannot be read, as for a session that has ended, leaves out what it was about.
    pub(crate) fn answered(
        &mut self,
        tag: CallTag,
        result: &Result<serde_json::Value, steg_sdk::ApiError>,
    ) -> bool {
        if let Some(reading) = self.reading_mut()
            && reading.answered(tag, result)
        {
            return true;
        }
        if let Some(Step::TerminalTheme(choosing)) = &mut self.step
            && matches!(choosing.themes, Themes::Asked(asked) if asked == tag)
        {
            choosing.themes = Themes::read(result);
            return true;
        }
        let Some(question) = self.asked.remove(&tag) else {
            return false;
        };
        let Ok(value) = result else {
            return true;
        };
        match question {
            Question::Tabs(session) => {
                if let Ok(tabs) = serde_json::from_value::<Vec<TabRecord>>(value.clone()) {
                    let panes = tabs.iter().map(|tab| Question::Panes(session, tab.id));
                    self.questions.extend(panes);
                    self.read.push(Tabs {
                        session,
                        tabs,
                        panes: HashMap::new(),
                    });
                }
            }
            Question::Panes(session, tab) => {
                let read = self.read.iter_mut().find(|read| read.session == session);
                if let Some(read) = read
                    && let Ok(panes) = serde_json::from_value(value.clone())
                {
                    read.panes.insert(tab, panes);
                }
            }
        }
        true
    }

    /// Whether every pane is listed that will be.
    pub(crate) fn is_read(&self) -> bool {
        self.questions.is_empty() && self.asked.is_empty()
    }

    #[cfg(test)]
    pub(crate) fn typed(&self) -> &str {
        &self.typed
    }

    /// What is said along its foot.
    #[cfg(test)]
    pub(crate) fn footer_words(&self) -> Vec<String> {
        self.footer(&self.listed())
    }

    /// What is asked, if anything is.
    pub(crate) fn asks(&self) -> Option<String> {
        self.asking().map(|asking| asking.closing.title())
    }

    /// What its input says and how many rows are under it, once all is there that will be.
    pub(crate) fn shown(&self) -> Option<(String, usize)> {
        if let Some(title) = self.asks() {
            let is_read = self.reading().is_none_or(Reading::is_over);
            return is_read.then(|| (title, self.row_count()));
        }
        if let Some(chip) = self.chip() {
            let says = format!("{chip} {}", self.typed);
            let said = (says.trim_end().to_owned(), self.row_count());
            let is_listing = self.theme_choosing().is_some_and(|choosing| {
                matches!(choosing.themes, Themes::Unasked | Themes::Asked(_))
            });
            return (!self.is_waiting() && !is_listing).then_some(said);
        }
        self.is_read()
            .then(|| (self.typed.clone(), self.row_count()))
    }

    /// What a step that is typed in is called in the input.
    fn chip(&self) -> Option<&'static str> {
        match self.step {
            Some(Step::Colour(_)) => Some(SET_COLOUR),
            Some(Step::Theme(_)) => Some(SET_THEME),
            Some(Step::Scrollback(_)) => Some(scrollback_setting::TITLE),
            Some(Step::Setting(choices, _)) => Some(choices.title),
            Some(Step::TerminalTheme(ref choosing)) => Some(match choosing.appearance {
                Appearance::Light => SET_LIGHT_TERMINAL_THEME,
                Appearance::Dark => SET_DARK_TERMINAL_THEME,
            }),
            Some(Step::Close(_)) | None => None,
        }
    }

    fn mode(&self) -> Mode {
        match self.typed.chars().next() {
            Some(ACTIONS) => Mode::Actions,
            Some(HELP) => Mode::Help,
            _ => Mode::GoTo,
        }
    }

    /// What was typed after the ">", if the actions are listed.
    fn typed_for_actions(&self) -> Option<&str> {
        self.typed.strip_prefix(ACTIONS)
    }

    /// What was typed with the spaces round it left out, which is what is looked for.
    fn wanted(&self) -> String {
        let typed = match self.step {
            Some(_) => &self.typed,
            None => self.typed_for_actions().unwrap_or(&self.typed),
        };
        typed.trim().to_lowercase()
    }

    /// The heading over the panes that do not need anyone.
    pub(crate) fn heading(&self) -> &'static str {
        if self.wanted().is_empty() {
            "Recent"
        } else {
            "Matches"
        }
    }

    /// What to say in place of the list when it has nothing in it, and what to try next. Nothing
    /// is said of a list that is still being read, which may yet have some.
    pub(crate) fn nothing_matches(&self) -> Option<(String, Option<&'static str>)> {
        let typed = self.typed.trim();
        match self.step {
            Some(Step::Colour(_)) => {
                return Some((
                    format!("No colour matches \"{typed}\""),
                    Some("There are five: violet, pink, orange, blue, green."),
                ));
            }
            Some(Step::Theme(_)) => {
                return Some((
                    format!("No theme matches \"{typed}\""),
                    Some("There are three: follows macOS, dark and light."),
                ));
            }
            Some(Step::Scrollback(_)) => {
                return Some((scrollback_setting::HINT.to_owned(), None));
            }
            Some(Step::Setting(choices, _)) => {
                return Some((format!("No choice matches \"{typed}\""), Some(choices.hint)));
            }
            // Nothing else to try is said (`choose-the-terminal-colour-themes` R7), and nothing
            // at all until the themes are listed.
            Some(Step::TerminalTheme(ref choosing)) => {
                return matches!(choosing.themes, Themes::Read(_))
                    .then(|| (format!("No theme matches \"{typed}\""), None));
            }
            Some(Step::Close(_)) | None => {}
        }
        if let Some(typed) = self.typed_for_actions() {
            return Some((
                format!("No action matches \"{}\"", typed.trim()),
                Some("Remove the > to look for a session, tab or pane instead."),
            ));
        }
        self.is_read().then(|| {
            let title = if self.wanted().is_empty() {
                "No sessions yet".to_owned()
            } else {
                format!("Nothing matches \"{}\"", self.typed)
            };
            (title, Some("Type > to run an action instead."))
        })
    }

    /// What is under the list: `App.dc.html`'s `pal.hints`, with only what works so far. Return
    /// is not named when it has no action to run (`Organisms.dc.html`, "nothing matches").
    fn footer(&self, listed: &Listed) -> Vec<String> {
        match listed {
            Listed::Panes(_) => vec![
                "\u{21b5} go to".to_owned(),
                format!("{ACTIONS} actions"),
                format!("{HELP} help"),
            ],
            Listed::Modes => vec![
                format!("{} modes", MODES.len()),
                "\u{21b5} switch to it".to_owned(),
                "\u{232b} to go to".to_owned(),
            ],
            Listed::Actions(rows) => {
                let noun = if rows.len() == 1 { "action" } else { "actions" };
                let run = (!rows.is_empty()).then(|| "\u{21b5} run".to_owned());
                let count = format!("{} {noun}", rows.len());
                let back = format!("\u{232b} on {ACTIONS} to go to");
                [Some(count), run, Some(back)]
                    .into_iter()
                    .flatten()
                    .collect()
            }
            Listed::Colours(_)
            | Listed::Themes(_)
            | Listed::Scrollback(_)
            | Listed::Values(_)
            | Listed::TerminalThemes(_) => {
                let refused = match self.sent() {
                    Some(Sent::Refused(words)) => Some(words),
                    Some(Sent::Not | Sent::Waiting(_)) | None => {
                        match self.theme_choosing().map(|choosing| &choosing.themes) {
                            Some(Themes::Refused(words)) => Some(*words),
                            Some(Themes::Unasked | Themes::Asked(_) | Themes::Read(_)) | None => {
                                None
                            }
                        }
                    }
                };
                let first = refused.unwrap_or("Step 2 of 2");
                let set = (!listed.choices().is_empty()).then_some("\u{21b5} set");
                let hints = [Some(first), set, Some("esc cancel")];
                hints.into_iter().flatten().map(str::to_owned).collect()
            }
            Listed::Answers(_) => {
                let asking = self.asking();
                let words = asking.map(|asking| asking.closing.words(&asking.found.running()));
                // The design has "keep" whichever is selected, but Return then does the other.
                let does = match (self.chosen(), asking) {
                    (Some(Choice::Answer(Answer::CloseAnyway)), Some(asking)) => {
                        asking.closing.verb()
                    }
                    _ => "keep",
                };
                let hints = [format!("\u{21b5} {does}"), "esc keep".to_owned()];
                words.into_iter().chain(hints).collect()
            }
        }
    }

    fn listed(&self) -> Listed {
        match &self.step {
            Some(Step::Close(_)) => {
                return Listed::Answers([Answer::Keep, Answer::CloseAnyway]);
            }
            Some(Step::Colour(colouring)) => {
                let wanted = self.wanted();
                let rows = COLOURS.iter().map(|(colour, title)| ColourRow {
                    colour: *colour,
                    title,
                    is_current: *colour == colouring.current,
                });
                let matching = rows.filter(|row| row.title.to_lowercase().contains(&wanted));
                return Listed::Colours(matching.collect());
            }
            Some(Step::Theme(_)) => {
                let wanted = self.wanted();
                let matches = |row: &ThemeSetting| row.title().to_lowercase().contains(&wanted);
                let rows = ThemeSetting::ALL.into_iter().filter(matches);
                return Listed::Themes(rows.collect());
            }
            Some(Step::Scrollback(_)) => {
                let rows = scrollback_setting::rows(&self.wanted(), self.scrollback);
                return Listed::Scrollback(rows);
            }
            Some(Step::Setting(choices, _)) => {
                let wanted = self.wanted();
                let rows = choices.rows.iter().copied();
                let matching = rows.filter(|(title, _)| title.to_lowercase().contains(&wanted));
                return Listed::Values(matching.collect());
            }
            Some(Step::TerminalTheme(choosing)) => {
                let wanted = self.wanted();
                let names = match &choosing.themes {
                    Themes::Read(names) => names.as_slice(),
                    Themes::Unasked | Themes::Asked(_) | Themes::Refused(_) => &[],
                };
                let rows = names.iter().cloned().enumerate();
                let matching = rows.filter(|(_, name)| name.to_lowercase().contains(&wanted));
                return Listed::TerminalThemes(matching.collect());
            }
            None => {}
        }
        match self.mode() {
            Mode::GoTo => return Listed::Panes(self.listing()),
            Mode::Help => return Listed::Modes,
            Mode::Actions => {}
        }
        let wanted = self.wanted();
        let offered = TABLE.iter().filter(|entry| self.offers(entry.action));
        let rows = offered.filter_map(|entry| {
            let title = entry.title_while(self.is_filled)?;
            title.to_lowercase().contains(&wanted).then(|| ActionRow {
                title,
                keys: entry.shortcut(),
                action: entry.action,
            })
        });
        Listed::Actions(rows.collect())
    }

    /// How many rows are listed.
    pub(crate) fn row_count(&self) -> usize {
        self.listed().choices().len()
    }

    /// The panes that match what is typed, in the order they are drawn. Of the others, the last
    /// used in this window come first and the rest follow in the server's order. The one the
    /// window is in is the last of all.
    pub(crate) fn listing(&self) -> Listing {
        let wanted = self.wanted();
        let mut listing = Listing::default();
        for row in self.all().into_iter().filter(|row| row.matches(&wanted)) {
            let is_failed = matches!(row.status, Some(Status::Failed { .. }));
            if is_failed && Some(row.pane) != self.current {
                listing.needs_you.push(row);
            } else {
                listing.others.push(row);
            }
        }
        // Stable, so what has the same place keeps the server's order.
        listing.others.sort_by_key(|row| {
            let place = self.recent.iter().position(|pane| *pane == row.pane);
            (
                Some(row.pane) == self.current,
                place.unwrap_or(self.recent.len()),
            )
        });
        listing
    }

    /// Every pane read so far, in the server's order.
    fn all(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        // A pane moved to another tab between two answers is in both.
        let mut seen = HashSet::new();
        for session in &self.sessions {
            let Some(read) = self.read.iter().find(|read| read.session == session.id) else {
                continue;
            };
            for tab in &read.tabs {
                let Some(panes) = read.panes.get(&tab.id) else {
                    continue;
                };
                let current = panes.iter().find(|pane| pane.id == tab.current_pane);
                let tab_name = tabs::title(tab, current);
                for record in panes.iter().filter(|record| seen.insert(record.id)) {
                    let caption = caption::caption_props(Some(record), false, self.home.as_deref());
                    rows.push(Row {
                        pane: record.id,
                        tab: tab.id,
                        session: session.id,
                        title: caption.title,
                        session_name: sessions::name(session),
                        tab_name: tab_name.clone(),
                        folder: caption.directory.unwrap_or_default(),
                        status: record.status,
                    });
                }
            }
        }
        rows
    }

    /// The place of the selected row among `choices`: the first until an arrow key moves it, and
    /// then wherever that row is.
    fn selected_in(&self, choices: &[Choice]) -> usize {
        let is_selected = |choice: &Choice| Some(*choice) == self.selected;
        choices.iter().position(is_selected).unwrap_or(0)
    }

    /// Whether there is a row for `choice`, and it can be chosen.
    pub(crate) fn lists(&self, choice: Choice) -> bool {
        !self.is_waiting() && self.listed().choices().contains(&choice)
    }

    /// The row Return chooses, if there is one.
    pub(crate) fn chosen(&self) -> Option<Choice> {
        let choices = self.listed().choices();
        choices.get(self.selected_in(&choices)).copied()
    }

    /// Selects the row before the selected one or after it, stopping at the ends, and scrolls the
    /// list so that it is in it.
    pub(crate) fn step(&mut self, is_down: bool) {
        if self.is_waiting() {
            return;
        }
        let listed = self.listed();
        let choices = listed.choices();
        let from = self.selected_in(&choices);
        let to = if is_down {
            from + 1
        } else {
            from.saturating_sub(1)
        };
        if let Some(choice) = choices.get(to) {
            self.selected = Some(*choice);
        }
        let place = self.selected_in(&choices);
        self.scroll.scroll_to_item(listed.item(place));
    }

    /// Adds `text` at the end of what is typed, without anything in it that is not to be seen.
    pub(crate) fn insert(&mut self, text: &str) {
        if !self.takes_text() {
            return;
        }
        let mut typed = std::mem::take(&mut self.typed);
        typed.extend(text.chars().filter(|c| !c.is_control()));
        self.retype(typed);
    }

    /// Adds the first line of `text`.
    pub(crate) fn paste(&mut self, text: &str) {
        self.insert(text.lines().next().unwrap_or_default());
    }

    /// With nothing typed in a step it goes back to the actions (`Molecules.dc.html`, card 06), and
    /// what was asked about stays.
    pub(crate) fn backspace(&mut self) {
        if self.is_waiting() {
            return;
        }
        if self.step.is_some() && self.typed.is_empty() {
            self.list(Mode::Actions);
            return;
        }
        let mut typed = std::mem::take(&mut self.typed);
        typed.pop();
        self.retype(typed);
    }

    /// Lists all there is in `mode`, as if only what is typed first for it had been.
    pub(crate) fn list(&mut self, mode: Mode) {
        if self.is_waiting() {
            return;
        }
        self.step = None;
        self.retype(match mode {
            Mode::GoTo => String::new(),
            Mode::Actions => ACTIONS.to_string(),
            Mode::Help => HELP.to_string(),
        });
    }

    /// Lists the settings, as if ">settings" had been typed.
    pub(crate) fn list_settings(&mut self) {
        self.list(Mode::Actions);
        self.insert(SETTINGS);
    }

    fn retype(&mut self, typed: String) {
        self.typed = typed;
        self.selected = None;
        self.scroll.scroll_to_item(0);
    }
}

/// A click while the palette is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Click {
    /// On the scrim, which covers everything but the box.
    Outside,
    Row(Choice),
}

/// The note on the row that sets `value`, at the step for the setting `name`.
fn value_note(value: &str, name: &str, in_force: InForce<'_>) -> &'static str {
    note(value == in_force.value(name))
}

/// What the row of `action` says at the far end, in place of a shortcut: the value of a setting.
fn value_of(action: Action, in_force: InForce<'_>) -> &str {
    match action {
        Action::SetTerminalTheme(appearance) => in_force.terminal_theme(appearance),
        Action::SetTheme => in_force.theme.words(),
        // The palette's own, as its step's rows depend on it (`far_end`).
        Action::SetScrollback => "",
        Action::SetProgramClipboard => in_force.value(clipboard_setting::NAME),
        Action::SetOptionKey => in_force.value(option_key::NAME),
        Action::SetCursorAnimation => in_force.value(CURSOR_ANIMATION),
        Action::SetBarPosition => in_force.value(bar_setting::NAME),
        Action::Copy
        | Action::Paste
        | Action::Find
        | Action::Scroll(_)
        | Action::Pane(_)
        | Action::Tab(_)
        | Action::Session(_)
        | Action::NewTab
        | Action::CloseTab
        | Action::RenameTab
        | Action::NewSession
        | Action::SetSessionColour
        | Action::RenameSession
        | Action::EndSession
        | Action::MoveBar(_)
        | Action::TextSize(_) => "",
    }
}

/// The same for any action, of the palette `palette`.
fn far_end(palette: &Palette, action: Action, in_force: InForce<'_>) -> String {
    if action == Action::SetScrollback {
        return palette.scrollback_words();
    }
    value_of(action, in_force).to_owned()
}

/// What the row of a choice says at the far end.
fn note(is_current: bool) -> &'static str {
    if is_current { "current" } else { "" }
}

/// The window the palette is drawn over.
pub(crate) struct Behind<'a> {
    pub(crate) viewport: Size<Pixels>,
    pub(crate) theme: &'a Theme,
    /// The settings as they are, `theme` being the one it follows.
    pub(crate) in_force: InForce<'a>,
}

/// Draws the palette. `motion` is asked how each ring moves.
pub(crate) fn render<C, P>(
    palette: &Palette,
    pointer: Pointer<Choice>,
    behind: Behind<'_>,
    motion: impl Fn(PaneId, Status) -> Motion,
    on_click: impl Fn(Click) -> C,
    on_pointer: impl Fn(Choice) -> P,
) -> impl IntoElement
where
    C: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    P: Fn(&PointerChange, &mut Window, &mut App) + 'static,
{
    let Behind {
        viewport,
        theme,
        in_force,
    } = behind;
    let listed = palette.listed();
    let selected = palette.chosen();
    let draw = |id: u64, title: String, choice: Choice, kind: palette_row::Kind| {
        let state = if pointer.is_held(choice) {
            palette_row::State::Pressed
        } else if Some(choice) == selected {
            palette_row::State::Selected
        } else {
            palette_row::State::AtRest
        };
        let on_click = on_click(Click::Row(choice));
        // A pane's id and an action's place may be the same number.
        let (row, around) = match choice {
            Choice::Pane(_) => ("palette-row", "palette-pointer"),
            Choice::Action(_) => ("palette-action", "palette-action-pointer"),
            Choice::Mode(_) => ("palette-mode", "palette-mode-pointer"),
            Choice::Answer(_) => ("palette-answer", "palette-answer-pointer"),
            Choice::Colour(_) => ("palette-colour", "palette-colour-pointer"),
            Choice::Theme(_) => ("palette-theme", "palette-theme-pointer"),
            Choice::Scrollback(_) => ("palette-scrollback", "palette-scrollback-pointer"),
            Choice::Value(_) => ("palette-value", "palette-value-pointer"),
            Choice::TerminalTheme(_) => {
                ("palette-terminal-theme", "palette-terminal-theme-pointer")
            }
        };
        watched(
            (around, id),
            on_pointer(choice),
            palette_row::render((row, id), title, kind, state, theme, on_click),
        )
    };
    let draw_pane = |row: &Row| {
        let status = row.status;
        let kind = palette_row::Kind::Place {
            status: status.map(|status| (tabs::ring(status), motion(row.pane, status))),
            place: row.place().into(),
            folder: row.folder.clone().into(),
        };
        let choice = Choice::Pane(row.pane);
        draw(row.pane.into_raw(), row.title.clone(), choice, kind)
    };
    // Each heading and each row is one item, which `Listed::item` counts on.
    let mut list = Vec::new();
    match &listed {
        Listed::Panes(listing) => {
            for (heading, rows) in [
                ("Needs you", &listing.needs_you),
                (palette.heading(), &listing.others),
            ] {
                if !rows.is_empty() {
                    list.push(group_label::render(heading, theme).into_any_element());
                    list.extend(rows.iter().map(draw_pane));
                }
            }
        }
        Listed::Actions(rows) => list.extend((0..).zip(rows).map(|(place, row)| {
            let kind = palette_row::Kind::Action {
                keys: row.keys.clone().map(Into::into),
                hint: far_end(palette, row.action, in_force).into(),
            };
            let choice = Choice::Action(row.action);
            draw(place, row.title.to_owned(), choice, kind)
        })),
        Listed::Modes => list.extend((0..).zip(&MODES).map(|(place, row)| {
            let kind = palette_row::Kind::Action {
                keys: row.keys.map(Into::into),
                hint: row.hint.into(),
            };
            draw(place, row.title.to_owned(), Choice::Mode(row.mode), kind)
        })),
        Listed::Colours(rows) => list.extend((0..).zip(rows).map(|(place, row)| {
            let kind = palette_row::Kind::Choice {
                swatch: Some(sessions::fill(row.colour, theme)),
                note: note(row.is_current).into(),
            };
            let choice = Choice::Colour(row.colour);
            draw(place, row.title.to_owned(), choice, kind)
        })),
        Listed::Themes(rows) => list.extend((0..).zip(rows).map(|(place, row)| {
            let kind = palette_row::Kind::Choice {
                swatch: None,
                note: note(*row == in_force.theme).into(),
            };
            draw(place, row.title().to_owned(), Choice::Theme(*row), kind)
        })),
        Listed::Scrollback(rows) => list.extend((0..).zip(rows).map(|(place, lines)| {
            let kind = palette_row::Kind::Choice {
                swatch: None,
                note: scrollback_setting::note(*lines, palette.scrollback).into(),
            };
            let title = scrollback_setting::words(*lines);
            draw(place, title, Choice::Scrollback(*lines), kind)
        })),
        Listed::Values(rows) => {
            let name = palette.setting_to_set().unwrap_or_default();
            list.extend((0..).zip(rows).map(|(place, (title, value))| {
                let kind = palette_row::Kind::Choice {
                    swatch: None,
                    note: value_note(value, name, in_force).into(),
                };
                draw(place, (*title).to_owned(), Choice::Value(value), kind)
            }));
        }
        Listed::TerminalThemes(rows) => {
            let chosen = palette
                .theme_choosing()
                .map(|choosing| in_force.terminal_theme(choosing.appearance));
            list.extend((0..).zip(rows).map(|(place, (listed_at, name))| {
                let kind = palette_row::Kind::Choice {
                    swatch: None,
                    note: note(Some(name.as_str()) == chosen).into(),
                };
                let choice = Choice::TerminalTheme(*listed_at);
                draw(place, name.clone(), choice, kind)
            }));
        }
        Listed::Answers(answers) => list.extend((0..).zip(answers).map(|(place, answer)| {
            let said = palette.asking().map(|asking| match answer {
                Answer::Keep => (asking.closing.keep(), String::new()),
                Answer::CloseAnyway => (asking.closing.close(), asking.found.consequence()),
            });
            let (title, consequence) = said.unwrap_or_default();
            let kind = palette_row::Kind::Answer {
                is_safe: *answer == Answer::Keep,
                consequence: consequence.into(),
            };
            draw(place, title.to_owned(), Choice::Answer(*answer), kind)
        })),
    }
    if list.is_empty()
        && let Some((words, hint)) = palette.nothing_matches()
    {
        let hint = hint.map(Into::into);
        list.push(empty_result::render(words, hint, theme).into_any_element());
    }
    let input = match (palette.asks(), palette.chip()) {
        (Some(title), _) => palette_input::render_step(title, "", theme),
        (None, Some(chip)) => palette_input::render_step(chip, palette.typed.clone(), theme),
        (None, None) => {
            // Only the ">" is muted: `States.dc.html`, card 04, draws the "?" at full strength.
            let (mark, typed) = match palette.typed_for_actions() {
                Some(typed) => (Some(ACTIONS.to_string().into()), typed),
                None => (None, palette.typed.as_str()),
            };
            palette_input::render(mark, typed.to_owned(), PLACEHOLDER, theme)
        }
    };
    organisms::palette::render(
        input,
        list,
        &palette.scroll,
        palette.footer(&listed).into_iter().map(Into::into),
        viewport,
        theme,
        on_click(Click::Outside),
    )
}

/// Where typing begins in a palette over a window `viewport` large, for an input method to put
/// its own window by.
pub(crate) fn input_bounds(viewport: Size<Pixels>) -> Bounds<Pixels> {
    let area = organisms::palette::area(viewport);
    let (around, _) = palette_input::PADDING;
    let (icon, gap) = palette_input::ICON;
    let (width, height) = palette_input::CARET;
    Bounds::new(
        area.origin + point(around + icon + gap, around),
        size(width, height),
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::actions::PaneAction;
    use serde_json::{Value, to_value};
    use steg_sdk::{Colour, Layout};

    use super::*;
    use crate::caption::tests::record as pane_record;

    fn session(id: u64, label: &str) -> SessionRecord {
        SessionRecord {
            id: SessionId::from_raw(id),
            label: Some(label.to_owned()),
            position: usize::try_from(id).expect("a small number"),
            current_tab: TabId::from_raw(id * 10),
            key: None,
            colour: Colour::Violet,
        }
    }

    fn tab(id: u64, label: Option<&str>, current: u64) -> TabRecord {
        TabRecord {
            id: TabId::from_raw(id),
            label: label.map(str::to_owned),
            title: None,
            position: 1,
            current_pane: PaneId::from_raw(current),
            layout: Layout::Pane(PaneId::from_raw(current)),
            shown_status: None,
            zoomed: None,
        }
    }

    fn pane(id: u64, title: &str, cwd: &str, status: Option<Status>) -> PaneRecord {
        PaneRecord {
            title: Some(title.to_owned()),
            cwd: cwd.to_owned(),
            status,
            ..pane_record(id, "shell")
        }
    }

    const FAILED: Option<Status> = Some(Status::Failed { exit_code: 1 });

    fn panes(ids: &[u64]) -> Vec<PaneId> {
        ids.iter().copied().map(PaneId::from_raw).collect()
    }

    /// Two sessions: "steg" with a tab "build" (panes 1 and 2) and one unlabelled (3), and
    /// "homelab" with a tab "logs" (4, 5), where 2 and 5 have failed. Nothing is read yet.
    fn opened(recent: &[u64], current: u64) -> Palette {
        Palette::new(
            vec![session(1, "steg"), session(2, "homelab")],
            panes(recent),
            Some(PaneId::from_raw(current)),
            Some("/home/me".to_owned()),
        )
    }

    fn answer(question: Question) -> Value {
        let (session, tab_id) = match question {
            Question::Tabs(session) => (session.into_raw(), None),
            Question::Panes(session, tab) => (session.into_raw(), Some(tab.into_raw())),
        };
        let value = match (session, tab_id) {
            (1, None) => to_value([tab(10, Some("build"), 1), tab(11, None, 3)]),
            (2, None) => to_value([tab(20, Some("logs"), 4)]),
            (_, Some(10)) => to_value([
                pane(1, "Cargo", "/home/me/src/steg", None),
                pane(2, "deploy", "/srv", FAILED),
            ]),
            (_, Some(11)) => to_value([pane(3, "vim", "/home/me", None)]),
            (_, Some(20)) => to_value([
                pane(4, "journal", "/var/log", Some(Status::Running)),
                pane(5, "backup", "/var", FAILED),
            ]),
            other => panic!("unexpected {other:?}"),
        };
        value.expect("a record encodes")
    }

    /// Answers every question, one at a time.
    fn read(palette: &mut Palette) {
        let mut tag = 100;
        while let Some(question) = palette.next_question(1) {
            palette.asked(tag, question);
            assert!(palette.answered(tag, &Ok(answer(question))));
            tag += 1;
        }
    }

    fn listed(palette: &Palette) -> (Vec<u64>, Vec<u64>) {
        let listing = palette.listing();
        let ids = |rows: &[Row]| rows.iter().map(|row| row.pane.into_raw()).collect();
        (ids(&listing.needs_you), ids(&listing.others))
    }

    fn chosen(palette: &Palette) -> Option<u64> {
        match palette.chosen()? {
            Choice::Pane(pane) => Some(pane.into_raw()),
            other @ (Choice::Action(_)
            | Choice::Mode(_)
            | Choice::Answer(_)
            | Choice::Colour(_)
            | Choice::Theme(_)
            | Choice::Scrollback(_)
            | Choice::Value(_)
            | Choice::TerminalTheme(_)) => {
                panic!("{other:?} is not a pane")
            }
        }
    }

    #[test]
    fn a_row_says_the_panes_title_session_tab_and_folder() {
        let mut palette = opened(&[], 4);
        read(&mut palette);
        let listing = palette.listing();
        let row = |pane: u64| {
            let mut rows = listing.rows();
            let row = rows.find(|row| row.pane.into_raw() == pane).expect("a row");
            (row.title.clone(), row.place(), row.folder.clone())
        };
        let words = |title: &str, place: &str, folder: &str| {
            (title.to_owned(), place.to_owned(), folder.to_owned())
        };
        assert_eq!(row(1), words("Cargo", "steg \u{b7} build", "~/src/steg"));
        // One with no label is called by its current pane's title, as in the bar.
        assert_eq!(row(3), words("vim", "steg \u{b7} vim", "~"));
        assert_eq!(row(4), words("journal", "homelab \u{b7} logs", "/var/log"));
    }

    #[test]
    fn failed_panes_come_first_then_the_last_used_then_the_servers_order_and_the_current_last() {
        let mut palette = opened(&[1, 4], 1);
        read(&mut palette);
        assert_eq!(listed(&palette), (vec![2, 5], vec![4, 3, 1]));
        // The pane the window is in is last even when it has failed.
        let mut palette = opened(&[], 2);
        read(&mut palette);
        assert_eq!(listed(&palette), (vec![5], vec![1, 3, 4, 2]));
    }

    #[test]
    fn typing_keeps_what_has_it_in_its_title_session_tab_or_folder_in_any_case() {
        let mut palette = opened(&[], 1);
        read(&mut palette);
        for (typed, expected) in [
            ("cargo", (vec![], vec![1])),
            ("HOME", (vec![5], vec![4])),
            ("Build", (vec![2], vec![1])),
            ("~/src", (vec![], vec![1])),
            ("  vim ", (vec![], vec![3])),
            // From the end of one of them to the start of the next is in neither.
            ("cargo steg", (vec![], vec![])),
            ("zz", (vec![], vec![])),
        ] {
            palette.list(Mode::GoTo);
            palette.insert(typed);
            assert_eq!(listed(&palette), expected, "{typed}");
        }
    }

    #[test]
    fn the_heading_and_the_words_for_nothing_follow_what_is_typed() {
        let mut palette = opened(&[], 1);
        assert_eq!(palette.heading(), "Recent");
        palette.insert("zz");
        assert_eq!(palette.heading(), "Matches");
        assert_eq!(palette.nothing_matches(), None, "it is still being read");
        read(&mut palette);
        let (words, hint) = palette.nothing_matches().expect("words");
        assert_eq!(words, "Nothing matches \"zz\"");
        assert_eq!(hint, Some("Type > to run an action instead."));
        assert_eq!(chosen(&palette), None);
    }

    #[test]
    fn the_selection_is_the_first_row_until_moved_and_then_stays_on_its_pane() {
        let mut palette = opened(&[], 1);
        let mut waiting = Vec::new();
        let mut tag = 0;
        // Everything but the panes of "homelab", among them the one that comes first.
        while let Some(question) = palette.next_question(8) {
            palette.asked(tag, question);
            if question == Question::Panes(SessionId::from_raw(2), TabId::from_raw(20)) {
                waiting.push((tag, question));
            } else {
                palette.answered(tag, &Ok(answer(question)));
            }
            tag += 1;
        }
        assert_eq!(listed(&palette), (vec![2], vec![3, 1]));
        assert_eq!(chosen(&palette), Some(2));
        palette.step(true);
        assert_eq!(chosen(&palette), Some(3));
        for (tag, question) in waiting {
            palette.answered(tag, &Ok(answer(question)));
        }
        assert_eq!(listed(&palette), (vec![2, 5], vec![3, 4, 1]));
        assert_eq!(chosen(&palette), Some(3));
        palette.insert("a");
        assert_eq!(chosen(&palette), Some(5), "the first of what now matches");
    }

    #[test]
    fn the_arrows_stop_at_the_ends() {
        let mut palette = opened(&[], 1);
        palette.step(true);
        read(&mut palette);
        palette.step(false);
        assert_eq!(chosen(&palette), Some(2));
        for expected in [5, 3, 4, 1, 1] {
            palette.step(true);
            assert_eq!(chosen(&palette), Some(expected));
        }
        palette.step(false);
        assert_eq!(chosen(&palette), Some(4));
    }

    fn titles(palette: &Palette) -> Vec<&'static str> {
        match palette.listed() {
            Listed::Actions(rows) => rows.iter().map(|row| row.title).collect(),
            Listed::Panes(_)
            | Listed::Modes
            | Listed::Answers(_)
            | Listed::Colours(_)
            | Listed::Themes(_)
            | Listed::Scrollback(_)
            | Listed::Values(_)
            | Listed::TerminalThemes(_) => {
                panic!("the actions are not listed")
            }
        }
    }

    #[test]
    fn typing_the_sign_first_lists_the_actions_and_backspace_over_it_the_panes() {
        let mut palette = opened(&[], 1);
        palette.insert(">");
        assert_eq!(palette.row_count(), 46, "with nothing read yet");
        for typed in ["  SPLIT", "x"] {
            palette.insert(typed);
        }
        assert_eq!(palette.row_count(), 0);
        let (words, hint) = palette.nothing_matches().expect("words");
        assert_eq!(words, "No action matches \"SPLITx\"");
        let expected = "Remove the > to look for a session, tab or pane instead.";
        assert_eq!(hint, Some(expected));
        assert_eq!(palette.chosen(), None);
        palette.backspace();
        assert_eq!(
            titles(&palette),
            [
                "Pane: Split right",
                "Pane: Split down",
                "Pane: Split left",
                "Pane: Split up"
            ]
        );
        palette.list(Mode::GoTo);
        read(&mut palette);
        palette.list(Mode::Actions);
        assert_eq!(palette.typed(), ">");
        palette.backspace();
        assert_eq!(palette.typed(), "");
        assert_eq!(listed(&palette), (vec![2, 5], vec![3, 4, 1]));
        assert_eq!(palette.row_count(), 5);
        // Anywhere else it is only a character.
        palette.insert("a>");
        assert!(palette.typed_for_actions().is_none());
    }

    /// R3: after the splits and before the close, with no key, named by what it would do now.
    #[test]
    fn filling_is_listed_between_split_down_and_close_and_renamed_while_filled() {
        let mut palette = opened(&[], 1);
        palette.list(Mode::Actions);
        let row = |palette: &Palette| match palette.listed() {
            Listed::Actions(rows) => {
                let fill = Action::Pane(PaneAction::Fill);
                let at = rows.iter().position(|row| row.action == fill);
                let at = at.expect("the action is listed");
                let around = [&rows[at - 3], &rows[at + 1]].map(|row| row.title);
                (rows[at].title, rows[at].keys.clone(), around)
            }
            Listed::Panes(_)
            | Listed::Modes
            | Listed::Answers(_)
            | Listed::Colours(_)
            | Listed::Themes(_)
            | Listed::Scrollback(_)
            | Listed::Values(_)
            | Listed::TerminalThemes(_) => panic!("the actions are not listed"),
        };
        let around = ["Pane: Split down", "Pane: Close"];
        assert_eq!(row(&palette), ("Pane: Fill the tab", None, around));
        palette.set_filled(true);
        assert_eq!(row(&palette), ("Pane: Restore the split", None, around));
        palette.insert("restore");
        assert_eq!(titles(&palette), ["Pane: Restore the split"]);
        palette.set_filled(false);
        assert_eq!(palette.row_count(), 0);
    }

    #[test]
    fn the_arrows_go_through_the_actions_and_typing_selects_the_first_again() {
        let mut palette = opened(&[], 1);
        palette.list(Mode::Actions);
        let mut seen = vec![palette.chosen()];
        for _ in 0..46 {
            palette.step(true);
            seen.push(palette.chosen());
        }
        seen.dedup();
        let table = TABLE.iter().filter(|entry| entry.title.is_some());
        // This palette's server has no bar setting, so the bar's rows are not offered.
        let table = table.filter(|entry| palette.offers(entry.action));
        let all: Vec<_> = table
            .map(|entry| Some(Choice::Action(entry.action)))
            .collect();
        assert_eq!(seen, all);
        palette.insert("tab:");
        assert_eq!(palette.chosen(), Some(Choice::Action(Action::NewTab)));
    }

    #[test]
    fn the_footer_names_what_works() {
        let mut palette = opened(&[], 1);
        let footer = |palette: &Palette| palette.footer(&palette.listed()).join(", ");
        assert_eq!(footer(&palette), "\u{21b5} go to, > actions, ? help");
        palette.insert(">split");
        let back = "\u{232b} on > to go to";
        assert_eq!(footer(&palette), format!("4 actions, \u{21b5} run, {back}"));
        palette.insert(" r");
        assert_eq!(footer(&palette), format!("1 action, \u{21b5} run, {back}"));
        palette.insert("zz");
        assert_eq!(footer(&palette), format!("0 actions, {back}"));
        palette.list(Mode::Help);
        let expected = "3 modes, \u{21b5} switch to it, \u{232b} to go to";
        assert_eq!(footer(&palette), expected);
    }

    fn colours(palette: &Palette) -> Vec<(&'static str, bool)> {
        match palette.listed() {
            Listed::Colours(rows) => {
                let rows = rows.iter();
                rows.map(|row| (row.title, row.is_current)).collect()
            }
            Listed::Panes(_)
            | Listed::Actions(_)
            | Listed::Modes
            | Listed::Answers(_)
            | Listed::Themes(_)
            | Listed::Scrollback(_)
            | Listed::Values(_)
            | Listed::TerminalThemes(_) => {
                panic!("the colours are not listed")
            }
        }
    }

    /// Session 1, which is pink, is asked about.
    fn colouring() -> Palette {
        let mut palette = opened(&[], 1);
        palette.insert(">colour");
        palette.ask_colour(SessionId::from_raw(1), Colour::Pink);
        palette
    }

    #[test]
    fn the_step_for_a_colour_lists_the_five_and_says_which_is_the_sessions() {
        let mut palette = colouring();
        let expected = [
            ("Violet", false),
            ("Pink", true),
            ("Orange", false),
            ("Blue", false),
            ("Green", false),
        ];
        assert_eq!(colours(&palette), expected);
        assert_eq!(COLOURS.map(|(colour, _)| colour), Colour::ALL);
        assert_eq!(palette.shown(), Some((SET_COLOUR.to_owned(), 5)));
        assert_eq!(palette.next_question(8), None, "it needs no list");
        for colour in Colour::ALL {
            assert_eq!(palette.chosen(), Some(Choice::Colour(colour)));
            palette.step(true);
        }
        assert_eq!(palette.chosen(), Some(Choice::Colour(Colour::Green)));
        // Somebody else gives it another meanwhile, and then another session.
        let one = SessionId::from_raw(1);
        assert!(palette.session_changed(one, Colour::Blue));
        assert!(!palette.session_changed(SessionId::from_raw(2), Colour::Green));
        let current: Vec<_> = colours(&palette).into_iter().filter(|row| row.1).collect();
        assert_eq!(current, [("Blue", true)]);
    }

    #[test]
    fn typing_narrows_the_colours_and_backspace_over_nothing_goes_back_to_the_actions() {
        let mut palette = colouring();
        let names = |palette: &Palette| -> Vec<_> {
            colours(palette).into_iter().map(|row| row.0).collect()
        };
        let footer = |palette: &Palette| palette.footer(&palette.listed()).join(", ");
        palette.insert(" E");
        assert_eq!(names(&palette), ["Violet", "Orange", "Blue", "Green"]);
        palette.insert("en ");
        assert_eq!(names(&palette), ["Green"]);
        assert_eq!(footer(&palette), "Step 2 of 2, \u{21b5} set, esc cancel");
        let shown = ("Session: Set colour  Een".to_owned(), 1);
        assert_eq!(palette.shown(), Some(shown));
        // Neither is a mode here.
        for typed in [">", "?"] {
            let mut palette = colouring();
            palette.insert(typed);
            let (words, hint) = palette.nothing_matches().expect("words");
            assert_eq!(words, format!("No colour matches \"{typed}\""));
            let five = "There are five: violet, pink, orange, blue, green.";
            assert_eq!(hint, Some(five));
            assert_eq!(footer(&palette), "Step 2 of 2, esc cancel");
            assert_eq!(palette.chosen(), None);
            palette.backspace();
            assert_eq!(names(&palette).len(), 5);
            palette.backspace();
            assert_eq!(palette.typed(), ">");
            assert_eq!(palette.row_count(), 46);
        }
    }

    #[test]
    fn nothing_is_done_to_it_while_it_waits_and_a_refusal_says_why() {
        for (code, words) in [
            (ErrorCode::BadRequest, "needs a newer server"),
            (ErrorCode::EngineFailed, "could not set it"),
        ] {
            let mut palette = colouring();
            palette.insert("e");
            palette.choice_sent(7);
            let chosen = palette.chosen();
            palette.insert("n");
            palette.paste("n");
            palette.backspace();
            palette.step(true);
            palette.list(Mode::Actions);
            palette.list(Mode::GoTo);
            assert_eq!((palette.typed(), palette.chosen()), ("e", chosen));
            assert!(!palette.lists(chosen.expect("a colour")));
            assert!(!palette.takes_text());
            assert_eq!(palette.shown(), None);

            let refused = Err(ApiError::new(code, ""));
            assert_eq!(palette.choice_answered(8, &refused), None);
            let stays = Some(Answered::Stay);
            assert_eq!(palette.choice_answered(7, &refused), stays);
            assert_eq!(palette.choice_answered(7, &refused), None, "once");
            assert_eq!(palette.footer(&palette.listed())[0], words);
            assert!(palette.lists(chosen.expect("a colour")));
            // Until another is sent.
            palette.choice_sent(9);
            assert_eq!(palette.footer(&palette.listed())[0], "Step 2 of 2");
        }
    }

    fn lengthening(in_force: Option<usize>) -> Palette {
        let mut palette = opened(&[], 1);
        palette.set_scrollback(in_force);
        palette.list_settings();
        palette.ask_scrollback();
        palette
    }

    /// Each row's words and what it says at the far end.
    fn lengths(palette: &Palette) -> Vec<(String, &'static str)> {
        let Listed::Scrollback(rows) = palette.listed() else {
            panic!("not the scrollback step");
        };
        let row = |lines: usize| {
            let note = scrollback_setting::note(lines, palette.scrollback);
            (scrollback_setting::words(lines), note)
        };
        rows.into_iter().map(row).collect()
    }

    fn expected(rows: &[(&str, &'static str)]) -> Vec<(String, &'static str)> {
        let row = |(words, note): &(&str, &'static str)| ((*words).to_owned(), *note);
        rows.iter().map(row).collect()
    }

    /// `keep-more-scrollback` R8, R9.
    #[test]
    fn the_scrollback_step_marks_the_current_row_and_each_lower_one() {
        let palette = lengthening(Some(10_000));
        assert_eq!(
            palette.shown(),
            Some(("Settings: Scrollback".to_owned(), 4))
        );
        assert_eq!(
            lengths(&palette),
            expected(&[
                ("1,000 lines", "new panes only"),
                ("10,000 lines", "current"),
                ("25,000 lines", ""),
                ("50,000 lines", ""),
            ])
        );
        // One that is not among the four is listed too, in its place.
        assert_eq!(
            lengths(&lengthening(Some(30_000))),
            expected(&[
                ("1,000 lines", "new panes only"),
                ("10,000 lines", "new panes only"),
                ("25,000 lines", "new panes only"),
                ("30,000 lines", "current"),
                ("50,000 lines", ""),
            ])
        );
        // A server that has not said marks none.
        assert!(
            lengths(&lengthening(None))
                .iter()
                .all(|(_, note)| note.is_empty())
        );
    }

    #[test]
    fn a_typed_number_is_the_one_row_and_anything_else_is_none() {
        for (typed, words, note) in [
            ("0", "0 lines", "new panes only"),
            ("10000", "10,000 lines", "current"),
            (" 50000 ", "50,000 lines", ""),
        ] {
            let mut palette = lengthening(Some(10_000));
            palette.insert(typed);
            assert_eq!(lengths(&palette), expected(&[(words, note)]), "{typed}");
        }
        for typed in [
            "50001",
            "abc",
            "-1",
            "+5",
            "1.5",
            "25,000",
            "99999999999999999999",
        ] {
            let mut palette = lengthening(Some(10_000));
            palette.insert(typed);
            assert_eq!(palette.chosen(), None, "{typed}");
            let words = "Type a number from 0 to 50,000.".to_owned();
            assert_eq!(palette.nothing_matches(), Some((words, None)), "{typed}");
        }
    }

    fn theming() -> Palette {
        let mut palette = opened(&[], 1);
        palette.list_settings();
        palette.ask_theme();
        palette
    }

    #[test]
    fn the_settings_are_one_action_with_its_value_and_need_nothing_read() {
        let mut palette = opened(&[], 1);
        for before in ["zz", ">split", "?"] {
            palette.list(Mode::GoTo);
            palette.insert(before);
            palette.list_settings();
            assert_eq!(palette.typed(), ">settings");
            let settings = [
                "Settings: Theme…",
                "Settings: Scrollback…",
                "Settings: Light terminal theme…",
                "Settings: Dark terminal theme…",
                "Settings: Option key…",
                "Settings: Cursor animation…",
                "Settings: Copy from programs…",
            ];
            assert_eq!(titles(&palette), settings);
        }
        let expected = "7 actions, \u{21b5} run, \u{232b} on > to go to";
        assert_eq!(palette.footer(&palette.listed()).join(", "), expected);
        for (setting, words) in [
            (ThemeSetting::FollowsMacos, "follows macOS"),
            (ThemeSetting::Dark, "dark"),
            (ThemeSetting::Light, "light"),
        ] {
            let in_force = InForce {
                theme: setting,
                program_clipboard: None,
                option_key: OptionKey::Alt,
                cursor_animation_enabled: false,
                light_terminal_theme: "paper",
                dark_terminal_theme: "night",
                bar_position: BarPosition::Top,
            };
            let light = Action::SetTerminalTheme(Appearance::Light);
            assert_eq!(value_of(light, in_force), "paper");
            let dark = Action::SetTerminalTheme(Appearance::Dark);
            assert_eq!(value_of(dark, in_force), "night");
            assert_eq!(value_of(Action::SetTheme, in_force), words);
            assert_eq!(value_of(Action::SetOptionKey, in_force), "alt");
            assert_eq!(value_of(Action::SetCursorAnimation, in_force), "off");
            assert_eq!(value_of(Action::EndSession, in_force), "");
        }
    }

    /// `put-the-bar-on-the-side` R5 and R6.
    #[test]
    fn of_the_bars_rows_only_the_move_that_applies_is_listed_and_none_without_the_setting() {
        for (bar, moving, to) in [
            (BarPosition::Top, "Bar: Move to the side", BarPosition::Side),
            (BarPosition::Side, "Bar: Move to the top", BarPosition::Top),
        ] {
            let mut palette = opened(&[], 1);
            palette.set_bar(Some(bar));
            palette.list(Mode::Actions);
            palette.insert("bar");
            assert_eq!(titles(&palette), [moving, "Settings: Bar position…"]);
            assert_eq!(palette.chosen(), Some(Choice::Action(Action::MoveBar(to))));
            palette.list_settings();
            assert_eq!(titles(&palette).len(), 8);
            assert_eq!(titles(&palette)[6], "Settings: Bar position…");
            let in_force = InForce {
                theme: ThemeSetting::Dark,
                program_clipboard: None,
                option_key: OptionKey::Alt,
                cursor_animation_enabled: true,
                bar_position: bar,
                light_terminal_theme: "steg light",
                dark_terminal_theme: "steg dark",
            };
            assert_eq!(value_of(Action::SetBarPosition, in_force), bar.to_wire());

            palette.ask_setting(&bar_setting::CHOICES);
            let Listed::Values(rows) = palette.listed() else {
                panic!("a setting's values");
            };
            assert_eq!(rows, [("Top", "top"), ("Side", "side")]);
            let noted: Vec<_> = rows
                .iter()
                .map(|(_, value)| value_note(value, bar_setting::NAME, in_force))
                .collect();
            let current = match bar {
                BarPosition::Top => ["current", ""],
                BarPosition::Side => ["", "current"],
            };
            assert_eq!(noted, current);
        }
        let mut palette = opened(&[], 1);
        palette.list(Mode::Actions);
        palette.insert("bar");
        assert_eq!(titles(&palette), [""; 0]);
    }

    #[test]
    fn the_step_for_a_theme_lists_the_three_and_typing_narrows_them() {
        let mut palette = theming();
        let names = |palette: &Palette| match palette.listed() {
            Listed::Themes(rows) => rows.into_iter().map(ThemeSetting::title).collect(),
            Listed::Panes(_)
            | Listed::Actions(_)
            | Listed::Modes
            | Listed::Answers(_)
            | Listed::Colours(_)
            | Listed::Scrollback(_)
            | Listed::Values(_)
            | Listed::TerminalThemes(_) => Vec::new(),
        };
        let footer = |palette: &Palette| palette.footer(&palette.listed()).join(", ");
        assert_eq!(names(&palette), ["Follows macOS", "Dark", "Light"]);
        assert_eq!(palette.shown(), Some((SET_THEME.to_owned(), 3)));
        assert_eq!(palette.next_question(8), None, "it needs no list");
        for setting in ThemeSetting::ALL {
            assert_eq!(palette.chosen(), Some(Choice::Theme(setting)));
            palette.step(true);
        }
        palette.insert(" MAC");
        assert_eq!(names(&palette), ["Follows macOS"]);
        assert_eq!(footer(&palette), "Step 2 of 2, \u{21b5} set, esc cancel");
        palette.insert("x ");
        let (words, hint) = palette.nothing_matches().expect("words");
        assert_eq!(words, "No theme matches \"MACx\"");
        assert_eq!(
            hint,
            Some("There are three: follows macOS, dark and light.")
        );
        assert_eq!(footer(&palette), "Step 2 of 2, esc cancel");
        assert_eq!(palette.chosen(), None);
        for _ in 0.." MACx ".len() {
            palette.backspace();
        }
        assert_eq!(names(&palette).len(), 3);
        palette.backspace();
        assert_eq!((palette.typed(), palette.row_count()), (">", 46));
    }

    #[test]
    fn the_step_for_the_option_key_marks_the_value_in_force_and_says_a_refusal() {
        let mut palette = opened(&[], 1);
        palette.list_settings();
        palette.ask_setting(&option_key::CHOICES);
        let Listed::Values(rows) = palette.listed() else {
            panic!("a setting's values");
        };
        assert_eq!(rows, [("Characters", "characters"), ("Alt", "alt")]);
        for (option_key, notes) in [
            (OptionKey::Characters, ["current", ""]),
            (OptionKey::Alt, ["", "current"]),
        ] {
            let in_force = InForce {
                theme: ThemeSetting::Dark,
                program_clipboard: None,
                option_key,
                cursor_animation_enabled: true,
                light_terminal_theme: "steg light",
                dark_terminal_theme: "steg dark",
                bar_position: BarPosition::Top,
            };
            let noted: Vec<_> = rows
                .iter()
                .map(|(_, value)| value_note(value, option_key::NAME, in_force))
                .collect();
            assert_eq!(noted, notes);
        }
        palette.choice_sent(7);
        let refused = Err(ApiError::new(ErrorCode::BadRequest, ""));
        assert_eq!(palette.choice_answered(7, &refused), Some(Answered::Stay));
        assert_eq!(palette.footer(&palette.listed())[0], "needs a newer server");
    }

    /// `turn-off-programs-copying-to-the-clipboard` R6 and R7.
    #[test]
    fn the_copy_from_programs_row_and_step_say_only_what_the_server_has() {
        let mut palette = opened(&[], 1);
        palette.ask_setting(&clipboard_setting::CHOICES);
        assert_eq!(
            palette.shown().expect("read").0,
            "Settings: Copy from programs"
        );
        assert_eq!(names_of_values(&palette), ["On", "Off"]);
        assert_eq!(
            palette.footer(&palette.listed()).join(", "),
            "Step 2 of 2, \u{21b5} set, esc cancel"
        );
        for (program_clipboard, value, notes) in [
            (Some(ClipboardSetting::On), "on", ["current", ""]),
            (Some(ClipboardSetting::Off), "off", ["", "current"]),
            (None, "", ["", ""]),
        ] {
            let in_force = InForce {
                theme: ThemeSetting::Dark,
                program_clipboard,
                option_key: OptionKey::Alt,
                cursor_animation_enabled: true,
                light_terminal_theme: "steg light",
                dark_terminal_theme: "steg dark",
                bar_position: BarPosition::Top,
            };
            assert_eq!(value_of(Action::SetProgramClipboard, in_force), value);
            let noted =
                ["on", "off"].map(|value| value_note(value, clipboard_setting::NAME, in_force));
            assert_eq!(noted, notes);
        }
        palette.insert("x");
        let (words, hint) = palette.nothing_matches().expect("words");
        assert_eq!(words, "No choice matches \"x\"");
        assert_eq!(hint, Some("There are two: on and off."));
        palette.backspace();
        palette.choice_sent(7);
        let refused = Err(ApiError::new(ErrorCode::NoSuchTarget, ""));
        assert_eq!(palette.choice_answered(7, &refused), Some(Answered::Stay));
        assert_eq!(palette.footer(&palette.listed())[0], "needs a newer server");
    }

    fn names_of_values(palette: &Palette) -> Vec<&'static str> {
        let Listed::Values(rows) = palette.listed() else {
            panic!("a setting's values");
        };
        rows.into_iter().map(|(title, _)| title).collect()
    }

    fn themed(appearance: Appearance) -> Palette {
        let mut palette = opened(&[], 1);
        palette.ask_terminal_theme(appearance);
        assert!(palette.wants_themes());
        palette.themes_asked(3);
        assert!(!palette.wants_themes());
        palette
    }

    fn theme_record(name: &str, source: &str, usable: bool) -> Value {
        let reason = (!usable).then_some("line 1: background");
        serde_json::json!({
            "name": name, "source": source, "usable": usable, "reason": reason,
        })
    }

    fn themes() -> Result<Value, ApiError> {
        Ok(Value::Array(vec![
            theme_record("steg dark", "builtin", true),
            theme_record("steg light", "builtin", true),
            theme_record("Night Owl", "file", true),
            theme_record("broken night", "file", false),
            theme_record("paper", "file", true),
        ]))
    }

    fn theme_rows(palette: &Palette) -> Vec<String> {
        match palette.listed() {
            Listed::TerminalThemes(rows) => rows.into_iter().map(|row| row.1).collect(),
            Listed::Panes(_)
            | Listed::Actions(_)
            | Listed::Modes
            | Listed::Answers(_)
            | Listed::Colours(_)
            | Listed::Themes(_)
            | Listed::Scrollback(_)
            | Listed::Values(_) => panic!("the themes are not listed"),
        }
    }

    #[test]
    fn a_terminal_themes_step_has_no_row_until_the_server_lists_the_themes() {
        let mut palette = themed(Appearance::Light);
        assert!(theme_rows(&palette).is_empty());
        assert_eq!(palette.nothing_matches(), None);
        assert_eq!(palette.shown(), None);
        assert!(!palette.answered(2, &themes()), "another call's answer");
        assert!(palette.answered(3, &themes()));
        let usable = ["steg dark", "steg light", "Night Owl", "paper"];
        assert_eq!(theme_rows(&palette), usable, "an unusable file has no row");
        let shown = ("Settings: Light terminal theme".to_owned(), 4);
        assert_eq!(palette.shown(), Some(shown));
        let chosen = (theme_colours::LIGHT_NAME, "steg dark");
        assert_eq!(palette.terminal_theme(0), Some(chosen));
    }

    #[test]
    fn typing_narrows_the_terminal_themes_and_no_match_says_only_that() {
        let mut palette = themed(Appearance::Dark);
        palette.answered(3, &themes());
        palette.insert(" NIGHT");
        assert_eq!(theme_rows(&palette), ["Night Owl"]);
        // The row still stands for the same theme.
        assert_eq!(palette.chosen(), Some(Choice::TerminalTheme(2)));
        let chosen = (theme_colours::DARK_NAME, "Night Owl");
        assert_eq!(palette.terminal_theme(2), Some(chosen));
        palette.insert("x");
        let nothing = ("No theme matches \"NIGHTx\"".to_owned(), None);
        assert_eq!(palette.nothing_matches(), Some(nothing));
        assert_eq!(palette.chosen(), None);
    }

    #[test]
    fn a_server_that_will_not_list_the_themes_is_said_to() {
        for (code, words) in [
            (ErrorCode::BadRequest, "needs a newer server"),
            (ErrorCode::NoSuchTarget, "needs a newer server"),
            (ErrorCode::EngineFailed, "could not list them"),
        ] {
            let mut palette = themed(Appearance::Dark);
            palette.answered(3, &Err(ApiError::new(code, "")));
            assert_eq!(palette.footer(&palette.listed())[0], words);
            assert_eq!(palette.nothing_matches(), None);
        }
    }

    /// Unlike a colour's, for which there may be no such session.
    #[test]
    fn a_server_that_does_not_know_the_setting_is_an_older_one() {
        for (code, words) in [
            (ErrorCode::BadRequest, "needs a newer server"),
            (ErrorCode::NoSuchTarget, "needs a newer server"),
            (ErrorCode::EngineFailed, "could not set it"),
        ] {
            let mut palette = theming();
            palette.choice_sent(7);
            palette.list_settings();
            assert_eq!(palette.shown(), None, "it waits");
            let refused = Err(ApiError::new(code, ""));
            let stays = Some(Answered::Stay);
            assert_eq!(palette.choice_answered(7, &refused), stays);
            assert_eq!(palette.footer(&palette.listed())[0], words);
            palette.choice_sent(8);
            let done = palette.choice_answered(8, &Ok(Value::Null));
            assert_eq!(done, Some(Answered::Close));
        }
    }

    #[test]
    fn the_question_mark_first_lists_the_three_modes_and_backspace_the_panes() {
        let mut palette = opened(&[], 1);
        palette.insert("?");
        let rows = MODES.map(|row| (row.title, row.keys.unwrap_or_default(), row.hint));
        let expected = [
            (
                "Go to a session, tab or pane",
                "\u{2318}P",
                "type nothing first",
            ),
            ("Run an action", "\u{21e7}\u{2318}P", "type > first"),
            ("This list", "", "type ? first"),
        ];
        assert_eq!(rows, expected);
        for mode in [Mode::GoTo, Mode::Actions, Mode::Help, Mode::Help] {
            assert_eq!(palette.chosen(), Some(Choice::Mode(mode)));
            palette.step(true);
        }
        palette.insert("zz");
        assert_eq!(palette.row_count(), 3, "nothing narrows it");
        palette.list(Mode::Help);
        read(&mut palette);
        palette.backspace();
        assert_eq!(palette.typed(), "");
        assert_eq!(listed(&palette), (vec![2, 5], vec![3, 4, 1]));
        // Anywhere else it is only a character.
        palette.insert("a?");
        assert_eq!(palette.mode(), Mode::GoTo);
    }

    #[test]
    fn no_more_is_asked_at_once_than_the_limit_and_a_refusal_leaves_out_only_its_own() {
        let mut palette = opened(&[], 1);
        let first = palette.next_question(1).expect("a question");
        palette.asked(7, first);
        assert_eq!(palette.next_question(1), None);
        assert!(!palette.is_read());
        let refused = Err(steg_sdk::ApiError::new(
            steg_sdk::ErrorCode::NoSuchTarget,
            "",
        ));
        assert!(palette.answered(7, &refused));
        assert!(!palette.answered(7, &refused), "it is answered once");
        read(&mut palette);
        assert!(palette.is_read());
        assert_eq!(listed(&palette), (vec![5], vec![4]));
    }

    #[test]
    fn what_is_typed_is_edited_at_its_end_and_only_the_first_line_is_pasted() {
        let mut palette = opened(&[], 1);
        palette.insert("a\u{e9}\u{7}");
        palette.paste("b c\r\nrm -rf\n");
        assert_eq!(palette.typed(), "a\u{e9}b c");
        for _ in 0..3 {
            palette.backspace();
        }
        assert_eq!(palette.typed(), "a\u{e9}");
        palette.backspace();
        palette.backspace();
        palette.backspace();
        assert_eq!(palette.typed(), "");
    }

    #[test]
    fn each_key_means_one_thing_and_any_other_nothing() {
        let key = |text: &'static str| {
            Keystroke::parse(text)
                .expect("a keystroke")
                .with_simulated_ime()
        };
        let of = |text: &'static str| meaning(&key(text), false, false);
        for (text, expected) in [
            ("a", Key::Text("a".to_owned())),
            ("shift-a", Key::Text("A".to_owned())),
            ("space", Key::Text(" ".to_owned())),
            ("backspace", Key::Backspace),
            ("up", Key::Up),
            ("down", Key::Down),
            ("enter", Key::Choose),
            ("escape", Key::Close),
            ("cmd-v", Key::Paste),
            ("cmd-p", Key::Clear),
            ("cmd-shift-p", Key::Actions),
            ("cmd-,", Key::Settings),
            ("cmd-shift-,", Key::Nothing),
            (",", Key::Text(",".to_owned())),
            ("ctrl-cmd-p", Key::Nothing),
            (">", Key::Text(">".to_owned())),
            ("/", Key::Text("/".to_owned())),
            ("`", Key::ForInputMethod),
            ("\u{b4}", Key::ForInputMethod),
            ("tab", Key::Nothing),
            ("left", Key::Nothing),
            ("ctrl-c", Key::Nothing),
            ("cmd-w", Key::Nothing),
            ("cmd-enter", Key::Nothing),
            ("f5", Key::Nothing),
        ] {
            assert_eq!(of(text), expected, "{text}");
        }
        for text in ["enter", "escape", "cmd-v", "cmd-p", "cmd-shift-p", "cmd-,"] {
            assert_eq!(meaning(&key(text), true, false), Key::Nothing, "{text}");
        }
        for text in ["a", "up", "backspace"] {
            assert_ne!(meaning(&key(text), true, false), Key::Nothing, "{text}");
        }
        assert_eq!(meaning(&key("escape"), false, true), Key::EndComposition);
        assert_eq!(meaning(&key("a"), false, true), Key::ForInputMethod);
        assert_eq!(meaning(&key("enter"), false, true), Key::Nothing);
        assert_eq!(meaning(&key("cmd-w"), false, true), Key::Nothing);
    }
}
