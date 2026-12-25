//! Hot exit: remembers the open folder and tabs, including unsaved text, so
//! nothing is lost on exit or crash (VS Code's `files.hotExit: "onExit"`).
//!
//! The session is written to `<config dir>/session.json` on exit and
//! periodically while editing, so a crash loses at most a second or two of typing.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::editor::document::Document;
use crate::editor::tab_groups::TabGroup;

const VERSION: u32 = 1;
/// Unsaved buffers larger than this are not backed up, to keep saves cheap.
const MAX_BACKUP_BYTES: usize = 32 * 1024 * 1024;

#[derive(Serialize, Deserialize, Default, PartialEq, Debug)]
pub struct Session {
    pub version: u32,
    pub root: Option<PathBuf>,
    pub active: usize,
    pub docs: Vec<SessionDoc>,
    pub window: Option<WindowState>,
    /// The run configuration each folder's Run button is set to.
    #[serde(default)]
    pub run_pins: std::collections::BTreeMap<PathBuf, String>,
    /// The file open in the log view.
    #[serde(default)]
    pub log_view: Option<PathBuf>,
    /// The other files open in log views.
    #[serde(default)]
    pub log_views: Vec<PathBuf>,
    /// Places pinned in the cursor info.
    #[serde(default)]
    pub cursor_pins: Vec<SavedPin>,
    /// Whether the cursor info sits beside the code.
    #[serde(default)]
    pub cursor_info_beside: bool,
    /// The tools on the right rail, by name.
    #[serde(default)]
    pub right_tools: Vec<String>,
    /// The panel opens at the right, not the bottom.
    #[serde(default)]
    pub panel_right: bool,
    /// The side bar was hidden (Ctrl+B, or the open tool's icon).
    #[serde(default)]
    pub sidebar_hidden: bool,
    /// Where the side bar and panel were moved, and how big they were made.
    #[serde(default)]
    pub layout: SavedLayout,
    /// Breakpoints by project folder, kept between runs.
    #[serde(default)]
    pub breakpoints: std::collections::BTreeMap<PathBuf, crate::launch::breakpoints::Saved>,
    /// The shells that were open in the terminal, started again in their folders.
    #[serde(default)]
    pub terminals: SavedTerminals,
    /// The tab groups; each tab says which it is in.
    #[serde(default)]
    pub tab_groups: Vec<TabGroup>,
}

/// The terminal's shells (not the programs run in it), to start again next time.
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone, Default)]
pub struct SavedTerminals {
    pub shells: Vec<SavedShell>,
    /// Which was active, and which was beside it.
    pub active: usize,
    #[serde(default)]
    pub split: Option<usize>,
}

#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
pub struct SavedShell {
    /// The command line it started with.
    pub command: String,
    pub cwd: PathBuf,
    /// A profile's name, when it came from one.
    #[serde(default)]
    pub title: Option<String>,
}

/// Where the side bar and panel are, and their sizes. Sizes are None until changed by hand.
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone, Default)]
pub struct SavedLayout {
    /// The side bar is right of the editor.
    #[serde(default)]
    pub side_right: bool,
    /// In the Dock layout, the side bar is pinned beside the code rather than floating over it.
    #[serde(default)]
    pub side_pinned: bool,
    /// The panel is in a window of its own.
    #[serde(default)]
    pub panel_floating: bool,
    /// The side bar's width.
    #[serde(default)]
    pub side_size: Option<f32>,
    /// The panel's height at the bottom.
    #[serde(default)]
    pub panel_height: Option<f32>,
    /// The panel's width at the right.
    #[serde(default)]
    pub panel_width: Option<f32>,
    /// The panel's window: left, top, width, height.
    #[serde(default)]
    pub panel_window: Option<[f32; 4]>,
}

/// A pinned place, found again by its line's text if lines above it changed.
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
pub struct SavedPin {
    pub path: PathBuf,
    pub label: String,
    pub line: usize,
    pub line_text: String,
    pub column: usize,
}

/// The window's size, in points.
#[derive(Serialize, Deserialize, PartialEq, Debug, Clone, Copy)]
pub struct WindowState {
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct SessionDoc {
    pub path: Option<PathBuf>,
    pub untitled_index: usize,
    /// Unsaved buffer content; `None` means the document matches the file on disk.
    pub backup: Option<String>,
    /// The tab group it is in, by id.
    #[serde(default)]
    pub group: Option<u32>,
    /// Where its cursor was, in characters from the start.
    #[serde(default)]
    pub cursor: usize,
}

impl Session {
    /// `include_unsaved: false` (hot exit off) remembers tabs but not unsaved text.
    pub fn capture(root: Option<&Path>, docs: &[Document], active: usize, include_unsaved: bool) -> Self {
        // Its place among those that are kept.
        let active = docs.iter().take(active).filter(|d| worth_keeping(d)).count();
        let docs = docs
            .iter()
            .filter(|d| worth_keeping(d))
            .map(|d| SessionDoc {
                path: d.path.clone(),
                untitled_index: d.untitled_index(),
                backup: (include_unsaved && d.is_dirty() && d.buffer.rope().len_bytes() <= MAX_BACKUP_BYTES)
                    .then(|| d.text()),
                group: d.tab_group,
                cursor: d.buffer.primary().head,
            })
            .collect();
        Self {
            version: VERSION,
            root: root.map(Path::to_path_buf),
            active,
            docs,
            window: None,
            run_pins: Default::default(),
            log_view: None,
            log_views: Vec::new(),
            cursor_pins: Vec::new(),
            cursor_info_beside: false,
            right_tools: Vec::new(),
            panel_right: false,
            sidebar_hidden: false,
            layout: SavedLayout::default(),
            breakpoints: Default::default(),
            terminals: Default::default(),
            tab_groups: Vec::new(),
        }
    }

    /// Rebuilds documents. Files that no longer exist are dropped unless they have
    /// unsaved content, which is kept so it can be saved elsewhere. Also returns which one was
    /// in front, or took its place.
    pub fn restore_docs(self) -> (Vec<Document>, usize) {
        // Past the end when the one in front was the last, and wasn't kept.
        let mut front = usize::MAX;
        let mut docs = Vec::new();
        for (i, d) in self.docs.into_iter().enumerate() {
            if i == self.active {
                front = docs.len();
            }
            docs.extend(d.restore());
        }
        let last = docs.len().saturating_sub(1);
        (docs, front.min(last))
    }
}

impl SessionDoc {
    fn restore(self) -> Option<Document> {
        let d = self;
        let on_disk = d.path.as_ref().and_then(|p| std::fs::read(p).ok());
        let decoded = on_disk.map(crate::editor::encoding::detect_and_decode);
        let mut doc = match (d.path, decoded, d.backup) {
            (Some(path), Some(decoded), backup) => {
                let text = backup.unwrap_or_else(|| decoded.text.clone());
                let mut doc = Document::restored(Some(path), 0, decoded.text, text);
                doc.encoding = decoded.encoding;
                doc.bom = decoded.bom;
                Some(doc)
            }
            (Some(path), None, Some(backup)) => Some(Document::restored(Some(path), 0, String::new(), backup)),
            (Some(_), None, None) => None,
            (None, _, backup) => {
                Some(Document::restored(None, d.untitled_index, String::new(), backup.unwrap_or_default()))
            }
        }?;
        doc.tab_group = d.group;
        // Changed meanwhile by another program, it may be shorter.
        let cursor = d.cursor.min(doc.buffer.len_chars());
        if cursor > 0 {
            doc.buffer.set_single(crate::editor::buffer::Selection::cursor(cursor));
            doc.reveal = true;
        }
        Some(doc)
    }
}

/// An empty, never-saved untitled tab is not worth restoring.
fn worth_keeping(doc: &Document) -> bool {
    doc.path.is_some() || doc.buffer.len_chars() > 0
}

fn session_path() -> Option<PathBuf> {
    crate::settings::config_dir().map(|d| d.join("session.json"))
}

pub fn load() -> Option<Session> {
    let text = std::fs::read_to_string(session_path()?).ok()?;
    let session: Session = serde_json::from_str(&text).ok()?;
    (session.version == VERSION).then_some(session)
}

/// Serializes the session. Kept separate from [`write`] so callers can skip
/// writing when nothing changed.
pub fn to_json(session: &Session) -> String {
    serde_json::to_string(session).unwrap_or_default()
}

/// Writes atomically (temp file + rename) so a crash mid-write can't corrupt the session.
pub fn write(json: &str) -> std::io::Result<()> {
    let Some(path) = session_path() else { return Ok(()) };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, &path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_keeps_unsaved_text() {
        let dir = std::env::temp_dir().join(format!("coiman-session-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.txt");
        std::fs::write(&file, "on disk").unwrap();

        let mut clean = Document::open(&file).unwrap();
        let mut dirty_file = Document::open(&file).unwrap();
        let end = dirty_file.buffer.len_chars();
        dirty_file.buffer.set_single(crate::editor::buffer::Selection::cursor(end));
        dirty_file.buffer.insert(" + edits");
        let mut untitled = Document::untitled(3);
        untitled.buffer.insert("scratch");
        let empty_untitled = Document::untitled(4);
        clean.uid = 1;
        untitled.tab_group = Some(2);

        let docs = vec![clean, dirty_file, untitled, empty_untitled];
        let session = Session::capture(Some(&dir), &docs, 1, true);
        assert_eq!(session.docs.len(), 3, "empty untitled tab is dropped");

        let json = to_json(&session);
        let back: Session = serde_json::from_str(&json).unwrap();
        assert_eq!(back, session);

        let (restored, front) = back.restore_docs();
        assert_eq!(front, 1);
        assert_eq!(restored.len(), 3);
        assert!(!restored[0].is_dirty());
        assert_eq!(restored[1].text(), "on disk + edits");
        assert!(restored[1].is_dirty());
        assert_eq!(restored[2].text(), "scratch");
        assert_eq!(restored[2].untitled_index(), 3);
        assert_eq!((restored[0].tab_group, restored[2].tab_group), (None, Some(2)));

        // Tabs that aren't kept, or whose file is gone, don't move another one to the front.
        let empty = |n| Document::untitled(n);
        let named = |n: &str| {
            let path = dir.join(n);
            std::fs::write(&path, n).unwrap();
            Document::open(&path).unwrap()
        };
        let docs = vec![empty(1), named("1"), named("2"), named("3"), named("4")];
        let session = Session::capture(None, &docs, 3, true);
        std::fs::remove_file(dir.join("1")).unwrap();
        let (restored, front) = session.restore_docs();
        assert_eq!((restored.len(), restored[front].text().as_str()), (3, "3"));
        let session = Session::capture(None, &[named("5"), named("6"), empty(1)], 2, true);
        assert_eq!(session.restore_docs().1, 1);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_clean_file_is_dropped_but_unsaved_one_is_kept() {
        let session = Session {
            version: VERSION,
            root: None,
            active: 0,
            window: None,
            run_pins: Default::default(),
            log_view: None,
            log_views: Vec::new(),
            cursor_pins: Vec::new(),
            cursor_info_beside: false,
            right_tools: Vec::new(),
            panel_right: false,
            sidebar_hidden: false,
            layout: SavedLayout::default(),
            breakpoints: Default::default(),
            terminals: SavedTerminals {
                shells: vec![SavedShell { command: "bash -l".into(), cwd: "/p".into(), title: Some("Bash".into()) }],
                active: 0,
                split: None,
            },
            tab_groups: Vec::new(),
            docs: vec![
                SessionDoc {
                    path: Some("Z:/does/not/exist.txt".into()),
                    untitled_index: 0,
                    backup: None,
                    group: None,
                    cursor: 0,
                },
                SessionDoc {
                    path: Some("Z:/does/not/exist2.txt".into()),
                    untitled_index: 0,
                    backup: Some("keep me".into()),
                    group: None,
                    cursor: 5,
                },
            ],
        };
        let (docs, front) = session.restore_docs();
        assert_eq!((docs.len(), front), (1, 0));
        assert_eq!(docs[0].text(), "keep me");
        assert_eq!(docs[0].cursor(), (1, 6), "the cursor is where it was");
    }
}
