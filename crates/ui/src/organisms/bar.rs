//! Bar (doc-17's own organism test: "arranges several independent units into a region of
//! the window, owns their layout and what happens between them") - along the top, or down the
//! side ([`side`]). Along the top it is the track of tabs
//! `project/Molecules.dc.html`'s own "Tab" story draws in its own "Try it" demo: "a rounded
//! container holding items of one height" (`foundations::TRACK_LAYOUT`'s own doc, citing
//! `Layout.dc.html`), each tab the same width, same gap.
//!
//! `a-window-to-work-in` task 12's own correction to the plan's own file list: `organisms/
//! pane_grid.rs`, the plan's own other placeholder name, does not exist in this crate at
//! all - doc-17's own test is applied below, not merely cited, and the finding is this
//! module's own doc, further down.
//!
//! This organism owns *arrangement* only, never construction: it takes however many
//! already-built tab elements the caller hands it (each one [`crate::molecules::tab::render`]'s
//! own result, or a stand-in in a test) and lays them out - it does not build a [`crate::
//! molecules::tab`] itself, which would need this organism to also know every tab's own
//! click handler, focus handle and status, duplicating that molecule's own prop surface for
//! no reason doc-17's own test asks for ("owns their layout", not their construction).
//!
//! # Why `organisms/pane_grid.rs` is not built here
//!
//! The plan's own step 10 names `pane_grid.rs` as a placeholder file, "for what it will
//! arrange" (the plan's own words) - but what a pane grid arranges is terminal views, and
//! doc-17's own scope note is explicit: "The terminal view's drawing of cells: doc-9 and the
//! app's own task... not a component of this package's four levels unless its plan finds it
//! should be." Nothing in `steg-ui` draws a terminal (R117/R118: this crate does no I/O and
//! knows nothing of a pane), so there is no independent unit *in this crate* for a pane grid
//! to arrange - it fails doc-17's own organism test on its very first clause before "owns
//! their layout" is even reached. No file is added for it. Recorded here, and on this task's
//! own pull request, as the correction the coordinator asked for, to carry into whichever
//! later task's own text still names it.

use gpui::{AnyElement, IntoElement, Pixels, SharedString, div, prelude::*, px};

use crate::atoms::outline::{self, Around};
use crate::foundations::{self, Theme};
use crate::molecules::name_field;

/// The space between the track and each session chip after it (`project/Organisms.dc.html`,
/// "Bar, on top").
pub const CHIP_GAP: Pixels = px(6.0);

/// The space between the bar's last button and the window's right edge
/// (`project/App.dc.html`, `aria-label="Sessions and tabs"`: `padding: 0 10px 0 0`).
pub const END_PADDING: Pixels = foundations::SPACE[4];

/// The space either side of the open session's name (the same card).
pub const NAME_PADDING: Pixels = px(12.0);

/// How far the name's field is in from each end of the name's place, which leaves the text where
/// it was (`project/States.dc.html`, card "Renaming a tab or a session": `margin-left: -6px`).
fn field_inset() -> Pixels {
    NAME_PADDING - name_field::PADDING
}

/// The width of the field that takes the place of a name `width` wide in [`open_name`].
pub fn name_field_width(width: Pixels) -> Pixels {
    width - field_inset() * 2.0
}

/// The open session's name, the first item of its track (the same card), `width` wide with
/// [`NAME_PADDING`] in it. A `field`, [`name_field_width`] wide, takes the place of the name while
/// the session is renamed.
pub fn open_name(
    name: impl Into<SharedString>,
    width: Pixels,
    theme: &Theme,
    field: Option<AnyElement>,
) -> gpui::Div {
    let place = div()
        .flex_none()
        .h(foundations::NAV_TOP.tab_height)
        .w(width)
        .flex()
        .items_center();
    if let Some(field) = field {
        return place.px(field_inset()).child(field);
    }
    let name: SharedString = name.into();
    place
        .px(NAME_PADDING)
        .text_color(theme.text())
        .font_weight(gpui::FontWeight(foundations::UI_BODY.weight_selected))
        .child(
            div()
                .flex_grow(1.0)
                .min_w(px(0.0))
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(name),
        )
}

/// A button at the top of the side bar (`project/Organisms.dc.html`, "Bar, on the side":
/// `width: 24px; height: 24px`).
pub const SIDE_BUTTON: Pixels = px(24.0);

/// The + that makes a session, in the side bar's header (`project/App.dc.html`, `nav`,
/// `aria-label="New session"`: `width: 22px; height: 22px`).
pub const SIDE_NEW_SESSION: Pixels = px(22.0);

/// How far down the side bar its rows start: the room for the lights (40px), the buttons with
/// the space below them (24px and 10px), and the header with its own (22px and 6px).
pub const SIDE_ABOVE_ROWS: Pixels = px(102.0);

/// [`SIDE_ABOVE_ROWS`] as it is `is_full_screen` or not ([`side_top`]).
pub fn side_above_rows(is_full_screen: bool) -> Pixels {
    SIDE_ABOVE_ROWS - foundations::NAV_TOP.height + side_top(is_full_screen)
}

/// How far down the side bar its buttons start: below the room for the traffic lights, as high as
/// the top bar (`project/App.dc.html`, `nav`: `height: 40px`). In full screen there are no lights,
/// and the buttons start as far in as the panes do (`put-the-bar-on-the-side` R16; the design
/// says nothing of full screen).
pub fn side_top(is_full_screen: bool) -> Pixels {
    if is_full_screen {
        foundations::PANE_GAP.resting
    } else {
        foundations::NAV_TOP.height
    }
}

/// The height that holds all of the side bar with the open session's row and one tab under it:
/// [`SIDE_ABOVE_ROWS`], two rows of 30px with 2px between them, and [`SIDE_BELOW_ROWS`]
/// (`put-the-bar-on-the-side` R17).
pub const SIDE_SMALLEST_HEIGHT: Pixels = px(174.0);

/// The side bar's padding below its rows (`project/App.dc.html`, `nav`:
/// `padding: 0 10px 10px 10px`).
pub const SIDE_BELOW_ROWS: Pixels = foundations::SPACE[4];

/// The side bar's rows, each a session row or a side tab, 2px apart (the same passage:
/// `gap: 2px`).
pub fn side_rows(rows: Vec<AnyElement>) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(foundations::SPACE[0])
        .children(rows)
}

/// Lays out the bar down the side (`project/App.dc.html`, `nav`, "Sessions and tabs", and the
/// buttons as `project/Organisms.dc.html`, "Bar, on the side", draws them), from the top: the
/// room for the traffic lights, unless `is_full_screen` ([`side_top`]); `buttons` at the right; the word "Sessions" with `new_session`;
/// and `list`, the rows, which has what height is left. It is `nav.side` wide, as high as it is
/// given, and has no fill of its own.
pub fn side(
    buttons: Vec<AnyElement>,
    new_session: AnyElement,
    list: impl IntoElement,
    is_full_screen: bool,
    theme: &Theme,
) -> impl IntoElement {
    let label = foundations::UI_LABEL;
    div()
        .flex_none()
        .w(foundations::NAV_SIDE.width)
        .h_full()
        .flex()
        .flex_col()
        // `padding: 0 10px 10px 10px`.
        .px(foundations::SPACE[4])
        .pb(foundations::SPACE[4])
        .child(div().flex_none().h(side_top(is_full_screen)))
        .child(
            // The card: `justify-content: flex-end; gap: 4px; padding: 0 0 10px 8px`.
            div()
                .flex_none()
                .flex()
                .justify_end()
                .gap(foundations::SPACE[1])
                .pl(foundations::SPACE[3])
                .pb(foundations::SPACE[4])
                .children(buttons),
        )
        .child(
            // `padding: 0 4px 6px 8px; min-height: 22px`.
            div()
                .flex_none()
                .flex()
                .items_center()
                .pl(foundations::SPACE[3])
                .pr(foundations::SPACE[1])
                .pb(foundations::SPACE[2])
                .child(
                    div()
                        .flex_grow(1.0)
                        .text_size(label.size)
                        .font_weight(gpui::FontWeight(label.weight))
                        .text_color(theme.text_muted())
                        .child("Sessions".to_uppercase()),
                )
                .child(new_session),
        )
        .child(
            div()
                .flex_grow(1.0)
                // No higher than what is left, however many rows there are.
                .min_h(px(0.0))
                .flex()
                .flex_col()
                .child(list),
        )
}

/// Lays out `items` in the artifact's own rounded track, `gap` apart: the tabs, and the new
/// tab button "at the end of its track" (`project/Tokens.dc.html`). Each item's own width is
/// its own business, not this organism's: a caller hands this function items already the
/// width they should be.
pub fn render(items: Vec<AnyElement>, theme: &Theme) -> impl IntoElement {
    let track = foundations::TRACK_LAYOUT;
    div()
        .flex()
        .gap(track.gap)
        .p(track.inset)
        .rounded(track.radius_outer)
        .bg(theme.tint().0.opacity(theme.tint().1))
        .children(items)
        .children(outline::render(Around::Surface, track.radius_outer, theme))
}
