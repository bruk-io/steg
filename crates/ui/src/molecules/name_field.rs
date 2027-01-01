//! Name field: a name edited where it is (`project/States.dc.html`, card "Renaming a tab or a
//! session", "Stories"). It draws what it is given and takes no typed input: the caller has the
//! keyboard. It tells the caller where in the text it was pressed.
//!
//! The card draws the field with the whole name selected, so it shows no caret and no composed
//! text. The caret takes the session's colour (`project/App.dc.html`, the inputs labelled "Tab
//! name": `caret-color: {{accent}}`), and composed text is underlined, as in GPUI's
//! `examples/input.rs` (decision-11).

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    App, Bounds, ContentMask, CursorStyle, DispatchPhase, Element, ElementId, GlobalElementId,
    Hitbox, HitboxBehavior, Hsla, InspectorElementId, LayoutId, MouseButton, MouseDownEvent,
    Pixels, ShapedLine, SharedString, Style, TextAlign, TextRun, UnderlineStyle, Window, div, fill,
    point, prelude::*, px, size,
};

use super::palette_input;
use crate::foundations::{self, Theme};

/// The field's height (the card: `height: 22px`).
pub const HEIGHT: Pixels = px(22.0);

/// At each side of the text (the card: `padding: 0 6px`). The card's `margin-left: -6px` keeps
/// the text where the name was, so a caller puts the field this far before the name.
pub const PADDING: Pixels = foundations::SPACE[2];

/// The field's corners (the card: `border-radius: 6px`).
pub const RADIUS: Pixels = px(6.0);

/// The corners of the selection's tint (the card: `border-radius: 3px`).
const SELECTION_RADIUS: Pixels = px(3.0);

/// The design gives the caret no width; it is the palette's.
const CARET_WIDTH: Pixels = palette_input::CARET.0;

/// The underline of what is being composed (GPUI's `examples/input.rs`).
const UNDERLINE: Pixels = px(1.0);

/// What is told where the field was pressed, as a byte offset in its text.
type OnPress = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Draws a field `width` wide holding `text`. `caret`, `selection` and `marked`, which is what an
/// input method is composing, are byte offsets in it. The caret is drawn when nothing is selected,
/// and a name too long for the field is scrolled to keep it in view.
#[expect(
    clippy::too_many_arguments,
    reason = "each is one of the field's own properties, as the tab's are"
)]
pub fn render(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    caret: usize,
    selection: Range<usize>,
    marked: Option<Range<usize>>,
    width: Pixels,
    theme: &Theme,
    on_press: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    let (tint, opacity) = theme.tint();
    let line = Line {
        id: id.into(),
        text: text.into(),
        caret,
        selection,
        marked,
        width,
        ground: theme.surface_ground(),
        tint: tint.opacity(opacity),
        caret_colour: theme.session(),
        on_press: Rc::new(on_press),
    };
    div()
        .flex_none()
        .text_size(foundations::UI_BODY.size)
        .text_color(theme.text())
        .font_weight(gpui::FontWeight(foundations::UI_BODY.weight_selected))
        .child(line)
}

/// How far the text is moved left, from how far it was: as little as keeps the caret in view and
/// leaves no room unused after the text.
fn scrolled(was: Pixels, caret_at: Pixels, line_width: Pixels, visible: Pixels) -> Pixels {
    let most = (line_width + CARET_WIDTH - visible).max(px(0.0));
    let was = was.min(most);
    let least = (caret_at + CARET_WIDTH - visible).max(px(0.0));
    was.max(least).min(caret_at)
}

/// The runs of a name `len` bytes long: `run` over all of it, with what is being composed
/// underlined. An empty name keeps one run of no length, because GPUI takes a line's height
/// from the fonts of its runs, and the caret is as high as the line.
fn runs(len: usize, marked: Option<Range<usize>>, run: TextRun) -> Vec<TextRun> {
    let run = TextRun { len, ..run };
    let Some(marked) = marked.filter(|marked| !marked.is_empty()) else {
        return vec![run];
    };
    let underlined = UnderlineStyle {
        color: Some(run.color),
        thickness: UNDERLINE,
        wavy: false,
    };
    [
        TextRun {
            len: marked.start,
            ..run.clone()
        },
        TextRun {
            len: marked.len(),
            underline: Some(underlined),
            ..run.clone()
        },
        TextRun {
            len: len - marked.end,
            ..run
        },
    ]
    .into_iter()
    .filter(|run| run.len > 0)
    .collect()
}

/// The room for the text and the caret in a field `width` wide. The caret after the last
/// character is in the padding, so a name as wide as what is between the paddings is not moved.
fn room(width: Pixels) -> Pixels {
    width - PADDING * 2.0 + CARET_WIDTH
}

/// The field itself, which is shaped and painted by hand: GPUI has no element for edited text.
struct Line {
    id: ElementId,
    text: SharedString,
    caret: usize,
    selection: Range<usize>,
    marked: Option<Range<usize>>,
    width: Pixels,
    ground: Hsla,
    tint: Hsla,
    caret_colour: Hsla,
    on_press: OnPress,
}

struct Shaped {
    line: Rc<ShapedLine>,
    scroll: Pixels,
    hitbox: Hitbox,
}

impl Element for Line {
    type RequestLayoutState = ();
    type PrepaintState = Shaped;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = self.width.into();
        style.size.height = HEIGHT.into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
        let style = window.text_style();
        let run = TextRun {
            len: self.text.len(),
            font: style.font(),
            color: style.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = runs(self.text.len(), self.marked.clone(), run);
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(self.text.clone(), font_size, &runs, None);

        let caret_at = line.x_for_index(self.caret);
        let visible = room(bounds.size.width);
        let scroll = match id {
            Some(id) => window.with_element_state(id, |was: Option<Pixels>, _| {
                let was = was.unwrap_or_default();
                let now = scrolled(was, caret_at, line.width, visible);
                (now, now)
            }),
            None => scrolled(px(0.0), caret_at, line.width, visible),
        };
        Shaped {
            line: Rc::new(line),
            scroll,
            hitbox: window.insert_hitbox(bounds, HitboxBehavior::Normal),
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        shaped: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.paint_quad(fill(bounds, self.ground).corner_radii(RADIUS));

        let line = shaped.line.clone();
        let height = line.ascent + line.descent;
        let start = point(
            bounds.left() + PADDING - shaped.scroll,
            bounds.top() + (bounds.size.height - height) / 2.0,
        );
        let inside = Bounds::new(
            point(bounds.left() + PADDING, bounds.top()),
            size(room(bounds.size.width), bounds.size.height),
        );
        let x = |index| start.x + line.x_for_index(index);
        window.with_content_mask(Some(ContentMask { bounds: inside }), |window| {
            if !self.selection.is_empty() {
                let selected = Bounds::from_corners(
                    point(x(self.selection.start), start.y),
                    point(x(self.selection.end), start.y + height),
                );
                window.paint_quad(fill(selected, self.tint).corner_radii(SELECTION_RADIUS));
            }
            if let Err(error) = line.paint(start, height, TextAlign::Left, None, window, cx) {
                eprintln!("name field: the name could not be drawn: {error}");
            }
            if self.selection.is_empty() {
                let caret = Bounds::new(point(x(self.caret), start.y), size(CARET_WIDTH, height));
                window.paint_quad(fill(caret, self.caret_colour));
            }
        });

        window.set_cursor_style(CursorStyle::IBeam, &shaped.hitbox);
        let hitbox = shaped.hitbox.clone();
        let on_press = self.on_press.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && hitbox.is_hovered(window)
            {
                on_press(
                    line.closest_index_for_x(event.position.x - start.x),
                    window,
                    cx,
                );
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VISIBLE: Pixels = px(100.0);

    /// A session's field is as wide as its name and the paddings, with the text where it was.
    #[test]
    fn a_name_as_wide_as_the_field_has_between_its_paddings_is_not_moved() {
        let line = px(60.0);
        let visible = room(line + PADDING * 2.0);
        assert_eq!(scrolled(px(0.0), line, line, visible), px(0.0));
    }

    #[test]
    fn a_name_that_fits_is_not_moved() {
        assert_eq!(scrolled(px(0.0), px(60.0), px(60.0), VISIBLE), px(0.0));
    }

    #[test]
    fn the_caret_at_the_end_of_a_long_name_is_in_view() {
        let moved = scrolled(px(0.0), px(300.0), px(300.0), VISIBLE);
        assert_eq!(moved, px(200.0) + CARET_WIDTH);
    }

    #[test]
    fn a_caret_already_in_view_leaves_the_name_where_it_is() {
        assert_eq!(
            scrolled(px(150.0), px(200.0), px(300.0), VISIBLE),
            px(150.0)
        );
    }

    #[test]
    fn a_caret_before_what_is_in_view_brings_the_name_back_to_it() {
        assert_eq!(scrolled(px(150.0), px(40.0), px(300.0), VISIBLE), px(40.0));
    }

    #[test]
    fn a_name_that_got_shorter_leaves_no_room_unused_after_it() {
        assert_eq!(scrolled(px(150.0), px(50.0), px(50.0), VISIBLE), px(0.0));
    }

    fn lengths(len: usize, marked: Option<Range<usize>>) -> Vec<(usize, bool)> {
        let run = TextRun {
            len: 0,
            font: gpui::font("Helvetica"),
            color: Hsla::default(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        runs(len, marked, run)
            .iter()
            .map(|run| (run.len, run.underline.is_some()))
            .collect()
    }

    #[test]
    fn an_empty_name_keeps_a_run_for_the_caret_to_take_its_height_from() {
        assert_eq!(lengths(0, None), [(0, false)]);
        assert_eq!(lengths(0, Some(0..0)), [(0, false)]);
    }

    #[test]
    fn only_what_is_being_composed_is_underlined() {
        assert_eq!(lengths(11, Some(6..11)), [(6, false), (5, true)]);
        assert_eq!(lengths(5, Some(0..5)), [(5, true)]);
    }
}
