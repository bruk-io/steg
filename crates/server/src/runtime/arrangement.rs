//! How every tab is laid out, which tabs and panes are current, and what sessions, tabs and panes
//! are called and in what order, compared from before a change to after it: the one place that says
//! any of it has changed, whatever changed it (doc-14, R38).

use steg_kernel::Tree;
use steg_sdk::{Colour, Layout, PaneId, SessionId, TabId, TreeEvent};

use super::{State, broadcast};

/// Taken before a change, for [`emit_changes`] to compare with after it.
pub(super) struct Arrangement(Vec<SessionArrangement>);

struct SessionArrangement {
    id: SessionId,
    label: Option<String>,
    colour: Colour,
    current: TabId,
    tabs: Vec<TabArrangement>,
}

struct TabArrangement {
    id: TabId,
    label: Option<String>,
    current: PaneId,
    layout: Layout,
    zoomed: Option<PaneId>,
    panes: Vec<PaneNaming>,
}

impl SessionArrangement {
    /// Whether both hold the same tabs, in whatever order.
    fn has_the_tabs_of(&self, other: &Self) -> bool {
        self.tabs.len() == other.tabs.len()
            && self
                .tabs
                .iter()
                .all(|tab| other.tabs.iter().any(|was| was.id == tab.id))
    }
}

struct PaneNaming {
    id: PaneId,
    label: Option<String>,
    name: String,
}

impl Arrangement {
    pub(super) fn of(tree: &Tree) -> Self {
        let pane = |pane: &steg_kernel::Pane| PaneNaming {
            id: pane.id(),
            label: pane.label().map(str::to_owned),
            name: pane.name().to_owned(),
        };
        let tab = |tab: &steg_kernel::Tab| TabArrangement {
            id: tab.id(),
            label: tab.label().map(str::to_owned),
            current: tab.current(),
            layout: tree
                .tab_layout(tab.id())
                .expect("this tab is in the tree right now")
                .clone(),
            zoomed: tab.fill(),
            panes: tab.panes().iter().map(pane).collect(),
        };
        let session = |session: &steg_kernel::Session| SessionArrangement {
            id: session.id(),
            label: session.label().map(str::to_owned),
            colour: session.colour(),
            current: session.current_tab(),
            tabs: session.tabs().iter().map(tab).collect(),
        };
        Self(tree.sessions().iter().map(session).collect())
    }

    /// The current pane and the filled one of `tab`, if it was there.
    pub(super) fn current_and_fill(&self, tab: TabId) -> Option<(PaneId, Option<PaneId>)> {
        self.0
            .iter()
            .flat_map(|session| &session.tabs)
            .find(|held| held.id == tab)
            .map(|held| (held.current, held.zoomed))
    }

    /// Whether both hold the same sessions, in whatever order.
    fn has_the_sessions_of(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self
                .0
                .iter()
                .all(|session| other.0.iter().any(|was| was.id == session.id))
    }
}

/// Says which tabs that were there `before` are laid out differently, then what is newly current.
/// A tab that was not there is told of by its own `tab.created`. When a session's current tab has
/// changed, one event has the whole path, so that tab's own current pane gets no second one.
pub(super) fn emit_changes(state: &State, before: &Arrangement) {
    let now = Arrangement::of(&state.tree);
    emit_session_changes(state, before, &now);
    emit_tab_changes(state, before, &now);
    emit_pane_changes(state, before, &now);
    let tab_before = |id| {
        before
            .0
            .iter()
            .flat_map(|session| &session.tabs)
            .find(|tab| tab.id == id)
    };
    emit_layout_changes(state, before, &now);
    for session in &now.0 {
        let was = before.0.iter().find(|was| was.id == session.id);
        let has_moved = was.is_none_or(|was| was.current != session.current);
        for tab in &session.tabs {
            let event = if has_moved && tab.id == session.current {
                TreeEvent::TabFocused {
                    session: session.id,
                    tab: tab.id,
                    pane: tab.current,
                }
            } else if tab_before(tab.id).is_some_and(|was| was.current != tab.current) {
                TreeEvent::PaneFocused {
                    session: session.id,
                    tab: tab.id,
                    pane: tab.current,
                }
            } else {
                continue;
            };
            broadcast(state, &event, session.id);
        }
    }
}

/// Says which tabs that were there `before` are laid out or filled differently.
pub(super) fn emit_layout_changes(state: &State, before: &Arrangement, now: &Arrangement) {
    let tab_before = |id| {
        before
            .0
            .iter()
            .flat_map(|session| &session.tabs)
            .find(|tab| tab.id == id)
    };
    for session in &now.0 {
        for tab in &session.tabs {
            if tab_before(tab.id)
                .is_some_and(|was| was.layout != tab.layout || was.zoomed != tab.zoomed)
            {
                let event = TreeEvent::TabLayoutChanged {
                    tab: tab.id,
                    layout: tab.layout.clone(),
                    zoomed: tab.zoomed,
                };
                broadcast(state, &event, session.id);
            }
        }
    }
}

/// Says which sessions have another label, colour or place. Only a move gives a session another
/// place to tell of: one that shifts because another was made or closed is told of by that.
fn emit_session_changes(state: &State, before: &Arrangement, now: &Arrangement) {
    let may_have_moved = now.has_the_sessions_of(before);
    for (index, session) in now.0.iter().enumerate() {
        let Some(was_at) = before.0.iter().position(|was| was.id == session.id) else {
            continue;
        };
        let was = &before.0[was_at];
        if was.label == session.label
            && was.colour == session.colour
            && (was_at == index || !may_have_moved)
        {
            continue;
        }
        let event = TreeEvent::SessionChanged {
            id: session.id,
            label: session.label.clone(),
            colour: session.colour,
            position: Some(index + 1),
        };
        broadcast(state, &event, session.id);
    }
}

/// Says which tabs that were there `before` have another label or place. As with sessions, only a
/// move gives a tab another place to tell of: one that shifts because another tab of its session
/// was made or closed is told of by that.
fn emit_tab_changes(state: &State, before: &Arrangement, now: &Arrangement) {
    for session in &now.0 {
        let Some(was) = before.0.iter().find(|was| was.id == session.id) else {
            continue;
        };
        let may_have_moved = session.has_the_tabs_of(was);
        for (index, tab) in session.tabs.iter().enumerate() {
            let Some(was_at) = was.tabs.iter().position(|was| was.id == tab.id) else {
                continue;
            };
            if was.tabs[was_at].label == tab.label && (was_at == index || !may_have_moved) {
                continue;
            }
            let event = TreeEvent::TabChanged {
                id: tab.id,
                label: tab.label.clone(),
                position: index + 1,
            };
            broadcast(state, &event, session.id);
        }
    }
}

/// Says which panes that were there `before` have another label.
fn emit_pane_changes(state: &State, before: &Arrangement, now: &Arrangement) {
    let pane_before = |id| {
        before
            .0
            .iter()
            .flat_map(|session| &session.tabs)
            .flat_map(|tab| &tab.panes)
            .find(|pane| pane.id == id)
    };
    for session in &now.0 {
        for pane in session.tabs.iter().flat_map(|tab| &tab.panes) {
            if pane_before(pane.id).is_some_and(|was| was.label != pane.label) {
                let event = TreeEvent::PaneChanged {
                    id: pane.id,
                    label: pane.label.clone(),
                    name: pane.name.clone(),
                };
                broadcast(state, &event, session.id);
            }
        }
    }
}
