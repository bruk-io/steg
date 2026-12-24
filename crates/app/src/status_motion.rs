//! What moves about the panes' statuses, and the frames drawn for it.
//!
//! How each moves is `steg_ui::atoms::status::Motion`'s; when a pane's status changed, and
//! whether anything drawn is moving, is kept here.
//!
//! One timer drives every ring and bar in the window. Each frame that has something moving in
//! it asks for the next, [`FRAME`] later, so a window with nothing moving is not drawn, any
//! number of running panes ask for as many frames as one, and a frame slow to draw puts off
//! the next. A window that is hidden draws nothing, so it asks for nothing either.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{Context, Pixels, Task};
use steg_sdk::{PaneId, PaneRecord, Status};
use steg_ui::atoms::status::Motion;
use steg_ui::molecules::pane_caption;

use crate::clock::Clock;
use crate::tabs;

/// How long one frame of a moving status is left up: thirty a second. The ring's arc, 6px
/// from its centre, moves under a pixel in that.
const FRAME: Duration = Duration::from_millis(33);

/// The status a pane was last seen with, and when it was seen to change to it.
struct Seen {
    status: Option<Status>,
    changed: Option<Instant>,
}

/// One window's status motion.
pub(crate) struct StatusMotion {
    clock: Rc<dyn Clock>,
    /// What every ring's turn is counted from, so that they turn together.
    opened: Instant,
    seen: HashMap<PaneId, Seen>,
    /// The timer for the next frame, while something moves. Dropping it stops it.
    next_frame: Option<Task<()>>,
}

impl StatusMotion {
    pub(crate) fn new(clock: Rc<dyn Clock>) -> Self {
        Self {
            opened: clock.now(),
            clock,
            seen: HashMap::new(),
            next_frame: None,
        }
    }

    /// Takes the panes' statuses for one frame. A status seen for the first time is not a
    /// change.
    pub(crate) fn frame(
        &mut self,
        records: &HashMap<PaneId, PaneRecord>,
        reduce_motion: bool,
    ) -> Frame<'_> {
        let now = self.clock.now();
        self.seen.retain(|pane, _| records.contains_key(pane));
        for (pane, record) in records {
            let seen = self.seen.entry(*pane).or_insert(Seen {
                status: record.status,
                changed: None,
            });
            if seen.status != record.status {
                *seen = Seen {
                    status: record.status,
                    changed: Some(now),
                };
            }
        }
        Frame {
            seen: &self.seen,
            now,
            running: now.saturating_duration_since(self.opened),
            reduce_motion,
            moving: Cell::new(false),
        }
    }

    /// Asks for the next frame if this one was `moving`, else for none. `of` finds this in the
    /// view it is part of.
    pub(crate) fn drive<V: 'static>(
        &mut self,
        moving: bool,
        cx: &Context<V>,
        of: fn(&mut V) -> &mut Self,
    ) {
        if !moving {
            self.next_frame = None;
        } else if self.next_frame.is_none() {
            self.next_frame = Some(cx.spawn(async move |view, cx| {
                cx.background_executor().timer(FRAME).await;
                // The view is gone when its window has closed.
                let _ = view.update(cx, |view, cx| {
                    of(view).next_frame = None;
                    cx.notify();
                });
            }));
        }
    }
}

/// The statuses at the moment of one frame. It is asked only about what is drawn, and
/// remembers whether any of that moves.
pub(crate) struct Frame<'a> {
    seen: &'a HashMap<PaneId, Seen>,
    now: Instant,
    running: Duration,
    reduce_motion: bool,
    moving: Cell<bool>,
}

impl Frame<'_> {
    /// How the ring showing `pane`'s status moves.
    pub(crate) fn ring(&self, pane: PaneId, status: Status) -> Motion {
        self.motion(Motion::of_ring(
            tabs::ring(status),
            self.running,
            self.age(pane),
        ))
    }

    /// How the bar showing `pane`'s status moves, in a caption `width` wide.
    pub(crate) fn bar(&self, pane: PaneId, status: Status, width: Pixels) -> Motion {
        if !pane_caption::shows_status(width) {
            return Motion::STILL;
        }
        self.motion(Motion::of_bar(
            tabs::ring(status),
            self.running,
            self.age(pane),
        ))
    }

    /// Whether anything asked about so far moves.
    pub(crate) fn is_moving(&self) -> bool {
        self.moving.get()
    }

    fn age(&self, pane: PaneId) -> Option<Duration> {
        let changed = self.seen.get(&pane)?.changed?;
        Some(self.now.saturating_duration_since(changed))
    }

    fn motion(&self, motion: Option<Motion>) -> Motion {
        let Some(motion) = motion.filter(|_| !self.reduce_motion) else {
            return Motion::STILL;
        };
        self.moving.set(true);
        motion
    }
}

#[cfg(test)]
mod tests {
    use gpui::{IntoElement, Render, TestAppContext, Window, div, px};

    use super::*;
    use crate::caption::tests::record;

    struct TestClock(Cell<Instant>);

    impl Clock for TestClock {
        fn now(&self) -> Instant {
            self.0.get()
        }
    }

    /// A window that asks about each pane's bar, as `AppWindow` does, and counts its frames.
    struct Panes {
        records: HashMap<PaneId, PaneRecord>,
        width: Pixels,
        motion: StatusMotion,
        frames: usize,
    }

    impl Render for Panes {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.frames += 1;
            let frame = self.motion.frame(&self.records, cx.reduce_motion());
            for (pane, record) in &self.records {
                if let Some(status) = record.status {
                    let _ = frame.bar(*pane, status, self.width);
                }
            }
            let moving = frame.is_moving();
            self.motion.drive(moving, cx, |panes| &mut panes.motion);
            div()
        }
    }

    struct Shown {
        window: gpui::WindowHandle<Panes>,
        clock: Rc<TestClock>,
    }

    impl Shown {
        fn new(cx: &mut TestAppContext, statuses: &[Option<Status>]) -> Self {
            let clock = Rc::new(TestClock(Cell::new(Instant::now())));
            let motion = StatusMotion::new(Rc::<TestClock>::clone(&clock));
            let records = (1..)
                .zip(statuses)
                .map(|(id, status)| {
                    let record = PaneRecord {
                        status: *status,
                        ..record(id, "make")
                    };
                    (PaneId::from_raw(id), record)
                })
                .collect();
            let window = cx.add_window(|_, _| Panes {
                records,
                width: px(400.0),
                motion,
                frames: 0,
            });
            cx.run_until_parked();
            Self { window, clock }
        }

        /// How many frames are drawn in the next `millis`.
        fn frames_in(&self, cx: &mut TestAppContext, millis: u64) -> usize {
            let before = self.frames(cx);
            for _ in 0..millis {
                let tick = Duration::from_millis(1);
                self.clock.0.set(self.clock.0.get() + tick);
                cx.executor().advance_clock(tick);
                cx.run_until_parked();
            }
            self.frames(cx) - before
        }

        fn frames(&self, cx: &mut TestAppContext) -> usize {
            self.change(cx, |panes, _| panes.frames)
        }

        fn change<R>(
            &self,
            cx: &mut TestAppContext,
            change: impl FnOnce(&mut Panes, &mut Context<Panes>) -> R,
        ) -> R {
            self.window
                .update(cx, |panes, _, cx| change(panes, cx))
                .expect("the window is open")
        }

        fn set_status(&self, cx: &mut TestAppContext, status: Status) {
            self.change(cx, |panes, cx| {
                for record in panes.records.values_mut() {
                    record.status = Some(status);
                }
                cx.notify();
            });
            cx.run_until_parked();
        }
    }

    #[gpui::test]
    fn no_frame_is_drawn_while_nothing_runs(cx: &mut TestAppContext) {
        let failed = Status::Failed { exit_code: 1 };
        let shown = Shown::new(cx, &[None, Some(Status::Finished), Some(failed)]);
        assert_eq!(shown.frames(cx), 1);
        assert_eq!(shown.frames_in(cx, 5000), 0);
    }

    #[gpui::test]
    fn many_running_panes_draw_as_many_frames_as_one(cx: &mut TestAppContext) {
        let one = Shown::new(cx, &[Some(Status::Running)]);
        assert_eq!(one.frames_in(cx, 990), 30);
        let many = Shown::new(cx, &[Some(Status::Running); 40]);
        assert_eq!(many.frames_in(cx, 990), 30);
    }

    #[gpui::test]
    fn the_frames_stop_once_a_command_has_finished_and_its_change_is_done(cx: &mut TestAppContext) {
        let shown = Shown::new(cx, &[Some(Status::Running)]);
        shown.set_status(cx, Status::Finished);
        let fading = shown.frames_in(cx, 300);
        assert!((5..=8).contains(&fading), "200ms of frames, got {fading}");
        assert_eq!(shown.frames_in(cx, 5000), 0);
    }

    #[gpui::test]
    fn no_frame_is_drawn_for_a_bar_there_is_no_room_for(cx: &mut TestAppContext) {
        let shown = Shown::new(cx, &[Some(Status::Running)]);
        shown.change(cx, |panes, _| panes.width = px(200.0));
        shown.frames_in(cx, 100);
        assert_eq!(shown.frames_in(cx, 1000), 0);
    }

    #[gpui::test]
    fn reduce_motion_draws_no_frame_and_moves_nothing(cx: &mut TestAppContext) {
        let shown = Shown::new(cx, &[Some(Status::Running)]);
        cx.update(|cx| cx.set_reduce_motion(true));
        cx.run_until_parked();
        assert_eq!(shown.frames_in(cx, 1000), 0);
        let motion = shown.change(cx, |panes, _| {
            let frame = panes.motion.frame(&panes.records, true);
            frame.ring(PaneId::from_raw(1), Status::Running)
        });
        assert_eq!(motion, Motion::STILL);
        shown.set_status(cx, Status::Failed { exit_code: 1 });
        assert_eq!(shown.frames_in(cx, 1000), 0);
    }
}
