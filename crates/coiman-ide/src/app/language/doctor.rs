//! Language: Doctor. Says, for the active file, what works and what doesn't and
//! why, because a missing piece usually just looks like the editor being unhelpful.

use std::sync::mpsc::{self, Receiver};

use coiman_core::language::lsp::servers::{self, Found, ServerKind};
use coiman_core::language::lsp::{language_id, registry};
use coiman_core::{language::syntax, launch::run, project::trust};
use eframe::egui::{self, RichText};

use crate::app::lsp::Setup;
use crate::app::{CodeApp, repaint};

#[derive(Clone, Copy, PartialEq)]
enum Health {
    Good,
    Note,
    Bad,
}

struct Row {
    label: &'static str,
    text: String,
    health: Health,
}

#[derive(Default)]
pub(crate) struct Doctor {
    open: bool,
    /// Looking for the server can run it, so it happens away from the UI.
    search: Option<Receiver<Found>>,
    found: Option<Found>,
}

impl CodeApp {
    pub(crate) fn show_doctor(&mut self, ctx: &egui::Context) {
        self.doctor.open = true;
        self.look_for_server(ctx);
    }

    fn look_for_server(&mut self, ctx: &egui::Context) {
        self.doctor.found = None;
        self.doctor.search = None;
        let Some(doc) = self.docs.get(self.active) else { return };
        let Some(kind) = language_id(&doc.extension()).and_then(ServerKind::for_language) else { return };
        let configured = self.configured_server(kind);
        let (tx, rx) = mpsc::channel();
        let wake = repaint(ctx);
        std::thread::spawn(move || {
            let _ = tx.send(servers::find(kind, &configured));
            wake();
        });
        self.doctor.search = Some(rx);
    }

    fn doctor_rows(&self) -> (String, Vec<Row>) {
        let row = |label, text: String, health| Row { label, text, health };
        let Some(doc) = self.docs.get(self.active) else {
            return (
                t!("No file").to_owned(),
                vec![row(t!("File"), t!("Open a file to check it").to_owned(), Health::Note)],
            );
        };
        let ext = doc.extension();
        let mut rows = Vec::new();
        let entry = registry::by_extension(&ext, false);
        let user = registry::by_extension(&ext, true);
        let name = user.map_or_else(|| doc.language_name(), |l| l.name).to_owned();
        let defined = match (user, entry, language_id(&ext)) {
            (Some(_), ..) => t!("Your languages.toml").to_owned(),
            (None, Some(l), Some(id)) if id == l.language_id => t!("Shipped data entry").to_owned(),
            (None, _, Some(_)) => t!("Built into the editor").to_owned(),
            (None, _, None) => t!("Not known: add it to languages.toml").to_owned(),
        };
        let known = language_id(&ext).is_some();
        rows.push(row(t!("Defined by"), defined, if known { Health::Good } else { Health::Note }));
        let colors = syntax::Lang::from_extension(&ext).is_some() || doc.highlighter.is_active();
        rows.push(row(
            t!("Colors"),
            if colors { t!("Syntax highlighting").to_owned() } else { t!("No grammar for this type").to_owned() },
            if colors { Health::Good } else { Health::Note },
        ));

        match language_id(&ext).and_then(ServerKind::for_language) {
            None => rows.push(row(t!("Server"), t!("None configured for this type").to_owned(), Health::Note)),
            Some(kind) => {
                rows.push(row(t!("Server"), kind.name().to_owned(), Health::Good));
                let hint = if let ServerKind::Custom(i) = kind { registry::get(i).and_then(|l| l.hint) } else { None };
                match (&self.doctor.search, &self.doctor.found) {
                    (Some(_), _) => rows.push(row(t!("Found"), "Looking…".to_owned(), Health::Note)),
                    (None, Some(Found::Server(launch))) => {
                        let text = match &launch.tcp {
                            Some(address) => t!("Connects to {address}", address = address),
                            None => format!("{} {}", launch.program.display(), launch.args.join(" ")),
                        };
                        rows.push(row(t!("Found"), text.trim_end().to_owned(), Health::Good));
                    }
                    (None, Some(Found::Missing { note, .. })) => {
                        let text = hint.map_or_else(|| note.clone(), |h| t!("Not found. {h}", h = h));
                        rows.push(row(t!("Found"), text, Health::Bad));
                    }
                    (None, None) => {}
                }
                let path = doc.path.as_deref();
                let client =
                    path.and_then(|p| self.lsp.clients.iter().find(|c| c.kind == kind && p.starts_with(&c.root)));
                let (state, health) = match (client, self.lsp.setups.get(&kind)) {
                    (Some(c), _) if c.is_ready() => (t!("Running").to_owned(), Health::Good),
                    (Some(_), _) => (t!("Starting…").to_owned(), Health::Note),
                    (None, _) if doc.buffer.read_only => {
                        (t!("Off: read-only documents aren't sent to servers").to_owned(), Health::Note)
                    }
                    (None, _) if !self.settings.lsp.enabled => {
                        (t!("Off: lsp.enabled is false").to_owned(), Health::Bad)
                    }
                    (None, _) if path.is_none() => (t!("Off: save the file first").to_owned(), Health::Note),
                    (None, Some(Setup::Off)) => {
                        let why = self.lsp.room.last_stop.clone().unwrap_or_else(|| t!("It stopped").to_owned());
                        (t!("Stopped. {why}", why = why), Health::Bad)
                    }
                    (None, Some(Setup::Missing { .. })) => (t!("Not installed").to_owned(), Health::Bad),
                    (None, Some(Setup::Installing(_))) => (t!("Installing…").to_owned(), Health::Note),
                    (None, _) => (t!("Not started").to_owned(), Health::Note),
                };
                rows.push(row(t!("State"), state, health));
                if let Some(c) = client {
                    rows.push(row(t!("Project root"), c.root.display().to_string(), Health::Good));
                    rows.push(row(t!("Offers"), offered(c), Health::Good));
                } else if let Some(p) = path {
                    let root = servers::root_for(kind, p, self.explorer.root.as_deref());
                    let trusted = trust::is_trusted(&root);
                    rows.push(row(t!("Project root"), root.display().to_string(), Health::Good));
                    if !trusted {
                        let text = t!("Not trusted: servers stay off until you trust this folder").to_owned();
                        rows.push(row(t!("Trust"), text, Health::Bad));
                    }
                }
                if let ServerKind::Custom(i) = kind
                    && registry::get(i).is_some_and(|l| !l.runs_project_code)
                {
                    rows.push(row(t!("Project code"), t!("Doesn't run it, per its entry").to_owned(), Health::Good));
                } else {
                    let text = t!("This server may run the project's own code, such as build scripts").to_owned();
                    rows.push(row(t!("Project code"), text, Health::Note));
                }
            }
        }

        if matches!(ext.as_str(), "py" | "pyw" | "pyi") {
            let text = self.python_env().map_or_else(
                || t!("No Python on PATH or in this project").to_owned(),
                |env| format!("{}: {}. {}", env.label(), env.python.display(), env.reason),
            );
            let health = if self.python_env().is_some() { Health::Good } else { Health::Bad };
            rows.push(row("Python", text, health));
        }
        if let Some((text, fine)) = self.cpp_doctor_row() {
            rows.push(row(t!("Compile flags"), text, if fine { Health::Good } else { Health::Bad }));
        }
        if let Some((text, fine)) = self.formatter_report() {
            rows.push(row(t!("Formatting"), text, if fine { Health::Good } else { Health::Bad }));
        }
        let tip = self.run_button_tip();
        let runs = doc.path.as_deref().is_some_and(run::may_run);
        let shown = if runs { tip.replace('\n', ": ") } else { t!("Nothing to run for this file").to_owned() };
        rows.push(row(t!("Run"), shown, if runs { Health::Good } else { Health::Note }));
        let can = self.can_debug() && (ext == "rs" || !self.cargo_project || ext == "py");
        let text = match ext.as_str() {
            "rs" => t!("CodeLLDB, in Cargo projects").to_owned(),
            "py" | "pyw" => t!("debugpy, from this Python, offered on F5 if missing").to_owned(),
            _ if can => t!("The adapter in its languages.toml entry").to_owned(),
            _ => t!("None: `debugger` in languages.toml adds one").to_owned(),
        };
        rows.push(row(t!("Debug"), text, if can { Health::Good } else { Health::Note }));
        (name, rows)
    }

    /// The doctor's window.
    pub(crate) fn doctor_window(&mut self, ctx: &egui::Context) {
        if !self.doctor.open {
            return;
        }
        if let Some(search) = &self.doctor.search
            && let Ok(found) = search.try_recv()
        {
            self.doctor.found = Some(found);
            self.doctor.search = None;
        }
        let (name, rows) = self.doctor_rows();
        let mut open = !ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let (mut again, mut edit) = (false, false);
        egui::Window::new(t!("Language Doctor: {name}", name = name))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .vscroll(true)
            .default_width(560.0)
            .default_pos(crate::ui::theme::window_spot(ctx, 560.0))
            .show(ctx, |ui| {
                crate::ui::theme::reading_page(ui, |ui| {
                    egui::Grid::new("doctor").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                        for row in &rows {
                            let (mark, color) = match row.health {
                                Health::Good => {
                                    ("OK", crate::ui::signal::signal(egui::Color32::from_rgb(0x89, 0xD1, 0x85)))
                                }
                                Health::Note => {
                                    ("--", crate::ui::signal::signal(egui::Color32::from_rgb(0xCC, 0xA7, 0x00)))
                                }
                                Health::Bad => {
                                    ("NO", crate::ui::signal::signal(egui::Color32::from_rgb(0xF1, 0x4C, 0x4C)))
                                }
                            };
                            ui.label(RichText::new(mark).strong().color(color));
                            ui.label(RichText::new(row.label).strong());
                            ui.add(egui::Label::new(&row.text).wrap());
                            ui.end_row();
                        }
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        again = ui
                            .button(t!("Retry"))
                            .on_hover_text(t!("Restart language servers and look again"))
                            .clicked();
                        edit = ui.button(t!("Edit languages.toml")).clicked();
                    });
                })
            });
        self.doctor.open = open;
        if again {
            self.restart_lsp();
            self.look_for_server(ctx);
        }
        if edit {
            self.open_languages_file();
        }
    }

    /// Opens the user's languages file, creating it from the template if needed.
    pub(crate) fn open_languages_file(&mut self) {
        let Some(path) = registry::user_file() else {
            self.status = Some(t!("No config directory available").to_owned());
            return;
        };
        if !path.exists() {
            let written = path
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&path, registry::user_file_template()));
            if let Err(e) = written {
                self.status = Some(t!("Could not create {path}: {e}", path = path.display(), e = e));
                return;
            }
        }
        self.open_file(&path);
    }
}

/// What the server said it can do.
fn offered(client: &coiman_core::language::lsp::Client) -> String {
    let Some(caps) = client.capabilities() else { return t!("Not known yet").to_owned() };
    let features = [
        ("completion", caps.completion_provider.is_some()),
        ("hover", caps.hover_provider.is_some()),
        ("definition", caps.definition_provider.is_some()),
        ("references", caps.references_provider.is_some()),
        ("rename", caps.rename_provider.is_some()),
        ("formatting", caps.document_formatting_provider.is_some()),
        (t!("code actions"), caps.code_action_provider.is_some()),
        (t!("code lens"), caps.code_lens_provider.is_some()),
        (t!("inlay hints"), caps.inlay_hint_provider.is_some()),
        ("colors", caps.semantic_tokens_provider.is_some()),
    ];
    let has: Vec<&str> = features.iter().filter(|(_, on)| *on).map(|(name, _)| *name).collect();
    if has.is_empty() { t!("Only problems").to_owned() } else { has.join(", ") }
}
