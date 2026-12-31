//! Panes held in the saved layout after their program ended them
//! (`restore-layout-after-restart` R4, R5).
//!
//! A shutdown may end the shells before it ends the server, and each shell's
//! end closes its pane. So the layout that is saved keeps such a pane for
//! [`HOLD`], with the arrangement of its tab as it was. The live tree is not
//! touched: [`Holds::merged`] puts the held panes back into a copy of it.
//! Times are passed in.

use std::time::Duration;

use steg_sdk::{Layout, Orientation, PaneId, Ratio, SessionId, TabId};

use crate::error::Error;
use crate::moment::Moment;
use crate::restore::{Arrangement, SavedLayout, SavedPane, SavedSession, SavedTab, saved_pane};
use crate::session::Session;
use crate::tab::{SPLIT_RATIO, Tab};
use crate::tree::{ExitOutcome, Tree};

/// How long a pane closed by its program ending stays in the saved layout.
pub const HOLD: Duration = Duration::from_secs(5);

/// The panes being held, the longest closed first.
#[derive(Debug, Default)]
pub struct Holds {
    held: Vec<Held>,
}

/// One pane that closed, and its surroundings from just before it did.
#[derive(Debug)]
struct Held {
    until: Moment,
    pane: PaneId,
    /// Its session as it was, with no tabs.
    session: Sess,
    session_position: usize,
    /// Its tab as it was, the pane included.
    tab: Page,
    tab_position: usize,
    /// What became current when the pane closed. `None` when its tab, or its
    /// session, went with it. A current choice is put back only while it is
    /// still the one the close left, so that a later choice stands.
    current_pane_after: Option<PaneId>,
    current_tab_after: Option<TabId>,
}

/// A session with the identifiers that the saved form leaves out.
#[derive(Debug, Clone)]
struct Sess {
    id: SessionId,
    key: u64,
    label: Option<String>,
    colour: steg_sdk::Colour,
    current_tab: TabId,
    tabs: Vec<Page>,
}

/// A tab with the identifiers that the saved form leaves out.
#[derive(Debug, Clone)]
struct Page {
    id: TabId,
    label: Option<String>,
    layout: Layout,
    panes: Vec<(PaneId, SavedPane)>,
    current: PaneId,
    fill: Option<PaneId>,
}

fn page(tab: &Tab) -> Page {
    Page {
        id: tab.id(),
        label: tab.label().map(str::to_owned),
        layout: tab.layout().clone(),
        panes: tab
            .panes()
            .iter()
            .map(|pane| (pane.id(), saved_pane(pane)))
            .collect(),
        current: tab.current(),
        fill: tab.fill(),
    }
}

/// `session` with no tabs.
fn sess(session: &Session) -> Sess {
    Sess {
        id: session.id(),
        key: session.key(),
        label: session.label().map(str::to_owned),
        colour: session.colour(),
        current_tab: session.current_tab(),
        tabs: Vec::new(),
    }
}

impl Holds {
    /// [`Tree::record_exit`], holding the pane if the exit closes it.
    ///
    /// # Errors
    ///
    /// Those of [`Tree::record_exit`].
    pub fn record_exit(
        &mut self,
        tree: &mut Tree,
        pane: PaneId,
        exit_code: i32,
        now: Moment,
    ) -> Result<ExitOutcome, Error> {
        self.held.retain(|held| now < held.until);
        let before = surroundings(tree, pane);
        let outcome = tree.record_exit(pane, exit_code, now)?;
        if matches!(outcome, ExitOutcome::Closed(_))
            && let Some((session, session_position, tab, tab_position)) = before
        {
            let live = tree.session(session.id);
            self.held.push(Held {
                until: now.plus(HOLD),
                pane,
                current_pane_after: live.and_then(|live| live.tab(tab.id)).map(Tab::current),
                current_tab_after: live.map(Session::current_tab),
                session,
                session_position,
                tab,
                tab_position,
            });
        }
        Ok(outcome)
    }

    /// Drops the panes held for a tab that a request has closed.
    pub fn forget_tab(&mut self, tab: TabId) {
        self.held.retain(|held| held.tab.id != tab);
    }

    /// Drops the panes held for a session that a request has closed.
    pub fn forget_session(&mut self, session: SessionId) {
        self.held.retain(|held| held.session.id != session);
    }

    /// When the next hold after `now` ends, which is when [`Holds::merged`]
    /// next gives something else with the tree unchanged.
    #[must_use]
    pub fn next_end(&self, now: Moment) -> Option<Moment> {
        self.held
            .iter()
            .map(|held| held.until)
            .filter(|until| now < *until)
            .min()
    }

    /// The arrangement of `tree` with the panes still held at `now` put back.
    #[must_use]
    pub fn merged(&self, tree: &Tree, now: Moment) -> Arrangement {
        let mut sessions: Vec<Sess> = tree
            .sessions()
            .iter()
            .map(|session| Sess {
                tabs: session.tabs().iter().map(page).collect(),
                ..sess(session)
            })
            .collect();
        // The last closed first: each was recorded among those closed after
        // it, so they are undone in the reverse of the order they closed.
        for held in self.held.iter().rev().filter(|held| now < held.until) {
            put_back(&mut sessions, held);
        }
        Arrangement {
            sessions: sessions.into_iter().map(saved_session).collect(),
        }
    }
}

/// The session and tab holding `pane`, each with its position.
fn surroundings(tree: &Tree, pane: PaneId) -> Option<(Sess, usize, Page, usize)> {
    tree.sessions()
        .iter()
        .enumerate()
        .find_map(|(session_position, session)| {
            let (tab_position, tab) = session
                .tabs()
                .iter()
                .enumerate()
                .find(|(_, tab)| tab.pane(pane).is_some())?;
            Some((sess(session), session_position, page(tab), tab_position))
        })
}

fn put_back(sessions: &mut Vec<Sess>, held: &Held) {
    let Some(pane) = held.tab.panes.iter().find(|(id, _)| *id == held.pane) else {
        return;
    };
    let at = sessions
        .iter()
        .position(|session| session.id == held.session.id)
        .unwrap_or_else(|| {
            let at = held.session_position.min(sessions.len());
            sessions.insert(at, held.session.clone());
            at
        });
    let session = &mut sessions[at];
    let tab_at = session.tabs.iter().position(|tab| tab.id == held.tab.id);
    match tab_at {
        Some(tab_at) => insert(&mut session.tabs[tab_at], held, pane.clone()),
        // The tab went, with this pane or by a move since: it comes back
        // with this pane alone, and the others put back join it.
        None => session.tabs.insert(
            held.tab_position.min(session.tabs.len()),
            Page {
                id: held.tab.id,
                label: held.tab.label.clone(),
                layout: Layout::Pane(held.pane),
                panes: vec![pane.clone()],
                current: held.pane,
                fill: held.tab.fill.filter(|fill| *fill == held.pane),
            },
        ),
    }
    let unchanged = held
        .current_tab_after
        .is_none_or(|after| after == session.current_tab);
    let was = held.session.current_tab;
    // A session just put back holds only this tab, whatever was current in it.
    if !session.tabs.iter().any(|tab| tab.id == session.current_tab) {
        session.current_tab = held.tab.id;
    }
    if unchanged && session.tabs.iter().any(|tab| tab.id == was) {
        session.current_tab = was;
    }
}

/// Puts `pane` back into a tab that is still there.
fn insert(tab: &mut Page, held: &Held, pane: (PaneId, SavedPane)) {
    let was = &held.tab;
    let (orientation, ratio, pane_first, sibling) = parent_split(&was.layout, held.pane)
        // A pane alone in its tab takes the tab with it, so this is not met.
        .unwrap_or_else(|| (Orientation::Horizontal, SPLIT_RATIO, false, vec![]));
    let survivors: Vec<PaneId> = sibling
        .into_iter()
        .filter(|id| tab.panes.iter().any(|(held, _)| held == id))
        .collect();
    let beside = if survivors.is_empty() {
        first_leaf(&mut tab.layout)
    } else {
        covering(&mut tab.layout, &survivors)
    };
    let kept = Box::new(beside.clone());
    let back = Box::new(Layout::Pane(held.pane));
    let (first, second) = if pane_first {
        (back, kept)
    } else {
        (kept, back)
    };
    *beside = Layout::Split {
        orientation,
        ratio,
        first,
        second,
    };

    let unchanged = held.current_pane_after == Some(tab.current);
    tab.panes.push(pane);
    if unchanged {
        tab.current = was.current;
        if !tab.panes.iter().any(|(id, _)| *id == tab.current) {
            tab.current = held.pane;
        }
        if tab.fill.is_none() {
            tab.fill = was
                .fill
                .filter(|fill| tab.panes.iter().any(|(id, _)| id == fill));
        }
    }
}

/// The split directly above `pane`: its axis, its ratio, whether `pane` is its
/// first part, and the panes of its other part.
fn parent_split(layout: &Layout, pane: PaneId) -> Option<(Orientation, Ratio, bool, Vec<PaneId>)> {
    let Layout::Split {
        orientation,
        ratio,
        first,
        second,
    } = layout
    else {
        return None;
    };
    let leaf = Layout::Pane(pane);
    if **first == leaf {
        Some((*orientation, *ratio, true, leaves(second)))
    } else if **second == leaf {
        Some((*orientation, *ratio, false, leaves(first)))
    } else {
        parent_split(first, pane).or_else(|| parent_split(second, pane))
    }
}

/// The panes of `layout`, first part before second.
fn leaves(layout: &Layout) -> Vec<PaneId> {
    match layout {
        Layout::Pane(pane) => vec![*pane],
        Layout::Split { first, second, .. } => [leaves(first), leaves(second)].concat(),
    }
}

fn first_leaf(layout: &mut Layout) -> &mut Layout {
    if matches!(layout, Layout::Pane(_)) {
        return layout;
    }
    let Layout::Split { first, .. } = layout else {
        unreachable!("a layout is a pane or a split")
    };
    first_leaf(first)
}

/// The smallest part of `layout` holding all of `panes`.
fn covering<'a>(layout: &'a mut Layout, panes: &[PaneId]) -> &'a mut Layout {
    let holds_all = |part: &Layout| {
        let held = leaves(part);
        panes.iter().all(|pane| held.contains(pane))
    };
    let side = match layout {
        Layout::Split { first, .. } if holds_all(first) => Some(true),
        Layout::Split { second, .. } if holds_all(second) => Some(false),
        Layout::Pane(_) | Layout::Split { .. } => None,
    };
    match (side, layout) {
        (Some(true), Layout::Split { first, .. }) => covering(first, panes),
        (Some(false), Layout::Split { second, .. }) => covering(second, panes),
        (_, layout) => layout,
    }
}

fn saved_session(session: Sess) -> SavedSession {
    SavedSession {
        key: session.key,
        label: session.label,
        colour: session.colour,
        current_tab: session
            .tabs
            .iter()
            .position(|tab| tab.id == session.current_tab)
            .expect("a session holds its current tab"),
        tabs: session.tabs.iter().map(saved_tab).collect(),
    }
}

fn saved_tab(tab: &Page) -> SavedTab {
    let order = leaves(&tab.layout);
    let position = |id| order.iter().position(|pane| *pane == id);
    SavedTab {
        label: tab.label.clone(),
        layout: saved_layout(tab, &tab.layout),
        current_pane: position(tab.current).expect("a tab holds its current pane"),
        filled_pane: tab.fill.and_then(position),
    }
}

fn saved_layout(tab: &Page, layout: &Layout) -> SavedLayout {
    match layout {
        Layout::Pane(id) => SavedLayout::Pane(
            tab.panes
                .iter()
                .find(|(pane, _)| pane == id)
                .map(|(_, saved)| saved.clone())
                .expect("a tab holds every pane it lays out"),
        ),
        Layout::Split {
            orientation,
            ratio,
            first,
            second,
        } => SavedLayout::Split {
            orientation: *orientation,
            ratio: *ratio,
            first: Box::new(saved_layout(tab, first)),
            second: Box::new(saved_layout(tab, second)),
        },
    }
}

#[cfg(test)]
#[path = "held_tests.rs"]
mod tests;
