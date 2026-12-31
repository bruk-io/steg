use std::collections::BTreeMap;
use std::time::Duration;

use steg_sdk::{Direction, PaneId, PaneKind, Program, Ratio, SessionId, TabId};

use super::{HOLD, Holds};
use crate::moment::Moment;
use crate::restore::{Arrangement, SavedLayout, SavedPane, SavedSession, SavedTab};
use crate::tree::Tree;

fn at(millis: u64) -> Moment {
    Moment::new(Duration::from_millis(millis))
}

/// A tree of shell panes, each known by its label.
#[derive(Default)]
struct World {
    tree: Tree,
    holds: Holds,
    named: u32,
    /// The panes a hold should still have, with where each closed.
    held: BTreeMap<String, (SessionId, TabId)>,
}

impl World {
    /// Two sessions: the first with a tab of `a` beside `b` above `c`, and a
    /// tab of `d`; the second with a tab of `e`.
    fn new() -> Self {
        let mut world = Self::default();
        let first = world.tree.new_session(Some("one".to_owned())).unwrap();
        let a = world.pane_of(first, 0);
        world.shell(a);
        let b = world.split(a, Direction::Right);
        world.split(b, Direction::Down);
        world
            .tree
            .resize_pane(a, Direction::Right, ratio(700))
            .unwrap();
        let tab = world.tree.new_tab(first, None).unwrap();
        let d = world
            .tree
            .session(first)
            .unwrap()
            .tab(tab)
            .unwrap()
            .current();
        world.shell(d);
        let second = world.tree.new_session(Some("two".to_owned())).unwrap();
        let e = world.pane_of(second, 0);
        world.shell(e);
        world.tree.focus_pane(b).unwrap();
        world
    }

    fn pane_of(&self, session: SessionId, tab: usize) -> PaneId {
        self.tree.session(session).unwrap().tabs()[tab].current()
    }

    fn shell(&mut self, pane: PaneId) {
        let cwd = "/tmp".to_owned();
        self.tree
            .start_program(pane, Program::Shell { cwd })
            .unwrap();
        let name = format!("p{}", self.named);
        self.named += 1;
        self.tree.set_pane_label(pane, Some(name)).unwrap();
    }

    fn split(&mut self, pane: PaneId, direction: Direction) -> PaneId {
        let new = self
            .tree
            .split_pane(pane, direction, PaneKind::Terminal)
            .unwrap();
        self.shell(new);
        new
    }

    /// The pane, tab and session holding the pane labelled `name`.
    fn find(&self, name: &str) -> PaneId {
        self.live()
            .into_iter()
            .find(|(label, ..)| label == name)
            .unwrap()
            .1
    }

    fn live(&self) -> Vec<(String, PaneId, TabId, SessionId)> {
        let mut live = Vec::new();
        for session in self.tree.sessions() {
            for tab in session.tabs() {
                for pane in tab.panes() {
                    live.push((
                        pane.label().unwrap().to_owned(),
                        pane.id(),
                        tab.id(),
                        session.id(),
                    ));
                }
            }
        }
        live
    }

    fn exit(&mut self, name: &str, now: Moment) {
        let (_, pane, tab, session) = self
            .live()
            .into_iter()
            .find(|(label, ..)| label == name)
            .unwrap();
        self.holds
            .record_exit(&mut self.tree, pane, 0, now)
            .unwrap();
        self.held.insert(name.to_owned(), (session, tab));
    }

    fn close_pane(&mut self, name: &str) {
        let pane = self.find(name);
        let closed = self.tree.close_pane(pane).unwrap();
        if let Some(tab) = closed.tab {
            self.forget_tab(tab);
        }
        if let Some(session) = closed.session {
            self.forget_session(session);
        }
    }

    fn close_tab(&mut self, tab: TabId) {
        let session = self
            .tree
            .sessions()
            .iter()
            .find(|session| session.tab(tab).is_some())
            .unwrap()
            .id();
        let closed = self.tree.close_tab(tab).unwrap();
        self.forget_tab(tab);
        if closed.session_now_empty {
            self.forget_session(session);
        }
    }

    fn close_session(&mut self, session: SessionId) {
        self.tree.close_session(session).unwrap();
        self.forget_session(session);
    }

    fn forget_tab(&mut self, tab: TabId) {
        self.holds.forget_tab(tab);
        self.held.retain(|_, (_, held)| *held != tab);
    }

    fn forget_session(&mut self, session: SessionId) {
        self.holds.forget_session(session);
        self.held.retain(|_, (held, _)| *held != session);
    }

    fn merged(&self, now: Moment) -> Arrangement {
        self.holds.merged(&self.tree, now)
    }
}

fn ratio(permille: u16) -> Ratio {
    Ratio::new(permille).unwrap()
}

fn panes(layout: &SavedLayout) -> Vec<&SavedPane> {
    match layout {
        SavedLayout::Pane(pane) => vec![pane],
        SavedLayout::Split { first, second, .. } => [panes(first), panes(second)].concat(),
    }
}

/// The labels in `layout`, with each split written as `(a|b)` or `(a/b)`.
fn shape(layout: &SavedLayout) -> String {
    match layout {
        SavedLayout::Pane(pane) => pane.label.clone().unwrap(),
        SavedLayout::Split {
            orientation,
            first,
            second,
            ..
        } => {
            let mark = match orientation {
                steg_sdk::Orientation::Horizontal => '|',
                steg_sdk::Orientation::Vertical => '/',
            };
            format!("({}{mark}{})", shape(first), shape(second))
        }
    }
}

fn shapes(arrangement: &Arrangement) -> Vec<Vec<String>> {
    let tabs = |session: &SavedSession| {
        let tab = |tab: &SavedTab| shape(&tab.layout);
        session.tabs.iter().map(tab).collect()
    };
    arrangement.sessions.iter().map(tabs).collect()
}

#[test]
fn a_pane_is_held_for_five_seconds_and_then_not() {
    let mut world = World::new();
    let before = world.tree.arrangement();
    world.exit("p1", at(1000));

    assert_eq!(world.merged(at(1000)), before);
    assert_eq!(world.merged(at(5999)), before);
    assert_eq!(world.holds.next_end(at(1000)), Some(at(1000).plus(HOLD)));
    assert_eq!(world.merged(at(6000)), world.tree.arrangement());
    assert_ne!(world.merged(at(6000)), before);
    assert_eq!(world.holds.next_end(at(6000)), None);
}

#[test]
fn each_hold_ends_on_its_own_time() {
    let mut world = World::new();
    world.exit("p0", at(0));
    world.exit("p1", at(3000));

    assert_eq!(world.holds.next_end(at(3000)), Some(at(5000)));
    assert_eq!(shapes(&world.merged(at(5000)))[0][0], "(p1/p2)");
    assert_eq!(world.holds.next_end(at(5000)), Some(at(8000)));
    assert_eq!(shapes(&world.merged(at(8000)))[0][0], "p2");
}

/// Every order of the elements of `items`.
fn orders(items: &[&'static str]) -> Vec<Vec<&'static str>> {
    if items.is_empty() {
        return vec![Vec::new()];
    }
    let mut all = Vec::new();
    for (index, first) in items.iter().enumerate() {
        let mut rest = items.to_vec();
        rest.remove(index);
        for mut order in orders(&rest) {
            order.insert(0, first);
            all.push(order);
        }
    }
    all
}

#[test]
fn every_order_of_exits_gives_back_the_arrangement_as_it_was() {
    let orders = orders(&["p0", "p1", "p2", "p3", "p4"]);
    assert_eq!(orders.len(), 120);
    for order in orders {
        let mut world = World::new();
        let filled = world.find("p1");
        world.tree.fill_pane(filled).unwrap();
        let before = world.tree.arrangement();
        for name in &order {
            world.exit(name, at(0));
            assert_eq!(world.merged(at(0)), before, "after {name} of {order:?}");
        }
        assert!(world.tree.sessions().is_empty());
    }
}

#[test]
fn a_split_of_the_sibling_keeps_the_held_pane_beside_it() {
    let mut world = World::new();
    world.exit("p2", at(0));
    let sibling = world.find("p1");
    world.split(sibling, Direction::Right);

    let merged = world.merged(at(0));

    assert_eq!(shapes(&merged)[0][0], "(p0|((p1/p2)|p5))");
}

#[test]
fn the_side_and_ratio_are_kept() {
    let mut world = World::new();
    world.exit("p0", at(0));

    let merged = world.merged(at(0));

    let layout = &merged.sessions[0].tabs[0].layout;
    assert_eq!(shape(layout), "(p0|(p1/p2))");
    assert!(matches!(layout, SavedLayout::Split { ratio: held, .. } if *held == ratio(700)));
}

#[test]
fn a_sibling_moved_away_leaves_the_pane_split_from_the_first_one() {
    let mut world = World::new();
    world.exit("p2", at(0));
    let sibling = world.find("p1");
    let other = world.tree.sessions()[0].tabs()[1].id();
    world
        .tree
        .move_pane_to_tab(sibling, other, Direction::Right)
        .unwrap();

    let merged = world.merged(at(0));

    assert_eq!(shapes(&merged)[0], ["(p0/p2)", "(p3|p1)"]);
}

#[test]
fn a_tab_and_session_emptied_by_a_move_come_back_where_they_were() {
    let mut world = World::new();
    let target = world.tree.sessions()[0].tabs()[0].id();
    let second = world.find("p4");
    let third = world.split(second, Direction::Right);
    world.exit("p4", at(0));
    world
        .tree
        .move_pane_to_tab(third, target, Direction::Right)
        .unwrap();
    assert_eq!(world.tree.sessions().len(), 1);

    let merged = world.merged(at(0));

    assert_eq!(shapes(&merged)[1], ["p4"]);
    assert_eq!(merged.sessions[1].label.as_deref(), Some("two"));
}

#[test]
fn a_current_choice_made_since_the_exit_stands() {
    let mut world = World::new();
    world.exit("p1", at(0));
    // Not the one the close made current, which would be no choice at all.
    let chosen = world.find("p0");
    assert_ne!(world.tree.sessions()[0].tabs()[0].current(), chosen);
    world.tree.focus_pane(chosen).unwrap();
    let other = world.tree.sessions()[0].tabs()[1].id();
    world.tree.focus_tab(other).unwrap();

    let merged = world.merged(at(0));

    let session = &merged.sessions[0];
    assert_eq!(session.current_tab, 1);
    let tab = &session.tabs[0];
    assert_eq!(
        panes(&tab.layout)[tab.current_pane].label.as_deref(),
        Some("p0")
    );
}

#[test]
fn a_tab_closed_by_a_request_drops_its_holds() {
    let mut world = World::new();
    world.exit("p0", at(0));
    let tab = world.tree.sessions()[0].tabs()[0].id();
    world.close_tab(tab);

    assert_eq!(world.merged(at(0)), world.tree.arrangement());
}

#[test]
fn a_session_closed_by_a_request_drops_its_holds_in_tabs_already_gone() {
    let mut world = World::new();
    world.exit("p3", at(0));
    let session = world.tree.sessions()[0].id();
    world.close_session(session);

    assert_eq!(world.merged(at(0)), world.tree.arrangement());
}

#[derive(Debug, Clone)]
enum Step {
    Exit(String),
    Split(String),
    Move(String, TabId),
    ClosePane(String),
    CloseTab(TabId),
    CloseSession(SessionId),
}

fn steps(world: &World) -> Vec<Step> {
    let mut steps = Vec::new();
    let tabs: Vec<TabId> = world
        .tree
        .sessions()
        .iter()
        .flat_map(|session| session.tabs())
        .map(crate::tab::Tab::id)
        .collect();
    for (name, _, tab, _) in world.live() {
        steps.push(Step::Exit(name.clone()));
        steps.push(Step::Split(name.clone()));
        steps.push(Step::ClosePane(name.clone()));
        for other in tabs.iter().filter(|other| **other != tab) {
            steps.push(Step::Move(name.clone(), *other));
        }
    }
    steps.extend(tabs.into_iter().map(Step::CloseTab));
    for session in world.tree.sessions() {
        steps.push(Step::CloseSession(session.id()));
    }
    steps
}

fn take(world: &mut World, step: &Step) {
    match step {
        Step::Exit(name) => world.exit(name, at(0)),
        Step::Split(name) => {
            let pane = world.find(name);
            world.split(pane, Direction::Down);
        }
        Step::Move(name, tab) => {
            let pane = world.find(name);
            world
                .tree
                .move_pane_to_tab(pane, *tab, Direction::Right)
                .unwrap();
        }
        Step::ClosePane(name) => world.close_pane(name),
        Step::CloseTab(tab) => world.close_tab(*tab),
        Step::CloseSession(session) => world.close_session(*session),
    }
}

/// The merge loses no pane, brings back none that a request closed and gives
/// none twice; its current and filled panes are ones it holds.
fn check(world: &World, taken: &[Step]) {
    let merged = world.merged(at(0));
    let mut got = Vec::new();
    for session in &merged.sessions {
        assert!(session.current_tab < session.tabs.len(), "{taken:?}");
        for tab in &session.tabs {
            let held = panes(&tab.layout);
            assert!(tab.current_pane < held.len(), "{taken:?}");
            assert!(
                tab.filled_pane.is_none_or(|at| at < held.len()),
                "{taken:?}"
            );
            got.extend(held.iter().map(|pane| pane.label.clone().unwrap()));
        }
    }
    let mut wanted: Vec<String> = world.live().into_iter().map(|pane| pane.0).collect();
    wanted.extend(world.held.keys().cloned());
    got.sort();
    wanted.sort();
    assert_eq!(got, wanted, "{taken:?}");
    assert_eq!(
        world.merged(at(5000)),
        world.tree.arrangement(),
        "{taken:?}"
    );
}

fn every_run(taken: &mut Vec<Step>, more: usize, runs: &mut u32) {
    let mut world = World::new();
    for step in taken.iter() {
        take(&mut world, step);
    }
    check(&world, taken);
    *runs += 1;
    if more == 0 {
        return;
    }
    for step in steps(&world) {
        taken.push(step);
        every_run(taken, more - 1, runs);
        taken.pop();
    }
}

#[test]
fn every_three_exits_splits_moves_and_closes_lose_and_bring_back_nothing() {
    let mut runs = 0;
    every_run(&mut Vec::new(), 3, &mut runs);
    assert!(runs > 10_000, "only {runs} runs");
}
