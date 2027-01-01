//! What the window shows when the session it had open has ended, in place of the panes: what
//! happened, and the one thing to do next.
//!
//! The design: `States.dc.html` ("Empty window") has the words and `App.dc.html` (`{{empty.on}}`)
//! the sizes.

use gpui::{
    App, ClickEvent, ElementInputHandler, Entity, FocusHandle, FontWeight, IntoElement, Window,
    canvas, div, prelude::*, px,
};
use steg_ui::atoms::icon::IconKind;
use steg_ui::atoms::{button, icon_button};
use steg_ui::foundations::{self, Theme};

use crate::bar_setting::BarPosition;
use crate::palette;
use crate::pointer::{PointerChange, watched};
use crate::window::AppWindow;

/// The title and the text under it, for the session called `ended`.
fn words(ended: &str, others_remain: bool) -> (String, &'static str) {
    if others_remain {
        (
            format!("{ended} has ended"),
            "Its last tab was closed. Nothing else is open in this window.",
        )
    } else {
        (
            "No sessions yet".to_owned(),
            "A session is a group of tabs that keeps running when you close this window.",
        )
    }
}

/// Draws it over the window below the top bar, or beside the side one. `state` is the button's.
#[expect(
    clippy::too_many_arguments,
    reason = "what it says, where typing goes, and the two things it reports"
)]
pub(crate) fn render(
    ended: &str,
    others_remain: bool,
    bar: BarPosition,
    state: icon_button::State,
    focus_handle: &FocusHandle,
    window: Entity<AppWindow>,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_pointer: impl Fn(&PointerChange, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let (title, text) = words(ended, others_remain);
    let focus_handle = focus_handle.clone();
    // As a pane does, so that an input method can write to a session on its way.
    let typing = canvas(
        |_, _, _| (),
        move |bounds, (), gpui_window, cx| {
            let handler = ElementInputHandler::new(bounds, window);
            gpui_window.handle_input(&focus_handle, handler, cx);
        },
    );
    div()
        .absolute()
        .map(|empty| match bar {
            BarPosition::Top => empty.top(foundations::NAV_TOP.height).left_0(),
            BarPosition::Side => empty.top_0().left(foundations::NAV_SIDE.width),
        })
        .bottom_0()
        .right_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.0))
        .text_center()
        .text_size(foundations::UI_BODY.size)
        .line_height(px(20.0))
        .text_color(theme.text())
        .child(typing.absolute().size_full())
        .child(
            div()
                .max_w_full()
                .text_size(foundations::EMPTY_TITLE.size)
                .font_weight(FontWeight(foundations::EMPTY_TITLE.weight))
                .child(title),
        )
        .child(
            div()
                .max_w(px(320.0))
                .text_color(theme.text_secondary())
                .child(text),
        )
        .child(div().mt(px(6.0)).child(watched(
            "empty-new-session-pointer",
            on_pointer,
            button::render(
                "empty-new-session",
                IconKind::Plus,
                "New session",
                Some("\u{2318}N".into()),
                state,
                theme,
                on_click,
            ),
        )))
        .child(
            div()
                .text_size(foundations::UI_SMALL)
                .text_color(theme.text_muted())
                .child(format!("{} to go to anything", palette::KEYS)),
        )
}

#[cfg(test)]
mod tests {
    use super::words;

    #[test]
    fn it_names_the_session_that_ended_only_while_others_remain() {
        assert_eq!(words("steg", true).0, "steg has ended");
        assert_eq!(words("steg", false).0, "No sessions yet");
    }
}
