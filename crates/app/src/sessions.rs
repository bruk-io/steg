//! The server's sessions, and what is decided about them without a window: what each is called
//! and coloured, which one a key goes to, and which chips the bar has room for.
//!
//! The design: `Tokens.dc.html` ("Rules: sessions and tabs") puts the open session's name in its
//! track and makes every other session a chip beside it; `Molecules.dc.html` ("Session chip")
//! shortens every chip at once to two letters before any tab goes below 120px. It is silent on
//! three things, decided here: a session with no label is called by its position, no name is
//! wider than `tab.width`'s 240px, and when even the short chips do not fit, the ones next to
//! the open session in the server's order are drawn.

use std::ops::Range;

use gpui::{FontWeight, Hsla, Pixels, SharedString, TextRun, Window, px};
use steg_sdk::{Colour, SessionId, SessionRecord};
use steg_ui::foundations::{self, Appearance, Theme};
use steg_ui::molecules::session_chip;
use steg_ui::organisms::bar;

use crate::actions::SessionAction;

/// What a session is called: its label, else its position, which `steg session show` takes. A
/// label is never only digits, so the two cannot be confused.
pub(crate) fn name(session: &SessionRecord) -> String {
    session
        .label
        .clone()
        .unwrap_or_else(|| session.position.to_string())
}

/// The first two letters of a name, for a chip short of room.
fn short(name: &str) -> String {
    name.chars().take(2).collect()
}

/// The session `action` asks for from `from`, if there is one. From one that is not listed, as when
/// it has ended, next is the first and previous the last.
pub(crate) fn chosen(
    sessions: &[SessionRecord],
    from: SessionId,
    action: SessionAction,
) -> Option<SessionId> {
    let count = sessions.len();
    let from = sessions.iter().position(|session| session.id == from);
    let place = match (action, from) {
        (SessionAction::Previous, None | Some(0)) => count.checked_sub(1)?,
        (SessionAction::Previous, Some(from)) => from - 1,
        (SessionAction::Next, None) => 0,
        (SessionAction::Next, Some(from)) => (from + 1) % count,
    };
    sessions.get(place).map(|session| session.id)
}

/// What a session made from the window is called: `scratch-1`, or the first number no session has.
/// `App.dc.html`'s own mock (`newSession`) names them so.
pub(crate) fn new_label(sessions: &[SessionRecord]) -> String {
    let is_free = |label: &String| {
        sessions
            .iter()
            .all(|session| session.label.as_ref() != Some(label))
    };
    (1..)
        .map(|number: usize| format!("scratch-{number}"))
        .find(is_free)
        .expect("fewer sessions than numbers")
}

/// The theme a session of this colour is drawn in: the default until its colour is known.
pub(crate) fn theme(appearance: Appearance, colour: Option<Colour>) -> Theme {
    let form = |colour, appearance| fill(colour, &Theme::with_default_session(appearance));
    match colour {
        None => Theme::with_default_session(appearance),
        Some(colour) => Theme::new(
            appearance,
            form(colour, appearance),
            form(colour, Appearance::Dark),
        ),
    }
}

/// `colour` as it is drawn in this theme's appearance, whichever session the theme is of.
pub(crate) fn fill(colour: Colour, theme: &Theme) -> Hsla {
    match colour {
        Colour::Violet => theme.ramp_1_violet(),
        Colour::Pink => theme.ramp_2_pink(),
        Colour::Orange => theme.ramp_4_orange(),
        Colour::Blue => theme.session_blue(),
        Colour::Green => theme.ramp_6_green(),
    }
}

/// A session that is not open, with the widths of its chip.
pub(crate) struct Chip {
    pub(crate) id: SessionId,
    whole: (String, Pixels),
    short: (String, Pixels),
}

impl Chip {
    /// What the chip says, and its width.
    pub(crate) fn at(&self, is_short: bool) -> (&str, Pixels) {
        let (name, width) = if is_short { &self.short } else { &self.whole };
        (name, *width)
    }
}

/// The sessions as the bar draws them, with the width of each name.
pub(crate) struct Measured {
    pub(crate) open: SessionId,
    /// Empty until the sessions have been read.
    pub(crate) open_name: String,
    pub(crate) open_width: Pixels,
    pub(crate) chips: Vec<Chip>,
    /// How many of the chips come before the open session in the server's order.
    before_open: usize,
}

/// Which chips are drawn, and what they leave.
#[derive(Debug, PartialEq)]
pub(crate) struct Arrangement {
    pub(crate) drawn: Range<usize>,
    pub(crate) is_short: bool,
    pub(crate) left_for_tabs: Pixels,
}

impl Measured {
    pub(crate) fn of(sessions: &[SessionRecord], open: SessionId, window: &Window) -> Self {
        let body = foundations::UI_BODY;
        Self::with(sessions, open, |name, is_open| {
            let (weight, padding) = if is_open {
                (body.weight_selected, bar::NAME_PADDING)
            } else {
                (body.weight, session_chip::PADDING)
            };
            text_width(name, FontWeight(weight), window) + padding * 2.0
        })
    }

    /// `width` is that of an item holding this name, the open session's or a chip's.
    fn with(
        sessions: &[SessionRecord],
        open: SessionId,
        width: impl Fn(&str, bool) -> Pixels,
    ) -> Self {
        let width =
            |name: &str, is_open| width(name, is_open).ceil().min(foundations::TAB_WIDTH.max);
        let place = sessions.iter().position(|session| session.id == open);
        let open_name = place.map_or_else(String::new, |place| name(&sessions[place]));
        let chip = |session: &SessionRecord| {
            let whole = name(session);
            let short = short(&whole);
            Chip {
                id: session.id,
                whole: (whole.clone(), width(&whole, false)),
                short: (short.clone(), width(&short, false)),
            }
        };
        Self {
            open,
            open_width: width(&open_name, true),
            open_name,
            chips: sessions
                .iter()
                .filter(|session| session.id != open)
                .map(chip)
                .collect(),
            before_open: place.unwrap_or(0),
        }
    }

    /// Shares `room` with the tabs, which would take `usual` and can do with `least`. The chips
    /// may have half: a session with many tabs does not hide the others. But one tab at its least,
    /// `one`, always fits beside them.
    pub(crate) fn arrange(
        &self,
        room: Pixels,
        usual: Pixels,
        least: Pixels,
        one: Pixels,
    ) -> Arrangement {
        let taken = |drawn: Range<usize>, is_short| {
            self.chips[drawn]
                .iter()
                .map(|chip| chip.at(is_short).1 + bar::CHIP_GAP)
                .fold(px(0.0), |sum, width| sum + width)
        };
        let all = 0..self.chips.len();
        let whole = taken(all.clone(), false);
        if whole + usual <= room {
            return Arrangement {
                drawn: all,
                is_short: false,
                left_for_tabs: room - whole,
            };
        }
        let allowed = (room - least).max((room / 2.0).min(room - one));
        // Outwards from the open session, one on each side in turn.
        let mut drawn = self.before_open..self.before_open;
        loop {
            let before = drawn.clone();
            if drawn.end < all.end && taken(drawn.start..drawn.end + 1, true) <= allowed {
                drawn.end += 1;
            }
            if drawn.start > 0 && taken(drawn.start - 1..drawn.end, true) <= allowed {
                drawn.start -= 1;
            }
            if drawn == before {
                break;
            }
        }
        Arrangement {
            left_for_tabs: room - taken(drawn.clone(), true),
            drawn,
            is_short: true,
        }
    }
}

/// The width of `text` in the bar in the weight of what is shown.
pub(crate) fn shown_width(text: &str, window: &Window) -> Pixels {
    let weight = FontWeight(foundations::UI_BODY.weight_selected);
    text_width(text, weight, window)
}

/// The width of `text` in the bar.
fn text_width(text: &str, weight: FontWeight, window: &Window) -> Pixels {
    // A line is all that can be shaped, and all the bar draws.
    let text: SharedString = text.replace('\n', " ").into();
    let mut font = window.text_style().font();
    font.weight = weight;
    let run = TextRun {
        len: text.len(),
        font,
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let size = foundations::UI_BODY.size;
    let shaped = window.text_system().shape_line(text, size, &[run], None);
    shaped.width
}

#[cfg(test)]
pub(crate) mod tests {
    use gpui::{Hsla, px, rgb};
    use steg_sdk::{Colour, SessionId, SessionRecord, TabId};
    use steg_ui::foundations::Appearance;

    use super::{Arrangement, Measured, chosen, new_label, theme};
    use crate::actions::SessionAction;

    pub(crate) fn session(id: u64, label: Option<&str>) -> SessionRecord {
        SessionRecord {
            id: SessionId::from_raw(id),
            label: label.map(str::to_owned),
            position: usize::try_from(id).expect("a small id"),
            colour: Colour::Violet,
            current_tab: TabId::from_raw(id),
            key: None,
        }
    }

    /// Ten pixels a letter, and 24 round it.
    pub(crate) fn measured(sessions: &[SessionRecord], open: u64) -> Measured {
        Measured::with(sessions, SessionId::from_raw(open), |name, _| {
            let letters = u16::try_from(name.chars().count()).expect("a short name");
            px(f32::from(letters) * 10.0 + 24.0)
        })
    }

    fn names(measured: &Measured, is_short: bool) -> Vec<&str> {
        let chips = measured.chips.iter();
        chips.map(|chip| chip.at(is_short).0).collect()
    }

    #[test]
    fn the_open_session_is_named_apart_and_the_others_keep_the_servers_order() {
        let sessions = [
            session(1, Some("asdlc")),
            session(2, Some("steg")),
            session(3, None),
            session(4, Some("homelab")),
        ];
        let bar = measured(&sessions, 2);
        assert_eq!((bar.open_name.as_str(), bar.open_width), ("steg", px(64.0)));
        assert_eq!(names(&bar, false), ["asdlc", "3", "homelab"]);
        assert_eq!(names(&bar, true), ["as", "3", "ho"]);
        assert_eq!(bar.chips[2].at(false).1, px(94.0));
        assert_eq!(bar.chips[2].at(true).1, px(44.0));
    }

    #[test]
    fn no_name_is_wider_than_the_widest_tab() {
        let long = "l".repeat(100);
        let bar = measured(&[session(1, Some(&long)), session(2, Some(&long))], 1);
        assert_eq!(bar.open_width, px(240.0));
        assert_eq!(bar.chips[0].at(false), (long.as_str(), px(240.0)));
    }

    #[test]
    fn previous_and_next_go_round_in_the_servers_order() {
        let sessions = [3, 1, 2].map(|id| session(id, None));
        let from = |id, action| {
            chosen(&sessions, SessionId::from_raw(id), action).map(SessionId::into_raw)
        };
        assert_eq!(from(3, SessionAction::Next), Some(1));
        assert_eq!(from(2, SessionAction::Next), Some(3));
        assert_eq!(from(3, SessionAction::Previous), Some(2));
        assert_eq!(from(9, SessionAction::Next), Some(3));
        assert_eq!(from(9, SessionAction::Previous), Some(2));
        let none_left = |action| chosen(&[], SessionId::from_raw(9), action);
        assert_eq!(none_left(SessionAction::Next), None);
        assert_eq!(none_left(SessionAction::Previous), None);
        let one = SessionId::from_raw(1);
        assert_eq!(
            chosen(&[session(1, None)], one, SessionAction::Next),
            Some(one)
        );
    }

    #[test]
    fn a_new_session_takes_the_first_number_no_session_has() {
        let label = |labels: &[Option<&str>]| {
            let sessions: Vec<_> = labels.iter().map(|label| session(1, *label)).collect();
            new_label(&sessions)
        };
        assert_eq!(label(&[]), "scratch-1");
        assert_eq!(label(&[None, Some("steg"), Some("scratch")]), "scratch-1");
        assert_eq!(label(&[Some("scratch-2"), Some("scratch-1")]), "scratch-3");
        assert_eq!(label(&[Some("scratch-1"), Some("scratch-3")]), "scratch-2");
    }

    /// Five chips of 70px whole and 50 short, their gaps with them.
    fn five() -> Vec<SessionRecord> {
        (1..=6).map(|id| session(id, Some("abcd"))).collect()
    }

    #[test]
    fn every_chip_shortens_at_once_when_the_tabs_would_go_below_their_usual_width() {
        let bar = measured(&five(), 1);
        let fits = bar.arrange(px(550.0), px(200.0), px(100.0), px(72.0));
        assert_eq!(
            fits,
            Arrangement {
                drawn: 0..5,
                is_short: false,
                left_for_tabs: px(200.0),
            }
        );
        let short = bar.arrange(px(549.0), px(200.0), px(100.0), px(72.0));
        assert_eq!(
            short,
            Arrangement {
                drawn: 0..5,
                is_short: true,
                left_for_tabs: px(299.0),
            }
        );
    }

    #[test]
    fn chips_that_do_not_fit_even_short_leave_out_those_furthest_from_the_open_session() {
        // Room for two beside tabs at their least.
        let drawn = |open| {
            let left = measured(&five(), open).arrange(px(200.0), px(400.0), px(100.0), px(72.0));
            assert_eq!(left.left_for_tabs, px(100.0));
            left.drawn
        };
        assert_eq!(drawn(1), 0..2);
        assert_eq!(drawn(3), 1..3);
        assert_eq!(drawn(6), 3..5);
        // Many tabs do not take the chips' half.
        let crowded = measured(&five(), 1).arrange(px(200.0), px(4000.0), px(2000.0), px(72.0));
        assert_eq!(crowded.drawn, 0..2);
        let none = measured(&five(), 1).arrange(px(20.0), px(400.0), px(100.0), px(72.0));
        assert_eq!(none.drawn, 0..0);
    }

    /// `crates/ui/design/foundations.json`: `ramp.1`, `ramp.2`, `ramp.4`, `session.blue` and
    /// `ramp.6`.
    #[test]
    fn a_session_is_drawn_in_its_own_colour_in_light_and_in_dark() {
        let colours = [
            (Colour::Violet, 0x7b5cf0, 0xa98cff),
            (Colour::Pink, 0xd6408c, 0xf277b5),
            (Colour::Orange, 0xe0701a, 0xff9950),
            (Colour::Blue, 0x2463c9, 0x6fb1ff),
            (Colour::Green, 0x14734a, 0x6fd3a0),
        ];
        for (colour, light, dark) in colours {
            for (appearance, hex) in [(Appearance::Light, light), (Appearance::Dark, dark)] {
                let wanted: Hsla = rgb(hex).into();
                assert_eq!(
                    theme(appearance, Some(colour)).session(),
                    wanted,
                    "{colour:?}"
                );
                // The ground is washed with the dark form in both.
                let washed = super::Theme::new(appearance, wanted, rgb(dark).into());
                assert_eq!(
                    theme(appearance, Some(colour)).ground_corner(),
                    washed.ground_corner(),
                    "{colour:?}"
                );
            }
        }
        let unread = theme(Appearance::Dark, None).session();
        assert_eq!(
            unread,
            theme(Appearance::Dark, Some(Colour::Violet)).session()
        );
    }
}
