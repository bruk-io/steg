//! The strip along the top of a pane, and what is decided about it without a window.
//!
//! The design: `Tokens.dc.html` names `pane.caption` (30px high). `App.dc.html` draws it
//! inside every pane, one that was never split included, over the pane's own fill, and starts
//! the terminal's padding below it. `Molecules.dc.html` ("Pane caption") says what it shows:
//! the running program, a path, and the status its tab's ring would show. The current pane's
//! also has buttons. While a pane fills the tab, the one that fills it restores the split, with
//! the glyph `IconSet.dc.html` draws for that.

use std::collections::HashMap;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, IntoElement, Pixels, Window, div, point, prelude::*, px,
    size,
};
use steg_sdk::{Direction, PaneId, PaneRecord, Status, TreeEvent};
use steg_ui::atoms::icon::IconKind;
use steg_ui::atoms::icon_button;
use steg_ui::foundations::{self, Theme};
use steg_ui::molecules::pane_caption::CONTROL_SIZE;

use crate::actions::PaneAction;
use crate::pointer::{Pointer, PointerChange, watched};
use crate::size::padded_bounds;
use crate::terminal_element::{CONTENT_PADDING_HORIZONTAL, CONTENT_PADDING_VERTICAL};
use crate::tooltip::{self, Places};

/// What a pane's caption shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CaptionProps {
    pub(crate) title: String,
    pub(crate) directory: Option<String>,
    pub(crate) status: Option<Status>,
    pub(crate) active: bool,
}

/// The caption of a pane, blank until its record has been read.
pub(crate) fn caption_props(
    record: Option<&PaneRecord>,
    active: bool,
    home: Option<&str>,
) -> CaptionProps {
    let Some(record) = record else {
        return CaptionProps {
            title: String::new(),
            directory: None,
            status: None,
            active,
        };
    };
    CaptionProps {
        title: pane_title(record),
        directory: (!record.cwd.is_empty()).then(|| on_one_line(&short_path(&record.cwd, home))),
        status: record.status,
        active,
    }
}

/// What a pane is called: its title, else its program.
pub(crate) fn pane_title(record: &PaneRecord) -> String {
    let title = record.title.as_deref().map(on_one_line);
    title
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| on_one_line(&record.program))
}

/// `text`, which a program or a person may have set, with no line break or other control
/// character in it, for what is drawn one line high.
pub(crate) fn on_one_line(text: &str) -> String {
    let spaced: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    spaced.trim().to_owned()
}

/// `path` as the design writes one: `~` for the home folder (`~/src/steg`).
fn short_path(path: &str, home: Option<&str>) -> String {
    let below = home
        .map(|home| home.trim_end_matches('/'))
        .filter(|home| !home.is_empty())
        .and_then(|home| path.strip_prefix(home))
        .filter(|rest| rest.is_empty() || rest.starts_with('/'));
    below.map_or_else(|| path.to_owned(), |rest| format!("~{rest}"))
}

/// The part of a pane's rectangle its terminal is drawn in: all of it under the caption.
pub(crate) fn below_caption(pane: Bounds<Pixels>) -> Bounds<Pixels> {
    let caption = foundations::PANE_CAPTION.min(pane.size.height);
    Bounds::new(
        point(pane.origin.x, pane.origin.y + caption),
        size(pane.size.width, (pane.size.height - caption).max(px(0.0))),
    )
}

/// The rectangle a pane's cells are drawn in: under its caption, inside the terminal's padding.
pub(crate) fn grid_bounds(pane: Bounds<Pixels>) -> Bounds<Pixels> {
    padded_bounds(
        below_caption(pane),
        CONTENT_PADDING_HORIZONTAL,
        CONTENT_PADDING_VERTICAL,
    )
}

/// What a pane has round its cells, on both sides together: its caption and the padding.
pub(crate) fn around_the_grid() -> gpui::Size<Pixels> {
    size(
        CONTENT_PADDING_HORIZONTAL * 2.0,
        foundations::PANE_CAPTION + CONTENT_PADDING_VERTICAL * 2.0,
    )
}

/// A button in a pane's caption: the pane, and what the button does to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Button {
    pub(crate) pane: PaneId,
    pub(crate) action: PaneAction,
}

/// What the button drawn as `kind` in `pane`'s caption does, its element's name, and which one its
/// tooltip names, while no pane fills the tab. `None` where nothing does it.
fn action_of(kind: IconKind, pane: PaneId) -> Option<(&'static str, PaneAction, tooltip::Button)> {
    match kind {
        IconKind::SplitVertical => Some((
            "split-right",
            PaneAction::Split(Direction::Right),
            tooltip::Button::SplitRight(pane),
        )),
        IconKind::SplitHorizontal => Some((
            "split-down",
            PaneAction::Split(Direction::Down),
            tooltip::Button::SplitDown(pane),
        )),
        IconKind::Expand => Some(("fill-pane", PaneAction::Fill, tooltip::Button::Fill(pane))),
        IconKind::Close => Some((
            "close-pane",
            PaneAction::Close,
            tooltip::Button::ClosePane(pane),
        )),
        IconKind::Restore
        | IconKind::Plus
        | IconKind::Command
        | IconKind::Search
        | IconKind::Pane
        | IconKind::ChevronDown
        | IconKind::ChevronRight
        | IconKind::BarOnSide
        | IconKind::BarOnTop => None,
    }
}

/// Draws the button for `kind` in `pane`'s caption, if there is one. A split that does not fit
/// is drawn muted ("A split that would make either half smaller is refused, and the split
/// button goes muted", `Organisms.dc.html`, card 04). No press on a button reaches the pane.
#[expect(
    clippy::too_many_arguments,
    reason = "what the button is, how it stands, and the two things it reports"
)]
pub(crate) fn button<C, P>(
    kind: IconKind,
    pane: PaneId,
    pointer: Pointer<Button>,
    places: &Places,
    split_fits: impl Fn(Direction) -> bool,
    is_filled: bool,
    theme: &Theme,
    on_click: impl Fn(Button) -> C,
    on_pointer: impl Fn(Button) -> P,
) -> Option<AnyElement>
where
    C: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    P: Fn(&PointerChange, &mut Window, &mut App) + 'static,
{
    let (name, action, mut named) = action_of(kind, pane)?;
    let mut kind = kind;
    if action == PaneAction::Fill && is_filled {
        kind = IconKind::Restore;
        named = tooltip::Button::Restore(pane);
    }
    let button = Button { pane, action };
    let id = (name, pane.into_raw());
    let state = match action {
        PaneAction::Split(direction) if !split_fits(direction) => icon_button::State::CannotBeUsed,
        PaneAction::Split(_)
        | PaneAction::Close
        | PaneAction::Fill
        | PaneAction::Focus(_)
        | PaneAction::MoveBorder(_)
        | PaneAction::Swap(_) => pointer.state(button),
    };
    Some(control(
        id,
        kind,
        places.mark(named),
        state,
        theme,
        on_click(button),
        on_pointer(button),
    ))
}

/// Draws a button beside the find field, with `mark` laid over it.
pub(crate) fn find_button(
    name: &'static str,
    kind: IconKind,
    mark: AnyElement,
    state: icon_button::State,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_pointer: impl Fn(&PointerChange, &mut Window, &mut App) + 'static,
) -> AnyElement {
    control((name, 0), kind, mark, state, theme, on_click, on_pointer)
}

fn control(
    id: (&'static str, u64),
    kind: IconKind,
    mark: AnyElement,
    state: icon_button::State,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_pointer: impl Fn(&PointerChange, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let drawn = icon_button::render(id, kind, CONTROL_SIZE, state, theme, on_click);
    let mut wrapper = div()
        .debug_selector(|| id.0.into())
        .flex_none()
        .relative()
        .child(watched(id, on_pointer, drawn))
        .child(mark);
    wrapper
        .interactivity()
        .on_any_mouse_down(|_, _, cx| cx.stop_propagation());
    wrapper.into_any_element()
}

/// Takes an event about one pane into its record, and returns the pane whose title, folder or
/// status it changed. Of a pane whose record has not been read it keeps nothing: the record says
/// as much when it comes.
pub(crate) fn apply(
    records: &mut HashMap<PaneId, PaneRecord>,
    event: &TreeEvent,
) -> Option<PaneId> {
    let mut change = |pane: &PaneId, to: &dyn Fn(&mut PaneRecord)| {
        if let Some(record) = records.get_mut(pane) {
            to(record);
        }
        Some(*pane)
    };
    match event {
        TreeEvent::PaneTitleChanged { pane, title } => change(pane, &|record| {
            record.title = Some(title.clone());
        }),
        TreeEvent::PaneChanged { id, label, name } => change(id, &|record| {
            record.label.clone_from(label);
            record.name.clone_from(name);
        }),
        TreeEvent::PaneCwdChanged { pane, cwd } => change(pane, &|record| {
            record.cwd.clone_from(cwd);
        }),
        TreeEvent::PaneStatusChanged { pane, status } => {
            change(pane, &|record| {
                record.status = *status;
                // Its program has been run again.
                if *status == Some(Status::Running) {
                    record.exit_code = None;
                }
            })
        }
        // The server sends no status event for a pane whose own program ends.
        TreeEvent::PaneExited { pane, exit_code } => change(pane, &|record| {
            record.exit_code = Some(*exit_code);
            record.status = Some(match *exit_code {
                0 => Status::Finished,
                exit_code => Status::Failed { exit_code },
            });
        }),
        TreeEvent::SessionCreated { .. }
        | TreeEvent::SessionClosed { .. }
        | TreeEvent::SessionChanged { .. }
        | TreeEvent::TabCreated { .. }
        | TreeEvent::TabChanged { .. }
        | TreeEvent::TabClosed { .. }
        | TreeEvent::TabFocused { .. }
        | TreeEvent::TabLayoutChanged { .. }
        | TreeEvent::PaneCreated { .. }
        | TreeEvent::PaneClosed { .. }
        | TreeEvent::PaneFocused { .. }
        | TreeEvent::PaneBell { .. }
        | TreeEvent::PaneCopied { .. }
        | TreeEvent::SettingChanged { .. } => None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::HashMap;

    use gpui::{Bounds, point, px, size};
    use steg_sdk::{PaneId, PaneKind, PaneRecord, Status, TreeEvent};

    use super::{apply, below_caption, caption_props, grid_bounds, short_path};
    use crate::metrics::cell_at_point;

    const HOME: Option<&str> = Some("/home/sam");

    pub(crate) fn record(id: u64, program: &str) -> PaneRecord {
        PaneRecord {
            id: PaneId::from_raw(id),
            label: None,
            title: None,
            kind: PaneKind::Terminal,
            cwd: "/home/sam/src".to_owned(),
            program: program.to_owned(),
            exit_code: None,
            program_status: None,
            status: None,
            size: None,
            name: String::new(),
            blocks_close: None,
            restored: None,
            scrollback_limit: None,
        }
    }

    #[test]
    fn a_caption_shows_the_program_the_folder_and_the_status() {
        let running = PaneRecord {
            status: Some(Status::Running),
            ..record(1, "cargo test")
        };
        let props = caption_props(Some(&running), true, HOME);
        assert_eq!(props.title, "cargo test");
        assert_eq!(props.directory.as_deref(), Some("~/src"));
        assert_eq!(props.status, Some(Status::Running));
        assert!(props.active);
        let idle = caption_props(Some(&record(1, "shell")), false, HOME);
        assert_eq!(idle.status, None);
        assert!(!idle.active);
    }

    #[test]
    fn a_title_the_program_set_stands_in_for_its_name_and_an_empty_one_does_not() {
        let titled = |title: &str| PaneRecord {
            title: Some(title.to_owned()),
            ..record(1, "shell")
        };
        let title = |record: &PaneRecord| caption_props(Some(record), true, HOME).title;
        assert_eq!(title(&titled("vim notes")), "vim notes");
        assert_eq!(title(&titled("")), "shell");
    }

    /// `project/Molecules.dc.html`, card 04: the caption is a strip, one line high.
    #[test]
    fn a_line_break_in_a_program_a_title_or_a_folder_is_drawn_as_a_space() {
        let props = |record: &PaneRecord| caption_props(Some(record), true, HOME);
        let command = PaneRecord {
            cwd: "/home/sam/two\nlines".to_owned(),
            ..record(1, "make\n\ttest\n")
        };
        assert_eq!(props(&command).title, "make  test");
        assert_eq!(props(&command).directory.as_deref(), Some("~/two lines"));
        let titled = |title: &str| PaneRecord {
            title: Some(title.to_owned()),
            ..command.clone()
        };
        assert_eq!(props(&titled("vim\r\nnotes")).title, "vim  notes");
        assert_eq!(props(&titled("\n")).title, "make  test", "as an empty one");
        let long = "x".repeat(200);
        assert_eq!(props(&titled(&long)).title, long, "the strip cuts it");
    }

    #[test]
    fn a_pane_whose_record_is_not_read_yet_has_a_blank_caption() {
        let props = caption_props(None, true, HOME);
        assert_eq!((props.title.as_str(), props.directory), ("", None));
        assert_eq!(props.status, None);
    }

    #[test]
    fn only_the_home_folder_itself_and_what_is_in_it_are_shortened() {
        assert_eq!(short_path("/home/sam", HOME), "~");
        assert_eq!(short_path("/home/sam/src/steg", HOME), "~/src/steg");
        assert_eq!(short_path("/home/samantha", HOME), "/home/samantha");
        assert_eq!(short_path("/tmp", HOME), "/tmp");
        assert_eq!(short_path("/tmp", None), "/tmp");
        assert_eq!(short_path("/tmp", Some("/")), "/tmp");
        assert_eq!(short_path("/home/sam/src", Some("/home/sam/")), "~/src");
    }

    #[test]
    fn the_terminal_has_what_the_caption_leaves_and_never_less_than_nothing() {
        let pane = |height: f32| Bounds::new(point(px(6.0), px(40.0)), size(px(200.0), px(height)));
        let below = below_caption(pane(110.0));
        assert_eq!(below.origin, point(px(6.0), px(70.0)));
        assert_eq!(below.size, size(px(200.0), px(80.0)));
        assert_eq!(below.bottom_right(), pane(110.0).bottom_right());
        assert_eq!(below_caption(pane(10.0)).size.height, px(0.0));
    }

    /// The pane starts at y 40; 30px of caption and 8px of padding put its first row at 78,
    /// and 14px of padding its first column at 20. Cells are 8 by 16 here.
    #[test]
    fn a_point_below_the_caption_is_in_the_cell_drawn_there() {
        let grid = grid_bounds(Bounds::new(
            point(px(6.0), px(40.0)),
            size(px(200.0), px(110.0)),
        ));
        let cell = |x: f32, y: f32| cell_at_point(point(px(x), px(y)), grid, px(8.0), px(16.0));
        assert_eq!(cell(21.0, 79.0), Some((0, 0)));
        assert_eq!(cell(37.0, 95.0), Some((2, 1)));
        assert_eq!(cell(37.0, 60.0), None, "on the caption");
    }

    #[test]
    fn an_event_changes_its_own_panes_record_and_no_other() {
        let pane = PaneId::from_raw(1);
        let mut records =
            HashMap::from([1, 2].map(|id| (PaneId::from_raw(id), record(id, "shell"))));
        let events = [
            (
                TreeEvent::PaneTitleChanged {
                    pane,
                    title: "vim".to_owned(),
                },
                Some(pane),
            ),
            (
                TreeEvent::PaneCwdChanged {
                    pane,
                    cwd: "/tmp".to_owned(),
                },
                Some(pane),
            ),
            (
                TreeEvent::PaneStatusChanged {
                    pane,
                    status: Some(Status::Running),
                },
                Some(pane),
            ),
            (
                TreeEvent::PaneChanged {
                    id: pane,
                    label: Some("build".to_owned()),
                    name: "build".to_owned(),
                },
                Some(pane),
            ),
            (TreeEvent::PaneBell { pane }, None),
        ];
        for (event, change) in events {
            assert_eq!(apply(&mut records, &event), change, "{event:?}");
        }
        let changed = &records[&pane];
        assert_eq!(changed.title.as_deref(), Some("vim"));
        assert_eq!(changed.cwd, "/tmp");
        assert_eq!(changed.status, Some(Status::Running));
        assert_eq!(changed.label.as_deref(), Some("build"));
        assert_eq!(changed.name, "build");
        assert_eq!(records[&PaneId::from_raw(2)], record(2, "shell"));
    }

    #[test]
    fn a_program_that_ends_leaves_finished_or_failed_by_its_exit_code() {
        let pane = PaneId::from_raw(1);
        let mut records = HashMap::from([(pane, record(1, "make"))]);
        let mut ended = |exit_code| {
            let event = TreeEvent::PaneExited { pane, exit_code };
            assert_eq!(apply(&mut records, &event), Some(pane));
            records[&pane].status
        };
        assert_eq!(ended(0), Some(Status::Finished));
        assert_eq!(ended(3), Some(Status::Failed { exit_code: 3 }));
    }
}
