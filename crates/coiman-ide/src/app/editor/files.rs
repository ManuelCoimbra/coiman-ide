//! Documents and files: open/save/close, hot exit, external changes and syntax sync.

use crate::app::editor::restoring::Restoring;
use crate::buffer::Indent;
use crate::document::Document;
use crate::session::{self, Session};
use crate::syntax::SyntaxWorker;
use crate::ui::explorer::ExplorerAction;
use crate::ui::palette::InputKind;
use crate::ui::theme;
use crate::watcher::same_path;
use coiman_core::project::file_undo::Action;
use coiman_core::project::op_journal::{Journal, Plan};
use coiman_core::{editor::editorconfig, editor::find};
use coiman_core::{project::project_tree, project::recent};
use std::path::{Path, PathBuf};

use crate::app::editor::undo_files;
use crate::app::{BACKUP_INTERVAL, CodeApp, PendingClose, SidebarView, repaint};

impl CodeApp {
    /// Takes in a deletion that finished in the background: the tree, then the status.
    pub(crate) fn pump_deleting(&mut self) {
        let Some(rx) = &self.deleting else { return };
        let Ok((gone, message)) = rx.try_recv() else { return };
        self.deleting = None;
        // In a remote folder's mirror, what is really gone here goes there too.
        let removed: Vec<std::path::PathBuf> = gone.iter().filter(|p| !p.exists()).cloned().collect();
        self.paths_deleted(&removed);
        self.explorer.forget(&gone);
        self.explorer.refresh();
        self.finder.mark_stale();
        self.status = Some(message);
    }

    /// Applies changes other programs made to files: reload clean tabs, flag
    /// conflicts and deletions, refresh the explorer and Quick Open index.
    pub(crate) fn pump_watcher(&mut self, ctx: &egui::Context) {
        self.pump_deleting();
        self.pump_undo_files();
        // The Explorer lists folders on its own thread; watch the ones it has
        // shown so changes there are reported without a recursive watch.
        for dir in self.explorer.take_watch_dirs() {
            self.watcher.watch_dir(&dir);
        }
        let changes = self.watcher.drain();
        if changes.git || changes.structure || !changes.paths.is_empty() {
            self.git_refresh_soon(ctx, 0.3);
        }
        if changes.structure || !changes.paths.is_empty() {
            self.plugin_panels_stale();
        }
        if changes.structure {
            self.explorer.refresh();
            self.finder.mark_stale();
        }
        self.every_file_changed(ctx, &changes.paths);
        for path in &changes.paths {
            if self.is_config_file(path) {
                self.settings_reload = true;
            }
            for i in 0..self.docs.len() {
                let doc = &mut self.docs[i];
                if doc.path.as_deref().is_some_and(|p| same_path(p, path)) {
                    let version = doc.buffer.version();
                    doc.check_disk();
                    // Reloaded with another program's changes: keep that version too.
                    if doc.buffer.version() != version && !doc.is_dirty() {
                        self.history_record(i, coiman_core::project::history::Source::External);
                    }
                }
            }
        }
    }

    /// Collects finished parses and sends the active document's latest text.
    pub(crate) fn pump_syntax(&mut self, ctx: &egui::Context) {
        let worker = self.syntax.get_or_insert_with(|| SyntaxWorker::spawn(repaint(ctx)));
        while let Some(parsed) = worker.try_recv() {
            if let Some(doc) = self.docs.iter_mut().find(|d| d.uid == parsed.uid)
                && let Some(ts) = &mut doc.ts
            {
                ts.accept(parsed);
            }
        }
        if let Some(doc) = self.docs.get_mut(self.active)
            && let Some(ts) = &mut doc.ts
        {
            ts.sync(doc.uid, &mut doc.buffer, worker);
        }
    }

    /// Restores the cheap parts of a session now and leaves the tabs for later frames.
    pub(crate) fn restore_session(&mut self, saved: Session) {
        use crate::app::slow_step;
        let mut clock = std::time::Instant::now();
        if let Some(root) = saved.root.clone().filter(|r| r.is_dir()) {
            self.open_folder(root);
        }
        slow_step("session: opening the folder", &mut clock);
        self.log_to_open = saved.log_view.clone().filter(|p| p.is_file());
        self.restore_log_views(saved.log_views.iter().filter(|p| p.is_file()).cloned().collect());
        self.at_cursor_restore(&saved.cursor_pins, saved.cursor_info_beside);
        self.rails.restore(&saved.right_tools, saved.panel_right);
        slow_step("session: restoring the side views", &mut clock);
        if saved.sidebar_hidden {
            self.sidebar_visible = false;
        }
        self.layout.saved = saved.layout.clone();
        self.terminals_to_restore = Some(saved.terminals.clone());
        self.sheet_pinned = saved.layout.side_pinned;
        self.tab_groups.list = saved.tab_groups.clone();
        let (docs, front) = saved.restore_docs();
        self.pending_docs = Restoring::new(docs, front);
    }

    /// Brings the saved tabs back a few per frame, so one slow file can't stall startup.
    pub(crate) fn pump_session(&mut self) {
        if let Some(saved) = self.pending_session.take() {
            self.restore_session(saved);
        }
        let restoring = !self.pending_docs.is_empty();
        let mut opened = 0usize;
        while opened < 3
            && let Some((doc, at, front)) = self.pending_docs.next()
        {
            self.untitled_counter = self.untitled_counter.max(doc.untitled_index());
            if front {
                self.add_doc(doc);
            } else {
                self.insert_doc(doc, at);
            }
            opened += 1;
        }
        if restoring && self.pending_docs.is_empty() {
            self.tidy_tab_groups();
        }
    }

    /// Writes the session if it changed. Returns false if writing failed.
    pub(crate) fn save_session(&mut self) -> bool {
        if self.measures_typing() {
            return true;
        }
        // Closed right after the start: the tabs that aren't back yet belong to it too.
        while !self.pending_docs.is_empty() {
            self.pump_session();
        }
        self.flush_activity();
        let mut session =
            Session::capture(self.explorer.root.as_deref(), &self.docs, self.active, self.settings.files.hot_exit);
        session.window = self.window;
        session.run_pins = self.cargo.run_pins.clone();
        session.log_view = self.log_view_path();
        session.log_views =
            self.log_view_paths().into_iter().filter(|p| Some(p) != session.log_view.as_ref()).collect();
        (session.cursor_pins, session.cursor_info_beside) = self.at_cursor_saved();
        session.right_tools = self.rails.saved();
        session.panel_right = self.rails.panel_right;
        session.sidebar_hidden = !self.sidebar_visible;
        session.layout = self.layout.saved.clone();
        session.layout.side_pinned = self.sheet_pinned;
        session.breakpoints = self.breakpoints_by_project();
        if self.settings.terminal.restore {
            session.terminals = self.terminal.saved();
        }
        session.tab_groups = self.tab_groups.list.clone();
        let json = session::to_json(&session);
        if json == self.last_session_json {
            return true;
        }
        match session::write(&json) {
            Ok(()) => {
                self.last_session_json = json;
                true
            }
            Err(e) => {
                self.status = Some(t!("Could not back up session: {e}", e = e));
                false
            }
        }
    }

    pub(crate) fn periodic_backup(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if now - self.last_backup_time >= BACKUP_INTERVAL {
            self.last_backup_time = now;
            self.save_session();
        }
        // Keep ticking while there is unsaved work, so idle edits still get backed up.
        if self.docs.iter().any(Document::is_dirty) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(BACKUP_INTERVAL));
        }
    }

    /// Applies indentation and save rules to a document: `.editorconfig` first,
    /// then how the file is already indented, then the settings.
    pub(crate) fn apply_file_rules(&self, doc: &mut Document) {
        let editor = &self.settings.editor;
        let config = doc.path.as_deref().map(editorconfig::lookup).unwrap_or_default();
        let detected =
            if editor.detect_indentation && !doc.large { editorconfig::detect_indent(&doc.text()) } else { None };
        let use_tabs = config.use_tabs.or(detected.map(|d| d.0)).unwrap_or(!editor.insert_spaces);
        let size = config.indent_size.or(detected.map(|d| d.1)).unwrap_or(editor.tab_size.max(1));
        doc.buffer.indent = Indent { use_tabs, size };
        doc.buffer.auto_close = editor.auto_close_brackets;
        doc.buffer.indent_rules = coiman_core::editor::indent_rules::IndentRules::for_extension(&doc.extension());
        let tags = coiman_core::editor::auto_tags::TagMode::for_extension(&doc.extension());
        doc.buffer.auto_tags = if editor.auto_close_tags { tags } else { coiman_core::editor::auto_tags::TagMode::Off };
        doc.buffer.auto_quotes = editor.auto_create_quotes;
        // Languages whose doc comments are `/** ... */` with `@param` and `@return`.
        let javadoc_like = matches!(
            doc.extension().as_str(),
            "c" | "h"
                | "cpp"
                | "hpp"
                | "cc"
                | "cxx"
                | "hh"
                | "hxx"
                | "java"
                | "js"
                | "jsx"
                | "ts"
                | "tsx"
                | "mjs"
                | "cs"
                | "php"
                | "kt"
                | "swift"
                | "scala"
                | "groovy"
                | "dart"
        );
        doc.buffer.doc_comments = editor.doc_comment_templates && javadoc_like;
        // `'` starts Rust lifetimes and is an apostrophe in prose.
        doc.buffer.pair_single_quote = !matches!(doc.extension().as_str(), "rs" | "md" | "markdown" | "txt");
        doc.trim_trailing_whitespace = config.trim_trailing_whitespace.unwrap_or(editor.trim_trailing_whitespace);
        doc.insert_final_newline = config.insert_final_newline.unwrap_or(editor.insert_final_newline);
        // Picked from the status bar: stays until the user asks to detect again.
        if let Some(indent) = self.indent_chosen.get(&doc.uid) {
            doc.buffer.indent = *indent;
        }
    }

    pub(crate) fn add_doc(&mut self, doc: Document) {
        self.insert_doc(doc, self.docs.len());
        self.active = self.docs.len() - 1;
    }

    /// Puts a tab at a place, and leaves the one in front that is.
    fn insert_doc(&mut self, mut doc: Document, at: usize) {
        self.apply_file_rules(&mut doc);
        doc.buffer.read_only = doc.path.as_deref().is_some_and(coiman_core::language::lsp::convert::is_virtual_path);
        // Focus the editor when the tab is first shown, so typing goes straight into it.
        doc.request_focus = true;
        doc.uid = self.next_uid;
        self.next_uid += 1;
        let at = at.min(self.docs.len());
        if at <= self.active && !self.docs.is_empty() {
            self.active += 1;
        }
        self.docs.insert(at, doc);
    }

    pub(crate) fn active_doc(&mut self) -> Option<&mut Document> {
        self.docs.get_mut(self.active)
    }

    pub(crate) fn new_file(&mut self) {
        self.untitled_counter += 1;
        let mut doc = Document::untitled(self.untitled_counter);
        doc.buffer.line_ending = self.settings.files.new_file_eol();
        if let Some((enc, bom)) = coiman_core::editor::encoding::from_setting(&self.settings.files.encoding) {
            (doc.encoding, doc.bom) = (enc, bom);
        }
        self.add_doc(doc);
    }

    pub(crate) fn open_file(&mut self, path: &Path) {
        coiman_core::applog::info(&format!("open file {}", path.display()));
        if path.is_file() {
            self.recent.add_file(path, recent::now());
            self.remember_recent();
        }
        self.hide_view_tabs();
        // A VS Code workspace: its first folder as the project, the rest beside it.
        if path.extension().is_some_and(|e| e == "code-workspace") && self.open_code_workspace(path) {
            return;
        }
        // A file an extension opens (a SQLite database, say) goes to it, not into a tab.
        if self.plugin_opens(path) {
            return;
        }
        if self.open_image_file(path) {
            return;
        }
        // A Jupyter notebook opens as its cells ("Open as JSON" there gives its text).
        if self.settings.pack_on(coiman_core::packs::DATA)
            && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ipynb"))
            && self.open_notebook(path)
        {
            return;
        }
        // Text only in name: it would come out garbled, and could be saved that way.
        if !self.docs.iter().any(|d| d.path.as_deref().is_some_and(|p| same_path(p, path)))
            && self.open_binary_file(path)
        {
            return;
        }
        // Too large for the editor to hold; reading it takes the view's own thread.
        let (log_mb, any_mb) = (self.settings.files.log_view_log_mb, self.settings.files.log_view_any_mb);
        const MIB: u64 = 1024 * 1024;
        if !self.logs.editor_anyway.contains(path)
            && coiman_core::data::logfile::belongs_in_log_view_from(path, log_mb * MIB, any_mb * MIB)
        {
            self.log_to_open = Some(path.to_path_buf());
            return;
        }
        if let Some(i) = self.docs.iter().position(|d| d.path.as_deref().is_some_and(|p| same_path(p, path))) {
            self.active = i;
            return;
        }
        match Document::open(path) {
            Ok(doc) => {
                self.watcher.watch_file(path);
                self.add_doc(doc);
                self.plugins_opened(path);
            }
            Err(e) => self.status = Some(t!("Could not open {path}: {e}", path = path.display(), e = e)),
        }
    }

    /// Replace All in the Search view. Open files change in the editor, with
    /// undo, and stay unsaved; others change on disk (local history sees that).
    pub(crate) fn replace_in_project(&mut self, now: f64) {
        let Some(job) = self.search.project_replace() else {
            if self.search.query.docs_only {
                self.status = Some(t!("Replace All works on whole files: turn Doc off first").to_owned());
            }
            return;
        };
        let (mut count, mut files, mut failed) = (0, 0, Vec::new());
        // What is changed on the disk keeps a note, for a Replace that stops half way.
        let open =
            |docs: &[Document], path: &Path| docs.iter().any(|d| d.path.as_deref().is_some_and(|p| same_path(p, path)));
        let on_disk: Vec<PathBuf> = job.files.iter().filter(|p| !open(&self.docs, p)).cloned().collect();
        let mut note = Journal::start(&Plan::Replace {
            files: on_disk.clone(),
            query: job.options.query.clone(),
            match_case: job.options.match_case,
            whole_word: job.options.whole_word,
            regex: job.options.regex,
            with: job.with.clone(),
        });
        for path in &job.files {
            let done = if let Some(doc) =
                self.docs.iter_mut().find(|d| d.path.as_deref().is_some_and(|p| same_path(p, path)))
            {
                doc.replace_all(&job.options, &job.with)
            } else {
                let i = on_disk.iter().position(|p| p == path).unwrap_or(usize::MAX);
                // Only UTF-8 text: anything else would be damaged by rewriting it.
                std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|text| {
                    let (new, n) = find::replace_in_text(&text, &job.options, &job.with)?;
                    if n > 0 {
                        note.keep(i, text.as_bytes());
                        note.begin(i, None);
                        coiman_core::editor::safe_save::write(path, new).map_err(|e| e.to_string())?;
                        note.done(i);
                    }
                    Ok(n)
                })
            };
            match done {
                Ok(n) => {
                    count += n;
                    files += usize::from(n > 0);
                }
                Err(_) => failed.push(path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            }
        }
        note.end();
        self.status = Some(if failed.is_empty() {
            t!("Replaced {count} occurrences in {files} files", count = count, files = files)
        } else {
            t!(
                "Replaced {count} occurrences in {files} files; couldn't change: {failed}",
                count = count,
                files = files,
                failed = failed.join(", ")
            )
        });
        self.search.search_again(now);
    }

    /// Starts a context menu or header action of the Explorer.
    pub(crate) fn start_explorer_action(&mut self, ctx: &egui::Context, action: ExplorerAction) {
        let root = self.explorer.root.clone();
        match action {
            ExplorerAction::NewFile(dir) => {
                self.path_target = dir.or(root);
                self.palette.show_input(
                    InputKind::NewFile,
                    "",
                    t!("New file name, then Enter (a/b.rs makes folders too)"),
                );
            }
            ExplorerAction::NewFromTemplate(dir, template) => {
                self.path_target = dir.or(root);
                self.path_template = Some(template);
                if let Some(name) = project_tree::TEMPLATES[template].fixed_name() {
                    self.finish_new_path(name, false);
                    return;
                }
                self.palette.show_input(
                    InputKind::NewFile,
                    "",
                    t!("New file's name, then Enter (its extension is added)"),
                );
            }
            ExplorerAction::NewFolder(dir) => {
                self.path_target = dir.or(root);
                self.palette.show_input(InputKind::NewFolder, "", t!("New folder name, then Enter"));
            }
            ExplorerAction::Rename(path) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.path_target = Some(path);
                self.palette.show_input(InputKind::RenamePath, &name, t!("New name, then Enter"));
            }
            ExplorerAction::Delete(paths, permanent) => self.delete_pending = Some((paths, permanent)),
            ExplorerAction::Paste(dir) => self.paste_into(ctx, &dir),
            ExplorerAction::Move(paths, dir) => self.move_into(&paths, &dir),
            ExplorerAction::OpenInFileManager(dir) => self.open_file_manager(Some(dir)),
            ExplorerAction::Reveal(path) => self.reveal_in_file_manager(&path),
            ExplorerAction::OpenOutside(path) => {
                if let Err(e) = crate::ui::os_files::open_default(&path) {
                    self.status = Some(e);
                }
            }
            ExplorerAction::OpenWith(path) => {
                let window = self.page_preview.window.unwrap_or(0);
                if let Err(e) = crate::ui::os_files::open_with(window, &path) {
                    self.status = Some(e);
                }
            }
            ExplorerAction::Properties(path) => self.show_properties(ctx, &path),
            ExplorerAction::AddRoot => {
                let title = t!("Choose a folder to add to the workspace");
                self.choose_folder("workspace_folder", title, crate::app::views::choose::Then::WorkspaceFolder);
            }
            ExplorerAction::RemoveRoot(dir) => self.change_workspace_folders(|folders, root| {
                let entry = coiman_core::settings::workspace_folder_entry(root, &dir);
                folders.retain(|f| f != &entry && Path::new(f) != dir);
            }),
        }
    }

    /// Opens a `.code-workspace` file's folders: the first as the project, the others in its
    /// `[workspace] folders`. False when it can't be read (it then opens as text).
    fn open_code_workspace(&mut self, file: &Path) -> bool {
        let read = std::fs::read_to_string(file)
            .map_err(|e| e.to_string())
            .and_then(|t| coiman_core::settings::code_workspace_folders(file, &t));
        let folders: Vec<PathBuf> = match read {
            Ok(f) => f.into_iter().filter(|p| p.is_dir()).collect(),
            Err(e) => {
                self.status = Some(format!("{}: {e}", file.display()));
                return false;
            }
        };
        let Some((first, rest)) = folders.split_first() else {
            self.status = Some(t!("None of the workspace's folders is here").to_owned());
            return false;
        };
        self.open_folder(first.clone());
        if !rest.is_empty() {
            let rest = rest.to_vec();
            self.change_workspace_folders(|folders, root| {
                for dir in &rest {
                    let entry = coiman_core::settings::workspace_folder_entry(root, dir);
                    if !folders.contains(&entry) {
                        folders.push(entry);
                    }
                }
            });
        }
        true
    }

    /// Changes `[workspace] folders` in the project's own settings file, and reloads.
    /// Explorer: Add Folder to Workspace, the folder chosen.
    pub(crate) fn add_workspace_folder(&mut self, dir: &Path) {
        self.change_workspace_folders(|folders, root| {
            let entry = coiman_core::settings::workspace_folder_entry(root, dir);
            if !folders.contains(&entry) {
                folders.push(entry);
            }
        });
    }

    pub(crate) fn change_workspace_folders(&mut self, change: impl FnOnce(&mut Vec<String>, &Path)) {
        let Some(root) = self.explorer.root.clone() else { return };
        let mut folders = self.settings.workspace.folders.clone();
        change(&mut folders, &root);
        let file = coiman_core::settings::workspace_settings_path(&root);
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let value = toml::Value::Array(folders.iter().map(|f| toml::Value::String(f.clone())).collect()).to_string();
        let text = coiman_core::settings::set_value_in_text(&text, "workspace", "folders", &value);
        let written = file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&file, text));
        match written {
            Ok(()) => {
                self.settings_reload = true;
                self.status = Some(if folders.is_empty() {
                    t!("Workspace folders: none").to_owned()
                } else {
                    t!("Workspace folders: {folders}", folders = folders.join(", "))
                });
            }
            Err(e) => self.status = Some(t!("Couldn't write {file}: {e}", file = file.display(), e = e)),
        }
    }

    pub(crate) fn finish_new_path(&mut self, name: &str, folder: bool) {
        let Some(dir) = self.path_target.take() else { return };
        let template = self.path_template.take().map(|t| &project_tree::TEMPLATES[t]);
        let typed =
            template.filter(|t| t.fixed_name().is_none()).map_or_else(|| name.to_owned(), |t| t.file_name(name));
        let Some(path) = child_path(&dir, &typed) else {
            self.status = Some(t!("\"{name}\" isn't a name inside this folder", name = name));
            return;
        };
        if path.exists() {
            self.status = Some(t!("{name} already exists", name = name));
            return;
        }
        let made = if folder {
            std::fs::create_dir_all(&path)
        } else {
            let text = template.map_or_else(String::new, |t| {
                let root = self.explorer.root.as_deref();
                let folder = path.parent().unwrap_or(&dir);
                let inside = root.and_then(|r| folder.strip_prefix(r).ok()).unwrap_or(folder);
                let file_name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                t.text(t.stem_of(&file_name), &inside.to_string_lossy())
            });
            path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&path, text))
        };
        match made {
            Ok(()) => {
                self.explorer.refresh();
                self.finder.mark_stale();
                if !folder {
                    self.open_file(&path);
                }
            }
            Err(e) => self.status = Some(t!("Could not create {name}: {e}", name = name, e = e)),
        }
    }

    pub(crate) fn finish_rename_path(&mut self, name: &str) {
        let Some(old) = self.path_target.take() else { return };
        let Some(dir) = old.parent() else { return };
        // A plain name: moving elsewhere isn't what Rename says.
        let new = dir.join(name);
        if child_path(dir, name).is_none() || name.contains(['/', '\\']) {
            self.status = Some(t!("\"{name}\" isn't a valid name", name = name));
            return;
        }
        if new == old {
            return;
        }
        if new.exists() && !same_path(&new, &old) {
            self.status = Some(t!("{name} already exists", name = name));
            return;
        }
        match std::fs::rename(&old, &new) {
            Ok(()) => {
                self.file_undo.list.did(Action::Moved(vec![(old.clone(), new.clone())]));
                // Open files follow, including those inside a renamed folder.
                for i in 0..self.docs.len() {
                    let moved = self.docs[i]
                        .path
                        .as_ref()
                        .and_then(|p| coiman_core::project::file_ops::moved_path(p, &old, &new));
                    if let Some(path) = moved {
                        self.watcher.watch_file(&path);
                        self.docs[i].path = Some(path);
                    }
                }
                self.explorer.refresh();
                self.finder.mark_stale();
                self.path_moved(&old, &new);
            }
            Err(e) => self.status = Some(t!("Could not rename: {e}", e = e)),
        }
    }

    /// Asks before moving files and folders to the Recycle Bin, or deleting them for good
    /// (Shift+Delete). Enter confirms and Escape cancels, as in VS Code's dialog.
    pub(crate) fn delete_prompt(&mut self, ui: &mut egui::Ui) {
        let Some((paths, permanent)) = self.delete_pending.clone() else { return };
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.delete_pending = None;
            return;
        }
        let name_of = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let what = match paths.as_slice() {
            [one] => format!("\"{}\"", name_of(one)),
            many => tn!("{n} item", "{n} items", many.len()),
        };
        let unsaved = self
            .docs
            .iter()
            .any(|d| d.is_dirty() && d.path.as_ref().is_some_and(|p| paths.iter().any(|gone| p.starts_with(gone))));
        let mut choice = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)).then_some(true);
        egui::Frame::new().fill(theme::colors().hover_bg).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
            let note = if unsaved { t!(" Their unsaved changes are saved first.") } else { "" };
            if permanent {
                ui.label(t!("Delete {what} for good? This can't be undone.{note}", what = what, note = note));
            } else {
                ui.label(t!("Move {what} to the Recycle Bin?{note}", what = what, note = note));
            }
            ui.horizontal(|ui| {
                let yes = if permanent { t!("Delete") } else { t!("Move to Recycle Bin") };
                if ui.button(yes).clicked() {
                    choice = Some(true);
                }
                if ui.button(t!("Cancel")).clicked() {
                    choice = Some(false);
                }
            });
        });
        match choice {
            Some(true) => {
                self.delete_pending = None;
                self.start_delete(ui.ctx(), paths, permanent);
            }
            Some(false) => self.delete_pending = None,
            None => {}
        }
    }

    /// Moves `paths` to the Recycle Bin (or deletes them for good) on a thread, saving unsaved
    /// work in them first. The Explorer's prompt and the File Manager both end here.
    pub(crate) fn start_delete(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>, permanent: bool) {
        // Unsaved work goes to disk first, so the Recycle Bin holds what was shown.
        for i in 0..self.docs.len() {
            let covered = self.docs[i].path.as_ref().is_some_and(|p| paths.iter().any(|gone| p.starts_with(gone)));
            if covered && self.docs[i].is_dirty() {
                self.save_doc(i);
            }
        }
        // Large trees take a while: the work goes to a thread, and the frame stays live.
        let count = paths.len();
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = repaint(ctx);
        let job = paths.clone();
        let binned = self.file_undo.binned.0.clone();
        std::thread::spawn(move || {
            let mut failed = Vec::new();
            let since = undo_files::now();
            let mut gone = Vec::new();
            let mut note = Journal::start(&Plan::Delete { paths: job.clone(), permanent });
            for (i, path) in job.iter().enumerate() {
                note.begin(i, None);
                let done = if permanent {
                    coiman_core::project::file_ops::remove_all(path).map_err(|e| e.to_string())
                } else {
                    to_trash(path)
                };
                match done {
                    Ok(()) => {
                        note.done(i);
                        gone.push(path.clone());
                    }
                    Err(e) => {
                        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        failed.push(format!("{name}: {e}"));
                    }
                }
            }
            note.end();
            if !permanent {
                let _ = binned.send(Action::Binned { paths: gone, since, until: undo_files::now() });
            }
            let message = if failed.is_empty() {
                let items = if count == 1 { "1 item".to_owned() } else { format!("{count} items") };
                if permanent {
                    t!("Deleted {items}", items = items)
                } else {
                    t!("Moved {items} to the Recycle Bin", items = items)
                }
            } else {
                t!("Could not delete {what}", what = failed.join("; "))
            };
            let _ = tx.send((job, message));
            wake();
        });
        self.deleting = Some(rx);
        self.status = Some(if count == 1 {
            t!("Deleting 1 item…").to_owned()
        } else {
            t!("Deleting {count} items…", count = count)
        });
    }

    /// Copies `files` into `dir`, each under a free name ("a copy.rs" when "a.rs" is taken).
    /// Returns what couldn't be copied, with why.
    pub(crate) fn copy_into_paths(files: &[PathBuf], dir: &Path) -> Vec<String> {
        use coiman_core::project::file_ops;
        let mut failed = Vec::new();
        let mut note = Journal::start(&Plan::Copy { files: files.to_vec(), into: dir.to_path_buf() });
        for (i, from) in files.iter().enumerate() {
            let name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if from.is_dir() && file_ops::is_within(dir, from) {
                failed.push(t!("{name}: a folder can't go inside itself", name = name));
                continue;
            }
            let to = file_ops::free_copy_name(dir, &name);
            note.begin(i, Some(&to));
            match file_ops::copy_all(from, &to) {
                Ok(()) => note.done(i),
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
        note.end();
        failed
    }

    /// Moves what was dragged onto a folder there, with open files following it.
    pub(crate) fn move_into(&mut self, files: &[PathBuf], dir: &Path) {
        let (moved, failed) = self.move_into_paths(files, dir);
        self.explorer.forget(&moved);
        self.explorer.refresh();
        self.finder.mark_stale();
        self.status = Some(if !failed.is_empty() {
            t!("Could not move: {what}", what = failed.join("; "))
        } else if moved.is_empty() {
            t!("Already in that folder").to_owned()
        } else {
            let to =
                dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| dir.display().to_string());
            t!("Moved {count} to {to}", count = tn!("{n} item", "{n} items", moved.len()), to = to)
        });
    }

    /// Moves `files` into `dir`; returns what moved and what couldn't be, with why.
    pub(crate) fn move_into_paths(&mut self, files: &[PathBuf], dir: &Path) -> (Vec<PathBuf>, Vec<String>) {
        use coiman_core::project::file_ops;
        let (mut moved, mut failed, mut pairs) = (Vec::new(), Vec::new(), Vec::new());
        let mut note = Journal::start(&Plan::Move { files: files.to_vec(), into: dir.to_path_buf() });
        for (i, from) in files.iter().enumerate() {
            let name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if from.parent().is_some_and(|parent| same_path(parent, dir)) {
                continue;
            }
            if from.is_dir() && file_ops::is_within(dir, from) {
                failed.push(t!("{name}: a folder can't go inside itself", name = name));
                continue;
            }
            let to = dir.join(&name);
            if to.exists() {
                failed.push(t!("{name} already exists there", name = name));
                continue;
            }
            note.begin(i, Some(&to));
            match file_ops::move_noting(from, &to, |whole| note.across(i, whole)) {
                Ok(()) => {
                    note.done(i);
                    for doc in &mut self.docs {
                        let follows = doc.path.as_ref().and_then(|p| file_ops::moved_path(p, from, &to));
                        if let Some(path) = follows {
                            self.watcher.watch_file(&path);
                            doc.path = Some(path);
                        }
                    }
                    self.path_moved(from, &to);
                    pairs.push((from.clone(), to));
                    moved.push(from.clone());
                }
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
        note.end();
        self.file_undo.list.did(Action::Moved(pairs));
        (moved, failed)
    }

    pub(crate) fn open_folder(&mut self, path: PathBuf) {
        use crate::app::slow_step;
        let mut clock = std::time::Instant::now();
        // What was done in another folder isn't undone from this one.
        if self.explorer.root.as_ref() != Some(&path) {
            self.file_undo.list.clear();
            self.can_run = None;
        }
        self.restore_breakpoints(&path);
        slow_step("reading breakpoints", &mut clock);
        self.recent.add_project(&path, recent::now());
        self.remember_recent();
        slow_step("recording the recent project", &mut clock);
        self.finder.set_root(Some(path.clone()));
        slow_step("starting the file index", &mut clock);
        self.watcher.set_root(Some(&path));
        slow_step("watching the folder for changes", &mut clock);
        // The workspace settings layer depends on the folder.
        self.settings_reload = true;
        self.terminal.set_cwd(&path);
        self.explorer.set_root(path);
        slow_step("reading the project tree", &mut clock);
        self.finder.mark_stale();
        self.sidebar_visible = true;
        self.sidebar_view = SidebarView::Explorer;
    }

    /// Files that other apps gave, once last time's tabs are back (they'd come in front).
    pub(crate) fn hear_from_outside(&mut self) {
        use crate::hooks::News;
        if !self.pending_docs.is_empty() {
            return;
        }
        for news in crate::hooks::take_news() {
            match news {
                News::Opened(path) => self.open_file(&path),
                News::Project(path) if path.is_dir() => {
                    if self.explorer.root.as_ref() != Some(&path) {
                        self.open_folder(path);
                    }
                }
                News::Project(path) => {
                    self.status = Some(t!("{path} isn't there any more", path = path.display()));
                    self.recent.remove(&path);
                    self.remember_recent();
                }
                News::Failed(e) => {
                    self.status = Some(t!("The other app's file couldn't be opened: {e}", e = e));
                }
                News::NotGivenBack(e) => {
                    self.status =
                        Some(t!("Saved in Coiman only: the app the file came from didn't take it ({e})", e = e));
                }
            }
        }
    }

    /// A document was saved: a file from another app goes back to it.
    fn give_back(&self, index: usize) {
        if let Some(outside) = crate::hooks::outside()
            && let Some(path) = self.docs.get(index).and_then(|d| d.path.as_deref())
        {
            (outside.saved)(path);
        }
    }

    pub(crate) fn save_doc(&mut self, index: usize) -> bool {
        let Some(doc) = self.docs.get_mut(index) else { return false };
        match doc.save() {
            Ok(true) => {
                let (title, path) = (doc.title(), doc.path.clone());
                self.status = Some(t!("Saved {title}", title = title));
                if path.is_some_and(|p| self.is_config_file(&p)) {
                    self.settings_reload = true;
                }
                self.give_back(index);
                self.lsp_did_save(index);
                if !self.auto_save.skip_history {
                    self.history_record(index, coiman_core::project::history::Source::Save);
                }
                self.plugins_saved(index);
                true
            }
            Ok(false) => self.save_doc_as(index),
            Err(e) => {
                self.status = Some(t!("Save failed: {e}", e = e));
                self.find_interrupted_saves();
                false
            }
        }
    }

    /// Save As: where is chosen in the File Manager, and the file is saved then
    /// (`save_doc_to`). Not saved yet, so it says false.
    pub(crate) fn save_doc_as(&mut self, index: usize) -> bool {
        let Some(doc) = self.docs.get(index) else { return false };
        // A saved file's own folder; an untitled one where Save As was last left.
        let own = doc.path.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf);
        let (title, uid) = (doc.title(), doc.uid);
        let mut dialog =
            self.file_dialog("save_as").set_file_name(title.clone()).set_title(t!("Save {title} as", title = title));
        if let Some(dir) = own {
            dialog = dialog.set_directory(dir);
        }
        self.choose("save_as", dialog, crate::hooks::PickKind::Save, crate::app::views::choose::Then::SaveAs(uid));
        false
    }

    /// A document saved where Save As chose. Says whether it was.
    pub(crate) fn save_doc_to(&mut self, index: usize, path: PathBuf) -> bool {
        let Some(doc) = self.docs.get_mut(index) else { return false };
        match doc.save_as(path) {
            Ok(()) => {
                self.status = Some(t!("Saved {doc}", doc = doc.title()));
                self.explorer.refresh();
                self.finder.mark_stale();
                self.give_back(index);
                self.lsp_did_save(index);
                self.history_record(index, coiman_core::project::history::Source::Save);
                self.plugins_saved(index);
                true
            }
            Err(e) => {
                self.status = Some(t!("Save failed: {e}", e = e));
                false
            }
        }
    }

    pub(crate) fn request_close_tab(&mut self, index: usize) {
        if self.docs.get(index).is_some_and(Document::is_dirty) {
            self.pending_close = Some(PendingClose::Tab(index));
        } else {
            self.close_tab(index);
        }
    }

    pub(crate) fn close_tab(&mut self, index: usize) {
        if index >= self.docs.len() {
            return;
        }
        let doc = self.docs.remove(index);
        self.views.remove(&doc.uid);
        self.hidden_forget(doc.uid);
        self.indent_chosen.remove(&doc.uid);
        self.auto_save.forget(doc.uid);
        self.bookmarks.forget(doc.uid);
        self.color_preview.forget(doc.uid);
        self.font_preview.forget(doc.uid);
        self.light_colors.forget(doc.uid);
        self.likely.forget(doc.uid);
        self.spelling.forget(doc.uid);
        self.markup.forget(doc.uid);
        self.tree_tools.forget(doc.uid);
        self.tables.forget(doc.uid);
        self.repls.clear_answers(doc.uid);
        self.lsp.extra.forget(doc.uid);
        self.lsp_did_close(&doc);
        if let Some(worker) = &self.syntax
            && doc.ts.is_some()
        {
            worker.close(doc.uid);
        }
        if let Some(path) = doc.path {
            self.closed_editors.retain(|p| p != &path);
            self.closed_editors.push(path);
        }
        if self.pending_docs.is_empty() {
            self.tab_groups.drop_empty(&self.docs);
        }
        let closed_active = index == self.active;
        if self.active > index || self.active >= self.docs.len() {
            self.active = self.active.saturating_sub(1);
        }
        if closed_active {
            self.close_split_if_doubled();
            // Keep typing in the tab that took its place.
            if let Some(doc) = self.docs.get_mut(self.active) {
                doc.request_focus = true;
            }
        }
    }

    /// Hot exit: on close, unsaved buffers go into the session backup instead of a
    /// "save changes?" prompt. The prompt is only a fallback if the backup fails.
    pub(crate) fn handle_close_request(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            return;
        }
        let saved = self.save_session();
        if (!saved || !self.settings.files.hot_exit) && self.docs.iter().any(Document::is_dirty) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending_close = Some(PendingClose::App);
            return;
        }
        // Everything is kept: the window goes now, and what is left to stop (language servers,
        // terminals, the page preview) is stopped without it on screen.
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }
}

/// `name` under `dir`, refusing anything that climbs out of it.
fn child_path(dir: &Path, name: &str) -> Option<PathBuf> {
    let name = Path::new(name.trim());
    let plain = name.components().all(|c| matches!(c, std::path::Component::Normal(_)));
    (plain && !name.as_os_str().is_empty()).then(|| dir.join(name))
}

/// Moves a file or folder to the system's Trash.
#[cfg(not(target_os = "android"))]
pub(crate) fn to_trash(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|e| e.to_string())
}

/// Android has no Trash for apps: say so, rather than delete for good unasked.
#[cfg(target_os = "android")]
pub(crate) fn to_trash(_path: &Path) -> Result<(), String> {
    Err(t!("there's no Trash here: use Delete Permanently").to_owned())
}
