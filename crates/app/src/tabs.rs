//! The bar of tabs along the top of the window, and what is decided about it without one.
//!
//! The design: `Tokens.dc.html` names `nav.top` (40px high, 30px tabs in a track inset by
//! 2px), `tab.width` (120 usual, 240 at most, 72 at least) and, under "Rules: sessions and
//! tabs", that a tab is called what the person named it, otherwise the program in its active
//! pane. That pane's header names the program by the pane's title, and so does the tab, whose
//! `title` is "set by the program or the person" (`Molecules.dc.html`, "Tab", props). Every tab
//! is the same width (the same card, rules): the usual one, or up to the most "when the title
//! needs it" (sizes). `App.dc.html`'s top bar holds the tabs in one track, and leaves no gap between the
//! bar and the panes beyond the bar's own height (`panePad` `0 6px 6px 6px`). macOS's own
//! buttons are at its left, and [`left_edge`] is where the track starts after them. In full
//! screen there are none, and the design is silent: the track takes the panes' own gap.
//!
//! A new tab is the "+" "at the end of its track along the top" (the same rules), a tab's
//! height square (`App.dc.html`, `aria-label="New tab"`).
//!
//! A new session is the "+" after the last chip, the same size (`App.dc.html`,
//! `aria-label="New session"`).
//!
//! The button that opens the palette is at the right end of the bar, the same size again
//! (`App.dc.html`, `aria-label="Command palette"`).
//!
//! The open session's name comes first in that track (`App.dc.html` `{{openName}}`), and the
//! others are chips after it: `sessions.rs` decides both.
//!
//! "They shrink together as tabs are added, and at 72px the track scrolls instead"
//! (`Molecules.dc.html`, "Tab", rules): [`Row`] is where it has scrolled to. The name and the "+"
//! stay where they are. The design is silent on when it moves by itself, which is R56 of
//! `a-window-to-work-in`.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    App, Bounds, ClickEvent, FocusHandle, IntoElement, MouseButton, MouseDownEvent, Pixels, Point,
    ScrollEvent, Size, Window, canvas, div, point, prelude::*, px, size,
};
use steg_sdk::{PaneId, PaneRecord, SessionId, Status, TabId, TabRecord};
use steg_ui::atoms::icon::IconKind;
use steg_ui::atoms::status::Motion;
use steg_ui::atoms::{icon_button, status};
use steg_ui::foundations::{self, Theme};
use steg_ui::molecules::{name_field, session_chip, tab};
use steg_ui::organisms::bar;

use crate::actions::TabAction;
use crate::bar_setting::BarPosition;
use crate::caption;
use crate::pointer::{Pointer, PointerChange, watched};
use crate::rename::{Field, Thing};
use crate::sessions::{Arrangement, Measured};
use crate::tooltip::{self, Places};

/// The area the panes are laid out in. It starts one gap short of the bar's foot, since
/// `layout::pane_rectangles` insets the panes by that gap: the top pane starts where the
/// bar ends.
/// Beside a side bar the same is so of its right edge, and there is nothing above (R3 of
/// `put-the-bar-on-the-side`).
pub(crate) fn pane_area(viewport: Size<Pixels>, bar: BarPosition) -> Bounds<Pixels> {
    let gap = foundations::PANE_GAP.resting;
    let start = match bar {
        BarPosition::Top => point(px(0.0), foundations::NAV_TOP.height - gap),
        BarPosition::Side => point(foundations::NAV_SIDE.width - gap, px(0.0)),
    };
    Bounds::new(
        start,
        size(
            (viewport.width - start.x).max(px(0.0)),
            (viewport.height - start.y).max(px(0.0)),
        ),
    )
}

/// Whether `position` in a window of size `viewport` is over the bar.
pub(crate) fn is_over_bar(
    position: Point<Pixels>,
    viewport: Size<Pixels>,
    bar: BarPosition,
) -> bool {
    let bar = match bar {
        BarPosition::Top => size(viewport.width, foundations::NAV_TOP.height),
        BarPosition::Side => size(foundations::NAV_SIDE.width, viewport.height),
    };
    Bounds::new(Point::default(), bar).contains(&position)
}

/// Where the track starts after the lights: `App.dc.html`'s top bar (`aria-label="Sessions and
/// tabs"`) has them 12px wide and 8px apart with 14px on each side, and then the bar's 6px gap.
const AFTER_THE_LIGHTS: Pixels = px(14.0 + 12.0 * 3.0 + 8.0 * 2.0 + 14.0 + 6.0);

/// Where the track, or the first chip when there is none, starts.
pub(crate) fn left_edge(is_full_screen: bool) -> Pixels {
    if is_full_screen {
        foundations::PANE_GAP.resting
    } else {
        AFTER_THE_LIGHTS
    }
}

/// The narrowest window whose bar holds the lights, a name and one tab at a tab's least width,
/// and the four buttons (`put-the-bar-on-the-side` R17). The one that moves the bar is counted
/// whether or not the server offers it: the window is made before that is known.
pub(crate) fn smallest_width() -> Pixels {
    let least = foundations::TAB_WIDTH.min;
    beside_the_tabs(AFTER_THE_LIGHTS, least, true) + least
}

/// What the bar holds beside the tabs and the session chips: what is left of `left`, the track's
/// insets, the open session's `name` at its start, the new tab button at its end, the new
/// session button after the chips, the one that moves the bar if `is_movable`, the palette's
/// after that, and the margin at the right.
fn beside_the_tabs(left: Pixels, name: Pixels, is_movable: bool) -> Pixels {
    let track = foundations::TRACK_LAYOUT;
    let button = foundations::ICON_BUTTON.top_bar + track.gap;
    let around = left + track.inset * 2.0 + bar::END_PADDING;
    let after_the_chips = (bar::CHIP_GAP + foundations::ICON_BUTTON.top_bar) * 2.0;
    around + (name + track.gap) + button + after_the_chips + move_button(is_movable)
}

/// What the button that moves the bar takes, with its space.
fn move_button(is_movable: bool) -> Pixels {
    if is_movable {
        bar::CHIP_GAP + foundations::ICON_BUTTON.top_bar
    } else {
        px(0.0)
    }
}

/// The width the tabs and the session chips share.
fn bar_room(viewport: Pixels, left: Pixels, name: Pixels, is_movable: bool) -> Pixels {
    viewport - beside_the_tabs(left, name, is_movable)
}

/// How wide the open session's name is drawn: `whole`, or what leaves room for one tab, but no
/// less than a tab's least width.
fn name_width(viewport: Pixels, left: Pixels, whole: Pixels, is_movable: bool) -> Pixels {
    let least = foundations::TAB_WIDTH.min;
    let room = bar_room(viewport, left, px(0.0), is_movable);
    whole.min((room - least).max(least))
}

/// The width the session chips have when no session is open, and so no track is drawn.
fn chips_room(viewport: Pixels, left: Pixels, is_movable: bool) -> Pixels {
    let buttons = foundations::ICON_BUTTON.top_bar * 2.0 + bar::CHIP_GAP;
    viewport - left - bar::END_PADDING - buttons - move_button(is_movable)
}

/// The width of `count` tabs of width `each`, with the gaps between them.
fn tabs_width(count: usize, each: Pixels) -> Pixels {
    let count = u16::try_from(count.max(1)).map_or(f32::from(u16::MAX), f32::from);
    each * count + foundations::TRACK_LAYOUT.gap * (count - 1.0)
}

/// Shares `room` between `count` tabs and the chips. The chips shorten before any tab goes
/// below its `usual` width, and are left out only when the tabs are at their least.
fn arrange(room: Pixels, count: usize, usual: Pixels, sessions: &Measured) -> Arrangement {
    let widths = foundations::TAB_WIDTH;
    sessions.arrange(
        room,
        tabs_width(count, usual),
        tabs_width(count, widths.min),
        widths.min,
    )
}

/// Something in the bar the pointer can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spot {
    Tab(TabId),
    NewTab,
    Session(SessionId),
    NewSession,
    MoveBar,
    Palette,
}

/// What a click in the bar asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Click {
    Show(TabId),
    Close(TabId),
    New,
    Session(SessionId),
    NewSession,
    /// The button that moves the bar, to this position.
    MoveBar(BarPosition),
    Palette,
    /// The x on a session's row in the side bar.
    EndSession(SessionId),
}

/// How a status is drawn in a ring. A program's status carries no progress, and
/// `App.dc.html`'s ring takes unknown progress as the whole circle when it has ended.
pub(crate) fn ring(status: Status) -> status::Status {
    match status {
        Status::Running => status::Status::RunningUnknown,
        Status::Finished => status::Status::Done,
        Status::Failed { .. } => status::Status::Error { progress: 100.0 },
    }
}

/// The width that shows the longest of `titles` whole, from the usual width to the most a tab may
/// be. `measure` is the width of a title as the shown tab draws it, which is the widest: no tab
/// changes width when another is chosen.
fn wanted_width(titles: &[String], measure: impl Fn(&str) -> Pixels) -> Pixels {
    let widths = foundations::TAB_WIDTH;
    titles
        .iter()
        .map(|title| (measure(title) + tab::around_title()).ceil())
        .fold(widths.usual, Pixels::max)
        .min(widths.max)
}

/// The width of each of `count` tabs in `room`: `wanted`, or an equal share of less, down to the
/// least a tab may be.
fn tab_width(room: Pixels, count: usize, wanted: Pixels) -> Pixels {
    let track = foundations::TRACK_LAYOUT;
    let widths = foundations::TAB_WIDTH;
    let count = u16::try_from(count.max(1)).map_or(f32::from(u16::MAX), f32::from);
    let shared = room - track.gap * (count - 1.0);
    (shared / count).max(widths.min).min(wanted)
}

/// How the tabs of a session were last drawn while the pointer was over the bar.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Drawn {
    session: SessionId,
    width: Pixels,
    is_short: bool,
}

/// Holds the width of the tabs while the pointer is over the bar: a title that changes, or a tab
/// that closes, would otherwise put another tab's close button under it. They still narrow when
/// there is no room. The design is silent on this.
#[derive(Debug, Default)]
pub(crate) struct HeldWidth {
    is_over: bool,
    drawn: Option<Drawn>,
}

impl HeldWidth {
    /// The pointer is over the bar, or is not. Returns whether that changed.
    pub(crate) fn set_over(&mut self, is_over: bool) -> bool {
        if !is_over {
            self.drawn = None;
        }
        std::mem::replace(&mut self.is_over, is_over) != is_over
    }

    pub(crate) fn is_over(&self) -> bool {
        self.is_over
    }

    /// Shares `room` between the chips and the tabs called `titles`, and says how wide each tab
    /// is. Nothing is held until every tab has its name.
    fn share(
        &mut self,
        room: Pixels,
        titles: &[String],
        sessions: &Measured,
        measure: impl Fn(&str) -> Pixels,
    ) -> (Arrangement, Pixels) {
        let usual = foundations::TAB_WIDTH.usual;
        let held = self.drawn.filter(|drawn| drawn.session == sessions.open);
        // Chips that are short stay so until whole ones leave the tabs the width they have.
        let least = held
            .filter(|drawn| drawn.is_short)
            .map_or(usual, |drawn| drawn.width.max(usual));
        let arranged = arrange(room, titles.len(), least, sessions);
        let room = arranged.left_for_tabs;
        let wanted = held.map_or_else(|| wanted_width(titles, measure), |drawn| drawn.width);
        let width = tab_width(room, titles.len(), wanted);
        let is_named = titles.iter().all(|title| !title.is_empty());
        self.drawn = (self.is_over && (held.is_some() || is_named)).then_some(Drawn {
            session: sessions.open,
            width,
            is_short: arranged.is_short,
        });
        (arranged, width)
    }
}

/// The shown tab of a session.
type Shown = (SessionId, TabId);

/// The tabs as they were last drawn.
#[derive(Debug)]
struct Laid {
    /// The part of the window they are seen in.
    seen: Bounds<Pixels>,
    scrolled: Pixels,
    each: Pixels,
    ids: Vec<TabId>,
}

/// Where the row of tabs is.
#[derive(Debug, Default)]
pub(crate) struct Row {
    /// How far it is moved left of where its first tab is whole.
    scrolled: Pixels,
    /// The furthest it can be, which is nothing when the tabs all fit.
    most: Pixels,
    /// The tab it was last brought to.
    brought: Option<Shown>,
    laid: Option<Laid>,
}

impl Row {
    /// Moves it with a scroll, and says whether it moved. As GPUI's own rows do, it goes by the
    /// up and down of a scroll that has nothing sideways.
    pub(crate) fn scroll(&mut self, by: Point<Pixels>) -> bool {
        let by = if by.x == px(0.0) { by.y } else { by.x };
        self.move_to(self.scrolled - by)
    }

    fn move_to(&mut self, to: Pixels) -> bool {
        let to = to.min(self.most).max(px(0.0));
        std::mem::replace(&mut self.scrolled, to) != to
    }

    /// Takes in how the tabs are now drawn: `count` of them, `each` wide, in `room`, with `shown`
    /// at `place`. It is kept between the first tab and the last, and the shown one is brought
    /// whole into it by the shortest way when it is another than before, or the pointer is not
    /// over the bar.
    fn settle(
        &mut self,
        count: usize,
        each: Pixels,
        room: Pixels,
        shown: Shown,
        place: Option<usize>,
        is_over: bool,
    ) {
        self.most = (tabs_width(count, each) - room).max(px(0.0));
        let mut to = self.scrolled.min(self.most);
        // One not listed yet is brought in once it is.
        if let Some(place) = place
            && (!is_over || self.brought != Some(shown))
        {
            let end = tabs_width(place + 1, each);
            to = to.max(end - room).min(end - each);
            self.brought = Some(shown);
        }
        self.move_to(to);
    }

    /// Has the shown tab brought into view when the row is next drawn, wherever the pointer is.
    pub(crate) fn bring_again(&mut self) {
        self.brought = None;
    }

    /// The tab it was last brought to, which changes when the shown one does.
    pub(crate) fn brought(&self) -> Option<Shown> {
        self.brought
    }

    /// The tab drawn at `position`.
    pub(crate) fn tab_at(&self, position: Point<Pixels>) -> Option<TabId> {
        let laid = self.laid.as_ref()?;
        if !laid.seen.contains(&position) {
            return None;
        }
        let along = position.x - laid.seen.left() + laid.scrolled;
        let start = |place| tabs_width(place + 1, laid.each) - laid.each;
        let under = (0..laid.ids.len())
            .find(|place| (start(*place)..start(*place) + laid.each).contains(&along))?;
        Some(laid.ids[under])
    }
}

/// What a tab is called: its label, else what its `current` pane is. Empty until that pane has
/// been read.
pub(crate) fn title(tab: &TabRecord, current: Option<&PaneRecord>) -> String {
    let label = tab.label.as_deref().map(caption::on_one_line);
    label
        .or_else(|| current.map(caption::pane_title))
        .unwrap_or_default()
}

/// The tab `action` asks for while `shown` is shown, if there is one.
pub(crate) fn chosen(tabs: &[TabRecord], shown: TabId, action: TabAction) -> Option<TabId> {
    let step = match action {
        TabAction::At(place) => return tabs.get(place).map(|tab| tab.id),
        TabAction::Previous => tabs.len().checked_sub(1)?,
        TabAction::Next => 1,
    };
    let from = tabs.iter().position(|tab| tab.id == shown)?;
    tabs.get((from + step) % tabs.len()).map(|tab| tab.id)
}

/// The part of the window, `width` wide, that the tabs are seen in. The track starts at `left`,
/// with a name `name` wide.
fn tabs_place(left: Pixels, name: Pixels, width: Pixels) -> Bounds<Pixels> {
    let track = foundations::TRACK_LAYOUT;
    let nav = foundations::NAV_TOP;
    let start = left + track.inset + name + track.gap;
    let top = (nav.height - nav.tab_height) / 2.0;
    Bounds::new(point(start, top), size(width, nav.tab_height))
}

/// The pointer is on no tab but `under`, if it is on that.
pub(crate) fn leave_other_tabs(pointer: &mut Pointer<Spot>, under: Option<TabId>) {
    pointer.leave(|spot| matches!(spot, Spot::Tab(id) if Some(id) != under));
}

/// The empty strip over the top of the window. No press on it takes the keyboard, and neither a
/// press nor a scroll reaches what is behind. `on_press` hears of a press that no control in the
/// strip stopped.
pub(crate) fn strip(
    on_press: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    let mut strip = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(foundations::NAV_TOP.height)
        // Before the tabs see it, or the one pressed would take the keyboard.
        .capture_any_mouse_down(|_, window, _| window.prevent_default())
        .on_scroll(|_, _, cx| cx.stop_propagation());
    strip
        .interactivity()
        .on_any_mouse_down(move |event, window, cx| {
            on_press(event, window, cx);
            cx.stop_propagation();
        });
    strip
}

/// What a press on the name field is told to.
type OnPress = Box<dyn Fn(&mut Window, &mut App)>;

/// What is told where in the name field's text a press was.
type OnPlace = Box<dyn Fn(usize, &mut Window, &mut App)>;

/// The tab or session whose name is being edited.
pub(crate) struct NameEdit<'a> {
    pub(crate) thing: Thing,
    pub(crate) field: &'a Field,
    /// Told what can be seen of the field, each time it is drawn.
    pub(crate) drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Told of a press on the field.
    pub(crate) on_press: OnPress,
    /// Told where in the text a press of the left button was, as a byte offset.
    pub(crate) on_place: OnPlace,
}

impl NameEdit<'_> {
    /// The field, `width` wide. A press on it goes no further: nothing is clicked and the window
    /// does not move.
    pub(crate) fn draw(self, width: Pixels, theme: &Theme) -> gpui::AnyElement {
        let Self {
            thing,
            field,
            drawn,
            on_press,
            on_place,
        } = self;
        let id = match thing {
            Thing::Tab { tab, .. } => ("name-field", tab.into_raw()),
            Thing::Session(session) => ("session-name-field", session.into_raw()),
        };
        let text = name_field::render(
            id,
            field.text().to_owned(),
            field.caret(),
            field.selection(),
            field.marked(),
            width,
            theme,
            on_place,
        );
        let seen = canvas(
            move |bounds, window, _| {
                drawn.set(Some(bounds.intersect(&window.content_mask().bounds)));
            },
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        div()
            .relative()
            .flex_none()
            .debug_selector(|| "name-field".into())
            .on_any_mouse_down(move |_, window, cx| {
                on_press(window, cx);
                cx.stop_propagation();
            })
            .child(text)
            .child(seen)
            .into_any_element()
    }
}

/// Draws the bar in `strip`, in a window `viewport` wide, from `left`, with the tab `shown` selected. With
/// none shown no session is open, and there is no track, only the chips and the buttons after
/// them. `pointer_at` is where the pointer is, if it is over the bar and nothing covers that: once
/// `row` has moved, it is on the tab that came under it. `measure` is the width of a tab's title
/// when shown. With `is_movable` there is a button that moves the bar to the side. `motion` is asked how each ring drawn moves. `on_session_name_press` hears of the
/// left button going down on the open session's name.
#[expect(
    clippy::too_many_arguments,
    reason = "what the bar shows, how it moves, and the five things it reports"
)]
pub(crate) fn render<C, N, P>(
    strip: gpui::Div,
    tabs: &[TabRecord],
    shown: Option<TabId>,
    sessions: &Measured,
    held: &mut HeldWidth,
    row: &mut Row,
    mut renaming: Option<NameEdit<'_>>,
    records: &HashMap<PaneId, PaneRecord>,
    pointer: &mut Pointer<Spot>,
    pointer_at: Option<Point<Pixels>>,
    places: &Places,
    viewport: Pixels,
    left: Pixels,
    is_movable: bool,
    focus_handle: &FocusHandle,
    theme: &Theme,
    measure: impl Fn(&str) -> Pixels,
    motion: impl Fn(PaneId, Status) -> Motion,
    on_click: impl Fn(Click) -> C,
    on_name_press: impl Fn(TabId) -> N,
    on_session_name_press: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_pointer: impl Fn(Spot) -> P,
    on_scroll: impl Fn(&ScrollEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement
where
    C: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    N: Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    P: Fn(&PointerChange, &mut Window, &mut App) + 'static,
{
    let titles: Vec<String> = tabs
        .iter()
        .map(|tab| title(tab, records.get(&tab.current_pane)))
        .collect();
    let name_width = name_width(viewport, left, sessions.open_width, is_movable);
    let (arranged, width) = if shown.is_some() {
        let room = bar_room(viewport, left, name_width, is_movable);
        held.share(room, &titles, sessions, measure)
    } else {
        let none = px(0.0);
        let room = chips_room(viewport, left, is_movable);
        (sessions.arrange(room, none, none, none), none)
    };
    if let Some(shown) = shown {
        let place = tabs.iter().position(|tab| tab.id == shown);
        let shown = (sessions.open, shown);
        let room = arranged.left_for_tabs;
        row.settle(tabs.len(), width, room, shown, place, held.is_over());
        let before = row.laid.replace(Laid {
            seen: tabs_place(left, name_width, tabs_width(tabs.len(), width).min(room)),
            scrolled: row.scrolled,
            each: width,
            ids: tabs.iter().map(|tab| tab.id).collect(),
        });
        // GPUI finds this out by itself only while the pointer was used last, and not the keyboard.
        if before.is_none_or(|before| before.scrolled != row.scrolled) {
            let under = pointer_at.and_then(|at| row.tab_at(at));
            leave_other_tabs(pointer, under);
            if let Some(under) = under {
                pointer.apply(Spot::Tab(under), PointerChange::Over(true));
            }
        }
    } else {
        row.laid = None;
    }
    let pointer = &*pointer;
    let track = shown.zip(row.laid.as_ref()).map(|(shown, laid)| {
        let field = renaming
            .take_if(|edit| edit.thing == Thing::Session(sessions.open))
            .map(|edit| edit.draw(bar::name_field_width(name_width), theme));
        let is_named = field.is_none();
        let name = bar::open_name(sessions.open_name.clone(), name_width, theme, field)
            .debug_selector(|| "open-name".into());
        // With the field in its place, what is left around that is empty bar like any other.
        let name = if is_named {
            name.on_mouse_down(MouseButton::Left, on_session_name_press)
        } else {
            name
        };
        let mut items = vec![name.into_any_element()];
        let drawn = tabs.iter().zip(&titles).map(|(record, title)| {
            let id = record.id;
            let spot = Spot::Tab(id);
            let hovered = pointer.is_over(spot);
            // Neither a shown tab nor one under the pointer has a ring.
            let reported = record.shown_status.filter(|_| id != shown && !hovered);
            let ring = reported.and_then(|pane| {
                let status = records.get(&pane)?.status?;
                Some((ring(status), motion(pane, status)))
            });
            let field = renaming
                .take_if(|edit| matches!(edit.thing, Thing::Tab { tab, .. } if tab == id))
                .map(|edit| edit.draw(tab::field_width(width), theme));
            let close = field
                .is_none()
                .then(|| places.mark(tooltip::Button::CloseTab(id)));
            let tab = watched(
                ("tab-pointer", id.into_raw()),
                on_pointer(spot),
                tab::render(
                    ("tab", id.into_raw()),
                    title.clone(),
                    id == shown,
                    hovered,
                    pointer.is_held(spot),
                    false,
                    ring,
                    width,
                    focus_handle.clone(),
                    theme,
                    on_click(Click::Show(id)),
                    on_click(Click::Close(id)),
                    on_name_press(id),
                    close,
                    field,
                ),
            );
            let name = move || format!("tab-{}", id.into_raw());
            div().flex_none().debug_selector(name).child(tab)
        });
        // As wide as can be seen of the tabs, which move behind it.
        let seen = div()
            .id("tabs")
            .debug_selector(|| "tabs".into())
            .flex_none()
            .w(laid.seen.size.width)
            .overflow_x_hidden()
            .on_scroll(on_scroll)
            .child(
                div()
                    .relative()
                    .left(-row.scrolled)
                    .flex()
                    .gap(foundations::TRACK_LAYOUT.gap)
                    .children(drawn),
            );
        items.push(seen.into_any_element());
        let new_tab = watched(
            "new-tab-pointer",
            on_pointer(Spot::NewTab),
            places.marked(
                tooltip::Button::NewTab,
                icon_button::render(
                    "new-tab",
                    IconKind::Plus,
                    foundations::ICON_BUTTON.top_bar,
                    pointer.state(Spot::NewTab),
                    theme,
                    on_click(Click::New),
                ),
            ),
        );
        let new_tab = div().flex_none().child(new_tab);
        items.push(
            new_tab
                .debug_selector(|| "new-tab-button".into())
                .into_any_element(),
        );
        bar::render(items, theme)
    });
    let chips = sessions.chips[arranged.drawn].iter().map(|chip| {
        let spot = Spot::Session(chip.id);
        let (name, width) = chip.at(arranged.is_short);
        let id = chip.id;
        let chip = watched(
            ("session-pointer", chip.id.into_raw()),
            on_pointer(spot),
            session_chip::render(
                ("session", chip.id.into_raw()),
                name.to_owned(),
                pointer.is_over(spot),
                pointer.is_held(spot),
                width,
                focus_handle.clone(),
                theme,
                on_click(Click::Session(chip.id)),
            ),
        );
        let place = move || format!("session-chip-{}", id.into_raw());
        div().flex_none().debug_selector(place).child(chip)
    });
    let new_session = watched(
        "new-session-pointer",
        on_pointer(Spot::NewSession),
        places.marked(
            tooltip::Button::NewSession,
            icon_button::render(
                "new-session",
                IconKind::Plus,
                foundations::ICON_BUTTON.top_bar,
                pointer.state(Spot::NewSession),
                theme,
                on_click(Click::NewSession),
            ),
        ),
    );
    let to_the_side = is_movable.then(|| {
        let move_to = tooltip::Button::MoveBar(BarPosition::Side);
        let button = watched(
            "move-bar-pointer",
            on_pointer(Spot::MoveBar),
            places.marked(
                move_to,
                icon_button::render(
                    "move-bar",
                    IconKind::BarOnSide,
                    foundations::ICON_BUTTON.top_bar,
                    pointer.state(Spot::MoveBar),
                    theme,
                    on_click(Click::MoveBar(BarPosition::Side)),
                ),
            ),
        );
        // It and the palette's are at the right end together.
        div()
            .flex_none()
            .ml_auto()
            .debug_selector(|| "move-bar-button".into())
            .child(button)
    });
    let palette = watched(
        "palette-pointer",
        on_pointer(Spot::Palette),
        places.marked(
            tooltip::Button::Palette,
            icon_button::render(
                "open-palette",
                IconKind::Command,
                foundations::ICON_BUTTON.top_bar,
                pointer.state(Spot::Palette),
                theme,
                on_click(Click::Palette),
            ),
        ),
    );
    strip
        .flex()
        .items_center()
        .gap(bar::CHIP_GAP)
        .pl(left)
        .pr(bar::END_PADDING)
        .text_size(foundations::UI_BODY.size)
        .children(track)
        .children(chips)
        .child(
            div()
                .flex_none()
                .debug_selector(|| "new-session-button".into())
                .child(new_session),
        )
        .children(to_the_side)
        .child(
            div()
                .flex_none()
                .when(!is_movable, |place| place.ml_auto())
                .debug_selector(|| "palette-button".into())
                .child(palette),
        )
}

#[cfg(test)]
mod tests {
    use gpui::{Pixels, point, px, size};
    use steg_sdk::{Layout, PaneId, PaneRecord, SessionId, Status, TabId, TabRecord};
    use steg_ui::atoms::status;

    use super::{
        HeldWidth, Row, arrange, bar_room, chips_room, chosen, left_edge, name_width, pane_area,
        ring, smallest_width, tab_width, tabs_width, title, wanted_width,
    };
    use crate::actions::TabAction;
    use crate::bar_setting::BarPosition;
    use crate::caption::tests::record as pane_record;
    use crate::layout::pane_rectangles;
    use crate::sessions::tests::{measured, session};

    fn record(label: Option<&str>) -> TabRecord {
        TabRecord {
            id: TabId::from_raw(1),
            label: label.map(str::to_owned),
            title: None,
            position: 1,
            current_pane: PaneId::from_raw(2),
            layout: Layout::Pane(PaneId::from_raw(2)),
            shown_status: None,
            zoomed: None,
        }
    }

    /// `put-the-bar-on-the-side` R3: nothing along the top, and `App.dc.html`'s `panePad`
    /// ("6px 6px 6px 0") once the panes are inset.
    #[test]
    fn beside_the_side_bar_the_panes_start_at_its_edge_and_6px_from_the_rest() {
        let window = size(px(600.0), px(400.0));
        let area = pane_area(window, BarPosition::Side);
        let panes = crate::layout::pane_rectangles(&Layout::Pane(PaneId::from_raw(1)), area);
        let pane = panes[0].1;
        assert_eq!((pane.left(), pane.top()), (px(232.0), px(6.0)));
        assert_eq!((pane.right(), pane.bottom()), (px(594.0), px(394.0)));
        let narrow = pane_area(size(px(100.0), px(400.0)), BarPosition::Side);
        assert_eq!(narrow.size.width, px(0.0));
        for (x, y, over) in [(231.0, 399.0, true), (232.0, 0.0, false)] {
            let at = point(px(x), px(y));
            assert_eq!(super::is_over_bar(at, window, BarPosition::Side), over);
        }
        assert!(super::is_over_bar(
            point(px(599.0), px(0.0)),
            window,
            BarPosition::Top
        ));
    }

    #[test]
    fn the_top_pane_starts_where_the_bar_ends_and_the_bottom_keeps_its_gap() {
        let area = pane_area(size(px(600.0), px(400.0)), BarPosition::Top);
        let rects = pane_rectangles(&Layout::Pane(PaneId::from_raw(1)), area);
        let (_, pane) = rects[0];
        assert_eq!(pane.origin, point(px(6.0), px(40.0)));
        assert_eq!(pane.bottom_right(), point(px(594.0), px(394.0)));
    }

    #[test]
    fn a_window_shorter_than_the_bar_leaves_no_negative_height() {
        assert_eq!(
            pane_area(size(px(600.0), px(10.0)), BarPosition::Top)
                .size
                .height,
            px(0.0)
        );
    }

    #[test]
    fn the_track_starts_after_the_lights_and_at_the_gap_when_there_are_none() {
        assert_eq!(left_edge(false), px(86.0));
        assert_eq!(left_edge(true), px(6.0));
        assert_eq!(smallest_width(), px(386.0));
    }

    /// Added up from the left edge as the bar is drawn, so not by `bar_room`'s own sum.
    #[test]
    fn nothing_in_the_bar_passes_the_windows_right_edge() {
        let widths = (386..=450).chain([900]);
        for (width, full_screen, others, tabs, name) in widths.flat_map(|width| {
            [false, true].into_iter().flat_map(move |full_screen| {
                [0, 1, 5].into_iter().flat_map(move |others| {
                    [1, 20].into_iter().flat_map(move |tabs| {
                        // 34px wide, and 240px.
                        ["a".to_owned(), "l".repeat(100)]
                            .map(|name| (width, full_screen, others, tabs, name))
                    })
                })
            })
        }) {
            let case = format!("{width}px, {full_screen}, {others} others, {tabs} tabs, {name}");
            let viewport = px(f32::from(u16::try_from(width).expect("a width")));
            let left = left_edge(full_screen);
            let sessions: Vec<_> = (1..=others + 1)
                .map(|id| session(id, Some(if id == 1 { &name } else { "homelab" })))
                .collect();
            let sessions = measured(&sessions, 1);
            let name = name_width(viewport, left, sessions.open_width, true);
            assert!(name >= sessions.open_width.min(px(72.0)), "{case}");
            let room = bar_room(viewport, left, name, true);
            let arranged = arrange(room, tabs, px(120.0), &sessions);
            let room = arranged.left_for_tabs;
            let track = px(2.0)
                + name
                + px(2.0)
                + tabs_width(tabs, tab_width(room, tabs, px(240.0))).min(room)
                + px(2.0 + 30.0 + 2.0);
            let chips = sessions.chips[arranged.drawn]
                .iter()
                .map(|chip| px(6.0) + chip.at(arranged.is_short).1)
                .fold(px(0.0), |sum, chip| sum + chip);
            let buttons = px((6.0 + 30.0) * 3.0);
            let right = left + track + chips + buttons + px(10.0);
            assert!(right <= viewport + px(0.01), "{case}: {right}");
        }
    }

    #[test]
    fn a_name_is_cut_only_when_it_would_push_a_tab_out() {
        let lights = left_edge(false);
        assert_eq!(name_width(px(900.0), lights, px(240.0), true), px(240.0));
        assert_eq!(name_width(px(436.0), lights, px(240.0), true), px(122.0));
        assert_eq!(name_width(px(386.0), lights, px(240.0), true), px(72.0));
        assert_eq!(name_width(px(386.0), lights, px(34.0), true), px(34.0));
        // Narrower than the window can be made.
        assert_eq!(name_width(px(200.0), lights, px(240.0), true), px(72.0));
    }

    /// A window 900px wide less the lights' room, the right margin, the two insets, a name 50px wide and its space,
    /// the new tab button and its space, and the new session, move and palette buttons and theirs.
    /// A server with no bar setting has no move button, and its 36px are the tabs'.
    #[test]
    fn the_name_and_the_buttons_take_their_room_from_the_tabs() {
        assert_eq!(bar_room(px(900.0), px(86.0), px(50.0), false), px(644.0));
        assert_eq!(bar_room(px(900.0), px(86.0), px(50.0), true), px(608.0));
        assert_eq!(chips_room(px(900.0), px(86.0), false), px(738.0));
        assert_eq!(chips_room(px(900.0), px(86.0), true), px(702.0));
    }

    #[test]
    fn tabs_take_the_width_they_want_until_there_is_no_room_and_never_less_than_the_least() {
        assert_eq!(tab_width(px(850.0), 1, px(120.0)), px(120.0));
        assert_eq!(tab_width(px(850.0), 6, px(120.0)), px(120.0));
        assert_eq!(tab_width(px(850.0), 3, px(240.0)), px(240.0));
        // Less three spaces, shared by four.
        assert_eq!(tab_width(px(850.0), 4, px(240.0)), px(211.0));
        // Less nine spaces, shared by ten.
        assert_eq!(tab_width(px(852.0), 10, px(120.0)), px(83.4));
        assert_eq!(tab_width(px(850.0), 20, px(240.0)), px(72.0));
    }

    fn ten_a_letter(title: &str) -> Pixels {
        px(10.0 * f32::from(u16::try_from(title.len()).expect("a short title")))
    }

    /// Ten pixels a letter, and 44 round a title.
    #[test]
    fn the_longest_title_widens_every_tab_from_the_usual_width_to_the_most() {
        let wanted = |titles: &[&str]| {
            let titles: Vec<String> = titles.iter().map(ToString::to_string).collect();
            wanted_width(&titles, ten_a_letter)
        };
        assert_eq!(wanted(&[]), px(120.0));
        assert_eq!(wanted(&["", "zsh"]), px(120.0));
        assert_eq!(wanted(&["zsh", "cargo test", "vim"]), px(144.0));
        assert_eq!(wanted(&["zsh", &"l".repeat(100)]), px(240.0));
    }

    /// The widths drawn in turn for each room and set of titles, in a session with no others.
    fn widths(held: &mut HeldWidth, open: u64, room: f32, titles: &[&str]) -> Pixels {
        let sessions = measured(&[session(open, Some("steg"))], open);
        let titles: Vec<String> = titles.iter().map(ToString::to_string).collect();
        held.share(px(room), &titles, &sessions, ten_a_letter).1
    }

    #[test]
    fn tabs_keep_their_width_while_the_pointer_is_over_the_bar() {
        let mut held = HeldWidth::default();
        let long = "l".repeat(100);
        assert!(held.set_over(true));
        assert!(!held.set_over(true));
        assert_eq!(widths(&mut held, 1, 850.0, &["zsh", "vim"]), px(120.0));
        assert_eq!(widths(&mut held, 1, 850.0, &["zsh", &long]), px(120.0));
        assert!(held.set_over(false));
        assert_eq!(widths(&mut held, 1, 850.0, &["zsh", &long]), px(240.0));
        // Four share the room, and the three left when one closes do not take its part.
        held.set_over(true);
        assert_eq!(widths(&mut held, 1, 646.0, &["", &long, "", ""]), px(160.0));
        assert_eq!(
            widths(&mut held, 1, 646.0, &["a", &long, "b", "c"]),
            px(160.0)
        );
        assert_eq!(widths(&mut held, 1, 646.0, &["a", &long, "b"]), px(160.0));
        // They narrow all the same when there is no room.
        let six = ["a", &long, "b", "c", "d", "e"];
        assert_eq!(widths(&mut held, 1, 646.0, &six), px(106.0));
    }

    #[test]
    fn a_width_is_held_only_for_its_own_session_and_only_once_every_tab_is_named() {
        let mut held = HeldWidth::default();
        held.set_over(true);
        assert_eq!(widths(&mut held, 1, 850.0, &["cargo test"]), px(144.0));
        assert_eq!(widths(&mut held, 2, 850.0, &[""]), px(120.0));
        assert_eq!(widths(&mut held, 2, 850.0, &["vim notes.md"]), px(164.0));
        // A new tab whose name is still to come lets go of nothing.
        assert_eq!(widths(&mut held, 2, 850.0, &["vim", ""]), px(164.0));
    }

    /// Five chips of 100px, their gaps with them, or 50px short. Three tabs leave too little for
    /// them whole; two leave enough, but not at the width the tabs have.
    #[test]
    fn chips_do_not_lengthen_at_the_cost_of_a_width_that_is_held() {
        let sessions: Vec<_> = (1..=6).map(|id| session(id, Some("abcdefg"))).collect();
        let sessions = measured(&sessions, 1);
        let mut held = HeldWidth::default();
        held.set_over(true);
        let mut share = |count: usize| {
            let titles = vec!["l".repeat(100); count];
            let (arranged, width) = held.share(px(800.0), &titles, &sessions, ten_a_letter);
            (arranged.is_short, width)
        };
        let (is_short, width) = share(3);
        assert!(is_short && width > px(180.0), "{width}");
        assert_eq!(share(2), (true, width));
    }

    const EACH: f32 = 72.0;
    const STEP: f32 = 74.0;

    fn settle(row: &mut Row, count: usize, room: f32, place: usize, is_over: bool) -> f32 {
        let id = u64::try_from(place).expect("a small place") + 1;
        let shown = (SessionId::from_raw(1), TabId::from_raw(id));
        row.settle(count, px(EACH), px(room), shown, Some(place), is_over);
        row.scrolled.as_f32()
    }

    fn sideways(by: f32) -> gpui::Point<Pixels> {
        point(px(by), px(0.0))
    }

    /// In the room a window of 350px leaves, and one of 900px.
    #[test]
    fn the_row_stops_at_its_first_tab_and_at_its_last() {
        for (room, fit) in [(72.0, 1), (644.0, 8)] {
            for (count, most) in [
                (1, 0.0),
                (fit, 0.0),
                (fit + 1, tabs_width(fit + 1, px(EACH)).as_f32() - room),
                (40, 40.0 * STEP - 2.0 - room),
            ] {
                let mut row = Row::default();
                let case = format!("{count} in {room}px");
                assert_eq!(settle(&mut row, count, room, 0, true), 0.0, "{case}");
                assert!(!row.scroll(sideways(30.0)), "{case}");
                assert_eq!(row.scroll(sideways(-5000.0)), most > 0.0, "{case}");
                assert_eq!(row.scrolled, px(most), "{case}");
                // It turns at once, with nothing of what went past the end to undo.
                assert_eq!(row.scroll(sideways(30.0)), most > 0.0, "{case}");
                assert_eq!(row.scrolled, px((most - 30.0).max(0.0)), "{case}");
            }
        }
    }

    #[test]
    fn a_scroll_goes_by_up_and_down_only_with_nothing_sideways() {
        let mut row = Row::default();
        settle(&mut row, 20, 644.0, 0, true);
        row.scroll(point(px(0.0), px(-50.0)));
        assert_eq!(row.scrolled, px(50.0));
        row.scroll(point(px(-10.0), px(50.0)));
        assert_eq!(row.scrolled, px(60.0));
    }

    #[test]
    fn a_tab_that_becomes_current_is_brought_whole_into_view_by_the_shortest_way() {
        for is_over in [true, false] {
            let mut row = Row::default();
            let mut show = |place| settle(&mut row, 20, 644.0, place, is_over);
            assert_eq!(show(0), 0.0);
            assert_eq!(show(7), 0.0, "already whole");
            // Against the right edge, then no move, then against the left.
            assert_eq!(show(10), 11.0 * STEP - 2.0 - 644.0);
            assert_eq!(show(5), 11.0 * STEP - 2.0 - 644.0);
            assert_eq!(show(1), STEP);
        }
    }

    #[test]
    fn a_scroll_may_hide_the_current_tab_until_the_pointer_leaves_the_bar() {
        let mut row = Row::default();
        settle(&mut row, 20, 644.0, 2, true);
        row.scroll(sideways(-500.0));
        assert_eq!(settle(&mut row, 20, 644.0, 2, true), 500.0);
        // Two others close, and the row stays.
        assert_eq!(settle(&mut row, 19, 644.0, 2, true), 500.0);
        assert_eq!(settle(&mut row, 18, 644.0, 2, true), 500.0);
        // Until it is too short for its place.
        assert_eq!(
            settle(&mut row, 12, 644.0, 2, true),
            12.0 * STEP - 2.0 - 644.0
        );
        assert_eq!(settle(&mut row, 12, 644.0, 2, false), 2.0 * STEP);
        // Narrower, with the pointer elsewhere.
        assert_eq!(settle(&mut row, 12, 100.0, 2, false), 2.0 * STEP);
        assert_eq!(
            settle(&mut row, 12, 100.0, 5, false),
            6.0 * STEP - 2.0 - 100.0
        );
    }

    #[test]
    fn the_same_tab_is_brought_in_again_for_another_session_and_once_it_is_listed() {
        let mut row = Row::default();
        settle(&mut row, 20, 644.0, 0, true);
        row.scroll(sideways(-500.0));
        let shown = (SessionId::from_raw(2), TabId::from_raw(1));
        row.settle(20, px(EACH), px(644.0), shown, None, true);
        assert_eq!(row.scrolled, px(500.0));
        row.settle(20, px(EACH), px(644.0), shown, Some(0), true);
        assert_eq!(row.scrolled, px(0.0));
    }

    #[test]
    fn an_ended_commands_ring_is_whole_and_a_running_ones_progress_is_unknown() {
        assert_eq!(ring(Status::Running), status::Status::RunningUnknown);
        assert_eq!(ring(Status::Finished), status::Status::Done);
        let failed = ring(Status::Failed { exit_code: 1 });
        assert_eq!(failed, status::Status::Error { progress: 100.0 });
    }

    #[test]
    fn previous_and_next_go_round_and_a_place_past_the_last_is_no_tab() {
        let tabs: Vec<TabRecord> = (1..=3)
            .map(|id| TabRecord {
                id: TabId::from_raw(id),
                ..record(None)
            })
            .collect();
        let of = |shown, action| chosen(&tabs, TabId::from_raw(shown), action);
        for (shown, action, wanted) in [
            (1, TabAction::Previous, Some(3)),
            (2, TabAction::Previous, Some(1)),
            (3, TabAction::Next, Some(1)),
            (1, TabAction::Next, Some(2)),
            (2, TabAction::At(1), Some(2)),
            (1, TabAction::At(2), Some(3)),
            (1, TabAction::At(3), None),
        ] {
            assert_eq!(of(shown, action), wanted.map(TabId::from_raw), "{action:?}");
        }
        assert_eq!(chosen(&[], TabId::from_raw(1), TabAction::Previous), None);
    }

    #[test]
    fn a_tab_is_called_its_label_else_its_current_panes_title_else_its_program() {
        let untitled = pane_record(2, "shell");
        let titled = PaneRecord {
            title: Some("cargo test".to_owned()),
            ..untitled.clone()
        };
        assert_eq!(title(&record(Some("build")), Some(&titled)), "build");
        assert_eq!(title(&record(None), Some(&titled)), "cargo test");
        assert_eq!(title(&record(None), Some(&untitled)), "shell");
        assert_eq!(title(&record(None), None), "");
        assert_eq!(title(&record(Some("two\nlines")), None), "two lines");
    }
}
