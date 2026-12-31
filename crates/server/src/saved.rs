//! The saved layout: the file a stopping server writes its arrangement to,
//! and its format.
//!
//! One JSON object with a format number. A tab's splits are a flat list, each
//! split before its two parts, so that a deep layout is not deep JSON, which
//! the parser would refuse.

use std::path::{Path, PathBuf};

use steg_kernel::{Arrangement, SavedLayout};
use steg_kernel::{SavedPane, SavedSession, SavedTab};
use steg_sdk::{Colour, Orientation, Ratio};

use serde_json::{Value, json};

use crate::state_dir::{self, StateDir};

/// The format written. A later one adds a reader for this one (R21).
const FORMAT: u64 = 1;

/// The most splits one inside another that are read. A pane needs a
/// pseudo-terminal and macOS gives at most 999, so a file past this is damage,
/// and reading it would overflow the stack.
const MAX_DEPTH: usize = 1024;

/// The layout file of the server on one socket.
#[derive(Debug, Clone)]
pub(crate) struct LayoutFile {
    folder: PathBuf,
    name: String,
}

impl LayoutFile {
    /// The file in `folder` of the server on `socket`, so that servers on
    /// different sockets never share one.
    pub(crate) fn new(folder: &Path, socket: &Path, default_socket: &Path) -> Self {
        let stem = steg_sdk::socket_file_stem("layout", socket, default_socket);
        Self {
            folder: folder.to_path_buf(),
            name: format!("{stem}.json"),
        }
    }

    /// Replaces the file with `arrangement`.
    pub(crate) fn save(&self, arrangement: &Arrangement) -> Result<(), state_dir::Error> {
        StateDir::open(&self.folder)?.write(&self.name, &encode(arrangement))
    }

    /// What is in the file, or `None` when there is no file.
    pub(crate) fn load(&self) -> Result<Option<Loaded>, LoadError> {
        let read = StateDir::open(&self.folder).and_then(|dir| dir.read(&self.name));
        let Some(bytes) = read.map_err(LoadError::Unreadable)? else {
            return Ok(None);
        };
        let arrangement = decode(&bytes)?;
        Ok(Some(Loaded { bytes, arrangement }))
    }

    /// Where the file is.
    pub(crate) fn path(&self) -> PathBuf {
        self.folder.join(&self.name)
    }

    /// Writes `bytes`, as read from the file, to the restored copy, over an
    /// earlier one.
    pub(crate) fn keep_restored(&self, bytes: &[u8]) -> Result<(), state_dir::Error> {
        StateDir::open(&self.folder)?.write(&self.copy_name("restored"), bytes)
    }

    /// Renames the file to the unreadable copy, over an earlier one, and says
    /// where that is.
    pub(crate) fn set_aside(&self) -> Result<PathBuf, state_dir::Error> {
        let copy = self.copy_name("unreadable");
        StateDir::open(&self.folder)?.rename(&self.name, &copy)?;
        Ok(self.folder.join(copy))
    }

    /// The name of the one copy of a kind. The kind comes last, so that a copy
    /// is never taken for a socket's layout file.
    fn copy_name(&self, kind: &str) -> String {
        format!("{}.{kind}", self.name)
    }
}

/// A layout file that was read.
#[derive(Debug)]
pub(crate) struct Loaded {
    /// The file byte for byte.
    pub(crate) bytes: Vec<u8>,
    pub(crate) arrangement: Arrangement,
}

/// Why a saved layout was not read.
#[derive(Debug)]
pub(crate) enum LoadError {
    /// Refused, or the system would not read it. The file is not to be touched.
    Unreadable(state_dir::Error),
    /// Damaged or cut short.
    Damaged,
    /// Of a format this build does not know.
    UnknownFormat,
}

fn encode(arrangement: &Arrangement) -> Vec<u8> {
    let sessions: Vec<Value> = arrangement
        .sessions
        .iter()
        .map(|session| {
            let tabs: Vec<Value> = session
                .tabs
                .iter()
                .map(|tab| {
                    let mut layout = Vec::new();
                    encode_layout(&tab.layout, &mut layout);
                    json!({
                        "label": tab.label,
                        "current_pane": tab.current_pane,
                        "filled_pane": tab.filled_pane,
                        "layout": layout,
                    })
                })
                .collect();
            json!({
                "key": session.key,
                "label": session.label,
                "colour": colour_word(session.colour),
                "current_tab": session.current_tab,
                "tabs": tabs,
            })
        })
        .collect();
    json!({ "format": FORMAT, "sessions": sessions })
        .to_string()
        .into_bytes()
}

fn encode_layout(layout: &SavedLayout, into: &mut Vec<Value>) {
    match layout {
        SavedLayout::Pane(pane) => into.push(json!({
            "label": pane.label,
            "name": pane.generated_name,
            "folder": pane.folder,
        })),
        SavedLayout::Split {
            orientation,
            ratio,
            first,
            second,
        } => {
            into.push(json!({
                "split": orientation_word(*orientation),
                "ratio": ratio.permille(),
            }));
            encode_layout(first, into);
            encode_layout(second, into);
        }
    }
}

fn colour_word(colour: Colour) -> &'static str {
    match colour {
        Colour::Violet => "violet",
        Colour::Pink => "pink",
        Colour::Orange => "orange",
        Colour::Blue => "blue",
        Colour::Green => "green",
    }
}

fn orientation_word(orientation: Orientation) -> &'static str {
    match orientation {
        Orientation::Horizontal => "horizontal",
        Orientation::Vertical => "vertical",
    }
}

fn decode(bytes: &[u8]) -> Result<Arrangement, LoadError> {
    let file: Value = serde_json::from_slice(bytes).map_err(|_| LoadError::Damaged)?;
    match file["format"].as_u64() {
        Some(FORMAT) => decode_sessions(&file["sessions"]).ok_or(LoadError::Damaged),
        Some(_) => Err(LoadError::UnknownFormat),
        None => Err(LoadError::Damaged),
    }
}

fn decode_sessions(sessions: &Value) -> Option<Arrangement> {
    let sessions = sessions
        .as_array()?
        .iter()
        .map(|session| {
            let tabs = session["tabs"]
                .as_array()?
                .iter()
                .map(decode_tab)
                .collect::<Option<Vec<_>>>()?;
            Some(SavedSession {
                key: session["key"].as_u64()?,
                label: optional_text(&session["label"])?,
                colour: Colour::ALL
                    .into_iter()
                    .find(|colour| session["colour"] == colour_word(*colour))?,
                current_tab: position(&session["current_tab"], tabs.len())?,
                tabs,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Arrangement { sessions })
}

fn decode_tab(tab: &Value) -> Option<SavedTab> {
    let mut nodes = tab["layout"].as_array()?.iter();
    let mut panes = 0;
    let layout = decode_layout(&mut nodes, &mut panes, 0)?;
    if nodes.next().is_some() {
        return None;
    }
    let filled = &tab["filled_pane"];
    let filled_pane = if filled.is_null() {
        None
    } else {
        Some(position(filled, panes)?)
    };
    Some(SavedTab {
        label: optional_text(&tab["label"])?,
        layout,
        current_pane: position(&tab["current_pane"], panes)?,
        filled_pane,
    })
}

/// Reads one layout off `nodes`, adding its panes to `panes`.
fn decode_layout<'a>(
    nodes: &mut impl Iterator<Item = &'a Value>,
    panes: &mut usize,
    depth: usize,
) -> Option<SavedLayout> {
    let node = nodes.next()?;
    let Some(split) = node.get("split") else {
        *panes += 1;
        return Some(SavedLayout::Pane(SavedPane {
            label: optional_text(&node["label"])?,
            generated_name: node["name"].as_str()?.to_owned(),
            folder: optional_text(&node["folder"])?,
        }));
    };
    if depth == MAX_DEPTH {
        return None;
    }
    let orientation = [Orientation::Horizontal, Orientation::Vertical]
        .into_iter()
        .find(|orientation| *split == orientation_word(*orientation))?;
    let ratio = Ratio::new(u16::try_from(node["ratio"].as_u64()?).ok()?)?;
    Some(SavedLayout::Split {
        orientation,
        ratio,
        first: Box::new(decode_layout(nodes, panes, depth + 1)?),
        second: Box::new(decode_layout(nodes, panes, depth + 1)?),
    })
}

/// A string or a null; anything else is damage.
fn optional_text(value: &Value) -> Option<Option<String>> {
    if value.is_null() {
        return Some(None);
    }
    value.as_str().map(|text| Some(text.to_owned()))
}

/// A position among `len` things.
fn position(value: &Value, len: usize) -> Option<usize> {
    usize::try_from(value.as_u64()?)
        .ok()
        .filter(|position| *position < len)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use steg_kernel::{Arrangement, SavedLayout, SavedPane, SavedSession, SavedTab, Tree};
    use steg_sdk::{Colour, Direction, Orientation, PaneKind, Ratio};

    use super::{LayoutFile, LoadError, decode, encode};
    use crate::test_support::ScopedTempDir;

    /// A layout as format 1 wrote it. Never edited: a later format reads it
    /// as it is (R21).
    const FORMAT_1: &str = include_str!("../tests/fixtures/layout-format-1.json");

    fn pane(label: Option<&str>, name: &str, folder: Option<&str>) -> Box<SavedLayout> {
        Box::new(SavedLayout::Pane(SavedPane {
            label: label.map(str::to_owned),
            generated_name: name.to_owned(),
            folder: folder.map(str::to_owned),
        }))
    }

    fn format_1_arrangement() -> Arrangement {
        let below = Box::new(SavedLayout::Split {
            orientation: Orientation::Vertical,
            ratio: Ratio::new(250).unwrap(),
            first: pane(Some("logs"), "brisk-heron", Some("/tmp/project")),
            second: pane(None, "mellow-wren", None),
        });
        let tab = SavedTab {
            label: Some("edit".to_owned()),
            layout: SavedLayout::Split {
                orientation: Orientation::Horizontal,
                ratio: Ratio::new(700).unwrap(),
                first: pane(None, "quiet-otter", None),
                second: below,
            },
            current_pane: 1,
            filled_pane: Some(2),
        };
        let other = SavedTab {
            label: None,
            layout: *pane(None, "plucky-lynx", None),
            current_pane: 0,
            filled_pane: None,
        };
        Arrangement {
            sessions: vec![SavedSession {
                key: u64::MAX,
                label: Some("work".to_owned()),
                colour: Colour::Green,
                current_tab: 1,
                tabs: vec![tab, other],
            }],
        }
    }

    #[test]
    fn the_format_1_fixture_loads() {
        assert_eq!(decode(FORMAT_1.as_bytes()).unwrap(), format_1_arrangement());
    }

    #[test]
    fn saving_then_loading_gives_the_same_arrangement() {
        let temp = ScopedTempDir::new("saved-layout");
        let socket = Path::new("/tmp/steg.sock");
        let file = LayoutFile::new(&temp.path().join("steg"), socket, socket);
        assert!(file.load().unwrap().is_none());
        let loaded = || file.load().unwrap().map(|loaded| loaded.arrangement);

        file.save(&format_1_arrangement()).unwrap();

        assert_eq!(loaded(), Some(format_1_arrangement()));
    }

    #[test]
    fn a_layout_split_many_times_over_still_loads() {
        let mut tree = Tree::new();
        let session = tree.new_session(None).unwrap();
        let mut pane = tree.session(session).unwrap().tabs()[0].current();
        for _ in 0..200 {
            pane = tree
                .split_pane(pane, Direction::Right, PaneKind::Terminal)
                .unwrap();
        }

        let saved = tree.arrangement();

        assert_eq!(decode(&encode(&saved)).unwrap(), saved);
    }

    #[test]
    fn a_file_cut_short_or_out_of_range_is_damaged() {
        let cut = &FORMAT_1.as_bytes()[..FORMAT_1.len() / 2];
        assert!(matches!(decode(cut), Err(LoadError::Damaged)));
        let out_of_range = FORMAT_1.replace("\"current_tab\":1", "\"current_tab\":2");
        assert_ne!(out_of_range, FORMAT_1);
        assert!(matches!(
            decode(out_of_range.as_bytes()),
            Err(LoadError::Damaged)
        ));
    }

    #[test]
    fn splits_nested_past_the_limit_are_damage() {
        let split = r#"{"split":"vertical","ratio":500},"#;
        let pane = r#"{"label":null,"name":"a","folder":null}"#;
        let file = format!(
            r#"{{"format":1,"sessions":[{{"key":1,"label":null,"colour":"green","current_tab":0,"tabs":[{{"label":null,"current_pane":0,"filled_pane":null,"layout":[{}{}]}}]}}]}}"#,
            split.repeat(100_000),
            vec![pane; 100_001].join(","),
        );

        assert!(matches!(decode(file.as_bytes()), Err(LoadError::Damaged)));
    }

    #[test]
    fn a_later_format_is_not_read() {
        assert!(matches!(
            decode(br#"{"format":2,"sessions":[]}"#),
            Err(LoadError::UnknownFormat)
        ));
    }

    #[test]
    fn each_socket_has_its_own_file() {
        let folder = Path::new("/state");
        let default = Path::new("/tmp/steg.sock");
        let own = LayoutFile::new(folder, default, default);
        let other = LayoutFile::new(folder, Path::new("/tmp/other.sock"), default);

        assert_eq!(own.name, "layout.json");
        assert_ne!(other.name, own.name);
    }
}
