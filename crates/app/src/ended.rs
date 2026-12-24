//! A pane whose program has ended: what its second line says, and whether a Return runs the
//! program again (`a-window-to-work-in` spec, R49 to R51). Running something unasked is the worst
//! this can do, so it is decided here alone, with no window, and whatever is in doubt runs nothing.

use std::cell::Cell;
use std::collections::HashSet;
use std::time::{Duration, Instant};

use gpui::{Keystroke, Modifiers};
use steg_sdk::{ErrorCode, PaneId};

/// How long the offer has to have been on screen, with no key pressed, before a Return takes it.
const UNREAD: Duration = Duration::from_millis(500);

/// What can be done with a pane whose program has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Offer {
    RunAgain,
    /// The last attempt was refused.
    TryAgain,
    /// The server does not know how.
    TooOld,
}

impl Offer {
    /// The words of the second line. The first of them are the design's (`project/States.dc.html`,
    /// card 02); it draws none for the others, which are the spec's (R50).
    pub(crate) fn words(self) -> &'static str {
        match self {
            Self::RunAgain => "\u{21b5} run it again   \u{2318}W close",
            Self::TryAgain => "could not run it   \u{21b5} try again   \u{2318}W close",
            Self::TooOld => "needs a newer server   \u{2318}W close",
        }
    }
}

/// What the server made of being asked to run a program again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answer {
    /// It runs, or has run since: the pane is no longer the one drawn.
    HasRun,
    Refused(Offer),
    /// The pane has gone, which the window hears of by itself.
    Gone,
}

pub(crate) fn read_answer(refusal: Option<ErrorCode>) -> Answer {
    match refusal {
        None | Some(ErrorCode::ProgramRunning) => Answer::HasRun,
        Some(ErrorCode::NoSuchTarget) => Answer::Gone,
        // What a server says of a method it does not know.
        Some(ErrorCode::BadRequest) => Answer::Refused(Offer::TooOld),
        Some(_) => Answer::Refused(Offer::TryAgain),
    }
}

/// Since when the offer has been on screen with no key pressed.
#[derive(Debug, Default)]
pub(crate) struct Seen(Cell<Option<Instant>>);

impl Seen {
    /// It is being drawn, at `now`.
    pub(crate) fn is_drawn(&self, now: Instant) {
        if self.0.get().is_none() {
            self.0.set(Some(now));
        }
    }

    /// A key was pressed, or it is not drawn. True if it was being counted.
    pub(crate) fn start_over(&self) -> bool {
        self.0.take().is_some()
    }

    pub(crate) fn is_long_enough(&self, now: Instant) -> bool {
        self.0
            .get()
            .is_some_and(|since| now.saturating_duration_since(since) >= UNREAD)
    }
}

/// What a key does to a line being typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Typed {
    Text,
    Return,
    /// Ctrl-C, Ctrl-D or Ctrl-U: nothing is left of the line.
    GivenUp,
    Neither,
}

impl Typed {
    pub(crate) fn of(keystroke: &Keystroke) -> Self {
        let modifiers = keystroke.modifiers;
        if modifiers.platform {
            return Self::Neither;
        }
        if is_return(keystroke) {
            return Self::Return;
        }
        if modifiers.control {
            return match keystroke.key.as_str() {
                "c" | "d" | "u" => Self::GivenUp,
                _ => Self::Neither,
            };
        }
        match &keystroke.key_char {
            Some(text) if text.chars().any(|c| !c.is_control()) => Self::Text,
            Some(_) | None => Self::Neither,
        }
    }
}

pub(crate) fn is_return(keystroke: &Keystroke) -> bool {
    keystroke.key == "enter"
}

/// The panes with typed text that no Return has ended. Kept for the window and not with what is
/// drawn of a pane, which is made anew each time its tab is shown.
#[derive(Debug, Default)]
pub(crate) struct OpenLines(HashSet<PaneId>);

impl OpenLines {
    /// `is_line` is false for what is typed to a full-screen program, whose keys are no line.
    pub(crate) fn typed(&mut self, pane: PaneId, typed: Typed, is_line: bool) {
        match typed {
            Typed::Text if is_line => {
                self.0.insert(pane);
            }
            Typed::Return | Typed::GivenUp => {
                self.0.remove(&pane);
            }
            Typed::Text | Typed::Neither => {}
        }
    }

    pub(crate) fn is_open(&self, pane: PaneId) -> bool {
        self.0.contains(&pane)
    }

    pub(crate) fn forget(&mut self, pane: PaneId) {
        self.0.remove(&pane);
    }
}

/// A Return pressed in a pane whose program has ended.
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is its own fact about the key press, and any one of them alone decides it"
)]
pub(crate) struct ReturnPress {
    pub(crate) modifiers: Modifiers,
    pub(crate) is_held: bool,
    pub(crate) is_composing: bool,
    pub(crate) is_scrolled: bool,
    /// Whether it ends a line of typed text.
    pub(crate) ends_line: bool,
    /// [`Seen::is_long_enough`], as it was before this key.
    pub(crate) was_seen: bool,
}

/// What a [`ReturnPress`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Does {
    Nothing,
    EndLine,
    /// Brings the offer back into view, and ends the line if there is one.
    ScrollBack,
    Run,
}

impl ReturnPress {
    pub(crate) fn does(self) -> Does {
        if self.is_held || self.is_composing {
            Does::Nothing
        } else if self.is_scrolled {
            Does::ScrollBack
        } else if self.ends_line {
            Does::EndLine
        } else if self.was_seen && !self.modifiers.modified() {
            Does::Run
        } else {
            Does::Nothing
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: ReturnPress = ReturnPress {
        modifiers: Modifiers {
            control: false,
            alt: false,
            shift: false,
            platform: false,
            function: false,
        },
        is_held: false,
        is_composing: false,
        is_scrolled: false,
        ends_line: false,
        was_seen: true,
    };

    #[test]
    fn only_a_plain_return_after_the_wait_runs_anything() {
        assert_eq!(PLAIN.does(), Does::Run);
        let others = [
            (
                ReturnPress {
                    is_held: true,
                    ..PLAIN
                },
                Does::Nothing,
            ),
            (
                ReturnPress {
                    is_composing: true,
                    ..PLAIN
                },
                Does::Nothing,
            ),
            (
                ReturnPress {
                    was_seen: false,
                    ..PLAIN
                },
                Does::Nothing,
            ),
            (
                ReturnPress {
                    modifiers: Modifiers::shift(),
                    ..PLAIN
                },
                Does::Nothing,
            ),
            (
                ReturnPress {
                    ends_line: true,
                    ..PLAIN
                },
                Does::EndLine,
            ),
            (
                ReturnPress {
                    is_scrolled: true,
                    ..PLAIN
                },
                Does::ScrollBack,
            ),
        ];
        for (press, does) in others {
            assert_eq!(press.does(), does, "{press:?}");
        }
    }

    #[test]
    fn the_offer_is_seen_half_a_second_after_it_was_first_drawn() {
        let start = Instant::now();
        let after = |millis| start + Duration::from_millis(millis);
        let seen = Seen::default();
        assert!(!seen.is_long_enough(after(900)), "never drawn");
        seen.is_drawn(start);
        seen.is_drawn(after(400));
        assert!(!seen.is_long_enough(after(499)));
        assert!(seen.is_long_enough(after(500)));
        assert!(seen.start_over());
        assert!(!seen.is_long_enough(after(900)));
        seen.is_drawn(after(900));
        assert!(!seen.is_long_enough(after(1399)));
        assert!(seen.is_long_enough(after(1400)));
    }

    fn typed(source: &'static str) -> Typed {
        Typed::of(
            &Keystroke::parse(source)
                .expect("a valid key")
                .with_simulated_ime(),
        )
    }

    #[test]
    fn text_opens_a_line_and_four_keys_end_it() {
        for text in ["l", "shift-l", "space", "1"] {
            assert_eq!(typed(text), Typed::Text, "{text}");
        }
        for key in ["enter", "shift-enter"] {
            assert_eq!(typed(key), Typed::Return, "{key}");
        }
        for key in ["ctrl-c", "ctrl-d", "ctrl-u"] {
            assert_eq!(typed(key), Typed::GivenUp, "{key}");
        }
        for key in ["ctrl-a", "left", "escape", "cmd-c", "cmd-enter", "f5"] {
            assert_eq!(typed(key), Typed::Neither, "{key}");
        }
    }

    #[test]
    fn a_line_is_open_in_its_own_pane_until_it_is_ended() {
        let (one, two) = (PaneId::from_raw(1), PaneId::from_raw(2));
        for end in [Typed::Return, Typed::GivenUp] {
            let mut lines = OpenLines::default();
            lines.typed(one, Typed::Text, true);
            lines.typed(one, Typed::Neither, true);
            lines.typed(two, end, true);
            assert!(lines.is_open(one));
            assert!(!lines.is_open(two));
            lines.typed(one, end, false);
            assert!(!lines.is_open(one));
            lines.typed(one, Typed::Text, false);
            assert!(!lines.is_open(one), "typed to a full-screen program");
        }
    }

    #[test]
    fn a_pane_that_has_run_since_is_never_said_not_to_run() {
        assert_eq!(read_answer(None), Answer::HasRun);
        assert_eq!(read_answer(Some(ErrorCode::ProgramRunning)), Answer::HasRun);
        let failed = read_answer(Some(ErrorCode::ProgramFailed));
        assert_eq!(failed, Answer::Refused(Offer::TryAgain));
        let unknown = read_answer(Some(ErrorCode::BadRequest));
        assert_eq!(unknown, Answer::Refused(Offer::TooOld));
        assert_eq!(read_answer(Some(ErrorCode::NoSuchTarget)), Answer::Gone);
    }

    #[test]
    fn the_second_line_is_the_designs() {
        assert_eq!(Offer::RunAgain.words(), "↵ run it again   ⌘W close");
        assert_eq!(
            Offer::TryAgain.words(),
            "could not run it   ↵ try again   ⌘W close"
        );
        assert_eq!(Offer::TooOld.words(), "needs a newer server   ⌘W close");
    }
}
