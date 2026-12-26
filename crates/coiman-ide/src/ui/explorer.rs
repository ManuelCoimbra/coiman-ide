//! File explorer side bar: a lazily loaded folder tree.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::SystemTime;

use egui::{Color32, RichText, Sense};

use crate::ui::icons::{self, Icon};
use crate::ui::theme;

use coiman_core::appearance::file_icons;
use coiman_core::project::project_tree::{self, FileRole, FolderKind};

struct Entry {
    path: PathBuf,
    name: String,
    is_dir: bool,
    modified: Option<SystemTime>,
}

/// How the Explorer orders a folder's entries, as VS Code's `explorer.sortOrder`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortOrder {
    /// Folders first, then by name.
    #[default]
    Default,
    /// Folders and files together, by name.
    Mixed,
    /// Files first, then folders.
    FilesFirst,
    /// Folders first, then files by extension.
    Type,
    /// Folders first, then the most recently changed first.
    Modified,
}

impl SortOrder {
    /// The setting's values and what to call them.
    pub const CHOICES: &[(&str, &str)] = &[
        ("default", tx!("Folders first")),
        ("mixed", tx!("Mixed")),
        ("files_first", tx!("Files first")),
        ("type", tx!("By type")),
        ("modified", tx!("By date modified")),
    ];

    pub fn from_setting(value: &str) -> Self {
        match value {
            "mixed" => Self::Mixed,
            "files_first" | "filesFirst" => Self::FilesFirst,
            "type" => Self::Type,
            "modified" => Self::Modified,
            _ => Self::Default,
        }
    }
}

/// Puts a folder's entries in `order`, names compared without case.
fn sort_entries(entries: &mut [Entry], order: SortOrder) {
    let name = |e: &Entry| e.name.to_lowercase();
    let extension = |e: &Entry| {
        e.name.rsplit_once('.').filter(|(stem, _)| !stem.is_empty()).map(|(_, x)| x.to_lowercase()).unwrap_or_default()
    };
    let folders_first = |a: &Entry, b: &Entry| b.is_dir.cmp(&a.is_dir);
    match order {
        SortOrder::Default => entries.sort_by(|a, b| folders_first(a, b).then_with(|| name(a).cmp(&name(b)))),
        SortOrder::Mixed => entries.sort_by_key(name),
        SortOrder::FilesFirst => entries.sort_by(|a, b| a.is_dir.cmp(&b.is_dir).then_with(|| name(a).cmp(&name(b)))),
        SortOrder::Type => entries.sort_by(|a, b| {
            folders_first(a, b).then_with(|| extension(a).cmp(&extension(b))).then_with(|| name(a).cmp(&name(b)))
        }),
        SortOrder::Modified => entries.sort_by(|a, b| {
            folders_first(a, b).then_with(|| b.modified.cmp(&a.modified)).then_with(|| name(a).cmp(&name(b)))
        }),
    }
}

/// A folder to read, how to sort it, and for which root (so stale answers are dropped).
type ReadRequest = (PathBuf, SortOrder, u64);
/// A folder's entries, read off the UI thread.
type Listed = (PathBuf, Vec<Entry>, u64);

/// One thread reading folders as they're asked for, so a big or slow folder (a network
/// drive) never holds a frame up.
struct Reader {
    ask: Sender<ReadRequest>,
    answers: Receiver<Listed>,
}

impl Reader {
    fn start(ctx: egui::Context) -> Self {
        let (ask, requests) = mpsc::channel::<ReadRequest>();
        let (answer, answers) = mpsc::channel();
        std::thread::spawn(move || {
            while let Ok((dir, order, generation)) = requests.recv() {
                let entries = read_dir_sorted(&dir, order);
                if answer.send((dir, entries, generation)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self { ask, answers }
    }
}

/// The open folder's files, for the filter: paths and the same paths relative, with `/`.
struct FileIndex {
    root: PathBuf,
    relative: Vec<String>,
}

/// The filter's matches, as rows: (depth, path, a folder).
fn filter_rows(relative: &[&str], root: &Path) -> Vec<(usize, PathBuf, bool)> {
    // Folders before files at each level, then by name: compare component by component.
    let mut sorted: Vec<&str> = relative.to_vec();
    let key = |rel: &str| {
        let parts: Vec<&str> = rel.split('/').collect();
        let last = parts.len() - 1;
        parts.iter().enumerate().map(|(i, p)| (i == last, p.to_lowercase())).collect::<Vec<_>>()
    };
    sorted.sort_by_key(|rel| key(rel));
    let mut rows = Vec::new();
    let mut open: Vec<String> = Vec::new();
    for rel in sorted {
        let parts: Vec<&str> = rel.split('/').collect();
        let folders = &parts[..parts.len() - 1];
        let same = open.iter().zip(folders).take_while(|(a, b)| a.as_str() == **b).count();
        open.truncate(same);
        for (depth, folder) in folders.iter().enumerate().skip(same) {
            open.push((*folder).to_owned());
            rows.push((depth + 1, root.join(open.join("/")), true));
        }
        rows.push((parts.len(), root.join(rel), false));
    }
    rows
}

/// Files and folders being dragged in the Explorer, to drop into a folder.
#[derive(Clone, Debug)]
pub struct DraggedFiles(pub Vec<PathBuf>);

/// What the Explorer's context menu or keys ask for (`None`: the open folder).
pub enum ExplorerAction {
    /// Show this folder in the File Manager.
    OpenInFileManager(PathBuf),
    NewFile(Option<PathBuf>),
    NewFolder(Option<PathBuf>),
    /// In this folder, of this one of `project_tree::TEMPLATES`.
    NewFromTemplate(Option<PathBuf>, usize),
    Rename(PathBuf),
    /// These files and folders: to the Recycle Bin, or for good (`true`).
    Delete(Vec<PathBuf>, bool),
    /// The copied or cut files into this folder.
    Paste(PathBuf),
    /// These files and folders into this folder, dragged and dropped.
    Move(Vec<PathBuf>, PathBuf),
    /// Show it in the system's file manager.
    Reveal(PathBuf),
    /// Open it with the program the system has for it, or one chosen there.
    OpenOutside(PathBuf),
    OpenWith(PathBuf),
    Properties(PathBuf),
    /// Another folder in this window, beside the project.
    AddRoot,
    /// This folder out of the window (the folder itself stays).
    RemoveRoot(PathBuf),
}

/// A row as last drawn, for the keyboard to move through.
#[derive(Clone, Debug, PartialEq)]
pub struct RowInfo {
    pub path: PathBuf,
    /// A folder, or a file with others nested under it.
    pub opens: bool,
    pub expanded: bool,
    pub is_dir: bool,
    pub depth: usize,
}

/// Where the keyboard goes from row `at` of `rows`, for an arrow, Home, End or Page key:
/// the row to move to, or a folder to open or close instead (`Some(true)`: open).
pub fn key_target(rows: &[RowInfo], at: Option<usize>, key: egui::Key, page: usize) -> (Option<usize>, Option<bool>) {
    use egui::Key;
    let last = rows.len().checked_sub(1);
    let Some(at) = at.filter(|&a| a < rows.len()) else {
        return (if matches!(key, Key::End | Key::ArrowUp) { last } else { last.map(|_| 0) }, None);
    };
    let row = &rows[at];
    match key {
        Key::ArrowUp => (Some(at.saturating_sub(1)), None),
        Key::ArrowDown => (Some((at + 1).min(rows.len() - 1)), None),
        Key::Home => (Some(0), None),
        Key::End => (last, None),
        Key::PageUp => (Some(at.saturating_sub(page)), None),
        Key::PageDown => (Some((at + page).min(rows.len() - 1)), None),
        // Left closes an open folder, else goes up to the one holding the row.
        Key::ArrowLeft if row.opens && row.expanded => (Some(at), Some(false)),
        Key::ArrowLeft => (Some((0..at).rev().find(|&i| rows[i].depth < row.depth).unwrap_or(at)), None),
        // Right opens a closed folder, else goes into it.
        Key::ArrowRight if row.opens && !row.expanded => (Some(at), Some(true)),
        Key::ArrowRight if row.opens && rows.get(at + 1).is_some_and(|r| r.depth > row.depth) => (Some(at + 1), None),
        _ => (Some(at), None),
    }
}

/// The row after `from` (wrapping) whose name starts with `typed`, ignoring case.
pub fn row_named(rows: &[RowInfo], from: Option<usize>, typed: &str, same_row_ok: bool) -> Option<usize> {
    let typed = typed.to_lowercase();
    let n = rows.len();
    let start = from.map_or(0, |f| if same_row_ok { f } else { f + 1 });
    (0..n).map(|k| (start + k) % n).find(|&i| {
        rows[i].path.file_name().is_some_and(|name| name.to_string_lossy().to_lowercase().starts_with(&typed))
    })
}

/// See `Explorer::known`.
#[derive(Default)]
struct Known {
    folders: HashMap<PathBuf, FolderFacts>,
    nested: HashMap<PathBuf, Rc<HashMap<String, String>>>,
    /// What `compact` was then.
    compact: bool,
}

/// A folder's row without what a click changes: the last folder it stands for, its label
/// and how it is marked.
#[derive(Clone)]
struct FolderFacts {
    end: PathBuf,
    label: String,
    kind: FolderKind,
    module: bool,
}

#[derive(Default)]
pub struct Explorer {
    /// Chosen in a context menu, for the app to carry out.
    pub action: Option<ExplorerAction>,
    pub root: Option<PathBuf>,
    /// The workspace's other folders, each its own tree under the project's.
    pub extra_roots: Vec<PathBuf>,
    expanded: HashSet<PathBuf>,
    /// Cached directory listings, cleared on refresh.
    cache: HashMap<PathBuf, Vec<Entry>>,
    /// What files are, cleared on refresh.
    roles: HashMap<PathBuf, FileRole>,
    reads_left: u32,
    /// What folders are and which files go under which, worked out once for what is listed
    /// and not for every frame. Forgotten when a folder is read again.
    known: Known,
    /// Show a chain of packages holding only each other as one row.
    pub compact: bool,
    /// Show a file's tests, styles and what's built from it under it.
    pub nest: bool,
    /// The open folder's `package.json`, as far as asked for.
    manifest: Option<String>,
    /// Bring this row into view when it's next drawn.
    scroll_to: Option<PathBuf>,
    /// Rows picked by click, Ctrl or Shift+click, or the keyboard.
    selection: Vec<PathBuf>,
    /// The row the keyboard is on, and the one Shift ranges from.
    cursor: Option<PathBuf>,
    anchor: Option<PathBuf>,
    /// The rows as last drawn, top to bottom.
    rows: Vec<RowInfo>,
    /// Rows drawn this frame, becoming `rows`.
    drawing: Vec<RowInfo>,
    /// Files copied (`false`) or cut (`true`) for pasting.
    pub clipboard: Option<(Vec<PathBuf>, bool)>,
    /// They're to go on the system's clipboard too, or a cut is to be taken off it.
    pub clip_new: bool,
    pub clip_forgotten: bool,
    /// Letters typed to jump to a row, and when the last came.
    typed: (String, f64),
    /// The open file when last drawn: the selection follows it when it changes.
    last_active: Option<PathBuf>,
    /// A row picked this frame: (path, whether the editor takes the keyboard).
    picked: Option<(PathBuf, bool)>,
    /// How folders are sorted.
    sort: SortOrder,
    /// Reads folders off the UI thread.
    reader: Option<Reader>,
    /// Folders being read, and listings kept on screen until they're read again.
    pending: HashSet<PathBuf>,
    stale: HashSet<PathBuf>,
    /// Folders listed since the watcher last asked, to watch one level deep.
    watch_pending: Vec<PathBuf>,
    /// Bumped when the root or the order changes, so older reads are dropped.
    generation: u64,
    /// The filter box (Ctrl+Alt+F): shown, what's typed, and whether it takes the keyboard.
    pub filter_open: bool,
    filter: String,
    filter_focus: bool,
    /// Every file in the open folder, for the filter; and one being built.
    index: Option<FileIndex>,
    indexing: Option<Receiver<FileIndex>>,
    index_stale: bool,
}

/// How a row is marked.
#[derive(Clone, Copy, Default)]
struct Marks {
    selected: bool,
    /// The keyboard's row, while the Explorer has the keyboard.
    cursor: bool,
    /// Cut, waiting to be pasted.
    cut: bool,
}

/// Takes `event` out of this frame's input.
fn consume(ui: &egui::Ui, event: &egui::Event) {
    ui.input_mut(|i| i.events.retain(|e| e != event));
}

/// The Explorer's keyboard focus.
pub fn focus_id() -> egui::Id {
    egui::Id::unique("explorer_keyboard")
}

/// How a folder's row looks.
#[derive(Clone, Copy)]
struct FolderLook {
    expanded: bool,
    /// A folder of the workspace itself, at the top.
    root: bool,
    kind: FolderKind,
    module: bool,
}

impl Explorer {
    pub fn set_root(&mut self, root: PathBuf) {
        self.cache.clear();
        self.known = Known::default();
        self.stale.clear();
        self.pending.clear();
        self.generation += 1;
        self.index = None;
        self.index_stale = true;
        self.roles.clear();
        self.manifest = None;
        self.expanded.clear();
        self.expanded.insert(root.clone());
        self.root = Some(root);
    }

    /// Reads every shown folder again. What's on screen stays until the new listing
    /// arrives, so nothing flickers.
    pub fn refresh(&mut self) {
        self.stale.extend(self.cache.keys().cloned());
        self.known = Known::default();
        self.roles.clear();
        self.manifest = None;
        self.index_stale = true;
    }

    /// Sorts folders this way from now on.
    pub fn set_sort(&mut self, order: SortOrder) {
        if self.sort != order {
            self.sort = order;
            self.generation += 1;
            self.pending.clear();
            self.known = Known::default();
            self.stale.extend(self.cache.keys().cloned());
        }
    }

    /// Opens the filter box and gives it the keyboard.
    pub fn open_filter(&mut self) {
        self.filter_open = true;
        self.filter_focus = true;
    }

    /// Takes in folders read since the last frame.
    fn take_listings(&mut self) {
        let Some(reader) = &self.reader else { return };
        while let Ok((dir, entries, generation)) = reader.answers.try_recv() {
            self.pending.remove(&dir);
            if generation == self.generation {
                self.stale.remove(&dir);
                self.known = Known::default();
                self.cache.insert(dir.clone(), entries);
                self.watch_pending.push(dir);
            }
        }
    }

    /// Folders listed since the last call, for the file watcher.
    pub fn take_watch_dirs(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.watch_pending)
    }

    /// Whether the Explorer has the keyboard.
    pub fn has_focus(ctx: &egui::Context) -> bool {
        ctx.memory(|m| m.has_focus(focus_id()))
    }

    /// The rows the next action is about: the selection, else the keyboard's row. Never
    /// the open folder itself, which Delete, Cut and Rename must not touch.
    pub fn picked_rows(&self) -> Vec<PathBuf> {
        let rows =
            if self.selection.is_empty() { self.cursor.iter().cloned().collect() } else { self.selection.clone() };
        rows.into_iter().filter(|p| self.root.as_ref() != Some(p)).collect()
    }

    /// The folder new or pasted things go in: the keyboard's row if a folder, else the
    /// one holding it, else the open folder.
    pub fn target_folder(&self) -> Option<PathBuf> {
        let row = self.cursor.as_ref().and_then(|c| self.rows.iter().find(|r| &r.path == c));
        match row {
            Some(r) if r.is_dir => Some(r.path.clone()),
            Some(r) => r.path.parent().map(Path::to_path_buf),
            None => self.root.clone(),
        }
    }

    /// Forgets rows that are gone, after files were deleted or moved.
    pub fn forget(&mut self, gone: &[PathBuf]) {
        let alive = |p: &PathBuf| !gone.iter().any(|g| p.starts_with(g));
        self.selection.retain(alive);
        if self.cursor.as_ref().is_some_and(|c| !alive(c)) {
            self.cursor = None;
        }
        if let Some((files, _)) = &mut self.clipboard {
            files.retain(alive);
        }
    }

    /// Marks a row while dragged files are held over it, and moves them into `dir` when
    /// they're dropped there.
    fn drop_here(&mut self, ui: &egui::Ui, response: &egui::Response, dir: &Path) {
        // Files from other programs too, on what can be seen of it.
        let seen = response.rect.intersect(ui.clip_rect());
        if seen.is_positive() {
            super::os_files::spot(ui.ctx(), seen, super::os_files::Spot::Folder(dir.to_path_buf()));
        }
        if response.dnd_hover_payload::<DraggedFiles>().is_some() {
            ui.painter().rect_stroke(
                response.rect.shrink(1.0),
                4.0,
                egui::Stroke::new(1.0, theme::colors().accent),
                egui::StrokeKind::Inside,
            );
        }
        if let Some(files) = response.dnd_release_payload::<DraggedFiles>() {
            self.action = Some(ExplorerAction::Move(files.0.clone(), dir.to_path_buf()));
        }
    }

    fn select_only(&mut self, path: &Path) {
        self.selection = vec![path.to_path_buf()];
        self.cursor = Some(path.to_path_buf());
        self.anchor = Some(path.to_path_buf());
    }

    /// Selects the rows from the anchor to `path`.
    fn select_range(&mut self, path: &Path) {
        let index = |p: &Path| self.rows.iter().position(|r| r.path == p);
        let to = index(path);
        let from = self.anchor.as_deref().and_then(index).or(to);
        if let (Some(a), Some(b)) = (from, to) {
            let (a, b) = (a.min(b), a.max(b));
            self.selection = self.rows[a..=b].iter().map(|r| r.path.clone()).collect();
        }
        self.cursor = Some(path.to_path_buf());
    }

    /// A click on a row, with the modifiers held: what VS Code's lists do.
    fn click_row(&mut self, ui: &egui::Ui, path: &Path) -> bool {
        let m = ui.input(|i| i.modifiers);
        ui.memory_mut(|mem| mem.request_focus(focus_id()));
        if m.shift {
            self.select_range(path);
            false
        } else if m.command || m.ctrl {
            if let Some(i) = self.selection.iter().position(|p| p == path) {
                self.selection.remove(i);
            } else {
                self.selection.push(path.to_path_buf());
            }
            self.cursor = Some(path.to_path_buf());
            self.anchor = Some(path.to_path_buf());
            false
        } else {
            self.select_only(path);
            true
        }
    }

    /// Opens the keyboard's row: a folder opens or closes, a file opens, in the editor
    /// with the keyboard (`to_editor`) or staying here.
    pub fn open_keyboard_row(&mut self, to_editor: bool) {
        let Some(row) = self.cursor.as_ref().and_then(|c| self.rows.iter().find(|r| &r.path == c)).cloned() else {
            return;
        };
        if row.is_dir {
            if row.expanded {
                self.expanded.remove(&row.path);
            } else {
                self.expanded.insert(row.path);
            }
        } else {
            self.picked = Some((row.path, to_editor));
        }
    }

    /// Renames the keyboard's row, unless it's the open folder.
    pub fn rename_picked(&mut self) {
        if let Some(path) = self.cursor.clone().filter(|c| self.root.as_ref() != Some(c)) {
            self.action = Some(ExplorerAction::Rename(path));
        }
    }

    /// What other programs can do with a row.
    fn outside_menu(&mut self, ui: &mut egui::Ui, path: &Path, is_dir: bool) {
        if ui.button(t!("Reveal in File Manager\tShift+Alt+R")).clicked() {
            self.action = Some(ExplorerAction::Reveal(path.to_path_buf()));
            ui.close();
        }
        let runs = super::os_files::runs(path);
        if !is_dir && !runs && ui.button(t!("Open in Default Program")).clicked() {
            self.action = Some(ExplorerAction::OpenOutside(path.to_path_buf()));
            ui.close();
        }
        if cfg!(windows) && !is_dir && ui.button(t!("Open With…")).clicked() {
            self.action = Some(ExplorerAction::OpenWith(path.to_path_buf()));
            ui.close();
        }
        if ui.button(t!("Properties")).clicked() {
            self.action = Some(ExplorerAction::Properties(path.to_path_buf()));
            ui.close();
        }
    }

    /// Deletes the picked rows, once confirmed: to the Recycle Bin, or for good.
    pub fn delete_picked(&mut self, permanent: bool) {
        let rows = self.picked_rows();
        if !rows.is_empty() {
            self.action = Some(ExplorerAction::Delete(rows, permanent));
        }
    }

    /// Copies or cuts the picked rows for Paste, here and in other programs.
    pub fn copy_picked(&mut self, cut: bool) {
        let rows = self.picked_rows();
        if !rows.is_empty() {
            self.set_clipboard(rows, cut);
        }
    }

    pub fn set_clipboard(&mut self, files: Vec<PathBuf>, cut: bool) {
        self.clipboard = Some((files, cut));
        self.clip_new = true;
    }

    /// Whether there may be something to paste, from here or another program.
    pub fn can_paste(&self) -> bool {
        self.clipboard.is_some() || super::os_files::may_paste()
    }

    /// Puts the picked rows' paths on the clipboard, full or from the open folder.
    pub fn copy_paths(&self, ctx: &egui::Context, relative: bool) {
        let root = self.root.clone().unwrap_or_default();
        let text: Vec<String> = self
            .picked_rows()
            .iter()
            .map(|p| {
                if relative {
                    p.strip_prefix(&root).unwrap_or(p).to_string_lossy().replace('\\', "/")
                } else {
                    p.display().to_string()
                }
            })
            .collect();
        if !text.is_empty() {
            ctx.copy_text(text.join("\n"));
        }
    }

    /// The row the keyboard is on.
    pub fn picked_path(&self) -> Option<PathBuf> {
        self.cursor.clone()
    }

    /// Selects every row but the open folder.
    pub fn select_all(&mut self) {
        let root = self.root.clone();
        self.selection = self.rows.iter().map(|r| r.path.clone()).filter(|p| Some(p) != root.as_ref()).collect();
    }

    /// Pastes what was copied or cut into the keyboard's folder.
    pub fn paste_here(&mut self) {
        if self.can_paste()
            && let Some(dir) = self.target_folder()
        {
            self.action = Some(ExplorerAction::Paste(dir));
        }
    }

    /// Keys while the Explorer has the keyboard. A key it acts on is taken out of the
    /// input, so the editor it hands the keyboard to doesn't act on it too.
    fn keys(&mut self, ui: &egui::Ui) {
        use egui::Key;
        if !Self::has_focus(ui.ctx()) || self.rows.is_empty() {
            return;
        }
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                focus_id(),
                egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: true },
            )
        });
        let at = self.cursor.as_ref().and_then(|c| self.rows.iter().position(|r| &r.path == c));
        let events = ui.input(|i| i.events.clone());
        let now = ui.input(|i| i.time);
        for event in events {
            match event {
                egui::Event::Key { key, pressed: true, modifiers, .. } => match key {
                    Key::ArrowUp
                    | Key::ArrowDown
                    | Key::ArrowLeft
                    | Key::ArrowRight
                    | Key::Home
                    | Key::End
                    | Key::PageUp
                    | Key::PageDown
                        if !modifiers.ctrl && !modifiers.alt =>
                    {
                        let (to, open) = key_target(&self.rows, at, key, 10);
                        if let Some(open) = open {
                            let path = self.rows[at.unwrap_or(0)].path.clone();
                            if open {
                                self.expanded.insert(path);
                            } else {
                                self.expanded.remove(&path);
                            }
                        }
                        if let Some(to) = to {
                            let path = self.rows[to].path.clone();
                            if modifiers.shift {
                                self.select_range(&path);
                            } else {
                                self.select_only(&path);
                            }
                            self.scroll_to = Some(path);
                        }
                        return consume(ui, &event);
                    }
                    Key::Escape => {
                        self.selection = self.cursor.iter().cloned().collect();
                        if self.clipboard.as_ref().is_some_and(|(_, cut)| *cut) {
                            self.clipboard = None;
                            self.clip_forgotten = true;
                        }
                        return consume(ui, &event);
                    }
                    _ => {}
                },
                // Typing a name jumps to it; letters within a second add to it.
                egui::Event::Text(ref text) if !text.chars().any(char::is_control) && text != " " => {
                    let fresh = now - self.typed.1 > 1.0;
                    if fresh {
                        self.typed.0.clear();
                    }
                    self.typed.0.push_str(text);
                    self.typed.1 = now;
                    let one_letter = self.typed.0.chars().count() == 1;
                    if let Some(to) = row_named(&self.rows, at, &self.typed.0, !one_letter) {
                        let path = self.rows[to].path.clone();
                        self.select_only(&path);
                        self.scroll_to = Some(path);
                    }
                    return consume(ui, &event);
                }
                _ => {}
            }
        }
    }

    pub fn collapse_all(&mut self) {
        self.expanded.retain(|path| self.root.as_ref() == Some(path));
    }

    /// Opens the folders down to a file, and scrolls to it.
    pub fn reveal(&mut self, file: &Path) {
        let Some(root) = self.root.clone() else { return };
        if !file.starts_with(&root) {
            return;
        }
        for folder in file.ancestors().skip(1).take_while(|f| f.starts_with(&root)) {
            self.expanded.insert(folder.to_path_buf());
        }
        if let (Some(dir), Some(name)) = (file.parent(), file.file_name()) {
            let top = self.nested_in(dir).get(name.to_string_lossy().as_ref()).cloned();
            self.expanded.extend(top.map(|top| dir.join(top)));
        }
        self.scroll_to = Some(file.to_path_buf());
    }

    /// A folder's entries as last read; reading it (again) on the reader thread if it
    /// hasn't been, or has changed. Empty until the first read arrives.
    fn listing(&mut self, dir: &Path) -> &[Entry] {
        let fresh = self.cache.contains_key(dir) && !self.stale.contains(dir);
        if !fresh
            && !self.pending.contains(dir)
            && let Some(reader) = &self.reader
            && reader.ask.send((dir.to_path_buf(), self.sort, self.generation)).is_ok()
        {
            self.pending.insert(dir.to_path_buf());
        }
        self.cache.get(dir).map_or(&[], Vec::as_slice)
    }

    /// Whether a folder is still being read for the first time.
    fn loading(&self, dir: &Path) -> bool {
        self.pending.contains(dir) && !self.cache.contains_key(dir)
    }

    /// Builds the file index for the filter, off the UI thread, and takes it in.
    fn update_index(&mut self, ctx: &egui::Context, root: &Path) {
        if let Some(rx) = &self.indexing
            && let Ok(index) = rx.try_recv()
        {
            self.indexing = None;
            if index.root == root {
                self.index = Some(index);
            }
        }
        let wrong_root = self.index.as_ref().is_some_and(|i| i.root != root);
        if self.indexing.is_none() && (self.index.is_none() || self.index_stale || wrong_root) {
            self.index_stale = false;
            let (tx, rx) = mpsc::channel();
            let (root, ctx) = (root.to_path_buf(), ctx.clone());
            std::thread::spawn(move || {
                let mut files = Vec::new();
                for entry in coiman_core::project::finder::walker(&root).build().flatten() {
                    if entry.file_type().is_some_and(|t| t.is_file()) {
                        files.push(entry.into_path());
                    }
                }
                let relative = files
                    .iter()
                    .map(|p| p.strip_prefix(&root).unwrap_or(p).to_string_lossy().replace('\\', "/"))
                    .collect();
                let _ = tx.send(FileIndex { root, relative });
                ctx.request_repaint();
            });
            self.indexing = Some(rx);
        }
    }

    /// The filter box over the tree. Escape closes it, Enter opens the first match and
    /// Down goes into the matches.
    fn filter_box(&mut self, ui: &mut egui::Ui) {
        let edit = egui::TextEdit::singleline(&mut self.filter)
            .hint_text(t!("Filter files (Esc closes)"))
            .desired_width(f32::INFINITY);
        let response = ui.add(edit);
        if std::mem::take(&mut self.filter_focus) {
            response.request_focus();
        }
        // A one-line box lets go of the keyboard on Enter and Escape before this sees them.
        let left = response.lost_focus();
        // Taken, so the editor the file opens in doesn't get them too.
        let escape = left && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let enter = left && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        let down = response.has_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
        if escape {
            self.filter_open = false;
            self.filter.clear();
            ui.memory_mut(|m| m.request_focus(focus_id()));
        }
        let first_file = self.rows.iter().find(|r| !r.is_dir).map(|r| r.path.clone());
        if enter && let Some(file) = first_file.clone() {
            self.select_only(&file);
            self.picked = Some((file, true));
        }
        if down && let Some(first) = first_file {
            self.select_only(&first);
            self.scroll_to = Some(first);
            ui.memory_mut(|m| m.request_focus(focus_id()));
        }
        ui.add_space(2.0);
    }

    /// The filter's matches as a tree, folders open, in place of the whole tree.
    fn filtered_ui(&mut self, ui: &mut egui::Ui, root: &Path, focused: bool, clicked: &mut Option<PathBuf>) {
        const MOST: usize = 300;
        let dim = theme::colors().text_dim;
        let matched = self.index.as_ref().map(|index| {
            let found = coiman_core::project::finder::rank(index.relative.iter().map(String::as_str), &self.filter);
            let picked: Vec<&str> = found.iter().take(MOST).map(|(i, _)| index.relative[*i].as_str()).collect();
            (filter_rows(&picked, root), found.len())
        });
        let Some((rows, total)) = matched else {
            ui.label(RichText::new(t!("Indexing files...")).color(dim));
            return;
        };
        if rows.is_empty() {
            ui.label(RichText::new(t!("No files match \"{filter}\"", filter = self.filter.trim())).color(dim));
            return;
        }
        for (depth, path, is_dir) in rows {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let marks = self.marks(&path, focused);
            let response = if is_dir {
                let look = FolderLook { expanded: true, root: false, kind: FolderKind::Plain, module: false };
                row(ui, depth, &name, "", marks, Row::Folder(look))
            } else {
                let place = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().into_owned();
                let role = self.role_in_tree(ui.ctx(), &path, &place);
                row(ui, depth, &name, "", marks, Row::File(&place, role, None))
            };
            self.drawing.push(RowInfo { path: path.clone(), opens: false, expanded: true, is_dir, depth });
            self.scroll_if_asked(&response, &path);
            if response.clicked() && self.click_row(ui, &path) && !is_dir {
                *clicked = Some(path.clone());
            }
            if response.double_clicked() && !is_dir {
                self.picked = Some((path, true));
            }
        }
        if total > MOST {
            ui.label(
                RichText::new(t!("{total} more: type more to narrow them down", total = total - MOST))
                    .small()
                    .color(dim),
            );
        }
    }

    /// Whether all that was just asked for is listed, so that what follows from it can be kept.
    fn all_listed(&self) -> bool {
        self.reader.is_some() && self.pending.is_empty()
    }

    /// A folder's row: how far down it reaches when packages are compact, what to call it
    /// and how it looks.
    fn folder_row(&mut self, folder: &Path, name: &str) -> (PathBuf, String, FolderLook) {
        if self.known.compact != self.compact {
            self.known = Known { compact: self.compact, ..Known::default() };
        }
        let facts = match self.known.folders.get(folder) {
            Some(facts) => facts.clone(),
            None => {
                let facts = self.folder_facts(folder, name);
                if self.all_listed() {
                    self.known.folders.insert(folder.to_path_buf(), facts.clone());
                }
                facts
            }
        };
        let expanded = self.expanded.contains(&facts.end);
        (facts.end, facts.label, FolderLook { expanded, root: false, kind: facts.kind, module: facts.module })
    }

    fn folder_facts(&mut self, folder: &Path, name: &str) -> FolderFacts {
        let (mut end, mut label) = (folder.to_path_buf(), name.to_owned());
        let root = self.root.clone().unwrap_or_default();
        let relative_of = |path: &Path| path.strip_prefix(&root).unwrap_or(path).to_string_lossy().into_owned();
        let relative = relative_of(folder);
        let names = self.children_of(folder);
        let children: Vec<(&str, bool)> = names.iter().map(|(n, d)| (n.as_str(), *d)).collect();
        let beside_manifest =
            folder.parent().is_some_and(|up| self.listing(up).iter().any(|e| e.name == "package.json"));
        let kind = project_tree::folder_kind_beside(&relative, &children, beside_manifest);
        let mut module = children.iter().any(|(child, dir)| !dir && project_tree::is_module_file(child));
        while self.compact && project_tree::is_root_package(&relative_of(&end)) {
            let (path, name) = match self.listing(&end) {
                [only] if only.is_dir => (only.path.clone(), only.name.clone()),
                _ => break,
            };
            module |= self.listing(&path).iter().any(|e| !e.is_dir && project_tree::is_module_file(&e.name));
            end = path;
            label = format!("{label}.{name}");
        }
        FolderFacts { end, label, kind, module }
    }

    /// Which files of a folder go under which.
    fn nested_in(&mut self, dir: &Path) -> Rc<HashMap<String, String>> {
        if !self.nest {
            return Rc::default();
        }
        if let Some(nested) = self.known.nested.get(dir) {
            return nested.clone();
        }
        let entries = self.listing(dir);
        let names: Vec<&str> = entries.iter().filter(|e| !e.is_dir).map(|e| e.name.as_str()).collect();
        let nested = Rc::new(project_tree::nested_files(&names));
        if self.all_listed() {
            self.known.nested.insert(dir.to_path_buf(), nested.clone());
        }
        nested
    }

    fn children_of(&mut self, dir: &Path) -> Vec<(String, bool)> {
        self.listing(dir).iter().map(|e| (e.name.clone(), e.is_dir)).collect()
    }

    /// What a file is, once read. Never more than a few new ones a frame, in case a folder
    /// holds thousands: the rest show what their names say, and catch up.
    fn role_in_tree(&mut self, ctx: &egui::Context, path: &Path, place: &str) -> FileRole {
        if self.roles.contains_key(path) {
            return self.roles[path];
        }
        if self.reads_left == 0 {
            ctx.request_repaint();
            return FileRole::of_name(place);
        }
        self.reads_left -= 1;
        self.role_of(path, place)
    }

    /// What a file is, reading it the first time it's asked for.
    pub fn role_of(&mut self, path: &Path, place: &str) -> FileRole {
        *self.roles.entry(path.to_path_buf()).or_insert_with(|| read_role(path, place))
    }

    /// What can be made in a folder, the languages already seen in the project first.
    pub fn new_menu(&mut self, ui: &mut egui::Ui, dir: Option<PathBuf>) {
        if ui.button(t!("File")).clicked() {
            self.action = Some(ExplorerAction::NewFile(dir.clone()));
            ui.close();
        }
        if ui.button(t!("Folder")).clicked() {
            self.action = Some(ExplorerAction::NewFolder(dir.clone()));
            ui.close();
        }
        ui.separator();
        let seen: HashSet<String> =
            self.cache.values().flatten().filter_map(|e| e.name.rsplit_once('.').map(|n| n.1.to_lowercase())).collect();
        let manifest = self.manifest.get_or_insert_with(|| {
            let file = self.root.as_ref().map(|r| r.join("package.json"));
            file.and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default()
        });
        let listed = |t: &project_tree::Template| t.needs.is_empty() || manifest.contains(&format!("\"{}\"", t.needs));
        let mut order: Vec<usize> =
            (0..project_tree::TEMPLATES.len()).filter(|&t| listed(&project_tree::TEMPLATES[t])).collect();
        order.sort_by_key(|&t| {
            let template = &project_tree::TEMPLATES[t];
            (template.needs.is_empty(), !seen.contains(template.extension))
        });
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for template in order {
                let t = &project_tree::TEMPLATES[template];
                let picked = ui.horizontal(|ui| {
                    let size = ui.text_style_height(&egui::TextStyle::Body);
                    let sample = t.fixed_name().map_or_else(|| format!("x.{}", t.extension), str::to_owned);
                    icons::show_file(ui, &sample, size);
                    ui.button(t.label).clicked()
                });
                if picked.inner {
                    self.action = Some(ExplorerAction::NewFromTemplate(dir.clone(), template));
                    ui.close();
                }
            }
        });
    }

    /// Draws the tree. Returns a file to open, and whether the editor takes the keyboard
    /// (a double click or Enter) or the Explorer keeps it (a click or Space).
    pub fn ui(&mut self, ui: &mut egui::Ui, active_file: Option<&Path>) -> Option<(PathBuf, bool)> {
        let Some(root) = self.root.clone() else {
            ui.add_space(8.0);
            ui.label(RichText::new(t!("You have not yet opened a folder.")).color(theme::colors().text_dim));
            ui.add_space(6.0);
            return None;
        };
        // The selection follows the open file, as VS Code's does.
        if self.last_active.as_deref() != active_file {
            self.last_active = active_file.map(Path::to_path_buf);
            if let Some(file) = active_file {
                self.selection = vec![file.to_path_buf()];
                self.cursor = Some(file.to_path_buf());
                self.anchor = Some(file.to_path_buf());
            }
        }
        if self.reader.is_none() {
            self.reader = Some(Reader::start(ui.ctx().clone()));
        }
        self.take_listings();
        self.keys(ui);
        let mut from_keys = self.picked.take();
        let (mut clicked, mut to_editor) = (None, false);
        let focused = Self::has_focus(ui.ctx());
        if self.filter_open {
            self.update_index(&ui.ctx().clone(), &root);
            self.filter_box(ui);
            from_keys = from_keys.or(self.picked.take());
        }
        let filtering = self.filter_open && !self.filter.trim().is_empty();
        let area = ui.available_rect_before_wrap();
        ui.interact(area, focus_id(), Sense::focusable_noninteractive());
        super::mouse::mark(ui, super::mouse::Place::Explorer, area);
        super::os_files::spot(ui.ctx(), area, super::os_files::Spot::Folder(root.clone()));
        self.drawing.clear();

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            self.reads_left = 16;
            if filtering {
                self.filtered_ui(ui, &root, focused, &mut clicked);
                return;
            }
            let name =
                root.file_name().map_or_else(|| root.display().to_string(), |n| n.to_string_lossy().into_owned());
            let module = self.listing(&root).iter().any(|e| !e.is_dir && project_tree::is_module_file(&e.name));
            let expanded = self.expanded.contains(&root);
            let look = FolderLook { expanded, root: true, kind: FolderKind::Plain, module };
            let marks = self.marks(&root, focused);
            let response = row(ui, 0, &name, &home_relative(&root), marks, Row::Folder(look));
            self.scroll_if_asked(&response, &root);
            self.drawing.push(RowInfo { path: root.clone(), opens: true, expanded, is_dir: true, depth: 0 });
            crate::ui::theme::context_menu(&response, |ui| {
                let dir = self.target_folder();
                crate::ui::theme::menu_button(ui, t!("New"), |ui| self.new_menu(ui, dir));
                if self.can_paste() && ui.button(t!("Paste\tCtrl+V")).clicked() {
                    self.action = Some(ExplorerAction::Paste(root.clone()));
                    ui.close();
                }
                ui.separator();
                if ui
                    .button(t!("Add Folder to Workspace…"))
                    .on_hover_text(t!("Another folder in this window, beside the project: shown and searched too"))
                    .clicked()
                {
                    self.action = Some(ExplorerAction::AddRoot);
                    ui.close();
                }
            });
            // Files dropped on the project row go back to the project's root.
            self.drop_here(ui, &response, &root);
            if response.clicked() && self.click_row(ui, &root) {
                if expanded {
                    self.expanded.remove(&root);
                } else {
                    self.expanded.insert(root.clone());
                }
            }
            if expanded {
                self.dir_ui(ui, &root, 1, focused, &mut clicked);
            }
            // The workspace's other folders, each a tree of its own.
            for extra in self.extra_roots.clone() {
                self.extra_root_ui(ui, &extra, focused, &mut clicked);
            }
        });
        self.rows = std::mem::take(&mut self.drawing);
        // A double click takes the file to the editor; a single one leaves the keyboard here.
        if let Some((path, editor)) = self.picked.take().or(from_keys) {
            clicked = Some(path);
            to_editor = editor;
        } else if clicked.is_some() && !to_editor {
            ui.memory_mut(|m| m.request_focus(focus_id()));
        }
        clicked.map(|path| (path, to_editor))
    }

    /// Another folder of the workspace: its row and, opened, its tree.
    fn extra_root_ui(&mut self, ui: &mut egui::Ui, root: &Path, focused: bool, clicked: &mut Option<PathBuf>) {
        let name = root.file_name().map_or_else(|| root.display().to_string(), |n| n.to_string_lossy().into_owned());
        let expanded = self.expanded.contains(root);
        let look = FolderLook { expanded, root: true, kind: FolderKind::Plain, module: false };
        let marks = self.marks(root, focused);
        let response = row(ui, 0, &name, &home_relative(root), marks, Row::Folder(look));
        self.scroll_if_asked(&response, root);
        self.drawing.push(RowInfo { path: root.to_path_buf(), opens: true, expanded, is_dir: true, depth: 0 });
        crate::ui::theme::context_menu(&response, |ui| {
            let dir = self.target_folder();
            crate::ui::theme::menu_button(ui, t!("New"), |ui| self.new_menu(ui, dir));
            if self.can_paste() && ui.button(t!("Paste\tCtrl+V")).clicked() {
                self.action = Some(ExplorerAction::Paste(root.to_path_buf()));
                ui.close();
            }
            ui.separator();
            if ui
                .button(t!("Remove Folder from Workspace"))
                .on_hover_text(t!("The folder itself stays where it is"))
                .clicked()
            {
                self.action = Some(ExplorerAction::RemoveRoot(root.to_path_buf()));
                ui.close();
            }
        });
        self.drop_here(ui, &response, root);
        if response.clicked() && self.click_row(ui, root) {
            if expanded {
                self.expanded.remove(root);
            } else {
                self.expanded.insert(root.to_path_buf());
            }
        }
        if expanded {
            self.dir_ui(ui, root, 1, focused, clicked);
        }
    }

    /// Opens the workspace's other folders' trees the first time they're seen.
    pub fn set_extra_roots(&mut self, roots: Vec<PathBuf>) {
        for r in roots.iter().filter(|r| !self.extra_roots.contains(r)) {
            self.expanded.insert(r.clone());
        }
        self.extra_roots = roots;
    }

    /// Brings a row into view that the keyboard went to, or that was revealed.
    fn scroll_if_asked(&mut self, row: &egui::Response, path: &Path) {
        if self.scroll_to.as_deref() == Some(path) {
            row.scroll_to_me(Some(egui::Align::Center));
            self.scroll_to = None;
        }
    }

    /// How row `path` is marked: selected, the keyboard's, cut.
    fn marks(&self, path: &Path, focused: bool) -> Marks {
        Marks {
            selected: self.selection.iter().any(|p| p == path),
            cursor: focused && self.cursor.as_deref() == Some(path),
            cut: self.clipboard.as_ref().is_some_and(|(files, cut)| *cut && files.iter().any(|f| f == path)),
        }
    }

    fn dir_ui(&mut self, ui: &mut egui::Ui, dir: &Path, depth: usize, focused: bool, clicked: &mut Option<PathBuf>) {
        // Collect what we need so `self` can be borrowed mutably while recursing.
        let entries: Vec<(PathBuf, String, bool)> =
            self.listing(dir).iter().map(|e| (e.path.clone(), e.name.clone(), e.is_dir)).collect();
        if entries.is_empty() && self.loading(dir) {
            let font = egui::TextStyle::Body.resolve(ui.style());
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), (font.size * 1.7).round()), Sense::hover());
            let inset = 4.0 + depth as f32 * INDENT + (font.size * 1.1).round() * 2.0 + 6.0;
            let (at, align) = if coiman_core::i18n::right_to_left() {
                (egui::pos2(rect.right() - inset, rect.center().y), egui::Align2::RIGHT_CENTER)
            } else {
                (egui::pos2(rect.left() + inset, rect.center().y), egui::Align2::LEFT_CENTER)
            };
            ui.painter().text(at, align, t!("Loading..."), font, theme::colors().text_dim);
            return;
        }
        let nested = self.nested_in(dir);
        // What goes under each file, gathered once: asking every entry about every other
        // took seconds in a folder of thousands.
        let mut under_of: HashMap<&str, Vec<(PathBuf, String)>> = HashMap::new();
        for (path, child, _) in &entries {
            if let Some(top) = nested.get(child) {
                under_of.entry(top.as_str()).or_default().push((path.clone(), child.clone()));
            }
        }
        for (path, name, is_dir) in &entries {
            if nested.contains_key(name) {
                continue;
            }
            let under = under_of.get(name.as_str()).map_or(&[][..], Vec::as_slice);
            self.entry_ui(ui, (path.clone(), name.clone(), *is_dir), under, depth, focused, clicked);
        }
    }

    /// A row, and whatever is open under it.
    fn entry_ui(
        &mut self,
        ui: &mut egui::Ui,
        (path, name, is_dir): (PathBuf, String, bool),
        under: &[(PathBuf, String)],
        depth: usize,
        focused: bool,
        clicked: &mut Option<PathBuf>,
    ) {
        // A compact row stands for its last folder.
        let (path, name, look) = if is_dir {
            let (end, label, look) = self.folder_row(&path, &name);
            (end, label, Some(look))
        } else {
            (path, name, None)
        };
        let expanded = match look {
            Some(look) => look.expanded,
            None => !under.is_empty() && self.expanded.contains(&path),
        };
        let marks = self.marks(&path, focused);
        self.drawing.push(RowInfo { path: path.clone(), opens: is_dir || !under.is_empty(), expanded, is_dir, depth });
        // Out of sight: the row keeps its place and its turn for the keyboard, but builds
        // nothing, so a folder of thousands costs what fits on screen.
        let height = (egui::TextStyle::Body.resolve(ui.style()).size * crate::ui::theme::row_lines()).round();
        let (top, clip) = (ui.cursor().top(), ui.clip_rect());
        let unseen = top > clip.bottom() || top + height < clip.top();
        if unseen && self.scroll_to.as_deref() != Some(path.as_path()) {
            ui.add_space(height);
            if is_dir && expanded {
                self.dir_ui(ui, &path, depth + 1, focused, clicked);
            } else if expanded {
                for (child, name) in under {
                    self.entry_ui(ui, (child.clone(), name.clone(), false), &[], depth + 1, focused, clicked);
                }
            }
            return;
        }
        let inside = self.root.as_deref().and_then(|r| path.strip_prefix(r).ok()).unwrap_or(&path);
        let place = inside.to_string_lossy().into_owned();
        let response = match look {
            Some(look) => row(ui, depth, &name, "", marks, Row::Folder(look)),
            None => {
                let role = self.role_in_tree(ui.ctx(), &path, &place);
                // A type goes by its name, as it does in the language.
                let named = role.class.is_some() && project_tree::hides_extension(&name);
                let shown = if named { name.rsplit_once('.').map_or(name.as_str(), |n| n.0) } else { name.as_str() };
                let parent = (!under.is_empty()).then_some(expanded);
                row(ui, depth, shown, "", marks, Row::File(&place, role, parent))
            }
        };
        self.scroll_if_asked(&response, &path);
        let tip = look.and_then(|l| l.kind.label());
        let on_chevron = response.interact_pointer_pos().is_some_and(|at| {
            let font = egui::TextStyle::Body.resolve(ui.style());
            let reach = 4.0 + depth as f32 * INDENT + (font.size * 1.1).round();
            if coiman_core::i18n::right_to_left() {
                at.x > response.rect.right() - reach
            } else {
                at.x < response.rect.left() + reach
            }
        });
        let response = match tip {
            Some(label) => response.on_hover_text(label),
            None => response,
        };
        // A right click on a row outside the selection picks that row alone.
        if response.secondary_clicked() && !self.selection.contains(&path) {
            self.select_only(&path);
        }
        crate::ui::theme::context_menu(&response, |ui| {
            // New items go in the folder, or next to the file.
            let dir_of = if is_dir { path.clone() } else { path.parent().unwrap_or(&path).to_path_buf() };
            crate::ui::theme::menu_button(ui, t!("New"), |ui| self.new_menu(ui, Some(dir_of.clone())));
            ui.separator();
            let rows = self.picked_rows();
            if ui.button(t!("Cut\tCtrl+X")).clicked() {
                self.set_clipboard(rows.clone(), true);
                ui.close();
            }
            if ui.button(t!("Copy\tCtrl+C")).clicked() {
                self.set_clipboard(rows.clone(), false);
                ui.close();
            }
            if self.can_paste() && ui.button(t!("Paste\tCtrl+V")).clicked() {
                self.action = Some(ExplorerAction::Paste(dir_of.clone()));
                ui.close();
            }
            if ui.button(t!("Open in File Manager")).clicked() {
                self.action = Some(ExplorerAction::OpenInFileManager(dir_of));
                ui.close();
            }
            if !cfg!(target_os = "android") {
                self.outside_menu(ui, &path, is_dir);
            }
            ui.separator();
            if ui.button(t!("Copy Path\tShift+Alt+C")).clicked() {
                let text: Vec<String> = rows.iter().map(|p| p.display().to_string()).collect();
                ui.ctx().copy_text(text.join("\n"));
                ui.close();
            }
            if ui.button(t!("Copy Relative Path")).clicked() {
                let root = self.root.clone().unwrap_or_default();
                let text: Vec<String> = rows
                    .iter()
                    .map(|p| p.strip_prefix(&root).unwrap_or(p).to_string_lossy().replace('\\', "/"))
                    .collect();
                ui.ctx().copy_text(text.join("\n"));
                ui.close();
            }
            ui.separator();
            if ui.button(t!("Rename...\tF2")).clicked() {
                self.action = Some(ExplorerAction::Rename(path.clone()));
                ui.close();
            }
            if ui.button(t!("Delete\tDelete")).clicked() {
                self.action = Some(ExplorerAction::Delete(rows, false));
                ui.close();
            }
        });
        // A dragged row carries the picked rows; a folder, or the folder holding a file,
        // takes what's dropped on it.
        let carried = if self.selection.contains(&path) { self.picked_rows() } else { vec![path.clone()] };
        response.dnd_set_drag_payload(DraggedFiles(carried));
        let folder = if is_dir { path.clone() } else { path.parent().unwrap_or(&path).to_path_buf() };
        self.drop_here(ui, &response, &folder);
        let plain_click = response.clicked() && self.click_row(ui, &path);
        if response.double_clicked() && !is_dir {
            self.picked = Some((path.clone(), true));
        }
        if plain_click {
            if is_dir || (!under.is_empty() && on_chevron) {
                if expanded {
                    self.expanded.remove(&path);
                } else {
                    self.expanded.insert(path.clone());
                }
            } else {
                *clicked = Some(path.clone());
            }
        }
        if is_dir && expanded {
            self.dir_ui(ui, &path, depth + 1, focused, clicked);
        } else if expanded {
            for (child, name) in under {
                self.entry_ui(ui, (child.clone(), name.clone(), false), &[], depth + 1, focused, clicked);
            }
        }
    }
}

/// What a row shows beside its name.
enum Row<'a> {
    Folder(FolderLook),
    /// Its path in the project, what it is, and whether what's under it is open.
    File(&'a str, FileRole, Option<bool>),
}

/// A full-width clickable row with indentation, hover/selection highlight, an icon and
/// after the name a dimmer `hint`.
fn row(ui: &mut egui::Ui, depth: usize, text: &str, hint: &str, marks: Marks, what: Row) -> egui::Response {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let height = (font.size * crate::ui::theme::row_lines()).round();
    // A finger dragged over the tree scrolls it, and moves no file.
    let sense = if crate::hooks::has_clear_area() { Sense::click() } else { Sense::click_and_drag() };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), sense);
    // Rows scrolled out of sight take their place but draw nothing: a folder of thousands
    // costs little more than what fits on screen.
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter_at(rect);
    let band = rect.shrink2(egui::vec2(2.0, 0.0));
    if marks.selected {
        painter.rect_filled(band, 4.0, theme::colors().selection);
    } else if response.hovered() {
        painter.rect_filled(band, 4.0, theme::colors().hover_bg);
    }
    if marks.cursor {
        painter.rect_stroke(
            band.shrink(0.5),
            4.0,
            egui::Stroke::new(1.0, theme::colors().accent),
            egui::StrokeKind::Inside,
        );
    }
    let size = (font.size * 1.1).round();
    let x = rect.left() + 4.0 + depth as f32 * INDENT;
    // Read from the right, the row is laid out from its right edge: the same distances, mirrored.
    let rtl = coiman_core::i18n::right_to_left();
    let flip = |x: f32| if rtl { rect.left() + rect.right() - x } else { x };
    let closed = icons::chevron_closed();
    let icon_box = |x: f32| {
        egui::Rect::from_center_size(egui::pos2(flip(x + size / 2.0), rect.center().y), egui::vec2(size, size))
    };
    let dim = theme::colors().text_dim;
    let mut color = theme::colors().text;
    match what {
        Row::Folder(look) => {
            let chevron = if look.expanded { Icon::ChevronDown } else { closed };
            icons::paint(&painter, icon_box(x).shrink(size * 0.1), chevron, dim);
            let place = icon_box(x + size);
            let at = |px: f32, py: f32| place.min + egui::vec2(px, py) * size;
            // The icon pack's folder, by name; else Coiman's outline, colored and marked by kind.
            let packed = icons::paint_pack_folder(&painter, place, text, look.expanded, look.root);
            if !packed {
                icons::paint(&painter, place, Icon::Folder, folder_color(look.kind));
            }
            match look.kind {
                FolderKind::Package if !packed => {
                    painter.circle_filled(at(0.5, 0.58), size * 0.09, folder_color(look.kind));
                }
                FolderKind::Resources | FolderKind::TestResources if !packed => {
                    let stroke = egui::Stroke::new(1.0, theme::colors().rainbow[0]);
                    for (y, from) in [(0.46, 0.46), (0.59, 0.34), (0.72, 0.46)] {
                        painter.line_segment([at(from, y), at(0.8, y)], stroke);
                    }
                }
                FolderKind::Excluded => color = dim,
                _ => {}
            }
            if look.module {
                let mark = egui::Rect::from_center_size(at(0.84, 0.8), egui::Vec2::splat(size * 0.36));
                painter.rect_filled(mark, 1.0, theme::colors().accent);
            }
        }
        Row::File(place, role, parent) => {
            if let Some(open) = parent {
                let chevron = if open { Icon::ChevronDown } else { closed };
                icons::paint(&painter, icon_box(x).shrink(size * 0.1), chevron, dim);
            }
            icons::paint_source(&painter, icon_box(x + size), place, role);
        }
    }
    if marks.cut {
        color = dim;
    }
    let pos = egui::pos2(flip(x + 2.0 * size + 6.0), rect.center().y);
    let start = if rtl { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER };
    let name = painter.text(pos, start, text, font.clone(), color);
    if !hint.is_empty() {
        let after = if rtl { name.left() - 8.0 } else { name.right() + 8.0 };
        painter.text(egui::pos2(after, rect.center().y), start, hint, font, dim);
    }
    response
}

const INDENT: f32 = 18.0;

/// Like JetBrains IDEs: colored sources, tests and output, the rest in plain outline, in the
/// color theme's colors: sources in its accent, tests in its color for added lines, excluded
/// folders (output) in its color for changed ones.
fn folder_color(kind: FolderKind) -> Color32 {
    let pal = theme::colors();
    match kind {
        FolderKind::Plain | FolderKind::Package | FolderKind::Resources => pal.text.gamma_multiply(0.8),
        FolderKind::Excluded => pal.modified,
        FolderKind::Source => pal.accent,
        FolderKind::Test | FolderKind::TestResources => pal.added,
    }
}

/// `~` for the home folder, as a place to show.
fn home_relative(path: &Path) -> String {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
    match home.and_then(|home| path.strip_prefix(home).ok().map(Path::to_path_buf)) {
        Some(inside) => format!("~{}{}", std::path::MAIN_SEPARATOR, inside.display()),
        None => path.display().to_string(),
    }
}

/// Reads as much of a file as says what it is, if it holds code.
fn read_role(path: &Path, place: &str) -> FileRole {
    use std::io::Read;
    const ENOUGH: u64 = 128 * 1024;
    let code = path.extension().is_some_and(|e| {
        let extension = e.to_string_lossy();
        file_icons::is_code(&extension) || matches!(extension.to_lowercase().as_str(), "html" | "htm")
    });
    let mut bytes = Vec::new();
    let read = code && std::fs::File::open(path).is_ok_and(|f| f.take(ENOUGH).read_to_end(&mut bytes).is_ok());
    if read { FileRole::of(place, &String::from_utf8_lossy(&bytes)) } else { FileRole::of_name(place) }
}

fn read_dir_sorted(dir: &Path, order: SortOrder) -> Vec<Entry> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries: Vec<Entry> = read
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let is_dir = e.file_type().ok()?.is_dir();
            if is_dir && name == ".git" {
                return None;
            }
            let modified = if order == SortOrder::Modified { e.metadata().ok()?.modified().ok() } else { None };
            Some(Entry { path: e.path(), name, is_dir, modified })
        })
        .collect();
    sort_entries(&mut entries, order);
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Key;

    fn rows() -> Vec<RowInfo> {
        // proj/  src/  main.rs  lib.rs  README.md, with src open.
        let r = |p: &str, opens: bool, expanded: bool, is_dir: bool, depth: usize| RowInfo {
            path: PathBuf::from(p),
            opens,
            expanded,
            is_dir,
            depth,
        };
        vec![
            r("proj", true, true, true, 0),
            r("proj/src", true, true, true, 1),
            r("proj/src/main.rs", false, false, false, 2),
            r("proj/src/lib.rs", false, false, false, 2),
            r("proj/README.md", false, false, false, 1),
        ]
    }

    #[test]
    fn arrows_move_open_and_close_like_vs_code() {
        let rows = rows();
        let go = |at: usize, key: Key| key_target(&rows, Some(at), key, 2);
        assert_eq!(go(2, Key::ArrowDown), (Some(3), None));
        assert_eq!(go(4, Key::ArrowDown), (Some(4), None), "stays on the last row");
        assert_eq!(go(0, Key::ArrowUp), (Some(0), None));
        assert_eq!(go(3, Key::Home), (Some(0), None));
        assert_eq!(go(0, Key::End), (Some(4), None));
        assert_eq!(go(0, Key::PageDown), (Some(2), None));
        // Left on an open folder closes it; on a file, goes to its folder.
        assert_eq!(go(1, Key::ArrowLeft), (Some(1), Some(false)));
        assert_eq!(go(3, Key::ArrowLeft), (Some(1), None));
        // Right on an open folder goes in; on a closed one, opens it.
        assert_eq!(go(1, Key::ArrowRight), (Some(2), None));
        let mut closed = rows.clone();
        closed[1].expanded = false;
        assert_eq!(key_target(&closed, Some(1), Key::ArrowRight, 2), (Some(1), Some(true)));
        // Nothing picked yet: Down starts at the top, Up at the bottom.
        assert_eq!(key_target(&rows, None, Key::ArrowDown, 2), (Some(0), None));
        assert_eq!(key_target(&rows, None, Key::ArrowUp, 2), (Some(4), None));
    }

    #[test]
    fn the_open_folder_is_never_picked() {
        let mut explorer = Explorer { root: Some(PathBuf::from("proj")), ..Default::default() };
        explorer.rows = rows();
        explorer.selection = vec![PathBuf::from("proj"), PathBuf::from("proj/README.md")];
        assert_eq!(explorer.picked_rows(), [PathBuf::from("proj/README.md")]);
        explorer.selection.clear();
        explorer.cursor = Some(PathBuf::from("proj"));
        assert!(explorer.picked_rows().is_empty());
        // New and pasted things go in the keyboard's folder, or the one holding its file.
        assert_eq!(explorer.target_folder(), Some(PathBuf::from("proj")));
        explorer.cursor = Some(PathBuf::from("proj/src/lib.rs"));
        assert_eq!(explorer.target_folder(), Some(PathBuf::from("proj/src")));
        // Gone files leave the selection and the clipboard.
        explorer.selection = vec![PathBuf::from("proj/src/lib.rs"), PathBuf::from("proj/README.md")];
        explorer.clipboard = Some((vec![PathBuf::from("proj/src/main.rs")], true));
        explorer.forget(&[PathBuf::from("proj/src")]);
        assert_eq!(explorer.selection, [PathBuf::from("proj/README.md")]);
        assert_eq!(explorer.clipboard, Some((vec![], true)));
        assert_eq!(explorer.cursor, None);
    }

    #[test]
    fn folders_sort_every_way() {
        let entry = |name: &str, is_dir: bool, secs: u64| Entry {
            path: PathBuf::from(name),
            name: name.to_owned(),
            is_dir,
            modified: Some(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs)),
        };
        let names = |order: SortOrder| {
            let mut entries = vec![
                entry("b.rs", false, 3),
                entry("src", true, 1),
                entry("A.md", false, 1),
                entry("docs", true, 2),
                entry("c.md", false, 2),
            ];
            sort_entries(&mut entries, order);
            entries.into_iter().map(|e| e.name).collect::<Vec<_>>()
        };
        assert_eq!(names(SortOrder::Default), ["docs", "src", "A.md", "b.rs", "c.md"]);
        assert_eq!(names(SortOrder::Mixed), ["A.md", "b.rs", "c.md", "docs", "src"]);
        assert_eq!(names(SortOrder::FilesFirst), ["A.md", "b.rs", "c.md", "docs", "src"]);
        assert_eq!(names(SortOrder::Type), ["docs", "src", "A.md", "c.md", "b.rs"]);
        assert_eq!(names(SortOrder::Modified), ["docs", "src", "b.rs", "c.md", "A.md"]);
        assert_eq!(SortOrder::from_setting("filesFirst"), SortOrder::FilesFirst);
        assert_eq!(SortOrder::from_setting("nonsense"), SortOrder::Default);
    }

    #[test]
    fn filter_matches_make_a_tree() {
        let root = Path::new("p");
        let rows = filter_rows(&["src/app/mod.rs", "README.md", "src/main.rs", "src/app/lsp.rs"], root);
        let shown: Vec<(usize, String, bool)> = rows
            .into_iter()
            .map(|(d, p, dir)| (d, p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), dir))
            .collect();
        assert_eq!(
            shown,
            [
                (1, "src".to_owned(), true),
                (2, "src/app".to_owned(), true),
                (3, "src/app/lsp.rs".to_owned(), false),
                (3, "src/app/mod.rs".to_owned(), false),
                (2, "src/main.rs".to_owned(), false),
                (1, "README.md".to_owned(), false),
            ]
        );
    }

    #[test]
    fn folders_are_read_off_the_ui_thread() {
        let dir = std::env::temp_dir().join(format!("coiman_explorer_read_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), "").unwrap();
        let mut explorer = Explorer { reader: Some(Reader::start(egui::Context::default())), ..Default::default() };
        assert!(explorer.listing(&dir).is_empty(), "nothing yet: it's being read");
        assert!(explorer.loading(&dir));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while explorer.listing(&dir).is_empty() && std::time::Instant::now() < deadline {
            explorer.take_listings();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let names: Vec<String> = explorer.listing(&dir).iter().map(|e| e.name.clone()).collect();
        assert_eq!(names, ["sub", "a.txt"]);
        // A refresh keeps the listing on screen while it's read again.
        std::fs::write(dir.join("b.txt"), "").unwrap();
        explorer.refresh();
        assert_eq!(explorer.listing(&dir).len(), 2);
        assert!(!explorer.loading(&dir));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while explorer.listing(&dir).len() < 3 && std::time::Instant::now() < deadline {
            explorer.take_listings();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(explorer.listing(&dir).len(), 3);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rows_follow_what_changes_in_a_folder() {
        let dir = std::env::temp_dir().join(format!("coiman_explorer_known_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let main = dir.join("src/main");
        std::fs::create_dir_all(main.join("java/org/demo")).unwrap();
        std::fs::write(dir.join("src/a.ts"), "").unwrap();
        std::fs::write(dir.join("src/a.test.ts"), "").unwrap();
        let mut explorer = Explorer { reader: Some(Reader::start(egui::Context::default())), ..Default::default() };
        (explorer.root, explorer.compact, explorer.nest) = (Some(dir.clone()), true, true);
        /// Draws until everything is read that the rows need.
        fn settled(explorer: &mut Explorer, src: &Path) -> (String, FolderKind, bool, usize) {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            loop {
                explorer.take_listings();
                let (_, label, look) = explorer.folder_row(&src.join("main/java/org"), "org");
                let (_, _, folder) = explorer.folder_row(&src.join("main"), "main");
                let nested = explorer.nested_in(src).len();
                if explorer.all_listed() || std::time::Instant::now() > deadline {
                    assert!(explorer.known.folders.len() == 2 && explorer.known.nested.len() == 1);
                    return (label, look.kind, folder.module, nested);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        let src = dir.join("src");
        assert_eq!(settled(&mut explorer, &src), ("org.demo".to_owned(), FolderKind::Package, false, 1));
        // The setting changes the rows at once.
        explorer.compact = false;
        assert_eq!(settled(&mut explorer, &src).0, "org");
        explorer.compact = true;
        // And so does what appears in a folder, once it is read again.
        std::fs::create_dir(main.join("java/org/other")).unwrap();
        std::fs::write(main.join("pom.xml"), "").unwrap();
        std::fs::write(src.join("a.spec.ts"), "").unwrap();
        explorer.refresh();
        assert_eq!(settled(&mut explorer, &src), ("org".to_owned(), FolderKind::Package, true, 2));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The project's own row too, which is above those of its files.
    #[test]
    fn home_scrolls_to_the_first_row() {
        let dir = std::env::temp_dir().join(format!("coiman_explorer_home_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for n in 0..60 {
            std::fs::write(dir.join(format!("{n:02}.txt")), "").unwrap();
        }
        let ctx = egui::Context::default();
        let mut explorer = Explorer::default();
        explorer.set_root(dir.clone());
        let frame = |explorer: &mut Explorer, key: Option<Key>| {
            let event = |key| egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 200.0)));
            let events = key.map(event).into_iter().collect();
            let mut out = ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| {
                ui.memory_mut(|m| m.request_focus(focus_id()));
                explorer.ui(ui, None);
            });
            out.textures_delta.clear();
        };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while explorer.rows.len() < 61 && std::time::Instant::now() < deadline {
            frame(&mut explorer, None);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        frame(&mut explorer, Some(Key::End));
        assert_eq!(explorer.cursor, Some(dir.join("59.txt")));
        assert_eq!(explorer.scroll_to, None, "the last row was brought into view");
        frame(&mut explorer, Some(Key::Home));
        assert_eq!(explorer.cursor, Some(dir.clone()));
        assert_eq!(explorer.scroll_to, None, "and the first");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn typing_jumps_to_a_name() {
        let rows = rows();
        assert_eq!(row_named(&rows, Some(0), "l", false), Some(3));
        assert_eq!(row_named(&rows, Some(3), "r", false), Some(4));
        // The same letter again moves on, wrapping.
        assert_eq!(row_named(&rows, Some(4), "r", false), Some(4));
        assert_eq!(row_named(&rows, Some(2), "ma", true), Some(2));
        assert_eq!(row_named(&rows, Some(0), "zz", false), None);
    }
}
