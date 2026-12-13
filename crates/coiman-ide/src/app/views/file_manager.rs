//! The File Manager: folders in one or two panes, each with tabs, beside places and
//! bookmarks, with a preview of what's picked. It shows in place of the editor like the
//! other views, and works alongside the Explorer: the same clipboard, drags between them, and
//! the same copy, move, rename and delete (open files follow, unsaved work is saved first).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use coiman_core::project::dir_listing::{self, Entry, Saved, SortBy};
use eframe::egui::{self, Key, Modifiers, RichText, Sense};

use crate::app::CodeApp;
use crate::app::views::choose::{self, Choice, Then};
use crate::hooks::PickKind;
use crate::ui::explorer::DraggedFiles;
use crate::ui::icons::{self, Icon};
use crate::ui::theme;

/// A folder is listed again this often while it shows, to catch changes made elsewhere.
const RELIST_SECS: f64 = 2.0;
/// Text files up to this size get a preview.
const PREVIEW_BYTES: u64 = 512 * 1024;
const PREVIEW_LINES: usize = 60;
const ROW: f32 = 22.0;
const PLACES_WIDTH: f32 = 170.0;
const PREVIEW_WIDTH: f32 = 260.0;
/// Column widths beside the name.
const SIZE_WIDTH: f32 = 80.0;
const DATE_WIDTH: f32 = 130.0;
const KIND_WIDTH: f32 = 64.0;
/// The name column keeps at least this; other columns go before it gets narrower.
const NAME_MIN: f32 = 150.0;

/// One tab of a pane: a folder, its history and what's picked in it.
struct Folder {
    dir: PathBuf,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    entries: Vec<Entry>,
    error: Option<String>,
    listed_at: f64,
    selected: BTreeSet<PathBuf>,
    /// Where a Shift+click range starts, and where the arrow keys are.
    anchor: Option<PathBuf>,
    cursor: Option<PathBuf>,
    sort: SortBy,
    descending: bool,
    filter: String,
    /// The path box's text while it's being typed in.
    path_text: String,
    scroll_to_cursor: bool,
}

impl Folder {
    fn new(dir: PathBuf) -> Self {
        Self {
            path_text: dir.display().to_string(),
            dir,
            back: Vec::new(),
            forward: Vec::new(),
            entries: Vec::new(),
            error: None,
            listed_at: f64::NEG_INFINITY,
            selected: BTreeSet::new(),
            anchor: None,
            cursor: None,
            sort: SortBy::Name,
            descending: false,
            filter: String::new(),
            scroll_to_cursor: false,
        }
    }

    fn title(&self) -> String {
        self.dir.file_name().map_or_else(|| self.dir.display().to_string(), |n| n.to_string_lossy().into_owned())
    }

    /// Goes to `dir`, keeping where it was for Back. The folder it came from is picked, so
    /// going up lands on it.
    fn go(&mut self, dir: PathBuf) {
        if dir == self.dir {
            return;
        }
        let came_from = std::mem::replace(&mut self.dir, dir);
        self.forward.clear();
        self.back.push(came_from.clone());
        self.arrive(Some(came_from));
    }

    fn arrive(&mut self, pick: Option<PathBuf>) {
        self.path_text = self.dir.display().to_string();
        self.filter.clear();
        self.selected.clear();
        self.anchor = None;
        self.cursor = None;
        if let Some(pick) = pick.filter(|p| p.parent() == Some(self.dir.as_path())) {
            self.selected.insert(pick.clone());
            self.anchor = Some(pick.clone());
            self.cursor = Some(pick);
            self.scroll_to_cursor = true;
        }
        self.listed_at = f64::NEG_INFINITY;
    }

    fn go_back(&mut self) {
        if let Some(dir) = self.back.pop() {
            let left = std::mem::replace(&mut self.dir, dir);
            self.forward.push(left.clone());
            self.arrive(Some(left));
        }
    }

    fn go_forward(&mut self) {
        if let Some(dir) = self.forward.pop() {
            let left = std::mem::replace(&mut self.dir, dir);
            self.back.push(left);
            self.arrive(None);
        }
    }

    fn go_up(&mut self) {
        if let Some(parent) = self.dir.parent().map(Path::to_path_buf) {
            self.go(parent);
        }
    }

    /// Lists the folder again when it's due (or `now` is forced with NEG_INFINITY listed_at).
    fn relist(&mut self, now: f64) {
        if now - self.listed_at < RELIST_SECS {
            return;
        }
        self.listed_at = now;
        match dir_listing::list(&self.dir) {
            Ok(mut entries) => {
                dir_listing::sort(&mut entries, self.sort, self.descending);
                self.selected.retain(|p| entries.iter().any(|e| &e.path == p));
                self.entries = entries;
                self.error = None;
            }
            Err(e) => {
                self.entries.clear();
                self.error = Some(e.to_string());
            }
        }
    }

    fn resort(&mut self) {
        dir_listing::sort(&mut self.entries, self.sort, self.descending);
    }

    /// The entries the filter lets through, in order.
    fn shown(&self, show_hidden: bool) -> Vec<&Entry> {
        self.entries.iter().filter(|e| dir_listing::passes(e, &self.filter, show_hidden)).collect()
    }

    /// What an action works on: the picked entries, in listing order.
    fn picked(&self) -> Vec<PathBuf> {
        self.entries.iter().filter(|e| self.selected.contains(&e.path)).map(|e| e.path.clone()).collect()
    }

    fn pick_only(&mut self, path: &Path) {
        self.selected = BTreeSet::from([path.to_path_buf()]);
        self.anchor = Some(path.to_path_buf());
        self.cursor = Some(path.to_path_buf());
    }

    /// A click with the keys held: alone picks one, Ctrl adds or takes away, Shift picks a range.
    fn click(&mut self, path: &Path, mods: Modifiers, show_hidden: bool) {
        if mods.shift
            && let Some(anchor) = self.anchor.clone()
        {
            let shown: Vec<PathBuf> = self.shown(show_hidden).iter().map(|e| e.path.clone()).collect();
            let (a, b) = (shown.iter().position(|p| *p == anchor), shown.iter().position(|p| p == path));
            if let (Some(a), Some(b)) = (a, b) {
                let range = a.min(b)..=a.max(b);
                if !mods.command {
                    self.selected.clear();
                }
                self.selected.extend(shown[range].iter().cloned());
                self.cursor = Some(path.to_path_buf());
                return;
            }
        }
        if mods.command {
            if !self.selected.remove(path) {
                self.selected.insert(path.to_path_buf());
            }
            self.anchor = Some(path.to_path_buf());
            self.cursor = Some(path.to_path_buf());
        } else {
            self.pick_only(path);
        }
    }

    /// The arrow keys: `by` rows from the cursor; Shift extends the pick.
    fn step(&mut self, by: isize, extend: bool, show_hidden: bool) {
        let shown: Vec<PathBuf> = self.shown(show_hidden).iter().map(|e| e.path.clone()).collect();
        if shown.is_empty() {
            return;
        }
        let at = self.cursor.as_ref().and_then(|c| shown.iter().position(|p| p == c));
        let next = match at {
            None => 0,
            Some(i) => (i as isize + by).clamp(0, shown.len() as isize - 1) as usize,
        };
        let path = shown[next].clone();
        if extend {
            let anchor = self.anchor.clone().unwrap_or_else(|| path.clone());
            let a = shown.iter().position(|p| *p == anchor).unwrap_or(next);
            self.selected = shown[a.min(next)..=a.max(next)].iter().cloned().collect();
            self.anchor = Some(anchor);
            self.cursor = Some(path);
        } else {
            self.pick_only(&path);
        }
        self.scroll_to_cursor = true;
    }
}

/// A pane: its tabs, one in front.
struct Pane {
    tabs: Vec<Folder>,
    tab: usize,
}

impl Pane {
    fn new(dirs: Vec<PathBuf>, tab: usize) -> Self {
        let tabs: Vec<Folder> = dirs.into_iter().map(Folder::new).collect();
        let tab = tab.min(tabs.len().saturating_sub(1));
        Self { tabs, tab }
    }

    fn folder(&self) -> &Folder {
        &self.tabs[self.tab]
    }

    fn folder_mut(&mut self) -> &mut Folder {
        &mut self.tabs[self.tab]
    }

    fn new_tab(&mut self) {
        let dir = self.folder().dir.clone();
        self.tabs.insert(self.tab + 1, Folder::new(dir));
        self.tab += 1;
    }

    fn close_tab(&mut self, i: usize) {
        if self.tabs.len() > 1 && i < self.tabs.len() {
            self.tabs.remove(i);
            if self.tab >= i && self.tab > 0 {
                self.tab -= 1;
            }
        }
    }
}

/// A question waiting at the top of the view.
enum Ask {
    Delete(Vec<PathBuf>, bool),
    NewFolder(PathBuf, String),
    Rename(PathBuf, String),
}

/// What's shown about the one picked entry.
enum Preview {
    Text(String),
    Picture(u32, u32),
    Folder(usize),
    Binary,
    TooLarge,
    Unreadable(String),
}

/// What Open File and Open Folder ask the File Manager to choose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PickFor {
    /// A folder, opened as the project.
    Folder,
    /// Files, opened in the editor.
    Files,
    /// What a `Choice` asks: a file, a folder or where to save, for another command.
    Choose,
}

/// The bar's question and answer for a `Choice`: the folder showing (or the one picked), the
/// file picked, or a name to save under in the folder showing.
fn choice_bar(ui: &mut egui::Ui, c: &mut Choice, dir: &Path, picked: &[PathBuf]) -> Option<Do> {
    ui.label(&c.title);
    let strong = |s: String| egui::Button::new(RichText::new(s).strong());
    match c.pick {
        PickKind::Folder => {
            let target = match picked {
                [one] if one.is_dir() => one.clone(),
                _ => dir.to_path_buf(),
            };
            ui.button(RichText::new(t!("Choose \"{name}\"", name = name_of(&target))).strong())
                .on_hover_text(target.display().to_string())
                .clicked()
                .then_some(Do::Chosen(target))
        }
        PickKind::File => {
            let file = match picked {
                [one] if !one.is_dir() => Some(one.clone()),
                _ => None,
            };
            let fits = file.as_ref().is_some_and(|f| c.fits(f));
            let label =
                file.as_ref().map_or_else(|| t!("Choose").to_owned(), |f| t!("Choose \"{name}\"", name = name_of(f)));
            let mut button = ui.add_enabled(fits, strong(label));
            if file.is_some() && !fits {
                button = button.on_disabled_hover_text(c.wants());
            }
            if button.clicked() { file.map(Do::Chosen) } else { None }
        }
        PickKind::Save => {
            // A file clicked gives its name, to save over it.
            if let [one] = picked
                && !one.is_dir()
                && c.named_from.as_ref() != Some(one)
            {
                c.name = name_of(one);
                c.named_from = Some(one.clone());
            }
            let edit = ui.add(egui::TextEdit::singleline(&mut c.name).desired_width(220.0).hint_text(t!("File name")));
            let name = c.name.trim();
            let ok = choose::valid_name(name) && c.fits(Path::new(name));
            let target = dir.join(name);
            let exists = ok && target.exists();
            if exists {
                ui.label(RichText::new(t!("It's there already: saving replaces it.")).color(theme::colors().modified));
            } else if !name.is_empty() && !ok {
                ui.label(
                    RichText::new(if choose::valid_name(name) {
                        c.wants()
                    } else {
                        t!("Not a name a file can have").to_owned()
                    })
                    .color(theme::colors().modified),
                );
            }
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let label = if exists { t!("Replace") } else { t!("Save here") };
            let clicked = ui.add_enabled(ok, strong(label.to_owned())).clicked();
            ((clicked || enter) && ok).then_some(Do::Chosen(target))
        }
    }
}

/// What the view asks the app to do.
enum Do {
    OpenProject(PathBuf),
    OpenFiles(Vec<PathBuf>),
    /// Picking is over (chosen or cancelled).
    EndPick,
    /// The answer to a `Choice`.
    Chosen(PathBuf),
    Properties(PathBuf),
    Open(PathBuf),
    Move(Vec<PathBuf>, PathBuf),
    /// Undo, or (true) redo, of a move, rename or delete.
    Undo(bool),
    Copy(Vec<PathBuf>, PathBuf),
    Delete(Vec<PathBuf>, bool),
    Rename(PathBuf, String),
    NewFolder(PathBuf, String),
    Clip(Vec<PathBuf>, bool),
    Paste(PathBuf),
    /// Open it with the system's program.
    OpenOutside(PathBuf),
    Note(String),
}

struct View {
    panes: [Pane; 2],
    dual: bool,
    focus: usize,
    showing: bool,
    /// The document that was in front: switching to another file leaves the view.
    over: Option<u64>,
    ask: Option<Ask>,
    show_hidden: bool,
    bookmarks: Vec<PathBuf>,
    preview: Option<(PathBuf, Option<std::time::SystemTime>, Preview)>,
    stored: Saved,
    /// Open File or Open Folder is choosing with it.
    pick: Option<PickFor>,
    /// It was opened for that alone, so it closes once chosen.
    pick_closes: bool,
    /// What `PickFor::Choose` asks.
    choice: Option<Choice>,
}

#[derive(Default)]
pub(crate) struct FileManager {
    view: Option<View>,
    /// Asked for since the last frame: open, at this folder when there's one.
    pub(super) to_open: Option<(Option<PathBuf>, Option<PickFor>)>,
    /// To pick once open: what Reveal shows.
    reveal: Option<PathBuf>,
    /// A choice asked for since the last frame, for the view to show.
    pub(super) choice: Option<Choice>,
    /// Chosen, for `CodeApp::pump_chosen` to go on with.
    pub(super) chosen: Vec<(Then, PathBuf)>,
}

impl FileManager {
    pub(crate) fn is_showing(&self) -> bool {
        self.view.as_ref().is_some_and(|v| v.showing)
    }

    pub(crate) fn current_dir(&self) -> Option<PathBuf> {
        self.view.as_ref().filter(|v| v.showing).map(|v| v.focused().dir.clone())
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

fn count(n: usize) -> String {
    tn!("{n} item", "{n} items", n)
}

/// "1 file", "2 files".
fn preview_of(entry: &Entry) -> Preview {
    if entry.is_dir {
        return match std::fs::read_dir(&entry.path) {
            Ok(items) => Preview::Folder(items.count()),
            Err(e) => Preview::Unreadable(e.to_string()),
        };
    }
    if crate::app::views::image_view::is_image(&entry.path)
        && let Ok((w, h)) = image::image_dimensions(&entry.path)
    {
        return Preview::Picture(w, h);
    }
    if entry.size > PREVIEW_BYTES {
        return Preview::TooLarge;
    }
    match std::fs::read(&entry.path) {
        Ok(bytes) if bytes.contains(&0) => Preview::Binary,
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            Preview::Text(text.lines().take(PREVIEW_LINES).collect::<Vec<_>>().join("\n"))
        }
        Err(e) => Preview::Unreadable(e.to_string()),
    }
}

impl View {
    fn new(saved: Saved, start: Option<PathBuf>, fallback: PathBuf) -> Self {
        let existing = |dirs: &[PathBuf]| -> Vec<PathBuf> { dirs.iter().filter(|d| d.is_dir()).cloned().collect() };
        let pane = |i: usize| {
            let (dirs, tab) = saved.panes.get(i).cloned().unwrap_or_default();
            let mut dirs = existing(&dirs);
            if dirs.is_empty() {
                dirs.push(fallback.clone());
            }
            Pane::new(dirs, tab)
        };
        let mut view = Self {
            panes: [pane(0), pane(1)],
            dual: saved.dual,
            focus: 0,
            showing: true,
            over: None,
            ask: None,
            show_hidden: saved.show_hidden,
            bookmarks: saved.bookmarks.clone(),
            preview: None,
            stored: saved,
            pick: None,
            pick_closes: false,
            choice: None,
        };
        if let Some(dir) = start {
            view.panes[0].folder_mut().go(dir);
        }
        view
    }

    fn saved(&self) -> Saved {
        Saved {
            bookmarks: self.bookmarks.clone(),
            panes: self.panes.iter().map(|p| (p.tabs.iter().map(|t| t.dir.clone()).collect(), p.tab)).collect(),
            dual: self.dual,
            show_hidden: self.show_hidden,
        }
    }

    fn focused(&self) -> &Folder {
        self.panes[self.focus].folder()
    }

    fn focused_mut(&mut self) -> &mut Folder {
        self.panes[self.focus].folder_mut()
    }

    /// The other pane's folder: where Copy and Move send things. None with one pane.
    fn other_dir(&self) -> Option<PathBuf> {
        self.dual.then(|| self.panes[1 - self.focus].folder().dir.clone())
    }

    fn relist_all(&mut self) {
        for pane in &mut self.panes {
            for tab in &mut pane.tabs {
                tab.listed_at = f64::NEG_INFINITY;
            }
        }
    }

    fn rename_picked(&mut self) {
        if let [one] = self.focused().picked().as_slice() {
            self.ask = Some(Ask::Rename(one.clone(), name_of(one)));
        }
    }

    fn send_to_other(&mut self, out: &mut Vec<Do>, moving: bool) {
        let picked = self.focused().picked();
        match self.other_dir() {
            None => out.push(Do::Note(t!("Copy and Move go to the other pane: show two panes first").to_owned())),
            Some(_) if picked.is_empty() => {}
            Some(to) if moving => out.push(Do::Move(picked, to)),
            Some(to) => out.push(Do::Copy(picked, to)),
        }
    }

    /// The keyboard, while the view is in front and no text box has it.
    fn keys(&mut self, ctx: &egui::Context, out: &mut Vec<Do>) {
        let key = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if let Some(Ask::Delete(paths, permanent)) = &self.ask {
            if key(Modifiers::NONE, Key::Enter) {
                out.push(Do::Delete(paths.clone(), *permanent));
                self.ask = None;
            } else if key(Modifiers::NONE, Key::Escape) {
                self.ask = None;
            }
            return;
        }
        let hidden = self.show_hidden;
        // Shift first: a plain key's check would take the Shift one too.
        if key(Modifiers::SHIFT, Key::ArrowDown) {
            self.focused_mut().step(1, true, hidden);
        }
        if key(Modifiers::NONE, Key::ArrowDown) {
            self.focused_mut().step(1, false, hidden);
        }
        if key(Modifiers::SHIFT, Key::ArrowUp) {
            self.focused_mut().step(-1, true, hidden);
        }
        if key(Modifiers::NONE, Key::ArrowUp) {
            self.focused_mut().step(-1, false, hidden);
        }
        if key(Modifiers::NONE, Key::Home) {
            self.focused_mut().step(isize::MIN / 2, false, hidden);
        }
        if key(Modifiers::NONE, Key::End) {
            self.focused_mut().step(isize::MAX / 2, false, hidden);
        }
        if key(Modifiers::NONE, Key::PageDown) {
            self.focused_mut().step(15, false, hidden);
        }
        if key(Modifiers::NONE, Key::PageUp) {
            self.focused_mut().step(-15, false, hidden);
        }
        if key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || key(Modifiers::COMMAND, Key::Y) {
            out.push(Do::Undo(true));
        }
        if key(Modifiers::COMMAND, Key::Z) {
            out.push(Do::Undo(false));
        }
        if key(Modifiers::NONE, Key::Enter) {
            self.open_cursor(out);
        }
        if key(Modifiers::NONE, Key::Backspace) {
            self.focused_mut().go_up();
        }
        if key(Modifiers::ALT, Key::ArrowLeft) {
            self.focused_mut().go_back();
        }
        if key(Modifiers::ALT, Key::ArrowRight) {
            self.focused_mut().go_forward();
        }
        if key(Modifiers::ALT, Key::ArrowUp) {
            self.focused_mut().go_up();
        }
        if key(Modifiers::SHIFT, Key::Delete) {
            self.ask_delete(true);
        }
        if key(Modifiers::NONE, Key::Delete) {
            self.ask_delete(false);
        }
        if key(Modifiers::NONE, Key::F2) {
            self.rename_picked();
        }
        if key(Modifiers::NONE, Key::F5) {
            self.send_to_other(out, false);
        }
        if key(Modifiers::NONE, Key::F6) {
            self.send_to_other(out, true);
        }
        if key(Modifiers::NONE, Key::F7) || key(Modifiers::COMMAND | Modifiers::SHIFT, Key::N) {
            self.ask = Some(Ask::NewFolder(self.focused().dir.clone(), String::new()));
        }
        if key(Modifiers::COMMAND, Key::A) {
            let shown: BTreeSet<PathBuf> = self.focused().shown(hidden).iter().map(|e| e.path.clone()).collect();
            self.focused_mut().selected = shown;
        }
        // Ctrl+C, X and V arrive as Copy, Cut and Paste events, not as keys.
        let (copy, cut, paste) = ctx.input_mut(|i| {
            let mut found = (false, false, false);
            i.events.retain(|e| match e {
                egui::Event::Copy => {
                    found.0 = true;
                    false
                }
                egui::Event::Cut => {
                    found.1 = true;
                    false
                }
                egui::Event::Paste(_) => {
                    found.2 = true;
                    false
                }
                _ => true,
            });
            found
        });
        if copy || cut {
            let picked = self.focused().picked();
            if !picked.is_empty() {
                out.push(Do::Clip(picked, cut));
            }
        }
        if paste {
            out.push(Do::Paste(self.focused().dir.clone()));
        }
        if key(Modifiers::NONE, Key::Tab) && self.dual {
            self.focus = 1 - self.focus;
        }
        if key(Modifiers::COMMAND, Key::T) {
            self.panes[self.focus].new_tab();
        }
        if key(Modifiers::COMMAND, Key::R) {
            self.relist_all();
        }
        if self.pick.is_some() && key(Modifiers::NONE, Key::Escape) {
            out.push(Do::EndPick);
        }
        if key(Modifiers::NONE, Key::Escape) {
            self.focused_mut().selected.clear();
        }
    }

    fn ask_delete(&mut self, permanent: bool) {
        let picked = self.focused().picked();
        if !picked.is_empty() {
            self.ask = Some(Ask::Delete(picked, permanent));
        }
    }

    /// Enter, or a double click: a folder opens in the pane, a file in the editor.
    fn open_cursor(&mut self, out: &mut Vec<Do>) {
        let folder = self.focused();
        let Some(path) = folder.cursor.clone().filter(|c| folder.selected.contains(c)) else { return };
        if path.is_dir() {
            self.focused_mut().go(path);
        } else {
            out.push(Do::Open(path));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, project: Option<&Path>, can_paste: bool, out: &mut Vec<Do>) {
        let now = ui.input(|i| i.time);
        for pane in &mut self.panes {
            pane.folder_mut().relist(now);
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(RELIST_SECS));
        let pal = theme::colors();
        egui::Frame::new().fill(pal.editor_bg).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            self.pick_bar(ui, out);
            self.toolbar(ui, can_paste, out);
            self.ask_bar(ui, out);
            ui.add_space(4.0);
            let room = ui.available_rect_before_wrap();
            // When room is short the preview narrows, then it and the places step aside for the panes.
            let places_width = if room.width() >= 640.0 { PLACES_WIDTH } else { 0.0 };
            let preview_width = match room.width() {
                w if w >= 980.0 => PREVIEW_WIDTH,
                w if w >= 820.0 => 200.0,
                _ => 0.0,
            };
            let places = egui::Rect::from_min_size(room.min, egui::vec2(places_width, room.height()));
            let preview = egui::Rect::from_min_max(egui::pos2(room.right() - preview_width, room.top()), room.max);
            let gap = |w: f32| if w > 0.0 { 8.0 } else { 0.0 };
            let panes = egui::Rect::from_min_max(
                egui::pos2(places.right() + gap(places_width), room.top()),
                egui::pos2(preview.left() - gap(preview_width), room.bottom()),
            );
            if places_width > 0.0 {
                ui.scope_builder(egui::UiBuilder::new().max_rect(places), |ui| self.places(ui, project));
            }
            if preview_width > 0.0 {
                ui.scope_builder(egui::UiBuilder::new().max_rect(preview), |ui| self.preview_ui(ui));
            }
            if self.dual {
                let half = (panes.width() - 8.0) / 2.0;
                let left = egui::Rect::from_min_size(panes.min, egui::vec2(half, panes.height()));
                let right = egui::Rect::from_min_max(egui::pos2(left.right() + 8.0, panes.top()), panes.max);
                ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| self.pane_ui(ui, 0, out));
                ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| self.pane_ui(ui, 1, out));
            } else {
                self.focus = 0;
                ui.scope_builder(egui::UiBuilder::new().max_rect(panes), |ui| self.pane_ui(ui, 0, out));
            }
            ui.allocate_rect(room, Sense::hover());
        });
    }

    /// While Open File or Open Folder is choosing: what will open, and the button that does it.
    fn pick_bar(&mut self, ui: &mut egui::Ui, out: &mut Vec<Do>) {
        let Some(pick) = self.pick else { return };
        let pal = theme::colors();
        let dir = self.focused().dir.clone();
        let picked = self.focused().picked();
        let choice = &mut self.choice;
        egui::Frame::new()
            .fill(pal.accent.gamma_multiply(0.15))
            .stroke(egui::Stroke::new(1.0, pal.accent))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let open = match pick {
                        PickFor::Folder => {
                            // The one folder picked, else the folder showing.
                            let target = match picked.as_slice() {
                                [one] if one.is_dir() => one.clone(),
                                _ => dir.clone(),
                            };
                            ui.label(t!("Choose a folder to open as the project."));
                            let label = t!("Open \"{name}\"", name = name_of(&target));
                            ui.button(RichText::new(label).strong()).clicked().then_some(Do::OpenProject(target))
                        }
                        PickFor::Files => {
                            let files: Vec<PathBuf> = picked.iter().filter(|p| !p.is_dir()).cloned().collect();
                            ui.label(t!("Choose files to open (double-click one, or pick several)."));
                            let label = match files.as_slice() {
                                [] => t!("Open").to_owned(),
                                [one] => t!("Open \"{name}\"", name = name_of(one)),
                                many => t!("Open {n} files", n = many.len()),
                            };
                            let button = egui::Button::new(RichText::new(label).strong());
                            ui.add_enabled(!files.is_empty(), button).clicked().then_some(Do::OpenFiles(files))
                        }
                        PickFor::Choose => choice.as_mut().and_then(|c| choice_bar(ui, c, &dir, &picked)),
                    };
                    if let Some(open) = open {
                        out.push(open);
                    }
                    if ui.button(t!("Cancel")).on_hover_text(t!("Escape")).clicked() {
                        out.push(Do::EndPick);
                    }
                });
            });
        ui.add_space(4.0);
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, can_paste: bool, out: &mut Vec<Do>) {
        let picked = self.focused().picked();
        let one = picked.len() == 1;
        let any = !picked.is_empty();
        let to_other = self.dual && any;
        let roomy = self.dual || ui.available_width() > 560.0;
        ui.horizontal_wrapped(|ui| {
            if ui.button(t!("New folder")).on_hover_text("F7").clicked() {
                self.ask = Some(Ask::NewFolder(self.focused().dir.clone(), String::new()));
            }
            if ui.add_enabled(one, egui::Button::new(t!("Rename"))).on_hover_text("F2").clicked() {
                self.rename_picked();
            }
            // With one pane on a phone, they would only take its room.
            if roomy {
                if ui.add_enabled(to_other, egui::Button::new(t!("Copy to other pane"))).on_hover_text("F5").clicked() {
                    self.send_to_other(out, false);
                }
                if ui.add_enabled(to_other, egui::Button::new(t!("Move to other pane"))).on_hover_text("F6").clicked() {
                    self.send_to_other(out, true);
                }
            }
            if ui
                .add_enabled(any, egui::Button::new(t!("Delete")))
                .on_hover_text(t!("Delete; Shift+Delete for good"))
                .clicked()
            {
                self.ask_delete(false);
            }
            ui.separator();
            if ui.add_enabled(any, egui::Button::new(t!("Copy"))).on_hover_text(t!("Ctrl+C")).clicked() {
                out.push(Do::Clip(picked.clone(), false));
            }
            if ui.add_enabled(any, egui::Button::new(t!("Cut"))).on_hover_text(t!("Ctrl+X")).clicked() {
                out.push(Do::Clip(picked.clone(), true));
            }
            if ui.add_enabled(can_paste, egui::Button::new(t!("Paste"))).on_hover_text(t!("Ctrl+V")).clicked() {
                out.push(Do::Paste(self.focused().dir.clone()));
            }
            ui.separator();
            ui.toggle_value(&mut self.dual, t!("Two panes")).on_hover_text(t!("Tab moves between them"));
            ui.toggle_value(&mut self.show_hidden, t!("Hidden files"));
            let here = self.focused().dir.clone();
            let marked = self.bookmarks.contains(&here);
            if ui
                .selectable_label(marked, t!("Bookmark"))
                .on_hover_text(t!("Keep this folder under Bookmarks"))
                .clicked()
            {
                if marked {
                    self.bookmarks.retain(|b| *b != here);
                } else {
                    self.bookmarks.push(here);
                }
            }
        });
    }

    fn ask_bar(&mut self, ui: &mut egui::Ui, out: &mut Vec<Do>) {
        let Some(ask) = &mut self.ask else { return };
        let pal = theme::colors();
        let mut done: Option<bool> = None;
        egui::Frame::new().fill(pal.hover_bg).corner_radius(6.0).inner_margin(egui::Margin::symmetric(8, 6)).show(
            ui,
            |ui| {
                ui.horizontal_wrapped(|ui| match ask {
                    Ask::Delete(paths, permanent) => {
                        let what = match paths.as_slice() {
                            [one] => format!("\"{}\"", name_of(one)),
                            many => format!("these {}", count(many.len())),
                        };
                        if *permanent {
                            ui.label(t!("Delete {what} for good? This can't be undone.", what = what));
                        } else {
                            ui.label(t!("Move {what} to the Recycle Bin?", what = what));
                        }
                        let yes = if *permanent { t!("Delete") } else { t!("Move to Recycle Bin") };
                        if ui.button(yes).clicked() {
                            done = Some(true);
                        }
                        if ui.button(t!("Cancel")).clicked() {
                            done = Some(false);
                        }
                    }
                    Ask::NewFolder(_, name) | Ask::Rename(_, name) => {
                        let edit = ui.add(egui::TextEdit::singleline(name).hint_text(t!("Name")).desired_width(260.0));
                        if !edit.has_focus() && !edit.lost_focus() {
                            edit.request_focus();
                        }
                        if edit.lost_focus() {
                            let enter = ui.input(|i| i.key_pressed(Key::Enter));
                            done = Some(enter);
                        }
                        if ui.button(t!("OK")).clicked() {
                            done = Some(true);
                        }
                        if ui.button(t!("Cancel")).clicked() {
                            done = Some(false);
                        }
                    }
                });
            },
        );
        match (done, self.ask.take()) {
            (Some(true), Some(Ask::Delete(paths, permanent))) => out.push(Do::Delete(paths, permanent)),
            (Some(true), Some(Ask::NewFolder(dir, name))) if !name.trim().is_empty() => {
                out.push(Do::NewFolder(dir, name.trim().to_owned()));
            }
            (Some(true), Some(Ask::Rename(path, name))) if !name.trim().is_empty() => {
                out.push(Do::Rename(path, name.trim().to_owned()));
            }
            (Some(_), _) => {}
            (None, ask) => self.ask = ask,
        }
    }

    fn places(&mut self, ui: &mut egui::Ui, project: Option<&Path>) {
        let pal = theme::colors();
        let mut go = None;
        let mut unmark = None;
        egui::ScrollArea::vertical().id_salt("fm_places").auto_shrink([false, false]).show(ui, |ui| {
            let heading = |ui: &mut egui::Ui, text: &str| {
                ui.add_space(4.0);
                ui.label(RichText::new(text).small().strong().color(pal.text_dim));
            };
            let here = self.focused().dir.clone();
            let mut place = |ui: &mut egui::Ui, name: &str, dir: &Path, icon: Icon| {
                let current = here == dir;
                let resp = ui
                    .horizontal(|ui| {
                        icons::show(ui, icon, 14.0, pal.text_dim);
                        ui.selectable_label(current, name)
                    })
                    .inner
                    .on_hover_text(dir.display().to_string());
                if resp.clicked() {
                    go = Some(dir.to_path_buf());
                }
                resp
            };
            if let Some(root) = project {
                heading(ui, t!("PROJECT"));
                place(ui, &name_of(root), root, Icon::FolderOpen);
            }
            heading(ui, t!("PLACES"));
            let outside = crate::hooks::outside();
            let storage = outside.map(|o| (o.storage)());
            let cards = match &storage {
                Some(crate::hooks::Storage::Allowed(cards)) => cards.as_slice(),
                _ => &[],
            };
            for (name, dir) in cards {
                place(ui, name, dir, Icon::Folder);
            }
            // The device's storage may be among the places known from the start, too.
            for (name, dir) in dir_listing::places().into_iter().filter(|(_, d)| !cards.iter().any(|c| c.1 == *d)) {
                place(ui, &name, &dir, Icon::Folder);
            }
            if let Some(outside) = outside {
                let ask = |ui: &mut egui::Ui, text: &str, help: &str, what: &crate::hooks::Notify| {
                    ui.horizontal(|ui| {
                        icons::show(ui, Icon::FolderOpen, 14.0, pal.text_dim);
                        if ui.selectable_label(false, text).on_hover_text(help).clicked() {
                            what();
                        }
                    });
                };
                if cards.is_empty() {
                    let help = t!("Android asks whether Coiman may open the files on this device.");
                    ask(ui, t!("This device..."), help, &outside.allow);
                }
                let help = t!("Files of other apps and of clouds, in Android's own file chooser.");
                ask(ui, t!("From other apps..."), help, &outside.choose);
            }
            heading(ui, t!("BOOKMARKS"));
            if self.bookmarks.is_empty() {
                let none =
                    RichText::new(t!("None yet: Bookmark keeps the folder showing.")).small().color(pal.text_dim);
                ui.add(egui::Label::new(none).wrap());
            }
            for dir in self.bookmarks.clone() {
                let resp = place(ui, &name_of(&dir), &dir, Icon::Pin);
                crate::ui::theme::context_menu(&resp, |ui| {
                    if ui.button(t!("Remove bookmark")).clicked() {
                        unmark = Some(dir.clone());
                        ui.close();
                    }
                });
            }
        });
        if let Some(dir) = go {
            self.focused_mut().go(dir);
        }
        if let Some(dir) = unmark {
            self.bookmarks.retain(|b| *b != dir);
        }
    }

    fn pane_ui(&mut self, ui: &mut egui::Ui, which: usize, out: &mut Vec<Do>) {
        let pal = theme::colors();
        let focused = self.focus == which && self.dual;
        let rect = ui.max_rect();
        if ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| rect.contains(p))) {
            self.focus = which;
        }
        let stroke = if focused { pal.accent } else { pal.border };
        ui.painter().rect_stroke(rect, 8.0, egui::Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
        let inner = rect.shrink(6.0);
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            self.tabs_row(ui, which);
            self.nav_row(ui, which, out);
            self.list(ui, which, out);
        });
    }

    fn tabs_row(&mut self, ui: &mut egui::Ui, which: usize) {
        let pane = &mut self.panes[which];
        let mut close = None;
        let mut pick = None;
        ui.horizontal(|ui| {
            for (i, tab) in pane.tabs.iter().enumerate() {
                let resp = ui.selectable_label(i == pane.tab, tab.title()).on_hover_text(tab.dir.display().to_string());
                if resp.clicked() {
                    pick = Some(i);
                }
                if resp.middle_clicked() {
                    close = Some(i);
                }
                crate::ui::theme::context_menu(&resp, |ui| {
                    if ui.add_enabled(pane.tabs.len() > 1, egui::Button::new(t!("Close tab"))).clicked() {
                        close = Some(i);
                        ui.close();
                    }
                });
            }
            if ui.small_button("+").on_hover_text(t!("New tab (Ctrl+T)")).clicked() {
                pick = Some(usize::MAX);
            }
        });
        match pick {
            Some(usize::MAX) => pane.new_tab(),
            Some(i) => pane.tab = i,
            None => {}
        }
        if let Some(i) = close {
            pane.close_tab(i);
        }
    }

    fn nav_row(&mut self, ui: &mut egui::Ui, which: usize, out: &mut Vec<Do>) {
        let folder = self.panes[which].folder_mut();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!folder.back.is_empty(), egui::Button::new("←"))
                .on_hover_text(t!("Back (Alt+Left)"))
                .clicked()
            {
                folder.go_back();
            }
            if ui
                .add_enabled(!folder.forward.is_empty(), egui::Button::new("→"))
                .on_hover_text(t!("Forward (Alt+Right)"))
                .clicked()
            {
                folder.go_forward();
            }
            if ui
                .add_enabled(folder.dir.parent().is_some(), egui::Button::new("↑"))
                .on_hover_text(t!("Up (Backspace)"))
                .clicked()
            {
                folder.go_up();
            }
            let filter_width = 140.0_f32.min(ui.available_width() * 0.35);
            let path_width = (ui.available_width() - filter_width - 8.0).max(60.0);
            let path = ui.add(egui::TextEdit::singleline(&mut folder.path_text).desired_width(path_width));
            if path.lost_focus() {
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    let typed = PathBuf::from(folder.path_text.trim());
                    if typed.is_dir() {
                        folder.go(typed);
                    } else {
                        out.push(Do::Note(t!("No folder at {path}", path = typed.display())));
                        folder.path_text = folder.dir.display().to_string();
                    }
                } else {
                    folder.path_text = folder.dir.display().to_string();
                }
            }
            ui.add(
                egui::TextEdit::singleline(&mut folder.filter)
                    .hint_text(t!("Filter, or *.rs"))
                    .desired_width(filter_width),
            );
        });
    }

    fn list(&mut self, ui: &mut egui::Ui, which: usize, out: &mut Vec<Do>) {
        let pal = theme::colors();
        let hidden = self.show_hidden;
        let folder = self.panes[which].folder_mut();
        if let Some(e) = &folder.error {
            ui.label(RichText::new(t!("Can't read this folder: {e}", e = e)).color(pal.text_dim));
            return;
        }
        let width = ui.available_width();
        // Columns beside the name, as many as fit: Type goes first, then Modified, then Size.
        let mut columns = Vec::new();
        let mut used = NAME_MIN;
        for (by, label, w) in [
            (SortBy::Size, t!("Size"), SIZE_WIDTH),
            (SortBy::Modified, t!("Modified"), DATE_WIDTH),
            (SortBy::Kind, t!("Type"), KIND_WIDTH),
        ] {
            if used + w <= width {
                used += w;
                columns.push((by, label, w));
            }
        }
        let name_width = width - columns.iter().map(|c| c.2).sum::<f32>();
        // Headers: a click sorts by the column, again reverses.
        let mut sort = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (by, label, w) in std::iter::once((SortBy::Name, t!("Name"), name_width)).chain(columns.iter().copied())
            {
                let arrow = if folder.sort == by { if folder.descending { " ▼" } else { " ▲" } } else { "" };
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, ROW), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rect, 3.0, pal.hover_bg);
                }
                ui.painter().text(
                    rect.left_center() + egui::vec2(6.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    format!("{label}{arrow}"),
                    egui::FontId::proportional(12.5),
                    pal.text_dim,
                );
                if resp.clicked() {
                    sort = Some(by);
                }
            }
        });
        if let Some(by) = sort {
            folder.descending = folder.sort == by && !folder.descending;
            folder.sort = by;
            folder.resort();
        }
        ui.separator();
        let shown: Vec<Entry> = folder.shown(hidden).into_iter().cloned().collect();
        let dir = folder.dir.clone();
        let mods = ui.input(|i| i.modifiers);
        let mut clicked = None;
        let mut opened = None;
        let choosing = self.pick.is_some();
        // A finger dragged over the list scrolls it.
        let finger = crate::hooks::has_clear_area();
        let sense = if finger { Sense::click() } else { Sense::click_and_drag() };
        let mut dropped: Option<(Vec<PathBuf>, PathBuf)> = None;
        let mut os_spots: Vec<(egui::Rect, PathBuf)> = Vec::new();
        let scroll_to = folder.scroll_to_cursor.then(|| folder.cursor.clone()).flatten();
        folder.scroll_to_cursor = false;
        let font = egui::FontId::proportional(13.0);
        let area = egui::ScrollArea::vertical().id_salt(("fm_list", which)).auto_shrink([false, false]);
        let list = area.show(ui, |ui| {
            if shown.is_empty() {
                let note = if folder.entries.is_empty() {
                    t!("This folder is empty.")
                } else {
                    t!("Nothing matches the filter.")
                };
                ui.label(RichText::new(note).color(pal.text_dim));
            }
            for entry in &shown {
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, ROW), sense);
                if scroll_to.as_ref() == Some(&entry.path) {
                    ui.scroll_to_rect(rect, None);
                }
                let picked = folder.selected.contains(&entry.path);
                let painter = ui.painter();
                if picked {
                    painter.rect_filled(rect, 4.0, pal.accent.gamma_multiply(0.25));
                } else if resp.hovered() {
                    painter.rect_filled(rect, 4.0, pal.hover_bg);
                }
                let icon =
                    egui::Rect::from_center_size(rect.left_center() + egui::vec2(14.0, 0.0), egui::vec2(15.0, 15.0));
                if entry.is_dir {
                    icons::paint_folder(painter, icon, &entry.name, false, pal.text_dim);
                } else {
                    icons::paint_file(painter, icon, &entry.name);
                }
                let color = if entry.hidden { pal.text_dim } else { pal.text };
                let name_rect = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + 28.0, rect.top()),
                    egui::pos2(rect.left() + name_width - 4.0, rect.bottom()),
                );
                painter.with_clip_rect(name_rect).text(
                    name_rect.left_center(),
                    egui::Align2::LEFT_CENTER,
                    &entry.name,
                    font.clone(),
                    color,
                );
                let mut x = rect.left() + name_width;
                let size = if entry.is_dir { String::new() } else { dir_listing::human_size(entry.size) };
                let date = entry.modified.map(dir_listing::date_text).unwrap_or_default();
                for (by, _, w) in &columns {
                    let (text, w, right) = match by {
                        SortBy::Size => (size.clone(), *w, true),
                        SortBy::Modified => (date.clone(), *w, false),
                        _ => (t!(&dir_listing::kind(entry)).to_owned(), *w, false),
                    };
                    let (pos, align) = if right {
                        (egui::pos2(x + w - 12.0, rect.center().y), egui::Align2::RIGHT_CENTER)
                    } else {
                        (egui::pos2(x + 6.0, rect.center().y), egui::Align2::LEFT_CENTER)
                    };
                    painter.text(pos, align, text, font.clone(), pal.text_dim);
                    x += w;
                }
                // Dragging carries the picked entries, or this one alone if it isn't picked.
                let carried = if picked { folder.picked() } else { vec![entry.path.clone()] };
                resp.dnd_set_drag_payload(DraggedFiles(carried));
                if entry.is_dir {
                    os_spots.push((rect.intersect(ui.clip_rect()), entry.path.clone()));
                    if resp.dnd_hover_payload::<DraggedFiles>().is_some() {
                        painter.rect_stroke(rect, 4.0, egui::Stroke::new(1.0, pal.accent), egui::StrokeKind::Inside);
                    }
                    if let Some(files) = resp.dnd_release_payload::<DraggedFiles>() {
                        dropped = Some((files.0.clone(), entry.path.clone()));
                    }
                }
                if resp.clicked() {
                    clicked = Some(entry.path.clone());
                    // A finger opens with one tap, as a phone's own files do; holding shows the menu.
                    if finger && (entry.is_dir || !choosing) {
                        opened = Some(entry.clone());
                    }
                }
                if resp.double_clicked() {
                    opened = Some(entry.clone());
                }
                crate::ui::theme::context_menu(&resp, |ui| {
                    if !folder.selected.contains(&entry.path) {
                        folder.pick_only(&entry.path);
                    }
                    let picked = folder.picked();
                    if ui.button(if entry.is_dir { t!("Open") } else { t!("Open in editor") }).clicked() {
                        opened = Some(entry.clone());
                        ui.close();
                    }
                    if ui.button(t!("Copy")).clicked() {
                        out.push(Do::Clip(picked.clone(), false));
                        ui.close();
                    }
                    if ui.button(t!("Cut")).clicked() {
                        out.push(Do::Clip(picked.clone(), true));
                        ui.close();
                    }
                    if ui.add_enabled(picked.len() == 1, egui::Button::new(t!("Rename"))).clicked() {
                        self.ask = Some(Ask::Rename(entry.path.clone(), entry.name.clone()));
                        ui.close();
                    }
                    if ui.button(t!("Delete")).clicked() {
                        self.ask = Some(Ask::Delete(picked.clone(), false));
                        ui.close();
                    }
                    if ui.button(t!("Copy path")).clicked() {
                        ui.ctx().copy_text(entry.path.display().to_string());
                        ui.close();
                    }
                    if ui.button(t!("Properties")).clicked() {
                        out.push(Do::Properties(entry.path.clone()));
                        ui.close();
                    }
                    let opens = !entry.is_dir && !crate::ui::os_files::runs(&entry.path);
                    if !cfg!(target_os = "android") && opens && ui.button(t!("Open in default program")).clicked() {
                        out.push(Do::OpenOutside(entry.path.clone()));
                        ui.close();
                    }
                });
            }
        });
        // Let go on the list itself (not on a folder in it): into this pane's folder.
        let background = ui.interact(list.inner_rect, egui::Id::unique(("fm_drop", which)), Sense::hover());
        // Files from other programs: the pane's folder, or a folder in it.
        crate::ui::os_files::spot(ui.ctx(), list.inner_rect, crate::ui::os_files::Spot::Folder(dir.clone()));
        for (rect, folder) in os_spots.into_iter().filter(|(r, _)| r.is_positive()) {
            crate::ui::os_files::spot(ui.ctx(), rect, crate::ui::os_files::Spot::Folder(folder));
        }
        if dropped.is_none()
            && let Some(files) = background.dnd_release_payload::<DraggedFiles>()
        {
            dropped = Some((files.0.clone(), dir.clone()));
        }
        if let Some(path) = clicked {
            folder.click(&path, mods, hidden);
        }
        if let Some(entry) = opened {
            folder.pick_only(&entry.path);
            if entry.is_dir {
                folder.go(entry.path);
            } else {
                out.push(Do::Open(entry.path));
            }
        }
        if let Some((files, to)) = dropped {
            let files: Vec<PathBuf> = files.into_iter().filter(|f| *f != to).collect();
            if !files.is_empty() {
                // Ctrl held copies, as desktop file managers do; otherwise it moves.
                out.push(if mods.command { Do::Copy(files, to) } else { Do::Move(files, to) });
            }
        }
    }

    fn preview_ui(&mut self, ui: &mut egui::Ui) {
        let pal = theme::colors();
        // The pane's fields only, so the preview's cache can change meanwhile.
        let hidden = self.show_hidden;
        let folder = self.panes[self.focus].folder();
        let picked: Vec<&Entry> = folder.entries.iter().filter(|e| folder.selected.contains(&e.path)).collect();
        egui::ScrollArea::vertical().id_salt("fm_preview").auto_shrink([false, false]).show(ui, |ui| {
            match picked.as_slice() {
                [] => {
                    ui.label(RichText::new(folder.title()).strong());
                    let shown = folder.shown(hidden);
                    let files = shown.iter().filter(|e| !e.is_dir).count();
                    let dirs = shown.len() - files;
                    let bytes: u64 = shown.iter().map(|e| e.size).sum();
                    ui.label(
                        RichText::new(format!(
                            "{}, {}, {}",
                            tn!("{n} folder", "{n} folders", dirs),
                            tn!("{n} file", "{n} files", files),
                            dir_listing::human_size(bytes)
                        ))
                        .color(pal.text_dim),
                    );
                }
                [entry] => {
                    let entry = (*entry).clone();
                    let fresh = self.preview.as_ref().is_some_and(|(p, m, _)| *p == entry.path && *m == entry.modified);
                    if !fresh {
                        self.preview = Some((entry.path.clone(), entry.modified, preview_of(&entry)));
                    }
                    ui.label(RichText::new(&entry.name).strong());
                    let row = |ui: &mut egui::Ui, key: &str, value: String| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(key).color(pal.text_dim));
                            ui.label(value);
                        });
                    };
                    row(ui, t!("Type"), t!(&dir_listing::kind(&entry)).to_owned());
                    if !entry.is_dir {
                        row(ui, t!("Size"), format!("{} ({} bytes)", dir_listing::human_size(entry.size), entry.size));
                    }
                    if let Some(m) = entry.modified {
                        row(ui, t!("Modified"), dir_listing::date_text(m));
                    }
                    if entry.readonly {
                        row(ui, t!("Access"), "read-only".to_owned());
                    }
                    ui.label(RichText::new(entry.path.display().to_string()).small().color(pal.text_dim));
                    ui.separator();
                    match self.preview.as_ref().map(|(.., p)| p) {
                        Some(Preview::Text(text)) => {
                            ui.label(RichText::new(text).monospace().size(11.5));
                        }
                        Some(Preview::Picture(w, h)) => {
                            ui.label(t!("Picture, {w} × {h} pixels", w = w, h = h));
                        }
                        Some(Preview::Folder(n)) => {
                            ui.label(format!("{} inside", count(*n)));
                        }
                        Some(Preview::Binary) => {
                            ui.label(RichText::new(t!("Not text: no preview")).color(pal.text_dim));
                        }
                        Some(Preview::TooLarge) => {
                            ui.label(RichText::new(t!("Too large to preview")).color(pal.text_dim));
                        }
                        Some(Preview::Unreadable(e)) => {
                            ui.label(RichText::new(t!("Can't read it: {e}", e = e)).color(pal.text_dim));
                        }
                        None => {}
                    }
                }
                many => {
                    let bytes: u64 = many.iter().map(|e| e.size).sum();
                    ui.label(RichText::new(format!("{} picked", count(many.len()))).strong());
                    ui.label(RichText::new(dir_listing::human_size(bytes)).color(pal.text_dim));
                }
            }
        });
    }
}

impl CodeApp {
    /// Opens the File Manager, at `dir` when given (else where it was, the project, or home).
    pub(crate) fn open_file_manager(&mut self, dir: Option<PathBuf>) {
        self.file_manager.to_open = Some((dir, None));
    }

    /// Reveal: the File Manager opens at the folder holding `path`, with it picked.
    pub(crate) fn reveal_in_file_manager(&mut self, path: &Path) {
        let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) else {
            self.open_file_manager(Some(path.to_path_buf()));
            return;
        };
        self.file_manager.reveal = Some(path.to_path_buf());
        self.open_file_manager(Some(dir.to_path_buf()));
    }

    /// Open File and Open Folder: the File Manager chooses, starting where that last chose.
    pub(crate) fn pick_with_file_manager(&mut self, pick: PickFor) {
        let kind = if pick == PickFor::Folder { "open_folder" } else { "open_file" };
        let dir = self.dialog_dirs.get(kind).map(Path::to_path_buf).or_else(|| self.explorer.root.clone());
        self.file_manager.to_open = Some((dir, Some(pick)));
    }

    /// The answer to the choice asked: remembered where, and handed on.
    fn file_chosen(&mut self, path: PathBuf) {
        let choice = self.file_manager.view.as_mut().and_then(|v| v.choice.take());
        self.end_pick();
        if let Some(c) = choice {
            self.dialog_chose(&c.kind, &path);
            self.file_manager.chosen.push((c.then, path));
        }
    }

    /// Picking is over: the File Manager goes if it came for that alone.
    fn end_pick(&mut self) {
        let closes = self.file_manager.view.as_ref().is_some_and(|v| v.pick_closes);
        if closes {
            self.close_file_manager_tab();
        } else if let Some(view) = &mut self.file_manager.view {
            view.pick = None;
            view.choice = None;
        }
    }

    pub(crate) fn file_manager_tab(&self) -> Option<(String, bool)> {
        let view = self.file_manager.view.as_ref()?;
        Some((t!("Files: {name}", name = view.focused().title()), view.showing))
    }

    pub(crate) fn hide_file_manager(&mut self) {
        if let Some(view) = &mut self.file_manager.view {
            view.showing = false;
        }
    }

    pub(crate) fn show_file_manager_tab(&mut self) {
        let over = self.docs.get(self.active).map(|d| d.uid);
        if let Some(view) = &mut self.file_manager.view {
            view.showing = true;
            view.over = over;
        }
    }

    pub(crate) fn close_file_manager_tab(&mut self) {
        self.file_manager.view = None;
    }

    /// The keys, taken before the shortcuts when the view is in front and no text box or the
    /// terminal has the keyboard. Says whether it took any.
    pub(crate) fn file_manager_keys(&mut self, ctx: &egui::Context) -> bool {
        let Some(view) = self.file_manager.view.as_mut().filter(|v| v.showing) else { return false };
        if ctx.egui_wants_keyboard_input() || self.terminal.has_focus(ctx) {
            return false;
        }
        let before = ctx.input(|i| i.events.len());
        let mut out = Vec::new();
        view.keys(ctx, &mut out);
        let took = ctx.input(|i| i.events.len()) != before || !out.is_empty();
        self.file_manager_do(ctx, out);
        took
    }

    /// Shows the File Manager in place of the editor. Says whether it did.
    pub(crate) fn file_manager_view(&mut self, ui: &mut egui::Ui) -> bool {
        let active = self.docs.get(self.active).map(|d| d.uid);
        if let Some((dir, pick)) = self.file_manager.to_open.take() {
            let was_showing = self.file_manager.view.as_ref().is_some_and(|v| v.showing && v.over == active);
            self.hide_logs();
            self.hide_bytes();
            self.hide_image();
            let dir = dir.filter(|d| d.is_dir());
            match &mut self.file_manager.view {
                Some(view) => {
                    if let Some(dir) = dir {
                        view.focused_mut().go(dir);
                    }
                }
                None => {
                    let fallback = self
                        .explorer
                        .root
                        .clone()
                        .or_else(|| dir_listing::places().first().map(|p| p.1.clone()))
                        .unwrap_or_else(|| PathBuf::from("."));
                    self.file_manager.view = Some(View::new(Saved::load(), dir, fallback));
                }
            }
            if let Some(view) = &mut self.file_manager.view {
                view.showing = true;
                view.over = active;
                view.pick = pick;
                view.pick_closes = pick.is_some() && !was_showing;
                view.choice = if pick == Some(PickFor::Choose) { self.file_manager.choice.take() } else { None };
                if let Some(path) = self.file_manager.reveal.take() {
                    let folder = view.focused_mut();
                    if path.parent() == Some(folder.dir.as_path()) {
                        folder.pick_only(&path);
                        folder.scroll_to_cursor = true;
                    }
                }
            }
        }
        if let Some(view) = self.file_manager.view.as_mut().filter(|v| v.over != active) {
            view.showing = false;
        }
        let Some(mut view) = self.file_manager.view.take() else { return false };
        if !view.showing {
            self.file_manager.view = Some(view);
            return false;
        }
        let mut out = Vec::new();
        let project = self.explorer.root.clone();
        view.ui(ui, project.as_deref(), self.explorer.can_paste(), &mut out);
        let saved = view.saved();
        if saved != view.stored {
            if let Err(e) = saved.store() {
                self.status = Some(t!("Could not save the File Manager's bookmarks: {e}", e = e));
            }
            view.stored = saved;
        }
        self.file_manager.view = Some(view);
        self.file_manager_do(ui.ctx(), out);
        true
    }

    pub(crate) fn file_manager_shown(&self) -> bool {
        self.file_manager.view.as_ref().is_some_and(|v| v.showing)
    }

    fn file_manager_do(&mut self, ctx: &egui::Context, out: Vec<Do>) {
        if out.is_empty() {
            return;
        }
        let picking_files = self.file_manager.view.as_ref().is_some_and(|v| v.pick == Some(PickFor::Files));
        // Choosing a file for another command: one opened (double-clicked) is the choice.
        let choosing_file = self
            .file_manager
            .view
            .as_ref()
            .filter(|v| v.pick == Some(PickFor::Choose))
            .and_then(|v| v.choice.as_ref())
            .filter(|c| c.pick == PickKind::File)
            .cloned();
        for action in out {
            match action {
                Do::Open(path) if choosing_file.as_ref().is_some_and(|c| c.fits(&path)) => {
                    self.file_chosen(path);
                }
                Do::Open(_) if choosing_file.is_some() => self.status = choosing_file.as_ref().map(Choice::wants),
                Do::Chosen(path) => self.file_chosen(path),
                Do::Properties(path) => self.show_properties(ctx, &path),
                // Choosing for Open File: a file opened is the choice.
                Do::Open(path) if picking_files => {
                    self.dialog_chose("open_file", &path);
                    self.end_pick();
                    self.open_file(&path);
                }
                Do::Open(path) => self.open_file(&path),
                Do::OpenProject(dir) => {
                    self.dialog_chose("open_folder", &dir);
                    self.end_pick();
                    self.open_folder(dir);
                }
                Do::OpenFiles(files) => {
                    if let Some(first) = files.first() {
                        self.dialog_chose("open_file", first);
                    }
                    self.end_pick();
                    for file in &files {
                        self.open_file(file);
                    }
                }
                Do::EndPick => self.end_pick(),
                Do::Move(files, dir) => self.move_into(&files, &dir),
                Do::Undo(redo) => self.undo_file_operation(ctx, redo),
                Do::Copy(files, dir) => {
                    let failed = Self::copy_into_paths(&files, &dir);
                    self.explorer.refresh();
                    self.finder.mark_stale();
                    self.status = Some(if failed.is_empty() {
                        t!("Copied {what} to {to}", what = count(files.len()), to = name_of(&dir))
                    } else {
                        t!("Could not copy {what}", what = failed.join("; "))
                    });
                }
                Do::Delete(paths, permanent) => self.start_delete(ctx, paths, permanent),
                Do::Rename(path, name) => {
                    self.path_target = Some(path);
                    self.finish_rename_path(&name);
                }
                Do::NewFolder(dir, name) => {
                    self.path_target = Some(dir);
                    self.finish_new_path(&name, true);
                }
                Do::Clip(files, cut) => {
                    let what = count(files.len());
                    self.explorer.set_clipboard(files, cut);
                    self.status = Some(if cut {
                        t!("Cut {what}: paste in a folder here, in the Explorer or in another program", what = what)
                    } else {
                        t!("Copied {what}: paste in a folder here, in the Explorer or in another program", what = what)
                    });
                }
                Do::Paste(dir) => self.paste_into(ctx, &dir),
                Do::OpenOutside(path) => {
                    if let Err(e) = crate::ui::os_files::open_default(&path) {
                        self.status = Some(e);
                    }
                }
                Do::Note(text) => self.status = Some(text),
            }
        }
        if let Some(view) = &mut self.file_manager.view {
            view.relist_all();
        }
    }
}
