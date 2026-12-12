//! Undo and redo of moves, renames and deletes, from the Explorer and the File Manager.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use coiman_core::project::file_ops;
use coiman_core::project::file_undo::{self, Action, FileUndo};
use eframe::egui;

use crate::app::{CodeApp, repaint};

/// What came back from the Recycle Bin, or went there again.
struct Finished {
    redo: bool,
    action: Action,
    failed: Vec<String>,
}

pub(crate) struct UndoFiles {
    pub(crate) list: FileUndo,
    /// Where the thread that deletes says what went to the Recycle Bin.
    pub(crate) binned: (Sender<Action>, Receiver<Action>),
    /// The Recycle Bin at work.
    busy: Option<Receiver<Finished>>,
}

impl Default for UndoFiles {
    fn default() -> Self {
        Self { list: FileUndo::default(), binned: mpsc::channel(), busy: None }
    }
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Takes `paths`, deleted between these moments, out of the Recycle Bin. Returns what came back,
/// and what didn't with why.
#[cfg(any(windows, target_os = "linux"))]
pub(crate) fn restore(paths: &[PathBuf], since: i64, until: i64) -> (Vec<PathBuf>, Vec<String>) {
    let (mut back, mut failed) = (Vec::new(), Vec::new());
    let items = match trash::os_limited::list() {
        Ok(items) => items,
        Err(e) => return (back, vec![t!("the Recycle Bin can't be read: {e}", e = e)]),
    };
    let known: Vec<(PathBuf, i64)> = items.iter().map(|i| (i.original_path(), i.time_deleted)).collect();
    // Last deleted first, so that what was in a folder finds it back.
    for path in paths.iter().rev() {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let why = if path.symlink_metadata().is_ok() {
            Some(t!("something else has that name now").to_owned())
        } else if !path.parent().is_some_and(std::path::Path::is_dir) {
            Some(t!("the folder it was in is gone").to_owned())
        } else if let Some(i) = file_undo::binned_item(&known, path, since, until) {
            let put = trash::os_limited::restore_all([items[i].clone()]).map_err(|e| e.to_string());
            match put {
                Err(e) => Some(e),
                Ok(()) if path.symlink_metadata().is_err() => Some(t!("the Recycle Bin kept it").to_owned()),
                Ok(()) => None,
            }
        } else {
            Some(t!("it wasn't found in the Recycle Bin").to_owned())
        };
        match why {
            None => back.push(path.clone()),
            Some(why) => failed.push(format!("{name}: {why}")),
        }
    }
    back.reverse();
    (back, failed)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub(crate) fn restore(_paths: &[PathBuf], _since: i64, _until: i64) -> (Vec<PathBuf>, Vec<String>) {
    (Vec::new(), vec![t!("this system's Trash can't be asked to put things back: do it there").to_owned()])
}

fn bin_again(paths: &[PathBuf]) -> (Action, Vec<String>) {
    let (mut gone, mut failed, since) = (Vec::new(), Vec::new(), now());
    for path in paths {
        match super::files::to_trash(path) {
            Ok(()) => gone.push(path.clone()),
            Err(e) => failed.push(format!("{}: {e}", path.display())),
        }
    }
    (Action::Binned { paths: gone, since, until: now() }, failed)
}

impl CodeApp {
    /// Undoes the last move, rename or delete, or does again the last one undone.
    pub(crate) fn undo_file_operation(&mut self, ctx: &egui::Context, redo: bool) {
        if self.deleting.is_some() || self.file_undo.busy.is_some() {
            self.status = Some(t!("Files are still being deleted or put back").to_owned());
            return;
        }
        let list = &mut self.file_undo.list;
        let Some(action) = (if redo { list.take_redo() } else { list.take_undo() }) else {
            self.status = Some(
                if redo {
                    t!("No move, rename or delete to do again")
                } else {
                    t!("No move, rename or delete to undo")
                }
                .to_owned(),
            );
            return;
        };
        match action {
            Action::Moved(pairs) => {
                let wanted = if redo { pairs.clone() } else { file_undo::reversed(&pairs) };
                let (moved, failed) = file_undo::move_pairs(&wanted);
                self.files_moved(&moved);
                let left = Action::Moved(if redo { moved } else { file_undo::reversed(&moved) });
                self.file_undo_done(redo, left, &Action::Moved(pairs), &failed);
            }
            Action::Binned { paths, since, until } => {
                // Unsaved work goes to disk first, as with any delete.
                if redo {
                    for i in 0..self.docs.len() {
                        let path = self.docs[i].path.as_ref();
                        if self.docs[i].is_dirty() && path.is_some_and(|p| paths.iter().any(|g| p.starts_with(g))) {
                            self.save_doc(i);
                        }
                    }
                }
                let (tx, rx) = mpsc::channel();
                let wake = repaint(ctx);
                std::thread::spawn(move || {
                    let (action, failed) = if redo {
                        bin_again(&paths)
                    } else {
                        let (back, failed) = restore(&paths, since, until);
                        (Action::Binned { paths: back, since, until }, failed)
                    };
                    let _ = tx.send(Finished { redo, action, failed });
                    wake();
                });
                self.file_undo.busy = Some(rx);
                self.status = Some(if redo { t!("Deleting again…") } else { t!("Putting back…") }.to_owned());
            }
        }
    }

    /// Open files follow what moved, and the lists are read again.
    pub(crate) fn files_moved(&mut self, moved: &[(PathBuf, PathBuf)]) {
        for (from, to) in moved {
            for doc in &mut self.docs {
                let follows = doc.path.as_ref().and_then(|p| file_ops::moved_path(p, from, to));
                if let Some(path) = follows {
                    self.watcher.watch_file(&path);
                    doc.path = Some(path);
                }
            }
            self.path_moved(from, to);
        }
        let gone: Vec<PathBuf> = moved.iter().map(|(from, _)| from.clone()).collect();
        self.explorer.forget(&gone);
        self.explorer.refresh();
        self.finder.mark_stale();
    }

    /// `done`: what of `asked` could be undone, or done again.
    fn file_undo_done(&mut self, redo: bool, done: Action, asked: &Action, failed: &[String]) {
        self.status = Some(if failed.is_empty() {
            let what = asked.label();
            if redo { t!("Done again: {what}", what = what) } else { t!("Undone: {what}", what = what) }
        } else {
            let (what, why) = (asked.label(), failed.join("; "));
            if redo {
                t!("Could not do all of it again ({what}): {why}", what = what, why = why)
            } else {
                t!("Could not undo all of it ({what}): {why}", what = what, why = why)
            }
        });
        if redo {
            self.file_undo.list.redid(done);
        } else {
            self.file_undo.list.undid(done);
        }
    }

    /// Each frame: what was deleted can be undone, and what the Recycle Bin gave back.
    pub(crate) fn pump_undo_files(&mut self) {
        while let Ok(action) = self.file_undo.binned.1.try_recv() {
            self.file_undo.list.did(action);
        }
        let Some(Ok(done)) = self.file_undo.busy.as_ref().map(Receiver::try_recv) else { return };
        self.file_undo.busy = None;
        if done.redo
            && let Action::Binned { paths, .. } = &done.action
        {
            let paths = paths.clone();
            self.paths_deleted(&paths);
            self.explorer.forget(&paths);
        }
        self.explorer.refresh();
        self.finder.mark_stale();
        let asked = done.action.clone();
        self.file_undo_done(done.redo, done.action, &asked, &done.failed);
    }
}
