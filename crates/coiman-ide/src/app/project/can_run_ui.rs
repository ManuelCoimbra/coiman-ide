//! The window of what the open folder can run, for deciding whether to trust it.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};

use coiman_core::project::can_run::{self, Report, When};
use coiman_core::project::trust;
use eframe::egui::{self, RichText};

use crate::app::{CodeApp, repaint};
use crate::ui::theme;

pub(crate) struct CanRun {
    folder: PathBuf,
    report: Option<Report>,
    coming: Receiver<Report>,
    stop: Arc<AtomicBool>,
}

impl Drop for CanRun {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl CodeApp {
    /// Looks through the folder, on a thread, and shows what it found.
    pub(crate) fn show_can_run(&mut self, ctx: &egui::Context) {
        let Some(folder) = self.explorer.root.clone().or_else(|| self.restricted_folder()) else {
            self.status = Some(t!("Open a folder first").to_owned());
            return;
        };
        let (tx, coming) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (root, told, wake) = (folder.clone(), stop.clone(), repaint(ctx));
        std::thread::spawn(move || {
            let _ = tx.send(can_run::look(&root, || told.load(Ordering::Relaxed)));
            wake();
        });
        self.can_run = Some(CanRun { folder, report: None, coming, stop });
    }

    pub(crate) fn can_run_window(&mut self, ctx: &egui::Context) {
        let Some(view) = &mut self.can_run else { return };
        if let Ok(report) = view.coming.try_recv() {
            view.report = Some(report);
        }
        let (mut open, mut shown, mut again) = (true, None, false);
        let name = view.folder.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let trusted = trust::is_trusted(&view.folder);
        let mut choice = None;
        egui::Window::new(t!("What {name} can run", name = name))
            .id(egui::Id::unique("can_run"))
            .open(&mut open)
            .collapsible(false)
            .default_size([760.0, 520.0])
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                crate::ui::theme::reading_page(ui, |ui| {
                    let dim = theme::colors().text_dim;
                    let Some(report) = &view.report else {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(t!("Reading the folder. Nothing in it is run."));
                        });
                        return;
                    };
                    ui.label(RichText::new(
                    "Read as text, from the files known to run programs. It may miss some: a program can hide one in \
                     any file it reads. Installed packages and built folders weren't looked into.",
                ).color(dim));
                    if report.cut {
                        ui.colored_label(
                            theme::colors().modified,
                            t!("The folder is large or deep: part of it wasn't looked at."),
                        );
                    }
                    if report.found.is_empty() {
                        ui.label(t!("Nothing known to run programs was found."));
                    }
                    let room = (ui.available_height() - 44.0).max(120.0);
                    egui::ScrollArea::both().max_height(room).auto_shrink([false, true]).show(ui, |ui| {
                        for (when, title) in [
                            (
                                When::Along,
                                t!("Can run along with opening, building, installing, committing or an agent"),
                            ),
                            (When::Asked, t!("Runs when asked for")),
                        ] {
                            let of: Vec<_> = report.found.iter().filter(|f| f.when == when).collect();
                            if of.is_empty() {
                                continue;
                            }
                            egui::CollapsingHeader::new(RichText::new(format!("{title}: {}", of.len())).strong())
                                .id_salt(title)
                                .default_open(when == When::Along)
                                .show(ui, |ui| {
                                    let mut group = "";
                                    for f in of {
                                        if f.group != group {
                                            group = f.group;
                                            ui.add_space(4.0);
                                            ui.label(RichText::new(group).color(dim));
                                        }
                                        ui.horizontal(|ui| {
                                            if ui.link(format!("{}:{}", f.path, f.line)).clicked() {
                                                shown = Some((view.folder.join(&f.path), f.line));
                                            }
                                            ui.add(egui::Label::new(RichText::new(&f.what).monospace()).extend());
                                        });
                                    }
                                });
                        }
                    });
                    ui.horizontal(|ui| {
                        if !trusted {
                            if ui.button(t!("Trust Folder")).clicked() {
                                choice = Some(true);
                            }
                            if ui.button(t!("Stay Restricted")).clicked() {
                                choice = Some(false);
                            }
                        }
                        again = ui.button(t!("Look Again")).clicked();
                    });
                })
            });
        let folder = view.folder.clone();
        if let Some((path, line)) = shown
            && path.is_file()
        {
            self.open_print(&path, line, 1);
        }
        match choice {
            Some(true) => self.set_workspace_trust(ctx, &folder, true),
            Some(false) => self.trust_prompt_hidden = true,
            None => {}
        }
        if !open || choice.is_some() {
            self.can_run = None;
        } else if again {
            self.show_can_run(ctx);
        }
    }
}
