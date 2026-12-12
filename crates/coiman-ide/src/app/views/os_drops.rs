//! Files between the Explorer (and the File Manager) and other programs: the system's
//! clipboard kept the same as theirs, rows dragged out of the window, and files dropped into it.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use eframe::egui;

use crate::app::{CodeApp, repaint};
use crate::ui::explorer::{DraggedFiles, Explorer};
use crate::ui::os_files::{self, Spot};
use crate::ui::theme;

/// Files a drop on the editor opens, at most.
const MAX_OPENED: usize = 20;

#[derive(Default)]
pub(crate) struct Shared {
    /// What's on the clipboard by its number, when the Explorer put it there.
    clip_number: Option<u32>,
    /// Files being copied here, and what to say when they are.
    copying: Vec<mpsc::Receiver<String>>,
    /// Files just dragged out: dropped back on the window they move, as any drag inside does.
    dragged_out: Option<(Vec<PathBuf>, u8)>,
    /// Ctrl+V was down when last looked at.
    paste_down: bool,
}

fn count(n: usize) -> String {
    tn!("{n} item", "{n} items", n)
}

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

impl CodeApp {
    fn our_window(&self) -> isize {
        self.page_preview.window.unwrap_or(0)
    }

    /// Each frame: the clipboard and drags out of the window.
    pub(crate) fn share_files(&mut self, ctx: &egui::Context) {
        let window = self.our_window();
        if std::mem::take(&mut self.explorer.clip_new)
            && let Some((files, cut)) = self.explorer.clipboard.clone()
        {
            match os_files::write_clipboard(window, &files, cut) {
                Ok(n) => self.shared.clip_number = Some(n),
                Err(e) => {
                    // At least their paths, as text.
                    self.shared.clip_number = None;
                    let text: Vec<String> = files.iter().map(|p| p.display().to_string()).collect();
                    ctx.copy_text(text.join("\n"));
                    self.status = Some(t!("Other programs can't paste them: {e}", e = e));
                }
            }
        }
        // A cut given up with Escape.
        if std::mem::take(&mut self.explorer.clip_forgotten) && self.clipboard_is_ours() {
            os_files::clear_clipboard(window);
            self.shared.clip_number = None;
        }
        // Something else was copied since.
        if self.explorer.clipboard.is_some() && self.shared.clip_number.is_some() && !self.clipboard_is_ours() {
            self.explorer.clipboard = None;
            self.shared.clip_number = None;
        }
        self.shared.copying.retain(|rx| match rx.try_recv() {
            Ok(message) => {
                self.status = Some(message);
                self.explorer.refresh();
                self.finder.mark_stale();
                false
            }
            Err(mpsc::TryRecvError::Empty) => true,
            Err(mpsc::TryRecvError::Disconnected) => false,
        });
        let Some(dragged) = egui::DragAndDrop::payload::<DraggedFiles>(ctx) else { return };
        // The pointer sends nothing while it's over another window.
        ctx.request_repaint_after(std::time::Duration::from_millis(40));
        if !ctx.input(|i| i.pointer.primary_down()) || !os_files::pointer_is_outside(window) {
            return;
        }
        let files: Vec<PathBuf> = dragged.0.iter().filter(|p| p.exists()).cloned().collect();
        egui::DragAndDrop::clear_payload(ctx);
        ctx.stop_dragging();
        if files.is_empty() {
            return;
        }
        // Until they're let go.
        let dropped = os_files::drag_out(window, &files);
        if dropped {
            self.status = Some(t!("Dragged {count} out", count = count(files.len())));
        }
        self.shared.dragged_out = Some((files, 3));
        ctx.request_repaint();
    }

    fn clipboard_is_ours(&self) -> bool {
        match (self.shared.clip_number, os_files::clipboard_number()) {
            (Some(ours), Some(now)) => ours == now,
            (ours, _) => ours.is_some(),
        }
    }

    /// Pastes what was copied or cut, here or in another program, into `dir`. Copies take a
    /// free name ("a copy.rs"); cut files move, and open files follow them. A picture becomes
    /// a file.
    pub(crate) fn paste_into(&mut self, ctx: &egui::Context, dir: &Path) {
        let ours = self.explorer.clipboard.clone();
        let (files, cut) = match os_files::read_clipboard() {
            // Where the system's clipboard can't say they were cut, ours does.
            Some(c) => {
                let cut = c.cut || ours.as_ref().is_some_and(|(files, cut)| *cut && *files == c.files);
                (c.files, cut)
            }
            None => match ours {
                Some(ours) => ours,
                None => return self.paste_picture(dir),
            },
        };
        if cut {
            let (moved, failed) = self.move_into_paths(&files, dir);
            self.explorer.clipboard = None;
            self.shared.clip_number = None;
            os_files::clear_clipboard(self.our_window());
            self.explorer.forget(&moved);
            self.explorer.refresh();
            self.finder.mark_stale();
            self.status = Some(if failed.is_empty() {
                format!("Moved {}", count(moved.len()))
            } else {
                t!("Could not paste {failed}", failed = failed.join("; "))
            });
        } else {
            self.copy_here(ctx, files, dir.to_path_buf(), t!("Pasted"));
        }
    }

    fn paste_picture(&mut self, dir: &Path) {
        let Some(png) = os_files::clipboard_picture() else {
            self.status = Some(t!("Nothing on the clipboard to paste as a file").to_owned());
            return;
        };
        let to = coiman_core::project::file_ops::free_copy_name(dir, "image.png");
        self.status = Some(match std::fs::write(&to, png) {
            Ok(()) => t!("Pasted the picture as {to}", to = name_of(&to)),
            Err(e) => t!("Could not paste the picture: {e}", e = e),
        });
        self.explorer.refresh();
        self.finder.mark_stale();
    }

    /// Copies files into `dir` apart from the interface: from elsewhere they may be large.
    pub(crate) fn copy_here(&mut self, ctx: &egui::Context, files: Vec<PathBuf>, dir: PathBuf, done: &'static str) {
        let (tx, rx) = mpsc::channel();
        let wake = repaint(ctx);
        self.status = Some(t!("Copying {count} to {folder}…", count = count(files.len()), folder = name_of(&dir)));
        std::thread::spawn(move || {
            let failed = CodeApp::copy_into_paths(&files, &dir);
            let copied = files.len().saturating_sub(failed.len());
            let _ = tx.send(if failed.is_empty() {
                t!("{done}: {count}", done = done, count = count(copied))
            } else {
                t!(
                    "{done}: {count}; could not copy {failed}",
                    done = done,
                    count = count(copied),
                    failed = failed.join("; ")
                )
            });
            wake();
        });
        self.shared.copying.push(rx);
    }

    /// At the end of a frame: files dropped on the window from another program, and where
    /// they'd go while they're held over it.
    pub(crate) fn take_file_drops(&mut self, ctx: &egui::Context) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
            if let Some((rect, _)) = os_files::pointer(ctx).and_then(|at| os_files::spot_at(ctx, at)) {
                let painter =
                    ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("os_drop_spot")));
                let stroke = egui::Stroke::new(1.5, theme::colors().accent);
                painter.rect_stroke(rect.shrink(1.0), 4.0, stroke, egui::StrokeKind::Inside);
            }
        }
        let dropped: Vec<PathBuf> = ctx
            .input(|i| {
                i.raw.dropped_files.iter().filter_map(|f| f.path().to_path_buf().into()).collect::<Vec<PathBuf>>()
            })
            .into_iter()
            .filter(|p| !p.as_os_str().is_empty())
            .collect();
        if dropped.is_empty() {
            // The files of a drag that ended elsewhere are forgotten after a few frames.
            if let Some((_, left)) = &mut self.shared.dragged_out {
                *left = left.saturating_sub(1);
                if *left == 0 {
                    self.shared.dragged_out = None;
                }
            }
            return;
        }
        let inside = self
            .shared
            .dragged_out
            .take()
            .is_some_and(|(files, _)| files.len() == dropped.len() && files.iter().all(|f| dropped.contains(f)));
        let spot = os_files::pointer(ctx).and_then(|at| os_files::spot_at(ctx, at)).map(|(_, spot)| spot);
        match spot {
            Some(Spot::Folder(dir)) => {
                // Not onto themselves.
                let files: Vec<PathBuf> = dropped.into_iter().filter(|f| *f != dir).collect();
                if files.is_empty() {
                } else if inside {
                    self.move_into(&files, &dir);
                } else {
                    self.copy_here(ctx, files, dir, t!("Copied in"));
                }
            }
            Some(Spot::Terminal(tab)) => self.type_paths(tab, &dropped),
            None => self.open_dropped(dropped),
        }
    }

    /// Types paths into a terminal, quoted; nothing is sent.
    pub(crate) fn type_paths(&mut self, tab: u64, paths: &[PathBuf]) {
        let words: Vec<String> = paths.iter().filter_map(|p| os_files::shell_word(p)).collect();
        if words.len() < paths.len() {
            self.status = Some(t!("A name with control characters in it isn't typed into a terminal").to_owned());
        }
        if !words.is_empty() {
            self.terminal.type_into(tab, &format!("{} ", words.join(" ")));
        }
    }

    /// Files dropped on the rest of the window open; a folder opens as the project when none
    /// is open, else in the File Manager.
    fn open_dropped(&mut self, dropped: Vec<PathBuf>) {
        let (dirs, files): (Vec<PathBuf>, Vec<PathBuf>) = dropped.into_iter().partition(|p| p.is_dir());
        if files.len() > MAX_OPENED {
            self.status = Some(t!(
                "The first {max_opened} of {files} files opened",
                max_opened = MAX_OPENED,
                files = files.len()
            ));
        }
        for file in files.iter().take(MAX_OPENED) {
            self.open_file(file);
        }
        if let Some(dir) = dirs.into_iter().next() {
            if self.explorer.root.is_none() {
                self.open_folder(dir);
            } else {
                self.open_file_manager(Some(dir));
            }
        }
    }

    /// Ctrl+V with files or a picture on the clipboard and no text: egui says nothing of it,
    /// so the key is asked for, while the Explorer or the File Manager has the keyboard.
    pub(crate) fn files_paste_key(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let files_have_keys =
            Explorer::has_focus(ctx) || (self.file_manager_shown() && !ctx.egui_wants_keyboard_input());
        // A picture pasted is for whoever takes pictures, unless files have the keyboard.
        if files_have_keys {
            raw.events.retain(|e| !matches!(e, egui::Event::PasteImage(_)));
        }
        let down = raw.focused && os_files::paste_keys_down();
        let pressed = down && !std::mem::replace(&mut self.shared.paste_down, down);
        if !down {
            self.shared.paste_down = false;
        }
        let said = raw.events.iter().any(|e| matches!(e, egui::Event::Paste(_)));
        if pressed && files_have_keys && !said && os_files::may_paste() {
            raw.events.push(egui::Event::Paste(String::new()));
        }
    }
}
