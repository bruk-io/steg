//! What carries over from one server to the next
//! (`restore-layout-after-restart`): the arrangement of sessions, tabs and
//! panes, their names and each pane's folder. These types have no room for
//! an identifier, a command, a title, a status or anything a program
//! printed, so none of those can be saved.

use steg_sdk::{Colour, Layout, Orientation, PaneId, PaneKind, Program, Ratio};

use crate::label;
use crate::pane::Pane;
use crate::session::Session;
use crate::tab::Tab;
use crate::tree::Tree;

/// Every session, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Arrangement {
    /// The sessions.
    pub sessions: Vec<SavedSession>,
}

/// One session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedSession {
    /// Its lasting key ([`Session::key`]).
    pub key: u64,
    /// Its label, if it has one.
    pub label: Option<String>,
    /// Its colour.
    pub colour: Colour,
    /// The position of its current tab in `tabs`, from zero.
    pub current_tab: usize,
    /// Its tabs, in order.
    pub tabs: Vec<SavedTab>,
}

/// One tab. A pane's position in it is its place among the leaves of
/// `layout`, first child before second, from zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedTab {
    /// Its label, if it has one.
    pub label: Option<String>,
    /// Its splits, with its panes at the leaves.
    pub layout: SavedLayout,
    /// The position of its current pane.
    pub current_pane: usize,
    /// The position of the pane filling it, if one does.
    pub filled_pane: Option<usize>,
}

/// A tree of splits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedLayout {
    /// A pane.
    Pane(SavedPane),
    /// Two parts, side by side or one above the other.
    Split {
        /// The split's axis.
        orientation: Orientation,
        /// The split's ratio between the two parts.
        ratio: Ratio,
        /// The left or top part.
        first: Box<SavedLayout>,
        /// The right or bottom part.
        second: Box<SavedLayout>,
    },
}

/// One pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedPane {
    /// Its label, if it has one.
    pub label: Option<String>,
    /// Its generated name.
    pub generated_name: String,
    /// The folder its process is in, never one a program reported. `None` only for a pane
    /// that has run nothing.
    pub folder: Option<String>,
}

impl Tree {
    /// The arrangement as it is now.
    #[must_use]
    pub fn arrangement(&self) -> Arrangement {
        Arrangement {
            sessions: self.sessions().iter().map(saved_session).collect(),
        }
    }

    /// Adds the sessions of `saved`, in order, and gives their panes. Each
    /// session keeps its key. A label steg would now refuse is dropped.
    ///
    /// Every pane runs a shell, whatever ran in it before, in the folder
    /// `folder_for` gives for its saved one, and is marked restored. The
    /// caller starts the shells.
    ///
    /// # Panics
    ///
    /// Never in practice: each pane is new, so has no program yet.
    pub fn restore(
        &mut self,
        saved: &Arrangement,
        mut folder_for: impl FnMut(Option<&str>) -> String,
    ) -> Vec<PaneId> {
        let mut labels = Vec::new();
        let mut names = Vec::new();
        let mut restored = Vec::new();
        for session in &saved.sessions {
            let id = self.ids.next_session();
            let mut tabs = Vec::new();
            for tab in &session.tabs {
                let tab_id = self.ids.next_tab();
                let mut panes = Vec::new();
                let layout = self.restore_layout(&tab.layout, &mut panes);
                let ids: Vec<PaneId> = panes.iter().map(|(pane, _)| pane.id()).collect();
                for (pane, saved) in &mut panes {
                    let program = Program::Shell {
                        cwd: folder_for(saved.folder.as_deref()),
                    };
                    let tick = self.tick();
                    pane.start_program(program, tick)
                        .expect("a pane just made has no program");
                    pane.set_restored(true);
                    names.push((pane.id(), saved.generated_name.clone()));
                    if let Some(label) = &saved.label {
                        labels.push((pane.id(), label.clone()));
                    }
                }
                restored.extend(&ids);
                let current = ids.get(tab.current_pane).unwrap_or(&ids[0]);
                tabs.push(Tab::restored(
                    tab_id,
                    accepted(tab.label.as_deref()),
                    panes.into_iter().map(|(pane, _)| pane).collect(),
                    layout,
                    *current,
                    tab.filled_pane.and_then(|at| ids.get(at).copied()),
                ));
            }
            let Some(current) = tabs.get(session.current_tab).or_else(|| tabs.first()) else {
                continue;
            };
            let current = current.id();
            self.sessions.push(Session::restored(
                id,
                session.key,
                accepted(session.label.as_deref()),
                session.colour,
                tabs,
                current,
            ));
        }
        self.restore_names(names, labels);
        restored
    }

    /// The splits of `saved` with new panes at the leaves, which are added to
    /// `panes` in position order.
    fn restore_layout<'a>(
        &mut self,
        saved: &'a SavedLayout,
        panes: &mut Vec<(Pane, &'a SavedPane)>,
    ) -> Layout {
        match saved {
            SavedLayout::Pane(pane) => {
                let id = self.ids.next_pane();
                panes.push((Pane::new(id, PaneKind::Terminal), pane));
                Layout::Pane(id)
            }
            SavedLayout::Split {
                orientation,
                ratio,
                first,
                second,
            } => Layout::Split {
                orientation: *orientation,
                ratio: *ratio,
                first: Box::new(self.restore_layout(first, panes)),
                second: Box::new(self.restore_layout(second, panes)),
            },
        }
    }
}

/// The label, unless steg would now refuse it.
fn accepted(label: Option<&str>) -> Option<String> {
    label::validate(label.map(str::to_owned)).ok().flatten()
}

fn saved_session(session: &Session) -> SavedSession {
    SavedSession {
        key: session.key(),
        label: session.label().map(str::to_owned),
        colour: session.colour(),
        current_tab: session
            .tabs()
            .iter()
            .position(|tab| tab.id() == session.current_tab())
            .expect("a session holds its current tab"),
        tabs: session.tabs().iter().map(saved_tab).collect(),
    }
}

fn saved_tab(tab: &Tab) -> SavedTab {
    let position = |id| tab.panes().iter().position(|pane| pane.id() == id);
    SavedTab {
        label: tab.label().map(str::to_owned),
        layout: saved_layout(tab, tab.layout()),
        current_pane: position(tab.current()).expect("a tab holds its current pane"),
        filled_pane: tab.fill().and_then(position),
    }
}

fn saved_layout(tab: &Tab, layout: &Layout) -> SavedLayout {
    match layout {
        Layout::Pane(id) => {
            let pane = tab.pane(*id).expect("a tab holds every pane it lays out");
            SavedLayout::Pane(saved_pane(pane))
        }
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

pub(crate) fn saved_pane(pane: &Pane) -> SavedPane {
    SavedPane {
        label: pane.label().map(str::to_owned),
        generated_name: pane.generated_name().to_owned(),
        folder: pane.process_folder().map(str::to_owned),
    }
}

#[cfg(test)]
mod tests {
    use steg_sdk::{Colour, Direction, Orientation, PaneKind, Program, Ratio};

    use super::{SavedLayout, SavedPane};
    use crate::moment::Moment;
    use crate::pane::Pane;
    use crate::tree::Tree;

    /// The panes of a layout, in position order.
    fn panes(layout: &SavedLayout) -> Vec<&SavedPane> {
        match layout {
            SavedLayout::Pane(pane) => vec![pane],
            SavedLayout::Split { first, second, .. } => [panes(first), panes(second)].concat(),
        }
    }

    #[test]
    fn an_empty_tree_has_no_sessions() {
        assert!(Tree::new().arrangement().sessions.is_empty());
    }

    #[test]
    fn it_holds_the_names_colour_splits_and_current_and_filled_panes() {
        let mut tree = Tree::new();
        let session = tree.new_session(Some("work".to_owned())).unwrap();
        tree.session_mut(session).unwrap().set_colour(Colour::Green);
        let tab = tree.session(session).unwrap().current_tab();
        let left = tree.session(session).unwrap().tabs()[0].current();
        let right = tree
            .split_pane(left, Direction::Right, PaneKind::Terminal)
            .unwrap();
        tree.set_pane_label(right, Some("logs".to_owned())).unwrap();
        let ratio = Ratio::new(700).unwrap();
        tree.resize_pane(left, Direction::Right, ratio).unwrap();
        tree.fill_pane(right).unwrap();
        tree.new_tab(session, Some("second".to_owned())).unwrap();
        tree.focus_tab(tab).unwrap();

        let saved = tree.arrangement().sessions.remove(0);

        assert_eq!(saved.label.as_deref(), Some("work"));
        assert_eq!(saved.colour, Colour::Green);
        assert_eq!(saved.current_tab, 0);
        assert_eq!(saved.tabs[1].label.as_deref(), Some("second"));
        let first = &saved.tabs[0];
        assert_eq!((first.current_pane, first.filled_pane), (1, Some(1)));
        assert!(matches!(
            first.layout,
            SavedLayout::Split { orientation: Orientation::Horizontal, ratio: held, .. }
                if held == ratio
        ));
        let held = panes(&first.layout);
        assert_eq!(held[0].label, None);
        assert!(!held[0].generated_name.is_empty());
        assert_eq!(held[1].label.as_deref(), Some("logs"));
        assert!(!held[1].generated_name.is_empty(), "kept under the label");
        assert_eq!(held[1].folder, None);
    }

    #[test]
    fn a_panes_folder_is_its_processs_own_and_not_a_reported_one() {
        let mut tree = Tree::new();
        let session = tree.new_session(None).unwrap();
        let pane = tree.session(session).unwrap().tabs()[0].current();
        let folder = |tree: &Tree| {
            panes(&tree.arrangement().sessions[0].tabs[0].layout)[0]
                .folder
                .clone()
        };
        let program = Program::Command {
            argv: vec!["true".to_owned()],
            cwd: "/started".to_owned(),
        };
        tree.start_program(pane, program).unwrap();
        assert_eq!(folder(&tree).as_deref(), Some("/started"));

        tree.note_cwd(pane, "/reported".to_owned()).unwrap();
        assert_eq!(folder(&tree).as_deref(), Some("/started"));

        assert_eq!(
            tree.note_process_folder(pane, "/moved".to_owned()),
            Ok(true)
        );
        assert_eq!(
            tree.note_process_folder(pane, "/moved".to_owned()),
            Ok(false)
        );
        assert_eq!(folder(&tree).as_deref(), Some("/moved"));

        let now = Moment::new(std::time::Duration::ZERO);
        tree.record_exit(pane, 0, now).unwrap();
        assert_eq!(folder(&tree).as_deref(), Some("/moved"));
        tree.restart_program(pane).unwrap();
        assert_eq!(folder(&tree).as_deref(), Some("/started"));
    }

    #[test]
    fn each_session_has_its_own_key_and_keeps_it() {
        let mut tree = Tree::new();
        tree.new_session(None).unwrap();
        let first = tree.arrangement().sessions[0].key;
        tree.new_session(None).unwrap();

        let saved = tree.arrangement();

        assert_eq!(saved.sessions[0].key, first);
        assert_ne!(saved.sessions[1].key, first);
    }

    /// Splits with unequal ratios, three tabs, labels, a colour, a current tab
    /// and pane and a filled pane.
    fn arranged() -> Tree {
        let mut tree = Tree::new();
        let session = tree.new_session(Some("work".to_owned())).unwrap();
        tree.session_mut(session).unwrap().set_colour(Colour::Pink);
        let left = tree.session(session).unwrap().tabs()[0].current();
        let right = tree
            .split_pane(left, Direction::Right, PaneKind::Terminal)
            .unwrap();
        let below = tree
            .split_pane(right, Direction::Down, PaneKind::Terminal)
            .unwrap();
        tree.resize_pane(left, Direction::Right, Ratio::new(700).unwrap())
            .unwrap();
        tree.resize_pane(right, Direction::Down, Ratio::new(250).unwrap())
            .unwrap();
        tree.set_pane_label(below, Some("logs".to_owned())).unwrap();
        tree.fill_pane(right).unwrap();
        let second = tree.new_tab(session, Some("second".to_owned())).unwrap();
        tree.new_tab(session, None).unwrap();
        tree.focus_tab(second).unwrap();
        tree.new_session(None).unwrap();
        let panes: Vec<_> = tree.all_panes().map(Pane::id).collect();
        for pane in panes {
            let program = Program::Shell {
                cwd: "/tmp".to_owned(),
            };
            tree.start_program(pane, program).unwrap();
        }
        tree
    }

    fn saved_folder(folder: Option<&str>) -> String {
        folder.unwrap_or("/home").to_owned()
    }

    #[test]
    fn a_restored_tree_has_the_same_arrangement_with_every_pane_marked() {
        let saved = arranged().arrangement();
        let mut tree = Tree::new();

        let panes = tree.restore(&saved, saved_folder);

        assert_eq!(tree.arrangement(), saved);
        assert_eq!(panes.len(), 6);
        for pane in tree.all_panes() {
            assert!(pane.restored());
            assert!(matches!(pane.program(), Some(Program::Shell { .. })));
        }
    }

    #[test]
    fn a_name_or_label_steg_would_refuse_is_dropped_and_the_rest_restored() {
        let mut saved = arranged().arrangement();
        saved.sessions[0].label = Some("a/b".to_owned());
        saved.sessions[0].tabs[1].label = Some("123".to_owned());
        let SavedLayout::Split { first, second, .. } = &mut saved.sessions[0].tabs[0].layout else {
            panic!("a split");
        };
        let SavedLayout::Pane(left) = first.as_mut() else {
            panic!("a pane");
        };
        left.label = Some("@left".to_owned());
        let taken = left.generated_name.clone();
        let SavedLayout::Split { first: right, .. } = second.as_mut() else {
            panic!("a split");
        };
        let SavedLayout::Pane(right) = right.as_mut() else {
            panic!("a pane");
        };
        right.label = Some(taken.to_uppercase());
        right.generated_name = taken.clone();
        let mut tree = Tree::new();

        tree.restore(&saved, saved_folder);

        let restored = tree.arrangement();
        let session = &restored.sessions[0];
        assert_eq!(session.label, None);
        assert_eq!(session.tabs[1].label, None);
        let held = panes(&session.tabs[0].layout);
        assert_eq!(held[0].label, None);
        assert_eq!(held[0].generated_name, taken);
        assert_eq!(held[1].label, None);
        assert_ne!(held[1].generated_name, taken);
        assert!(!held[1].generated_name.is_empty());
        assert_eq!(held[2].label.as_deref(), Some("logs"));
    }
}
