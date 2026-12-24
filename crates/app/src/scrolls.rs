//! Whose a scroll is, decided without a window.
//!
//! A scroll goes on by itself after the fingers have left, and the pointer can meanwhile reach
//! something else, or the palette close under it. The rest of it stays with what it began over,
//! and does nothing anywhere else (`a-window-to-work-in` R56).

use std::time::{Duration, Instant};

use gpui::TouchPhase;

/// macOS sends the rest of a scroll frame by frame and marks neither where it goes on nor, for a
/// wheel with notches, where one begins: a pause this long is what ends it.
const SCROLL_GAP: Duration = Duration::from_millis(150);

/// What a scroll can be for. The panes are one: a scroll goes from one to another as it always
/// has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Owner {
    Palette,
    /// The whole strip at the top, not only the tabs.
    Bar,
    Panes,
}

/// The scroll last heard: when, and whose it is, or `None` once the rest of it is nobody's.
#[derive(Debug, Default)]
pub(crate) struct Scrolls {
    last: Option<(Instant, Option<Owner>)>,
}

impl Scrolls {
    /// Takes in a scroll at `now` with the pointer over what is `under`'s. Returns whether it is
    /// for that, and otherwise it is for nothing.
    pub(crate) fn hear(&mut self, under: Owner, phase: TouchPhase, now: Instant) -> bool {
        let going_on = self.last.filter(|(at, _)| {
            phase != TouchPhase::Started && now.saturating_duration_since(*at) < SCROLL_GAP
        });
        let owner = going_on.map_or(Some(under), |(_, owner)| owner);
        self.last = Some((now, owner));
        owner == Some(under)
    }

    /// Whatever is left of a scroll that is the bar's is nobody's.
    pub(crate) fn drop_the_bars(&mut self) {
        if let Some((_, owner)) = &mut self.last {
            *owner = owner.filter(|owner| *owner != Owner::Bar);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use gpui::TouchPhase::{Ended, Moved, Started};

    use super::{Owner, Scrolls};

    const ALL: [Owner; 3] = [Owner::Palette, Owner::Bar, Owner::Panes];

    #[test]
    fn a_scroll_that_goes_on_is_only_for_what_it_began_over() {
        for (from, to) in ALL.into_iter().flat_map(|from| ALL.map(|to| (from, to))) {
            let mut scrolls = Scrolls::default();
            let mut now = Instant::now();
            assert!(scrolls.hear(from, Started, now));
            // However long it goes on, each part of it counts from the one before.
            for phase in [Moved, Ended, Moved, Moved] {
                now += Duration::from_millis(149);
                assert_eq!(scrolls.hear(to, phase, now), from == to, "{from:?} {to:?}");
            }
            assert!(scrolls.hear(from, Moved, now), "back where it began");
            assert!(scrolls.hear(to, Started, now), "a new one");
            assert!(scrolls.hear(to, Moved, now));
        }
    }

    #[test]
    fn a_pause_ends_a_scroll_with_no_new_start() {
        let mut scrolls = Scrolls::default();
        let now = Instant::now();
        assert!(scrolls.hear(Owner::Bar, Moved, now));
        assert!(scrolls.hear(Owner::Panes, Moved, now + Duration::from_millis(150)));
    }

    #[test]
    fn what_is_dropped_of_the_bars_scroll_is_for_nothing_until_the_next() {
        let mut scrolls = Scrolls::default();
        let now = Instant::now();
        scrolls.hear(Owner::Bar, Started, now);
        scrolls.drop_the_bars();
        assert!(!scrolls.hear(Owner::Bar, Moved, now));
        assert!(!scrolls.hear(Owner::Panes, Moved, now));
        assert!(scrolls.hear(Owner::Bar, Started, now));

        scrolls.hear(Owner::Panes, Started, now);
        scrolls.drop_the_bars();
        assert!(scrolls.hear(Owner::Panes, Moved, now));
    }
}
