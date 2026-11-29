//! Saves that were stopped half way (a crash, a lost drive, a full disk): their whole texts
//! were kept, and are offered back.

use coiman_core::editor::{encoding, safe_save};
use eframe::egui;

use crate::app::CodeApp;
use crate::document::Document;

enum Choice {
    Restore,
    Show,
    Discard,
}

impl CodeApp {
    /// Where texts are kept while they're saved, as the settings ask.
    pub(crate) fn apply_safe_save(&self) {
        let dir = coiman_core::settings::config_dir().map(|d| d.join("recovery"));
        safe_save::set_recovery_dir(dir.filter(|_| self.settings.files.safe_save));
    }

    /// Looks for stopped saves: at the start, and after a save that failed.
    pub(crate) fn find_interrupted_saves(&mut self) {
        self.interrupted_saves = safe_save::interrupted();
    }

    pub(crate) fn interrupted_saves_ui(&mut self, ctx: &egui::Context) {
        if self.interrupted_saves.is_empty() {
            return;
        }
        let mut chosen = None;
        let mut later = false;
        egui::Window::new("Saves that were stopped")
            .id(egui::Id::unique("interrupted_saves"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 80.0))
            .show(ctx, |ui| {
                ui.set_max_width(560.0);
                ui.label(
                    "Saving these stopped half way, so the files may be part old and part new. The whole text of each \
                     was kept.",
                );
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for (i, save) in self.interrupted_saves.iter().enumerate() {
                        ui.separator();
                        ui.label(egui::RichText::new(save.path.display().to_string()).strong());
                        if save.changed_since {
                            ui.label("The file was changed after that: look at the kept text before restoring it.");
                        }
                        ui.horizontal(|ui| {
                            let restore = ui.button("Restore").on_hover_text("Put the kept text in the file");
                            if restore.clicked() {
                                chosen = Some((i, Choice::Restore));
                            }
                            if ui.button("Show the Kept Text").on_hover_text("In a tab of its own").clicked() {
                                chosen = Some((i, Choice::Show));
                            }
                            if ui.button("Discard").on_hover_text("Keep the file as it is").clicked() {
                                chosen = Some((i, Choice::Discard));
                            }
                        });
                    }
                });
                ui.separator();
                later = ui.button("Later").on_hover_text("Asked again on the next start").clicked();
            });
        if later {
            self.interrupted_saves.clear();
        }
        let Some((i, choice)) = chosen else { return };
        let save = self.interrupted_saves[i].clone();
        match choice {
            Choice::Restore => match save.restore() {
                Ok(()) => {
                    self.status = Some(format!("Restored {}", save.path.display()));
                    for doc in self.docs.iter_mut().filter(|d| d.path.as_ref() == Some(&save.path)) {
                        doc.check_disk();
                    }
                    self.interrupted_saves.remove(i);
                }
                Err(e) => self.status = Some(format!("Could not restore it: {e}")),
            },
            Choice::Show => match std::fs::read(&save.text) {
                Ok(bytes) => {
                    self.untitled_counter += 1;
                    let text = encoding::detect_and_decode(bytes).text;
                    self.add_doc(Document::untitled_with(self.untitled_counter, &text));
                }
                Err(e) => self.status = Some(format!("Could not read the kept text: {e}")),
            },
            Choice::Discard => {
                save.forget();
                self.interrupted_saves.remove(i);
            }
        }
    }
}
