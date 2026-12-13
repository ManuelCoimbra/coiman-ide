//! Saves that were stopped half way (a crash, a lost drive, a full disk): their whole texts
//! were kept, and are offered back. And work on many files that stopped half way (a copy, a
//! move, a delete, a Replace All): what was done and what wasn't, to finish or put back.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use coiman_core::editor::{encoding, safe_save};
use coiman_core::project::op_journal::{self, Outcome, State, Stopped};
use eframe::egui;

use crate::app::{CodeApp, repaint};
use crate::document::Document;

/// Work on files that stopped half way, to ask about.
#[derive(Default)]
pub(crate) struct StoppedWork {
    list: Vec<Stopped>,
    /// Finishing or putting back, on a thread: what it was, and what came of it.
    busy: Option<Receiver<(String, Vec<PathBuf>, Outcome)>>,
}

enum Do {
    Finish,
    PutBack,
    Leave,
}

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
        op_journal::set_dir(coiman_core::settings::config_dir().map(|d| d.join("operations")));
    }

    /// Looks for work on files that stopped half way: at the start.
    pub(crate) fn find_stopped_work(&mut self) {
        self.stopped_work.list = op_journal::stopped();
    }

    pub(crate) fn stopped_work_ui(&mut self, ctx: &egui::Context) {
        self.pump_stopped_work();
        if self.stopped_work.list.is_empty() {
            return;
        }
        let busy = self.stopped_work.busy.is_some();
        let mut chosen = None;
        let mut later = false;
        egui::Window::new(t!("Work that was stopped"))
            .id(egui::Id::unique("stopped_work"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 110.0))
            .show(ctx, |ui| crate::ui::theme::reading_page(ui, |ui| {
                ui.set_max_width(600.0);
                ui.label(
                    t!("Coiman stopped while this work was going on. Finish it, or put back what was done: nothing is written over, and what was changed since is left as it is."),
                );
                let root = self.explorer.root.clone();
                egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                    for (i, work) in self.stopped_work.list.iter().enumerate() {
                        ui.separator();
                        let ago = coiman_core::project::recent::ago(work.when / 1000, coiman_core::project::recent::now());
                        ui.label(egui::RichText::new(work.plan.title()).strong());
                        ui.label(egui::RichText::new(t!("Started {ago}", ago = ago)).weak());
                        let count = |state| work.steps.iter().filter(|s| s.state == state).count();
                        let mut said = Vec::new();
                        for state in [State::Done, State::Half, State::NotDone, State::Changed] {
                            let n = count(state);
                            if n > 0 {
                                said.push(format!("{n} {}", state.label()));
                            }
                        }
                        ui.label(said.join(", "));
                        egui::CollapsingHeader::new(t!("Each item")).id_salt(("stopped_items", work.when)).show(ui, |ui| {
                            for step in &work.steps {
                                // Inside the open folder, from there; the whole path on hover.
                                let shown = root.as_deref().and_then(|r| step.path.strip_prefix(r).ok());
                                let shown = shown.unwrap_or(&step.path).display().to_string();
                                let mut whole = step.path.display().to_string();
                                if let Some(to) = &step.to {
                                    whole.push_str(&format!("
to {}", to.display()));
                                }
                                ui.horizontal(|ui| {
                                    ui.label(step.state.label());
                                    let name = egui::Label::new(egui::RichText::new(shown).monospace()).truncate();
                                    ui.add(name).on_hover_text(whole);
                                });
                            }
                        });
                        ui.add_enabled_ui(!busy, |ui| {
                            ui.horizontal(|ui| {
                                let finish = t!("Do what is left; an item stopped half way is done again from its start, what of it was there going to the Recycle Bin");
                                if ui.button(t!("Finish")).on_hover_text(finish).clicked() {
                                    chosen = Some((i, Do::Finish));
                                }
                                if ui.button(t!("Put Back")).on_hover_text(put_back_hint(work)).clicked() {
                                    chosen = Some((i, Do::PutBack));
                                }
                                let leave = t!("Keep everything as it is now, and forget this");
                                if ui.button(t!("Leave It")).on_hover_text(leave).clicked() {
                                    chosen = Some((i, Do::Leave));
                                }
                            });
                        });
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    let button = ui.add_enabled(!busy, egui::Button::new(t!("Later")));
                    later = button.on_hover_text(t!("Asked again on the next start")).clicked();
                    if busy {
                        crate::ui::theme::busy(ui);
                        ui.label(t!("Working…"));
                    }
                });
            }));
        if later {
            self.stopped_work.list.clear();
        }
        let Some((i, choice)) = chosen else { return };
        let mut work = self.stopped_work.list.remove(i);
        if let Do::Leave = choice {
            work.forget();
            return;
        }
        let finish = matches!(choice, Do::Finish);
        let (tx, rx) = mpsc::channel();
        let wake = repaint(ctx);
        std::thread::spawn(move || {
            let bin = |p: &std::path::Path| super::files::to_trash(p);
            let mut out = if finish { work.finish(&bin) } else { work.put_back(&bin) };
            if let Some((paths, since, until)) = out.unbin.take() {
                let (_, failed) = super::undo_files::restore(&paths, since, until);
                out.failed.extend(failed);
            }
            work.forget();
            let what =
                format!("{}: {}", if finish { "Finished" } else { t!("Put back") }, lower_first(&work.plan.title()));
            let _ = tx.send((what, work.plan.paths().to_vec(), out));
            wake();
        });
        self.stopped_work.busy = Some(rx);
        self.status = Some(if finish { t!("Finishing…") } else { t!("Putting back…") }.to_owned());
    }

    fn pump_stopped_work(&mut self) {
        let Some(Ok((what, paths, out))) = self.stopped_work.busy.as_ref().map(Receiver::try_recv) else { return };
        self.stopped_work.busy = None;
        self.files_moved(&out.moved);
        // What a deletion finished took away.
        let gone: Vec<std::path::PathBuf> =
            paths.iter().filter(|p| !p.exists() && !out.moved.iter().any(|(from, _)| from == *p)).cloned().collect();
        self.paths_deleted(&gone);
        for doc in self.docs.iter_mut().filter(|d| d.path.as_ref().is_some_and(|p| paths.contains(p))) {
            doc.check_disk();
        }
        self.explorer.refresh();
        self.finder.mark_stale();
        self.status = Some(if out.failed.is_empty() {
            what
        } else {
            t!("{what}; not all of it: {failed}", what = what, failed = out.failed.join("; "))
        });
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
        egui::Window::new(t!("Saves that were stopped"))
            .id(egui::Id::unique("interrupted_saves"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 80.0))
            .show(ctx, |ui| {
                crate::ui::theme::reading_page(ui, |ui| {
                    ui.set_max_width(560.0);
                    ui.label(
                    t!("Saving these stopped half way, so the files may be part old and part new. The whole text of each was kept."),
                );
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for (i, save) in self.interrupted_saves.iter().enumerate() {
                            ui.separator();
                            ui.label(egui::RichText::new(save.path.display().to_string()).strong());
                            if save.changed_since {
                                ui.label(t!(
                                    "The file was changed after that: look at the kept text before restoring it."
                                ));
                            }
                            ui.horizontal(|ui| {
                                let restore =
                                    ui.button(t!("Restore")).on_hover_text(t!("Put the kept text in the file"));
                                if restore.clicked() {
                                    chosen = Some((i, Choice::Restore));
                                }
                                if ui
                                    .button(t!("Show the Kept Text"))
                                    .on_hover_text(t!("In a tab of its own"))
                                    .clicked()
                                {
                                    chosen = Some((i, Choice::Show));
                                }
                                if ui.button(t!("Discard")).on_hover_text(t!("Keep the file as it is")).clicked() {
                                    chosen = Some((i, Choice::Discard));
                                }
                            });
                        }
                    });
                    ui.separator();
                    later = ui.button(t!("Later")).on_hover_text(t!("Asked again on the next start")).clicked();
                })
            });
        if later {
            self.interrupted_saves.clear();
        }
        let Some((i, choice)) = chosen else { return };
        let save = self.interrupted_saves[i].clone();
        match choice {
            Choice::Restore => match save.restore() {
                Ok(()) => {
                    self.status = Some(t!("Restored {path}", path = save.path.display()));
                    for doc in self.docs.iter_mut().filter(|d| d.path.as_ref() == Some(&save.path)) {
                        doc.check_disk();
                    }
                    self.interrupted_saves.remove(i);
                }
                Err(e) => self.status = Some(t!("Could not restore it: {e}", e = e)),
            },
            Choice::Show => match std::fs::read(&save.text) {
                Ok(bytes) => {
                    self.untitled_counter += 1;
                    let text = encoding::detect_and_decode(bytes).text;
                    self.add_doc(Document::untitled_with(self.untitled_counter, &text));
                }
                Err(e) => self.status = Some(t!("Could not read the kept text: {e}", e = e)),
            },
            Choice::Discard => {
                save.forget();
                self.interrupted_saves.remove(i);
            }
        }
    }
}

fn put_back_hint(work: &Stopped) -> &'static str {
    match work.plan {
        op_journal::Plan::Copy { .. } => t!("Send the copies made to the Recycle Bin"),
        op_journal::Plan::Move { .. } => t!("Move what was moved back where it was"),
        op_journal::Plan::Delete { permanent: true, .. } => {
            t!("What was deleted for good can't come back; the rest stays")
        }
        op_journal::Plan::Delete { .. } => t!("Take what was deleted out of the Recycle Bin"),
        op_journal::Plan::Replace { .. } => t!("Give the files that were changed their text from before"),
    }
}

/// "Copying 3 items" as it goes on in a sentence: "copying 3 items".
fn lower_first(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_lowercase().chain(chars).collect()).unwrap_or_default()
}
