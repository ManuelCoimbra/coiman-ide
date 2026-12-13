//! The editor's right-click menu: undo and redo, clipboard, the language server's go-to and refactoring
//! commands, and the edits most often wanted on a selection. On a misspelled word, its
//! suggestions come first.

use coiman_core::editor::commands::Command;
use egui::{Pos2, RichText};

use crate::app::CodeApp;
use crate::ui::theme;

/// The open menu: where, for which document, and whether it opened this frame (so the click
/// that opened it doesn't close it).
pub(crate) struct EditorMenu {
    at: Pos2,
    uid: u64,
    fresh: bool,
    /// The misspelled word under it: its range and itself.
    misspelled: Option<(usize, usize, String)>,
    /// When it was asked for: it waits a moment for suggestions, so rows don't move later.
    since: std::time::Instant,
}

/// How long the menu waits for suggestions before it shows without them.
const PATIENCE: std::time::Duration = std::time::Duration::from_millis(250);

/// One row of the menu.
enum Item {
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,
    Run(Command, &'static str),
    /// Write this over the misspelled word.
    Fix(String),
    /// Said, not chosen.
    Note(&'static str),
    Line,
}

impl CodeApp {
    pub(crate) fn open_editor_menu(&mut self, at: Pos2) {
        let Some(uid) = self.docs.get(self.active).map(|d| d.uid) else { return };
        self.close_completion();
        let misspelled = self.misspelling_at_cursor();
        self.editor_menu = Some(EditorMenu { at, uid, fresh: true, misspelled, since: std::time::Instant::now() });
    }

    pub(crate) fn editor_menu_ui(&mut self, ctx: &egui::Context) {
        let misspelled = self.editor_menu.as_ref().and_then(|m| m.misspelled.clone());
        let suggestions = misspelled.as_ref().map(|(_, _, word)| self.spelling_suggestions(word));
        let Some(menu) = self.editor_menu.as_mut() else { return };
        if suggestions == Some(None) && menu.since.elapsed() < PATIENCE {
            ctx.request_repaint_after(PATIENCE);
            return;
        }
        let fresh = std::mem::take(&mut menu.fresh);
        let at = menu.at;
        if self.docs.get(self.active).map(|d| d.uid) != Some(menu.uid) {
            self.editor_menu = None;
            return;
        }
        let doc = self.docs.get(self.active);
        let selected = doc.is_some_and(|d| d.buffer.selections().iter().any(|s| !s.is_empty()));
        let (can_undo, can_redo) =
            doc.map_or((false, false), |d| (d.buffer.undo_depth() > 0, d.buffer.redo_depth() > 0));
        let mut items = Vec::new();
        if let Some(suggestions) = suggestions {
            match suggestions {
                None => items.push(Item::Note(t!("Looking for suggestions..."))),
                Some(none) if none.is_empty() => items.push(Item::Note(t!("No suggestions"))),
                Some(some) => items.extend(some.into_iter().map(Item::Fix)),
            }
            items.push(Item::Line);
            items.push(Item::Run(Command::AddWordToDictionary, t!("Add to dictionary")));
            if self.explorer.root.is_some() {
                let label = t!("Add to this folder's dictionary");
                items.push(Item::Run(Command::AddWordToFolderDictionary, label));
            }
            items.push(Item::Line);
        } else {
            // A misspelled word is text: there's nowhere to go from it.
            items.extend([
                Item::Run(Command::GoToDefinition, t!("Go to Definition")),
                Item::Run(Command::GoToTypeDefinition, t!("Go to Type Definition")),
                Item::Run(Command::GoToImplementation, t!("Go to Implementations")),
                Item::Run(Command::FindReferences, t!("Go to References")),
                Item::Line,
                Item::Run(Command::RenameSymbol, t!("Rename Symbol")),
                Item::Run(Command::QuickFix, t!("Quick Fix...")),
                Item::Run(Command::FormatDocument, t!("Format Document")),
                Item::Line,
            ]);
        }
        items.extend([
            Item::Undo,
            Item::Redo,
            Item::Line,
            Item::Cut,
            Item::Copy,
            Item::Paste,
            Item::Line,
            Item::Run(Command::ToggleLineComment, t!("Toggle Line Comment")),
            Item::Run(Command::SelectAllOccurrences, t!("Select All Occurrences")),
            Item::Line,
            Item::Run(Command::CommandPalette, t!("Command Palette...")),
        ]);
        let pal = theme::colors();
        let mut chosen = None;
        let mut close = false;
        let area = egui::Area::new(egui::Id::unique("editor_context_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    ui.set_min_width(260.0);
                    ui.set_max_width(260.0);
                    ui.style_mut().interaction.selectable_labels = false;
                    // Above a phone's keyboard there isn't room for all of it.
                    let room = ctx.content_rect().height() - 24.0;
                    egui::ScrollArea::vertical().max_height(room).show(ui, |ui| {
                        for (i, item) in items.iter().enumerate() {
                            let (label, command, enabled) = match item {
                                Item::Line => {
                                    ui.separator();
                                    continue;
                                }
                                Item::Undo => (t!("Undo"), None, can_undo),
                                Item::Redo => (t!("Redo"), None, can_redo),
                                Item::Cut => (t!("Cut"), None, selected),
                                Item::Copy => (t!("Copy"), None, selected),
                                Item::Paste => (t!("Paste"), None, true),
                                Item::Run(c, label) => (*label, Some(*c), true),
                                Item::Fix(word) => (word.as_str(), None, true),
                                Item::Note(text) => (*text, None, false),
                            };
                            let keys = match (item, command) {
                                (Item::Undo, _) => "Ctrl+Z".to_owned(),
                                (Item::Redo, _) => "Ctrl+Y".to_owned(),
                                (Item::Cut, _) => "Ctrl+X".to_owned(),
                                (Item::Copy, _) => "Ctrl+C".to_owned(),
                                (Item::Paste, _) => "Ctrl+V".to_owned(),
                                (_, Some(c)) => self.keymap.shortcut_text(c),
                                _ => String::new(),
                            };
                            let keys = RichText::new(keys).color(pal.text_dim);
                            let button = if coiman_core::i18n::right_to_left() {
                                egui::Button::new((keys, egui::Atom::grow(), label))
                            } else {
                                egui::Button::new(label).right_text(keys)
                            };
                            let button = button.frame(false).min_size(egui::vec2(ui.available_width(), 0.0));
                            if ui.add_enabled(enabled, button).clicked() {
                                chosen = Some(i);
                            }
                        }
                    });
                });
            });
        let outside = ui_clicked_outside(ctx, area.response.rect);
        if !fresh && (outside || ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
            close = true;
        }
        let Some(i) = chosen else {
            if close {
                self.editor_menu = None;
            }
            return;
        };
        let uid = self.editor_menu.take().map(|m| m.uid).unwrap_or_default();
        // The click on the menu took the keyboard; the editor gets it back to act on it.
        ctx.memory_mut(|m| m.request_focus(crate::ui::editor_view::editor_id(uid, 0)));
        match &items[i] {
            // The editor handles these as it does the keys, next frame.
            Item::Cut => ctx.send_viewport_cmd(egui::ViewportCommand::RequestCut),
            Item::Copy => ctx.send_viewport_cmd(egui::ViewportCommand::RequestCopy),
            Item::Paste => crate::hooks::paste(ctx),
            Item::Undo => {
                if let Some(doc) = self.docs.get_mut(self.active) {
                    doc.buffer.undo();
                }
            }
            Item::Redo => {
                if let Some(doc) = self.docs.get_mut(self.active) {
                    doc.buffer.redo();
                }
            }
            Item::Run(c, _) => self.run_command(ctx, *c),
            Item::Fix(word) => {
                if let Some((start, end, _)) = misspelled {
                    self.fix_spelling(start, end, word);
                }
            }
            Item::Line | Item::Note(_) => {}
        }
    }
}

/// Whether a mouse button went down this frame outside `rect`.
fn ui_clicked_outside(ctx: &egui::Context, rect: egui::Rect) -> bool {
    ctx.input(|i| (i.pointer.any_pressed()) && i.pointer.interact_pos().is_some_and(|p| !rect.contains(p)))
}
