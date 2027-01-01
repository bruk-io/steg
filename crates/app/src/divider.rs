//! Dragging the gap between two panes: which split a point in a gap belongs to, the ratio a
//! drag asks for, and what is still to be asked of the server. No window and no socket here.
//!
//! The design: `Molecules.dc.html` ("Split handle") has the gap "drawn 6px wide, grabbed across
//! 12px", and a double click that "makes the two sides equal". `Organisms.dc.html` ("Pane
//! layout") has the drag stop at the smallest pane, "200px wide and 110px high".
//!
//! While a border is held its panes are drawn where the pointer has it, at once. The server is
//! asked for one move at a time, always to where the pointer is by then, so a fast drag skips
//! places instead of queueing them. The programs are given their new sizes at the same pace.

use gpui::{
    AnyElement, App, Bounds, CursorStyle, Pixels, Point, Size, Window, div, prelude::*, px, size,
};
use steg_sdk::{Direction, Layout, Orientation, PaneId, Ratio};
use steg_ui::foundations::{PANE_GAP, Theme};
use steg_ui::molecules::split_handle;

use crate::client::CallTag;
use crate::pointer::{Pointer, PointerChange};
use crate::size::GridSize;

/// The smallest a pane may be drawn (`Organisms.dc.html`, "Pane layout", "smallest pane").
pub(crate) const SMALLEST_PANE: Size<Pixels> = size(px(200.0), px(110.0));

/// How many times the server is asked for one place before the border is left where the server
/// has it: once is enough, unless another client moves the border or gives the tab another size.
const MAX_TRIES: u8 = 3;

/// The smallest a pane may be dragged to: the design's size, or a larger one where `grid`, the
/// room the smallest terminal takes with everything round it, is larger.
pub(crate) fn smallest_pane(grid: Size<Pixels>) -> Size<Pixels> {
    grid.map(|side| side.ceil()).max(&SMALLEST_PANE)
}

/// Whether a pane drawn `pane` large can be split on `direction`'s side: "A split that would
/// make either half smaller is refused" (`Organisms.dc.html`, "Pane layout", "at the smallest"),
/// where a drag stops too. The halves share what the gap between them leaves.
pub(crate) fn split_fits(pane: Size<Pixels>, direction: Direction, smallest: Size<Pixels>) -> bool {
    let half = |side: Pixels| (side - PANE_GAP.resting) / 2.0;
    let half = match direction.orientation() {
        Orientation::Horizontal => size(half(pane.width), pane.height),
        Orientation::Vertical => size(pane.width, half(pane.height)),
    };
    half.width >= smallest.width && half.height >= smallest.height
}

/// A split, named by the panes on each side of its gap: the last one before it and the first
/// one after. A pane made or closed beside the gap makes it another divider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Divider {
    pub(crate) before: PaneId,
    pub(crate) after: PaneId,
    pub(crate) orientation: Orientation,
}

impl Divider {
    /// The side of [`Self::before`] this divider is on.
    pub(crate) fn direction(self) -> Direction {
        match self.orientation {
            Orientation::Horizontal => Direction::Right,
            Orientation::Vertical => Direction::Down,
        }
    }

    /// This divider's ratio in `layout`, if it is still there.
    pub(crate) fn ratio_in(self, layout: &Layout) -> Option<Ratio> {
        match layout.bordering_split(self.before, self.direction())? {
            Layout::Split { ratio, second, .. } if second.leaves().first() == Some(&self.after) => {
                Some(*ratio)
            }
            Layout::Split { .. } | Layout::Pane(_) => None,
        }
    }

    /// `layout` with this divider at `ratio`, if it is still there.
    pub(crate) fn placed_in(self, layout: &Layout, ratio: Ratio) -> Option<Layout> {
        self.ratio_in(layout)?;
        let mut placed = layout.clone();
        match placed.bordering_split_mut(self.before, self.direction())? {
            Layout::Split { ratio: held, .. } => *held = ratio,
            Layout::Pane(_) => return None,
        }
        Some(placed)
    }

    /// How many cells this divider's two sides share, in a tab `tab` large.
    fn cells(self, layout: &Layout, tab: GridSize) -> Option<u16> {
        let tab = steg_sdk::Size::new(tab.columns, tab.rows);
        let shared = layout.inherited_size(self.before, self.direction(), tab)?;
        Some(match self.orientation {
            Orientation::Horizontal => shared.columns(),
            Orientation::Vertical => shared.rows(),
        })
    }

    fn along(self, point: Point<Pixels>) -> f32 {
        f32::from(match self.orientation {
            Orientation::Horizontal => point.x,
            Orientation::Vertical => point.y,
        })
    }
}

/// The size a tab of `layout` has when its panes have the sizes `size_of` gives: side by side
/// their columns add up, one above the other their rows.
pub(crate) fn cells_of_panes(layout: &Layout, size_of: &impl Fn(PaneId) -> GridSize) -> GridSize {
    match layout {
        Layout::Pane(pane) => size_of(*pane),
        Layout::Split {
            orientation,
            first,
            second,
            ..
        } => {
            let first = cells_of_panes(first, size_of);
            let second = cells_of_panes(second, size_of);
            match orientation {
                Orientation::Horizontal => GridSize {
                    columns: first.columns.saturating_add(second.columns),
                    rows: first.rows.max(second.rows),
                },
                Orientation::Vertical => GridSize {
                    columns: first.columns.max(second.columns),
                    rows: first.rows.saturating_add(second.rows),
                },
            }
        }
    }
}

/// The border of `pane` that a move towards `direction` moves: for left and right the one on its
/// right, or on its left where it has none there, and for up and down the one below it, or above.
/// `None` where `pane` has no border that way.
pub(crate) fn border_to_move(
    layout: &Layout,
    pane: PaneId,
    direction: Direction,
) -> Option<Divider> {
    let (after, before) = match direction.orientation() {
        Orientation::Horizontal => (Direction::Right, Direction::Left),
        Orientation::Vertical => (Direction::Down, Direction::Up),
    };
    let split = layout
        .bordering_split(pane, after)
        .or_else(|| layout.bordering_split(pane, before))?;
    let Layout::Split {
        orientation,
        first,
        second,
        ..
    } = split
    else {
        return None;
    };
    Some(Divider {
        before: *first.leaves().last()?,
        after: *second.leaves().first()?,
        orientation: *orientation,
    })
}

/// Where a divider is on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Place {
    pub(crate) divider: Divider,
    /// Where it is grabbed: 12px across the gap, and as long as the gap.
    pub(crate) grab: Bounds<Pixels>,
    /// How many pixels its two sides and the gap share.
    pub(crate) extent: f32,
    pub(crate) ratio: Ratio,
}

/// The place whose grab area has `point` in it. Where one gap meets another the outer split
/// wins, as it is the one drawn through.
pub(crate) fn place_at(places: &[Place], point: Point<Pixels>) -> Option<Place> {
    places
        .iter()
        .find(|place| place.grab.contains(&point))
        .copied()
}

/// The least `layout` can be along `orientation` with every pane at least `smallest`. A split
/// inside keeps its ratio, so its larger share is what holds the smaller one to its least.
fn least_extent(layout: &Layout, orientation: Orientation, smallest: Size<Pixels>) -> f32 {
    match layout {
        Layout::Pane(_) => f32::from(match orientation {
            Orientation::Horizontal => smallest.width,
            Orientation::Vertical => smallest.height,
        }),
        Layout::Split {
            orientation: own,
            ratio,
            first,
            second,
        } => {
            let first = least_extent(first, orientation, smallest);
            let second = least_extent(second, orientation, smallest);
            if *own != orientation {
                return first.max(second);
            }
            let half_gap = f32::from(PANE_GAP.resting) / 2.0;
            let share = fraction(*ratio);
            ((first + half_gap) / share).max((second + half_gap) / (1.0 - share))
        }
    }
}

fn fraction(ratio: Ratio) -> f32 {
    f32::from(ratio.permille()) / 1000.0
}

/// The ratios a divider may be dragged between.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Limits {
    least: f32,
    most: f32,
}

fn limits(layout: &Layout, place: &Place, smallest: Size<Pixels>) -> Option<Limits> {
    let Divider {
        before,
        orientation,
        ..
    } = place.divider;
    let split = layout.bordering_split(before, place.divider.direction())?;
    let Layout::Split { first, second, .. } = split else {
        return None;
    };
    let half_gap = f32::from(PANE_GAP.resting) / 2.0;
    let share = |side| (least_extent(side, orientation, smallest) + half_gap) / place.extent;
    Some(Limits {
        least: share(first),
        most: 1.0 - share(second),
    })
}

/// The ratio `delta_px` from `start`, in a split `total_px` long whose sides share `cells`
/// cells, on a cell's edge and inside `limits`: past one, the last cell before it, as
/// `Tree::resize_pane` stops at its own floor. `start` when nothing fits between the limits.
fn ratio_from_drag(
    start: Ratio,
    delta_px: f32,
    total_px: f32,
    cells: u16,
    limits: Limits,
) -> Ratio {
    let asked = (fraction(start) + delta_px / total_px).clamp(0.0, 1.0);
    (0..=cells)
        .map(|cell| Ratio::at_cell(cell, cells))
        .filter(|ratio| (limits.least..=limits.most).contains(&fraction(*ratio)))
        .min_by(|a, b| {
            let distance = |ratio: &Ratio| (fraction(*ratio) - asked).abs();
            distance(a).total_cmp(&distance(b))
        })
        .unwrap_or(start)
}

/// The ratio one cell from `from` towards `direction`, or `None` where the side that gives up
/// the cell would pass its limit. Only that side is asked about, so that a side already under the
/// smallest pane can still be made larger.
fn ratio_one_cell_on(
    from: Ratio,
    direction: Direction,
    cells: u16,
    limits: Limits,
) -> Option<Ratio> {
    let cell = from.first_cells(cells);
    let next = if direction.is_before() {
        cell.checked_sub(1)?
    } else {
        cell.checked_add(1).filter(|next| *next < cells)?
    };
    let ratio = Ratio::at_cell(next, cells);
    let is_within = if direction.is_before() {
        fraction(ratio) >= limits.least
    } else {
        fraction(ratio) <= limits.most
    };
    (is_within && ratio.first_cells(cells) == next).then_some(ratio)
}

/// A divider being dragged, or moved from the palette, or let go of while the server has yet to put it where it was left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Drag {
    pub(crate) divider: Divider,
    /// Its ratio and the pointer's place when the button went down.
    from: (Ratio, f32),
    /// Where it is drawn, and what the server is asked for.
    pub(crate) wanted: Ratio,
    pub(crate) is_held: bool,
    /// The request the server has not answered yet.
    asked: Option<CallTag>,
    tries: u8,
}

/// What is left to do about a drag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Next {
    /// Nothing until the server has answered.
    Wait,
    /// Ask for the border to move by this many cells.
    Ask(i64),
    /// The server has the border where it is drawn.
    Rest,
    /// The border is no longer there, or the server will not have it where it is drawn.
    GiveUp,
}

impl Drag {
    /// Takes hold of the divider at `place`. A request already out for an earlier drag is still
    /// waited for.
    pub(crate) fn begin(place: &Place, point: Point<Pixels>, earlier: Option<Self>) -> Self {
        Self {
            divider: place.divider,
            from: (place.ratio, place.divider.along(point)),
            wanted: place.ratio,
            is_held: true,
            asked: earlier.and_then(|drag| drag.asked),
            tries: 0,
        }
    }

    /// The divider at `place`, to be moved by [`Self::nudge`] with no button held: `earlier`
    /// itself if it is for the same divider, so that moves add up.
    pub(crate) fn unheld(place: &Place, earlier: Option<Self>) -> Self {
        let same = earlier.filter(|drag| drag.divider == place.divider);
        Self {
            is_held: false,
            ..same.unwrap_or_else(|| Self {
                divider: place.divider,
                from: (place.ratio, 0.0),
                wanted: place.ratio,
                is_held: false,
                asked: earlier.and_then(|drag| drag.asked),
                tries: 0,
            })
        }
    }

    /// Moves the border one cell towards `direction` from where it is drawn. Returns whether it
    /// moved: it does not where the side it takes from would be under what a drag allows.
    pub(crate) fn nudge(
        &mut self,
        layout: &Layout,
        places: &[Place],
        tab: GridSize,
        smallest: Size<Pixels>,
        direction: Direction,
    ) -> bool {
        let Some(place) = places.iter().find(|place| place.divider == self.divider) else {
            return false;
        };
        let (Some(cells), Some(limits)) = (
            self.divider.cells(layout, tab),
            limits(layout, place, smallest),
        ) else {
            return false;
        };
        let Some(wanted) = ratio_one_cell_on(self.wanted, direction, cells, limits) else {
            return false;
        };
        self.wanted = wanted;
        self.tries = 0;
        true
    }

    /// Follows the pointer to `point`. Returns whether the border moved.
    pub(crate) fn follow(
        &mut self,
        layout: &Layout,
        places: &[Place],
        tab: GridSize,
        smallest: Size<Pixels>,
        point: Point<Pixels>,
    ) -> bool {
        let (start, pressed_at) = self.from;
        let delta = self.divider.along(point) - pressed_at;
        self.place(layout, places, tab, smallest, start, delta)
    }

    /// Makes the two sides equal, or as near to it as the smallest pane allows.
    pub(crate) fn even_out(
        &mut self,
        layout: &Layout,
        places: &[Place],
        tab: GridSize,
        smallest: Size<Pixels>,
    ) -> bool {
        self.place(layout, places, tab, smallest, Ratio::at_cell(1, 2), 0.0)
    }

    fn place(
        &mut self,
        layout: &Layout,
        places: &[Place],
        tab: GridSize,
        smallest: Size<Pixels>,
        start: Ratio,
        delta: f32,
    ) -> bool {
        let Some(place) = places.iter().find(|place| place.divider == self.divider) else {
            return false;
        };
        let (Some(cells), Some(limits)) = (
            self.divider.cells(layout, tab),
            limits(layout, place, smallest),
        ) else {
            return false;
        };
        let mut wanted = ratio_from_drag(start, delta, place.extent, cells, limits);
        // Another ratio for the cell it is on already is no move.
        if wanted.first_cells(cells) == place.ratio.first_cells(cells) {
            wanted = place.ratio;
        }
        let moved = wanted != self.wanted;
        if moved {
            self.wanted = wanted;
            self.tries = 0;
        }
        moved
    }

    /// What to do now, given the `layout` the server last told of.
    pub(crate) fn next(&self, layout: &Layout, tab: GridSize) -> Next {
        let (Some(now), Some(cells)) = (
            self.divider.ratio_in(layout),
            self.divider.cells(layout, tab),
        ) else {
            return Next::GiveUp;
        };
        if self.asked.is_some() {
            return Next::Wait;
        }
        match i64::from(self.wanted.first_cells(cells)) - i64::from(now.first_cells(cells)) {
            0 => Next::Rest,
            _ if self.tries >= MAX_TRIES => Next::GiveUp,
            by => Next::Ask(by),
        }
    }

    /// Notes that `tag` has gone out for [`Next::Ask`].
    pub(crate) fn sent(&mut self, tag: CallTag) {
        self.asked = Some(tag);
        self.tries += 1;
    }

    /// Whether `tag` was this drag's own request, which is then no longer waited for.
    pub(crate) fn answered(&mut self, tag: CallTag) -> bool {
        self.asked.take_if(|asked| *asked == tag).is_some()
    }
}

/// Draws the handle at `place`. It only says when the pointer is over it: a press is found by
/// [`place_at`], before any pane is looked for.
pub(crate) fn handle(
    place: &Place,
    pointer: Pointer<Divider>,
    held: Option<Divider>,
    theme: &Theme,
    on_pointer: impl Fn(&PointerChange, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let Place { divider, grab, .. } = place;
    let state = if held == Some(*divider) {
        split_handle::State::Dragged
    } else if held.is_none() && pointer.is_over(*divider) {
        split_handle::State::UnderPointer
    } else {
        split_handle::State::AtRest
    };
    let (name, direction) = match divider.orientation {
        Orientation::Horizontal => ("divider-across", split_handle::Direction::Across),
        Orientation::Vertical => ("divider-down", split_handle::Direction::Down),
    };
    div()
        .id((name, divider.before.into_raw()))
        .absolute()
        .left(grab.origin.x)
        .top(grab.origin.y)
        .w(grab.size.width)
        .h(grab.size.height)
        .cursor(cursor(*divider))
        .on_hover(move |on, window, cx| on_pointer(&PointerChange::Over(*on), window, cx))
        .child(split_handle::render("pill", direction, state, theme))
        .into_any_element()
}

/// Covers the window while `divider` is held, so that the pointer keeps its shape wherever it
/// goes and nothing under it answers.
pub(crate) fn cover(divider: Divider) -> AnyElement {
    div()
        .absolute()
        .size_full()
        .occlude()
        .cursor(cursor(divider))
        .into_any_element()
}

fn cursor(divider: Divider) -> CursorStyle {
    match divider.orientation {
        Orientation::Horizontal => CursorStyle::ResizeColumn,
        Orientation::Vertical => CursorStyle::ResizeRow,
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, px, size};
    use steg_sdk::{Direction, Layout, Orientation, PaneId, Ratio};

    use super::{
        Divider, Drag, Limits, SMALLEST_PANE, border_to_move, place_at, ratio_from_drag, split_fits,
    };
    use crate::layout::{dividers, pane_rectangles};
    use crate::size::GridSize;

    fn split(orientation: Orientation, permille: u16, first: Layout, second: Layout) -> Layout {
        Layout::Split {
            orientation,
            ratio: Ratio::new(permille).expect("a valid ratio"),
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    fn pane(id: u64) -> Layout {
        Layout::Pane(PaneId::from_raw(id))
    }

    #[test]
    fn a_split_fits_while_both_halves_are_at_least_the_smallest_pane() {
        let fits = |width, height, direction| {
            split_fits(size(px(width), px(height)), direction, SMALLEST_PANE)
        };
        // Two of 200px and the gap, and two of 110px and the gap.
        assert!(fits(406.0, 110.0, Direction::Right));
        assert!(!fits(405.0, 110.0, Direction::Right));
        assert!(!fits(406.0, 109.0, Direction::Right));
        assert!(fits(200.0, 226.0, Direction::Down));
        assert!(!fits(200.0, 225.0, Direction::Down));
        assert!(!fits(199.0, 226.0, Direction::Down));
    }

    #[test]
    fn a_drag_moves_the_ratio_by_its_share_and_stops_at_the_limits() {
        let half = Ratio::new(500).expect("a half");
        let limits = Limits {
            least: 0.25,
            most: 0.75,
        };
        let dragged = |delta| ratio_from_drag(half, delta, 800.0, 100, limits).permille();
        assert_eq!(dragged(0.0), 500);
        assert_eq!(dragged(80.0), 600);
        assert_eq!(dragged(-120.0), 350);
        // To the nearest cell, 8px each.
        assert_eq!(dragged(83.0), 600);
        assert_eq!(dragged(85.0), 610);
        assert_eq!(dragged(390.0), 750);
        assert_eq!(ratio_from_drag(half, 0.0, 800.0, 71, limits), half);
        assert_eq!(dragged(-9000.0), 250);
        // With no room for both sides at their smallest, nothing moves.
        let none = Limits {
            least: 0.6,
            most: 0.4,
        };
        assert_eq!(ratio_from_drag(half, 80.0, 800.0, 100, none), half);
    }

    fn border(layout: &Layout, id: u64, direction: Direction) -> Option<(u64, u64)> {
        let divider = border_to_move(layout, PaneId::from_raw(id), direction)?;
        Some((divider.before.into_raw(), divider.after.into_raw()))
    }

    /// 1 beside 2, beside 3, with 4 under all three.
    #[test]
    fn the_border_moved_is_the_one_after_the_pane_or_else_the_one_before() {
        let across = Orientation::Horizontal;
        let three = split(across, 500, split(across, 500, pane(1), pane(2)), pane(3));
        let layout = split(Orientation::Vertical, 500, three, pane(4));
        for direction in [Direction::Left, Direction::Right] {
            assert_eq!(border(&layout, 1, direction), Some((1, 2)));
            // The border on its right is that of the split further out.
            assert_eq!(border(&layout, 2, direction), Some((2, 3)));
            // Nothing on its right, so the one on its left.
            assert_eq!(border(&layout, 3, direction), Some((2, 3)));
        }
        for direction in [Direction::Up, Direction::Down] {
            // The one below, for a pane above, and the one above for the pane at the bottom.
            assert_eq!(border(&layout, 2, direction), Some((3, 4)));
            assert_eq!(border(&layout, 4, direction), Some((3, 4)));
        }
    }

    #[test]
    fn a_pane_with_no_border_that_way_has_none_to_move() {
        let layout = split(Orientation::Horizontal, 500, pane(1), pane(2));
        for direction in [Direction::Up, Direction::Down] {
            assert_eq!(border(&layout, 1, direction), None);
        }
        assert_eq!(border(&pane(1), 1, Direction::Right), None);
    }

    #[test]
    fn a_tabs_cells_add_up_along_each_split_from_its_panes() {
        use super::cells_of_panes;
        let pane = |id| Layout::Pane(PaneId::from_raw(id));
        let split = |orientation, first, second| Layout::Split {
            orientation,
            ratio: Ratio::at_cell(1, 2),
            first: Box::new(first),
            second: Box::new(second),
        };
        let right = split(Orientation::Vertical, pane(2), pane(3));
        let layout = split(Orientation::Horizontal, pane(1), right);
        let size_of = |id: PaneId| match id.into_raw() {
            1 => GridSize {
                columns: 55,
                rows: 27,
            },
            2 => GridSize {
                columns: 56,
                rows: 13,
            },
            _ => GridSize {
                columns: 56,
                rows: 14,
            },
        };
        assert_eq!(
            cells_of_panes(&layout, &size_of),
            GridSize {
                columns: 111,
                rows: 27,
            }
        );
    }

    /// The ratios a nudge of pane 1's right border goes through, in cells, until it stops.
    fn nudged(layout: &Layout, direction: Direction) -> Vec<u16> {
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(618.0), px(400.0)));
        let places = dividers(layout, content);
        let divider = border_to_move(layout, PaneId::from_raw(1), direction).expect("a border");
        let place = places
            .iter()
            .find(|place| place.divider == divider)
            .expect("it is drawn");
        let tab = GridSize {
            columns: 60,
            rows: 24,
        };
        let cells = divider_cells(divider, layout, tab);
        let mut drag = Drag::unheld(place, None);
        let mut stops = Vec::new();
        while drag.nudge(layout, &places, tab, SMALLEST_PANE, direction) {
            stops.push(drag.wanted.first_cells(cells));
            assert!(stops.len() <= usize::from(cells), "it stops");
        }
        stops
    }

    fn divider_cells(divider: Divider, layout: &Layout, tab: GridSize) -> u16 {
        divider.cells(layout, tab).expect("the split is there")
    }

    /// 600px for the two panes and the gap, so the smallest, 200px and half the gap, is 203px:
    /// 21 of the 60 columns at the least, and 39 at the most.
    #[test]
    fn a_nudge_goes_one_cell_at_a_time_and_stops_at_the_smallest_pane() {
        let layout = split(Orientation::Horizontal, 500, pane(1), pane(2));
        assert_eq!(
            nudged(&layout, Direction::Right),
            (31..=39).collect::<Vec<_>>()
        );
        let left: Vec<_> = (21..=29).rev().collect();
        assert_eq!(nudged(&layout, Direction::Left), left);
    }

    #[test]
    fn a_side_already_under_the_smallest_pane_can_be_made_larger_and_no_smaller() {
        let layout = split(Orientation::Horizontal, 200, pane(1), pane(2));
        assert_eq!(nudged(&layout, Direction::Left), Vec::<u16>::new());
        assert_eq!(nudged(&layout, Direction::Right).first(), Some(&13));
    }

    /// Pane 2 is itself split across, so it needs twice the room.
    #[test]
    fn a_nudge_stops_where_a_split_inside_has_no_more_room() {
        let across = Orientation::Horizontal;
        let inner = split(across, 500, pane(2), pane(3));
        let layout = split(across, 300, pane(1), inner);
        // From 18 columns; alone, pane 2 would let it go on to 39.
        assert_eq!(nudged(&layout, Direction::Right), [19]);
    }

    /// 1 beside 2 over 3, with 3 itself beside 4: three splits, three gaps.
    #[test]
    fn a_point_in_a_gap_finds_the_split_that_made_it() {
        let across = Orientation::Horizontal;
        let layout = split(
            across,
            500,
            pane(1),
            split(
                Orientation::Vertical,
                500,
                pane(2),
                split(across, 400, pane(3), pane(4)),
            ),
        );
        let content = Bounds::new(point(px(0.0), px(0.0)), size(px(1000.0), px(800.0)));
        let places = dividers(&layout, content);
        let rects = pane_rectangles(&layout, content);
        let rect = |id: u64| {
            let id = PaneId::from_raw(id);
            let found = rects.iter().find(|(pane, _)| *pane == id);
            found.expect("a pane of the layout").1
        };
        let found = |x, y| {
            place_at(&places, point(x, y)).map(|place| {
                let divider = place.divider;
                (divider.before.into_raw(), divider.after.into_raw())
            })
        };
        let right_of = |id| rect(id).right() + px(3.0);
        assert_eq!(found(right_of(1), px(100.0)), Some((1, 2)));
        assert_eq!(found(right_of(1), px(700.0)), Some((1, 2)));
        assert_eq!(found(px(800.0), rect(2).bottom() + px(3.0)), Some((2, 3)));
        assert_eq!(found(right_of(3), px(700.0)), Some((3, 4)));
        assert_eq!(found(right_of(3), px(100.0)), None);
        // Grabbed across 12px, so 3px into the pane on either side.
        assert_eq!(found(rect(1).right() - px(2.9), px(100.0)), Some((1, 2)));
        assert_eq!(found(rect(1).right() - px(3.1), px(100.0)), None);
        for place in &places {
            assert_eq!(place.divider.ratio_in(&layout), Some(place.ratio));
        }
    }
}
