//! Language: Set Up Languages. On a phone or tablet, one window with every language that can be
//! set up: what comes with it, what it downloads, the room it takes, and a button to remove it.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use coiman_core::language::lsp::servers;
use coiman_core::language::lsp::status::format_bytes;
use coiman_core::language::ubuntu::{self, Installed, Look, SETS, Set};
use eframe::egui::{self, RichText};

use crate::app::{CodeApp, repaint};
use crate::ui::terminal::Task;

#[derive(Default)]
pub(crate) struct SetupPage {
    open: bool,
    /// Counting the sizes reads every folder, so it happens away from the window.
    looking: Option<Receiver<Look>>,
    look: Option<Look>,
    /// The set asked about before it goes; `None` in it for all of them.
    removing: Option<Option<&'static str>>,
    /// The terminal at work, by its title.
    working: Option<String>,
}

/// What was pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    Install(&'static str),
    /// Ask first.
    Ask(Option<&'static str>),
    Remove(Option<&'static str>),
    Keep,
}

impl CodeApp {
    pub(crate) fn show_setup_page(&mut self, ctx: &egui::Context) {
        self.setup_page.open = true;
        self.look_at_languages(ctx);
    }

    fn look_at_languages(&mut self, ctx: &egui::Context) {
        let Some(root) = ubuntu::root() else { return };
        let (tx, rx) = mpsc::channel();
        let wake = repaint(ctx);
        std::thread::spawn(move || {
            let _ = tx.send(ubuntu::look(&root));
            wake();
        });
        self.setup_page.looking = Some(rx);
    }

    pub(crate) fn setup_page_window(&mut self, ctx: &egui::Context) {
        if let Some(title) = &self.setup_page.working
            && self.terminal.running_tab(title).is_none()
        {
            self.setup_page.working = None;
            if self.setup_page.open {
                self.look_at_languages(ctx);
            }
        }
        let page = &mut self.setup_page;
        if !page.open {
            return;
        }
        if let Some(look) = page.looking.as_ref().and_then(|rx| rx.try_recv().ok()) {
            page.look = Some(look);
            page.looking = None;
        }
        let mut open = !ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut press = None;
        let height = (ctx.content_rect().height() - 120.0).max(200.0);
        egui::Window::new(t!("Set up languages"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .vscroll(true)
            .min_height(height.min(440.0))
            .max_height(height)
            .default_width(560.0)
            .default_pos(crate::ui::theme::window_spot(ctx, 560.0))
            .show(ctx, |ui| {
                crate::ui::theme::keep_typed_in_sight(ui);
                press =
                    crate::ui::theme::reading_page(ui, |ui| rows(ui, page.look.as_ref(), page.removing, &page.working));
            });
        page.open = open;
        match press {
            Some(Press::Install(set)) => self.run_linux(ctx, &["install", set], format!("linux install {set}")),
            Some(Press::Ask(set)) => page.removing = Some(set),
            Some(Press::Keep) => page.removing = None,
            Some(Press::Remove(set)) => {
                page.removing = None;
                // A language server of a set that goes away would hold on to its files.
                self.restart_lsp();
                match set {
                    Some(set) => self.run_linux(ctx, &["remove", set], format!("linux remove {set}")),
                    None => self.run_linux(ctx, &["remove"], "linux remove".to_owned()),
                }
            }
            None => {}
        }
    }

    /// Runs the `linux` command in a terminal of its own, where what it does can be read.
    fn run_linux(&mut self, ctx: &egui::Context, args: &[&str], title: String) {
        let Some(program) = servers::which("linux") else { return };
        let program = program.to_string_lossy().into_owned();
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let cwd = std::env::var_os("HOME").map_or_else(std::env::temp_dir, PathBuf::from);
        let task = Task { title: &title, program: &program, args: &args, env: &[], cwd: &cwd, scan: None };
        match self.terminal.run_task(ctx, task, self.settings.terminal.scrollback) {
            Ok(()) => {
                self.terminal.focus_requested = false;
                self.panel_tab = crate::app::PanelTab::Terminal;
                self.panel_visible = true;
                self.setup_page.working = Some(title);
            }
            Err(e) => self.status = Some(e),
        }
    }
}

fn rows(
    ui: &mut egui::Ui,
    look: Option<&Look>,
    removing: Option<Option<&'static str>>,
    working: &Option<String>,
) -> Option<Press> {
    let Some(look) = look else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(t!("Looking at what is installed..."));
        });
        return None;
    };
    let mut press = None;
    let idle = working.is_none();
    if look.ready {
        ui.label(t!("All languages together take {size}.", size = format_bytes(look.size)));
    } else {
        ui.label(t!("The first language also downloads Ubuntu itself: 29 MB from cdimage.ubuntu.com."));
    }
    if let Some(free) = look.free {
        ui.label(t!("{size} are free on this device.", size = format_bytes(free)));
    }
    if let Some(title) = working {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(t!("At work in the terminal: {title}", title = title));
        });
    }
    for (set, found) in SETS.iter().zip(&look.sets) {
        ui.separator();
        ui.label(RichText::new(set.name).strong());
        ui.label(RichText::new(set.what).weak());
        ui.add_enabled_ui(idle, |ui| {
            if let Some(pressed) = one(ui, set, found.as_ref(), removing == Some(Some(set.id))) {
                press = Some(pressed);
            }
        });
    }
    if look.ready {
        ui.separator();
        ui.add_enabled_ui(idle, |ui| {
            let size = format_bytes(look.size);
            if removing == Some(None) {
                ui.label(t!("Remove every language, and all else installed in Ubuntu? Your projects stay."));
                press = sure(ui, None).or(press);
            } else if ui.button(t!("Remove everything ({size})", size = size)).clicked() {
                press = Some(Press::Ask(None));
            }
        });
    }
    press
}

/// The line of a set that says how it stands, and its button.
fn one(ui: &mut egui::Ui, set: &Set, found: Option<&Installed>, asked: bool) -> Option<Press> {
    let mut press = None;
    match found {
        None => {
            let from = t!("Downloads about {size} MB from {from}.", size = set.download, from = set.from);
            ui.label(from);
            if ui.button(t!("Install")).clicked() {
                press = Some(Press::Install(set.id));
            }
        }
        Some(Installed { needed_by: Some(other), .. }) => {
            ui.label(t!("Installed. {name} needs it too.", name = other));
        }
        Some(found) => {
            ui.label(t!("Installed. Removing it frees {size}.", size = format_bytes(found.frees)));
            if asked {
                ui.label(t!("Remove {name}? Your projects stay.", name = set.name));
                press = sure(ui, Some(set.id));
            } else if ui.button(t!("Remove")).clicked() {
                press = Some(Press::Ask(Some(set.id)));
            }
        }
    }
    press
}

fn sure(ui: &mut egui::Ui, set: Option<&'static str>) -> Option<Press> {
    let mut press = None;
    ui.horizontal(|ui| {
        if ui.button(t!("Remove")).clicked() {
            press = Some(Press::Remove(set));
        }
        if ui.button(t!("Cancel")).clicked() {
            press = Some(Press::Keep);
        }
    });
    press
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(look: Option<&Look>, removing: Option<Option<&'static str>>, working: &Option<String>) -> Vec<String> {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            rows(ui, look, removing, working);
        });
        out.textures_delta.clear();
        let words = |s: &egui::epaint::ClippedShape| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        };
        out.shapes.iter().filter_map(words).collect()
    }

    #[test]
    fn each_language_says_how_it_stands() {
        let mut sets: Vec<Option<Installed>> = SETS.iter().map(|_| None).collect();
        let nothing = Look { ready: false, size: 0, free: Some(3 << 30), sets: sets.clone() };
        let count = |all: &[String], text: &str| all.iter().filter(|t| *t == text).count();
        let seen = texts(Some(&nothing), None, &None);
        assert_eq!((count(&seen, "Install"), count(&seen, "Remove")), (SETS.len(), 0));
        assert!(seen.iter().any(|t| t == "3.0 GB are free on this device."), "{seen:?}");

        sets[0] = Some(Installed { frees: 0, needed_by: Some("JavaFX") });
        sets[1] = Some(Installed { frees: 300 << 20, needed_by: None });
        let some = Look { ready: true, size: 900 << 20, free: None, sets };
        let seen = texts(Some(&some), None, &None);
        assert_eq!((count(&seen, "Install"), count(&seen, "Remove")), (SETS.len() - 2, 1));
        assert!(seen.iter().any(|t| t == "Installed. Removing it frees 300 MB."), "{seen:?}");
        assert_eq!(count(&seen, "Cancel"), 0);
        // Nothing goes without a second press.
        assert_eq!(count(&texts(Some(&some), Some(Some("javafx")), &None), "Cancel"), 1);
        assert_eq!(count(&texts(Some(&some), Some(None), &None), "Cancel"), 1);
    }
}
