//! The palette's rows that move a border of the current pane, split it to the left or above, and
//! swap it with its neighbour, in a window that draws.

use steg_sdk::{Orientation, Ratio};

use super::*;

/// What a `pane.resize` asked: its target, direction and number of cells.
type Resize = (Value, Value, i64);

impl Shown<'_> {
    /// Chooses the row titled "Pane: Move border `side`".
    fn move_border(&mut self, side: &'static str) {
        self.press("cmd-shift-p", false);
        self.commit(&format!("Pane: Move border {side}"));
        self.press("enter", false);
    }

    /// Every `pane.resize` sent since the last time this was asked.
    fn resizes(&mut self) -> Vec<Resize> {
        self.with(|window, _, _| window.phase.send_typed(b"mark".to_vec()));
        let mut sent = Vec::new();
        loop {
            match self.server.next() {
                Sent::Call(method, params) if method == "pane.resize" => sent.push((
                    params["target"].clone(),
                    params["direction"].clone(),
                    params["by"].as_i64().expect("a whole number"),
                )),
                Sent::Call(..) => {}
                Sent::Typed { .. } => return sent,
            }
        }
    }

    /// Lays out panes 1 and 2 as the server would tell of it, with pane 1 given `ratio`.
    fn split_as(&mut self, orientation: Orientation, ratio: Ratio) {
        let layout = Layout::Split {
            orientation,
            ratio,
            first: Box::new(Layout::Pane(pane(1))),
            second: Box::new(Layout::Pane(pane(2))),
        };
        self.with(|window, _, cx| {
            window
                .phase
                .handle_tree_event(&TreeEvent::TabLayoutChanged {
                    tab: TabId::from_raw(1),
                    zoomed: None,
                    layout,
                });
            cx.notify();
        });
    }

    fn current(&mut self, id: u64) {
        self.with(|window, _, _| attachment_of(&mut window.phase).current_pane = pane(id));
    }

    /// The columns and rows of the first side of the split at the root.
    fn first_cells(&mut self) -> (u16, u16) {
        self.with(|window, _, _| {
            let attachment = attachment_of(&mut window.phase);
            let tab = attachment.declared_tab_size.get();
            let Layout::Split { ratio, .. } = &attachment.layout else {
                panic!("a split");
            };
            (ratio.first_cells(tab.columns), ratio.first_cells(tab.rows))
        })
    }

    /// Does the last resize as the server would, by `by` cells: the event, then the answer.
    fn grant(&mut self, orientation: Orientation, by: i64) {
        let (columns, rows) = self.first_cells();
        let tab =
            self.with(|window, _, _| attachment_of(&mut window.phase).declared_tab_size.get());
        let (first, extent) = match orientation {
            Orientation::Horizontal => (columns, tab.columns),
            Orientation::Vertical => (rows, tab.rows),
        };
        let first = u16::try_from(i64::from(first) + by).expect("inside the tab");
        self.split_as(orientation, Ratio::at_cell(first, extent));
        let event = self.server.answered("pane.resize", done());
        self.with(|window, _, _| FakeServer::take(&mut window.phase, event));
    }
}

fn half() -> Ratio {
    Ratio::new(500).expect("a half")
}

fn resize(id: u64, direction: &str, by: i64) -> Resize {
    (json!(pane_target(1, id)), json!(direction), by)
}

/// Each row names the pane before the border, so from pane 2 it is pane 1's border that moves.
#[gpui::test]
fn each_row_moves_the_current_panes_border_one_cell(cx: &mut TestAppContext) {
    let rows = [
        ("left", Orientation::Horizontal, "right", -1),
        ("right", Orientation::Horizontal, "right", 1),
        ("up", Orientation::Vertical, "down", -1),
        ("down", Orientation::Vertical, "down", 1),
    ];
    for current in [1, 2] {
        for (side, orientation, direction, by) in rows {
            let mut shown = Shown::new(cx);
            shown.split_as(orientation, half());
            shown.current(current);
            shown.resizes();
            shown.move_border(side);
            assert_eq!(
                shown.resizes(),
                [resize(1, direction, by)],
                "{side} from pane {current}"
            );
        }
    }
}

#[gpui::test]
fn one_move_is_out_at_a_time_and_presses_made_meanwhile_add_up(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.split_as(Orientation::Horizontal, half());
    shown.resizes();
    shown.move_border("right");
    assert_eq!(shown.resizes(), [resize(1, "right", 1)]);
    shown.move_border("right");
    shown.move_border("right");
    assert_eq!(shown.resizes(), []);
    shown.grant(Orientation::Horizontal, 1);
    assert_eq!(shown.resizes(), [resize(1, "right", 2)]);
    shown.grant(Orientation::Horizontal, 2);
    assert_eq!(shown.resizes(), []);
    let drag = shown.with(|window, _, _| attachment_of(&mut window.phase).drag);
    assert_eq!(drag, None, "nothing is left to ask");
}

#[gpui::test]
fn a_move_back_while_one_is_out_is_asked_for_after_it(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.split_as(Orientation::Horizontal, half());
    shown.resizes();
    shown.move_border("right");
    shown.move_border("left");
    assert_eq!(shown.resizes(), [resize(1, "right", 1)]);
    shown.grant(Orientation::Horizontal, 1);
    assert_eq!(shown.resizes(), [resize(1, "right", -1)]);
}

#[gpui::test]
fn with_no_border_that_way_nothing_is_sent(cx: &mut TestAppContext) {
    for (orientation, sides) in [
        (Orientation::Horizontal, ["up", "down"]),
        (Orientation::Vertical, ["left", "right"]),
    ] {
        let mut shown = Shown::new(cx);
        shown.split_as(orientation, half());
        shown.resizes();
        for side in sides {
            shown.move_border(side);
        }
        assert_eq!(shown.resizes(), [], "{orientation:?}");
    }
}

/// A tenth of the window is under the smallest pane, so that side can only be given more.
#[gpui::test]
fn at_the_smallest_pane_nothing_is_sent(cx: &mut TestAppContext) {
    for (permille, refused, taken, by) in [(100, "left", "right", 1), (900, "right", "left", -1)] {
        let mut shown = Shown::new(cx);
        shown.split_as(
            Orientation::Horizontal,
            Ratio::new(permille).expect("a ratio"),
        );
        shown.resizes();
        shown.move_border(refused);
        assert_eq!(shown.resizes(), [], "{permille} {refused}");
        shown.move_border(taken);
        assert_eq!(
            shown.resizes(),
            [resize(1, "right", by)],
            "{permille} {taken}"
        );
    }
}

impl Shown<'_> {
    /// Chooses the row titled `title`.
    fn run_row(&mut self, title: &str) {
        self.press("cmd-shift-p", false);
        self.commit(title);
        self.press("enter", false);
    }

    /// Every call of `method` sent since the last time anything was read.
    fn sent_of(&mut self, method: &str) -> Vec<Map<String, Value>> {
        self.with(|window, _, _| window.phase.send_typed(b"mark".to_vec()));
        let mut sent = Vec::new();
        loop {
            match self.server.next() {
                Sent::Call(called, params) if called == method => sent.push(params),
                Sent::Call(..) => {}
                Sent::Typed { .. } => return sent,
            }
        }
    }
}

#[gpui::test]
fn split_left_and_up_ask_for_a_pane_on_that_side(cx: &mut TestAppContext) {
    for side in ["left", "up"] {
        let mut shown = Shown::new(cx);
        shown.split_as(Orientation::Horizontal, half());
        shown.sent_of("pane.split");
        shown.run_row(&format!("Pane: Split {side}"));
        let sent = shown.sent_of("pane.split");
        assert_eq!(sent.len(), 1, "{side}");
        assert_eq!(sent[0]["target"], json!(pane_target(1, 1)), "{side}");
        assert_eq!(sent[0]["direction"], json!(side));
    }
}

#[gpui::test]
fn each_swap_row_exchanges_the_current_pane_with_the_one_on_that_side(cx: &mut TestAppContext) {
    for (side, orientation, current, other) in [
        ("left", Orientation::Horizontal, 2, 1),
        ("right", Orientation::Horizontal, 1, 2),
        ("up", Orientation::Vertical, 2, 1),
        ("down", Orientation::Vertical, 1, 2),
    ] {
        let mut shown = Shown::new(cx);
        shown.split_as(orientation, half());
        shown.current(current);
        shown.sent_of("pane.swap");
        shown.run_row(&format!("Pane: Swap {side}"));
        let expected = Map::from_iter([
            ("target".to_owned(), json!(pane_target(1, current))),
            ("with".to_owned(), json!(pane_target(1, other))),
        ]);
        assert_eq!(shown.sent_of("pane.swap"), [expected], "{side}");
    }
}

/// It does not go round to the far edge, as going to a pane does.
#[gpui::test]
fn with_no_pane_that_way_nothing_is_swapped(cx: &mut TestAppContext) {
    let mut shown = Shown::new(cx);
    shown.split_as(Orientation::Horizontal, half());
    shown.current(1);
    shown.sent_of("pane.swap");
    for side in ["left", "up", "down"] {
        shown.run_row(&format!("Pane: Swap {side}"));
    }
    assert!(shown.sent_of("pane.swap").is_empty());
}
