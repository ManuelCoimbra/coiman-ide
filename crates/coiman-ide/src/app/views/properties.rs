//! Properties of a file or folder, in a window of Coiman's own rather than the system's: kind,
//! where it is, size (a folder's counted on a thread), dates and flags.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use coiman_core::project::dir_listing::{self, Contents};
use eframe::egui::{self, RichText};

use crate::app::CodeApp;
use crate::ui::theme;

/// A folder's count stops here, so a huge one doesn't keep a thread busy for long.
const COUNT_LIMIT: u64 = 500_000;

pub(crate) struct Properties {
    path: PathBuf,
    read: Result<dir_listing::Properties, String>,
    counting: Option<Receiver<Contents>>,
    counted: Option<Contents>,
}

impl CodeApp {
    /// Opens the Properties window for `path`.
    pub(crate) fn show_properties(&mut self, ctx: &egui::Context, path: &Path) {
        let read = dir_listing::properties(path).map_err(|e| e.to_string());
        let counting = (read.as_ref().is_ok_and(|p| p.size.is_none())).then(|| {
            let (tx, rx) = mpsc::channel();
            let (dir, ctx) = (path.to_path_buf(), ctx.clone());
            std::thread::spawn(move || {
                let _ = tx.send(dir_listing::contents(&dir, COUNT_LIMIT));
                ctx.request_repaint();
            });
            rx
        });
        self.properties = Some(Properties { path: path.to_path_buf(), read, counting, counted: None });
    }

    pub(crate) fn properties_window(&mut self, ctx: &egui::Context) {
        let Some(shown) = &mut self.properties else { return };
        if let Some(rx) = &shown.counting
            && let Ok(counted) = rx.try_recv()
        {
            shown.counted = Some(counted);
            shown.counting = None;
        }
        let pal = theme::colors();
        let mut open = !ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut close = false;
        let mut show_in = None;
        let title = shown
            .path
            .file_name()
            .map_or_else(|| shown.path.display().to_string(), |n| n.to_string_lossy().into_owned());
        egui::Window::new(t!("Properties: {title}", title = title))
            .id(egui::Id::unique("properties_window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .default_pos(theme::window_spot(ctx, 420.0))
            .show(ctx, |ui| {
                crate::ui::theme::reading_page(ui, |ui| {
                    match &shown.read {
                        Err(e) => {
                            ui.label(t!("Couldn't read {path}: {e}", path = shown.path.display(), e = e));
                        }
                        Ok(p) => {
                            let date = |t: Option<std::time::SystemTime>| {
                                t.map_or_else(|| "-".to_owned(), dir_listing::date_text)
                            };
                            let size = match (p.size, &shown.counted) {
                                (Some(bytes), _) => format!("{} ({bytes} bytes)", dir_listing::human_size(bytes)),
                                (None, Some(c)) => {
                                    let more = if c.stopped { t!(" (counting stopped: there is more)") } else { "" };
                                    format!(
                                        "{}, in {} file{} and {} folder{}{more}",
                                        dir_listing::human_size(c.bytes),
                                        c.files,
                                        if c.files == 1 { "" } else { "s" },
                                        c.folders,
                                        if c.folders == 1 { "" } else { "s" },
                                    )
                                }
                                (None, None) => t!("Counting…").to_owned(),
                            };
                            egui::Grid::new("properties_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                                let row = |ui: &mut egui::Ui, label: &str, value: String| {
                                    ui.label(RichText::new(label).color(pal.text_dim));
                                    ui.add(egui::Label::new(value).wrap().selectable(true));
                                    ui.end_row();
                                };
                                row(ui, t!("Name"), p.name.clone());
                                row(ui, t!("Kind"), p.kind.clone());
                                if let Some(dir) = &p.location {
                                    row(ui, t!("Location"), dir.display().to_string());
                                }
                                if let Some(to) = &p.link {
                                    row(ui, t!("Link to"), to.display().to_string());
                                }
                                row(ui, t!("Size"), size);
                                row(ui, t!("Modified"), date(p.modified));
                                row(ui, t!("Created"), date(p.created));
                                row(ui, t!("Opened"), date(p.accessed));
                                let mut flags = Vec::new();
                                if p.readonly {
                                    flags.push("read-only");
                                }
                                if p.hidden {
                                    flags.push("hidden");
                                }
                                row(ui, t!("Marked"), if flags.is_empty() { "-".to_owned() } else { flags.join(", ") });
                                if let Some(mode) = &p.mode {
                                    row(ui, t!("Permissions"), mode.clone());
                                }
                            });
                            if let Some(c) = shown.counted.filter(|c| c.unreadable > 0) {
                                ui.label(
                                    RichText::new(t!(
                                        "{unreadable} folder(s) inside couldn't be read.",
                                        unreadable = c.unreadable
                                    ))
                                    .small()
                                    .color(pal.text_dim),
                                );
                            }
                        }
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button(t!("Copy path")).clicked() {
                            ui.ctx().copy_text(shown.path.display().to_string());
                        }
                        if ui.button(t!("Show in File Manager")).clicked() {
                            show_in = Some(shown.path.clone());
                        }
                        close = ui.button(t!("Close")).clicked();
                    });
                })
            });
        if let Some(path) = show_in {
            self.reveal_in_file_manager(&path);
            close = true;
        }
        if !open || close {
            self.properties = None;
        }
    }
}
