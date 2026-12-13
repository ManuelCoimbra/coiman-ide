//! The Keyboard Shortcuts window: search commands, press new keys or click, done. Changes
//! go to the keybindings file, which can still be edited by hand.

use eframe::egui::{self, Key, KeyboardShortcut, RichText};

use coiman_core::i18n::folded;

use crate::app::CodeApp;
use crate::commands::{COMMANDS, Command, command_id};
use crate::settings;
use crate::ui::keymap::{
    BindingChange, Keymap, format_keys, format_mouse, is_modifier, mouse_for_file, parse_keys, set_binding_in_text,
};
use crate::ui::mouse::{MouseStroke, plain};
use crate::ui::theme;

#[derive(Default)]
pub(crate) struct KeysUi {
    pub(crate) open: bool,
    filter: String,
    /// The command getting new keys, and the strokes pressed so far.
    capture: Option<(Command, Vec<KeyboardShortcut>)>,
    /// What the mouse did instead, in `mouse_box`.
    mouse: Option<MouseStroke>,
    mouse_box: Option<egui::Rect>,
    /// Shown last frame: the search box takes the keyboard when the window opens.
    shown: bool,
}

impl KeysUi {
    /// Keys pressed now are for this window, not for running commands.
    pub(crate) fn capturing(&self) -> bool {
        self.open && self.capture.is_some()
    }

    /// Notes a click or turn of the wheel in the box for it. Others go on as usual.
    pub(crate) fn capture_mouse(&mut self, stroke: MouseStroke, pos: egui::Pos2) -> bool {
        let inside = self.mouse_box.is_some_and(|b| b.contains(pos));
        if let Some((_, strokes)) = &mut self.capture
            && inside
        {
            strokes.clear();
            self.mouse = Some(stroke);
        }
        inside
    }
}

enum Action {
    Change(Command, BindingChange),
    OpenFile,
}

/// Adds this frame's key presses to `strokes`. Returns true on Escape.
fn read_strokes(ctx: &egui::Context, strokes: &mut Vec<KeyboardShortcut>) -> bool {
    let events = ctx.input(|i| i.events.clone());
    for event in events {
        if let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = event {
            if key == Key::Escape {
                return true;
            }
            if !is_modifier(key) && strokes.len() < 2 {
                // The same form as keys read from the file.
                strokes.push(KeyboardShortcut::new(plain(modifiers), key));
            }
        }
    }
    false
}

impl CodeApp {
    pub(crate) fn keys_window(&mut self, ctx: &egui::Context) {
        if !self.keys_ui.open {
            self.keys_ui.shown = false;
            return;
        }
        let opening = !std::mem::replace(&mut self.keys_ui.shown, true);
        // While a key is being captured, Esc cancels that instead.
        let mut open = self.keys_ui.capture.is_some()
            || !ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut action = None;
        let keymap = &self.keymap;
        let state = &mut self.keys_ui;
        if let Some((_, strokes)) = &mut state.capture
            && read_strokes(ctx, strokes)
        {
            state.capture = None;
        }
        if state.capture.as_ref().is_none_or(|(_, strokes)| !strokes.is_empty()) {
            state.mouse = None;
        }
        state.mouse_box = None;
        egui::Window::new(t!("Keyboard Shortcuts"))
            .open(&mut open)
            .collapsible(false)
            .default_size([760.0, 560.0])
            .default_pos(ctx.content_rect().center() - egui::vec2(360.0, 260.0))
            .show(ctx, |ui| {
                crate::ui::theme::reading_page(ui, |ui| {
                    ui.horizontal(|ui| {
                        let search =
                            egui::TextEdit::singleline(&mut state.filter).hint_text(t!("Search commands or keys"));
                        let search = ui.add_enabled(state.capture.is_none(), search.desired_width(320.0));
                        if opening {
                            search.request_focus();
                        }
                        if ui.button(t!("Edit as File")).clicked() {
                            action = Some(Action::OpenFile);
                        }
                    });
                    if let Some((command, strokes)) = &state.capture {
                        state.mouse_box = capture_bar(ui, keymap, *command, strokes, state.mouse, &mut action);
                    }
                    ui.separator();
                    let filter = folded(&state.filter);
                    let rows: Vec<(Command, &str, String)> = COMMANDS
                        .iter()
                        .map(|(c, name)| (*c, *name, keymap.all_text(*c)))
                        .filter(|(_, name, keys)| {
                            filter.is_empty()
                                || folded(name).contains(&filter)
                                || folded(t!(name)).contains(&filter)
                                || folded(keys).contains(&filter)
                        })
                        .collect();
                    let row_h = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
                    let mut change = None;
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(
                        ui,
                        row_h,
                        rows.len(),
                        |ui, range| {
                            for (command, name, keys) in &rows[range] {
                                ui.horizontal(|ui| {
                                    let left = egui::Layout::left_to_right(egui::Align::Center);
                                    ui.allocate_ui_with_layout(egui::vec2(272.0, row_h), left, |ui| {
                                        ui.set_width(272.0);
                                        ui.add(egui::Label::new(t!(name)).truncate());
                                    });
                                    let text = if keys.is_empty() { "—" } else { keys.as_str() };
                                    // Where the keys work, when not everywhere.
                                    let place = if keys.is_empty() {
                                        ""
                                    } else if keymap.is_explorer_only(*command) {
                                        t!("Explorer")
                                    } else if keymap.is_editor_only(*command) {
                                        t!("Editor")
                                    } else {
                                        ""
                                    };
                                    ui.allocate_ui_with_layout(egui::vec2(258.0, row_h), left, |ui| {
                                        ui.set_width(258.0);
                                        ui.add(egui::Label::new(RichText::new(text).monospace()).truncate());
                                    });
                                    ui.allocate_ui_with_layout(egui::vec2(60.0, row_h), left, |ui| {
                                        ui.set_width(60.0);
                                        ui.label(RichText::new(place).small().color(theme::colors().text_dim));
                                    });
                                    if ui.small_button(t!("Change")).clicked() {
                                        change = Some(*command);
                                    }
                                    if !keys.is_empty() && ui.small_button(t!("Remove")).clicked() {
                                        action = Some(Action::Change(*command, BindingChange::Remove));
                                    }
                                    if ui.small_button(t!("Reset")).clicked() {
                                        action = Some(Action::Change(*command, BindingChange::Reset));
                                    }
                                });
                            }
                        },
                    );
                    if let Some(command) = change {
                        state.capture = Some((command, Vec::new()));
                        // Keys go to the capture, not to a text box.
                        ui.memory_mut(|m| {
                            if let Some(id) = m.focused() {
                                m.surrender_focus(id);
                            }
                        });
                    }
                })
            });
        self.keys_ui.open = open;
        if !open {
            self.keys_ui.capture = None;
        }
        match action {
            Some(Action::Change(command, change)) => {
                self.keys_ui.capture = None;
                if let Err(e) = self.change_binding(ctx, command, change) {
                    self.status = Some(e);
                }
            }
            Some(Action::OpenFile) => {
                self.keys_ui.open = false;
                self.open_config_file(settings::user_keybindings_path(), Keymap::defaults().default_file_contents());
            }
            None => {}
        }
    }

    fn change_binding(&mut self, ctx: &egui::Context, command: Command, change: BindingChange) -> Result<(), String> {
        let path = settings::user_keybindings_path().ok_or(t!("No config directory available"))?;
        let text = std::fs::read_to_string(&path).unwrap_or_else(|_| Keymap::defaults().default_file_contents());
        let updated = set_binding_in_text(&text, command_id(command), &change)?;
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        coiman_core::editor::safe_save::write(&path, updated)
            .map_err(|e| t!("Could not save keybindings: {e}", e = e))?;
        self.reload_settings(ctx);
        Ok(())
    }
}

fn capture_bar(
    ui: &mut egui::Ui,
    keymap: &Keymap,
    command: Command,
    strokes: &[KeyboardShortcut],
    mouse: Option<MouseStroke>,
    action: &mut Option<Action>,
) -> Option<egui::Rect> {
    let name = COMMANDS.iter().find(|(c, _)| *c == command).map_or("", |(_, n)| *n);
    egui::Frame::new()
        .fill(theme::colors().hover_bg)
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.label(RichText::new(t!("New keys for \"{name}\"", name = name)).strong());
            ui.label(t!("Press the keys, one stroke or two for a chord. Esc cancels."));
            let (area, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width().min(520.0), 36.0), egui::Sense::hover());
            let outline = egui::Stroke::new(1.0, theme::colors().text_dim);
            ui.painter().rect_stroke(area, 6.0, outline, egui::StrokeKind::Inside);
            let hint = t!("Or click or turn the wheel here, with Ctrl, Shift or Alt held if you like");
            let font = egui::TextStyle::Body.resolve(ui.style());
            ui.painter().text(area.center(), egui::Align2::CENTER_CENTER, hint, font, theme::colors().text_dim);
            if strokes.is_empty() && mouse.is_none() {
                return Some(area);
            }
            let keys = mouse.map_or_else(|| format_keys(strokes), format_mouse);
            ui.label(RichText::new(&keys).monospace());
            let others = mouse.map_or_else(|| keymap.commands_using(strokes), |m| keymap.commands_at_mouse(m));
            // Keys may be shared by commands that work in different places, as F2 is.
            let others: Vec<String> = COMMANDS
                .iter()
                .filter(|(c, _)| *c != command && others.contains(c))
                .map(|(c, n)| {
                    if keymap.is_explorer_only(*c) {
                        t!("{n} (in the Explorer)", n = n)
                    } else if keymap.is_editor_only(*c) {
                        t!("{n} (in the editor)", n = n)
                    } else {
                        (*n).to_owned()
                    }
                })
                .collect();
            if !others.is_empty() {
                ui.label(
                    RichText::new(t!("Also used by: {others}", others = others.join(", ")))
                        .color(theme::colors().modified),
                );
            }
            // What is saved must read back as the same keys.
            let needs_key = mouse.is_some_and(|m| m.modifiers.is_none() && m.click.needs_key());
            let valid = if mouse.is_some() { !needs_key } else { parse_keys(&keys).is_ok_and(|k| k == strokes) };
            if needs_key {
                let text = t!("Hold Ctrl, Shift or Alt with it: alone it keeps doing what it does.");
                ui.label(RichText::new(text).color(theme::colors().modified));
            } else if !valid {
                ui.label(RichText::new(t!("These keys can't be saved.")).color(theme::colors().modified));
            }
            if ui.add_enabled(valid, egui::Button::new(t!("Save"))).clicked() {
                let editor_only = keymap.is_editor_only(command);
                let explorer_only = keymap.is_explorer_only(command);
                let keys = mouse.map_or(keys, mouse_for_file);
                *action = Some(Action::Change(command, BindingChange::Set { keys, editor_only, explorer_only }));
            }
            Some(area)
        })
        .inner
}
