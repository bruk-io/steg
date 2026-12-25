//! How every tab is laid out and which tabs and panes are current, compared from before a change
//! to after it: the one place that says either has changed, whatever changed it (doc-14, R38).

use steg_kernel::Tree;
use steg_sdk::{Layout, PaneId, SessionId, TabId, TreeEvent};

use super::{State, broadcast};

/// Taken before a change, for [`emit_changes`] to compare with after it.
pub(super) struct Arrangement(Vec<SessionArrangement>);

struct SessionArrangement {
    id: SessionId,
    current: TabId,
    tabs: Vec<TabArrangement>,
}

struct TabArrangement {
    id: TabId,
    current: PaneId,
    layout: Layout,
    zoomed: Option<PaneId>,
}

impl Arrangement {
    pub(super) fn of(tree: &Tree) -> Self {
        let tab = |tab: &steg_kernel::Tab| TabArrangement {
            id: tab.id(),
            current: tab.current(),
            layout: tree
                .tab_layout(tab.id())
                .expect("this tab is in the tree right now")
                .clone(),
            zoomed: tab.fill(),
        };
        let session = |session: &steg_kernel::Session| SessionArrangement {
            id: session.id(),
            current: session.current_tab(),
            tabs: session.tabs().iter().map(tab).collect(),
        };
        Self(tree.sessions().iter().map(session).collect())
    }
}

/// Says which tabs that were there `before` are laid out differently, then what is newly current.
/// A tab that was not there is told of by its own `tab.created`. When a session's current tab has
/// changed, one event has the whole path, so that tab's own current pane gets no second one.
pub(super) fn emit_changes(state: &State, before: &Arrangement) {
    let now = Arrangement::of(&state.tree);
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
