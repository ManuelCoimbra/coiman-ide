//! A tab with the windows of the programs run, where the system has no windows of its own for them
//! (Android): what is on the port's virtual screen ([`crate::hooks::set_screen`]). It opens by
//! itself when a program opens a window, and goes when the last one closes.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use coiman_core::screen::{Frame, Screen, key_of};
use eframe::egui::{self, Event, Key, Sense};

use crate::app::CodeApp;
use crate::ui::theme;

/// Points: a page this wide has room for the code and the program's window side by side (a tablet,
/// or a phone held on its side).
const BESIDE: f32 = 800.0;

/// The screen's pixels to a point: the toolkits are told to draw twice their size.
const SCALE: f32 = 2.0;

#[derive(Default)]
pub(crate) struct AppWindow {
    /// The screen, once there is one: put here by the thread that looks for it.
    screen: Arc<Mutex<Option<Screen>>>,
    looking: bool,
    texture: Option<egui::TextureHandle>,
    drawn: u64,
    /// A window is open on it, and its tab with it.
    open: bool,
    /// Closed by the user, until the next window.
    dismissed: bool,
    showing: bool,
    /// Drawn beside the code instead of in a tab.
    beside: bool,
    /// The user wants it in a tab, even with room beside the code.
    alone: bool,
    over: Option<u64>,
    /// The panel gave way to the window, and comes back after it.
    panel: bool,
    asked: (usize, usize),
    buttons: u8,
    wheel: f32,
    typing: bool,
}

impl AppWindow {
    fn with<R>(&self, f: impl FnOnce(&Screen) -> R) -> Option<R> {
        self.screen.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map(f)
    }

    /// Looks for the screen for as long as Coiman runs: it comes with the first program that may
    /// open a window, and can go and come again.
    fn look(&mut self, ctx: &egui::Context) {
        if std::mem::replace(&mut self.looking, true) || !crate::hooks::has_screen() {
            return;
        }
        let (slot, ctx) = (self.screen.clone(), ctx.clone());
        std::thread::spawn(move || {
            let put = |screen| *slot.lock().unwrap_or_else(PoisonError::into_inner) = screen;
            loop {
                let repaint = ctx.clone();
                let screen = crate::hooks::screen().and_then(|(from, to)| {
                    Screen::start(from, to, move || repaint.request_repaint())
                        .map_err(|e| coiman_core::applog::warn(&format!("the programs' screen: {e}")))
                        .ok()
                });
                if screen.is_some() {
                    put(screen);
                    // Its first picture may have come before it was here to look at.
                    ctx.request_repaint();
                    let ended = || {
                        let slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
                        slot.as_ref().is_none_or(|s| s.frame().ended.is_some())
                    };
                    while !ended() {
                        std::thread::sleep(Duration::from_millis(500));
                    }
                    put(None);
                    ctx.request_repaint();
                }
                std::thread::sleep(Duration::from_millis(700));
            }
        });
    }
}

/// The X11 number of a key that types no character.
fn special(key: Key) -> Option<u32> {
    Some(match key {
        Key::Enter => 0xff0d,
        Key::Tab => 0xff09,
        Key::Backspace => 0xff08,
        Key::Escape => 0xff1b,
        Key::Delete => 0xffff,
        Key::Insert => 0xff63,
        Key::Home => 0xff50,
        Key::ArrowLeft => 0xff51,
        Key::ArrowUp => 0xff52,
        Key::ArrowRight => 0xff53,
        Key::ArrowDown => 0xff54,
        Key::PageUp => 0xff55,
        Key::PageDown => 0xff56,
        Key::End => 0xff57,
        _ => return (0..12).find(|i| Key::from_name(&format!("F{}", i + 1)) == Some(key)).map(|i| 0xffbe + i),
    })
}

/// What an event types into the screen: keys, each going down or up.
fn typed(event: &Event) -> Vec<(u32, bool)> {
    match event {
        Event::Text(text) | Event::Paste(text) | Event::Ime(egui::ImeEvent::Commit(text)) => {
            text.chars().flat_map(|c| [(key_of(c), true), (key_of(c), false)]).collect()
        }
        Event::Key { key, pressed: true, modifiers, .. } => {
            let shortcut = modifiers.ctrl || modifiers.alt;
            // Without Ctrl or Alt, a character's key comes again as text.
            let letter = || key.symbol_or_name().chars().next().filter(|_| key.symbol_or_name().chars().count() == 1);
            let Some(sym) =
                special(*key).or_else(|| letter().filter(|_| shortcut).map(|c| key_of(c.to_ascii_lowercase())))
            else {
                return Vec::new();
            };
            let held = [(modifiers.ctrl, 0xffe3), (modifiers.alt, 0xffe9), (modifiers.shift, 0xffe1)];
            let held = held.into_iter().filter(|h| h.0).map(|h| h.1);
            let mut keys: Vec<_> = held.clone().map(|k| (k, true)).collect();
            keys.extend([(sym, true), (sym, false)]);
            keys.extend(held.rev().map(|k| (k, false)));
            keys
        }
        // Ctrl+C and Ctrl+X come as these.
        Event::Copy => vec![(0xffe3, true), (key_of('c'), true), (key_of('c'), false), (0xffe3, false)],
        Event::Cut => vec![(0xffe3, true), (key_of('x'), true), (key_of('x'), false), (0xffe3, false)],
        _ => Vec::new(),
    }
}

impl CodeApp {
    /// Opens and closes the tab with the programs' windows. Called each frame.
    pub(crate) fn app_window_frame(&mut self, ctx: &egui::Context) {
        self.app_window.look(ctx);
        let now = self.app_window.with(|s| {
            let mut f = s.frame();
            (f.in_use, f.copied.take())
        });
        let (in_use, copied) = now.unwrap_or_default();
        if let Some(text) = copied {
            ctx.copy_text(text);
        }
        let w = &mut self.app_window;
        let room = !self.docs.is_empty() && ctx.content_rect().width() >= BESIDE;
        let beside = room && in_use && !w.alone && !(w.open && w.dismissed);
        if std::mem::replace(&mut w.beside, beside) && !beside && w.open && in_use && !w.dismissed {
            // No room any more (the tablet was turned), or wanted alone: it goes to its tab.
            self.show_view_tab(super::view_tabs::ViewTab::App);
        }
        if in_use == self.app_window.open {
            return;
        }
        self.app_window.open = in_use;
        self.app_window.dismissed = false;
        if in_use {
            // The keyboard was the terminal's, for the command that opened the window: it would
            // cover half of it.
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
            if !self.app_window.beside {
                self.show_view_tab(super::view_tabs::ViewTab::App);
            }
        } else {
            self.close_app_window_tab();
            self.app_window.dismissed = false;
        }
    }

    pub(crate) fn app_window_tab(&self) -> Option<(String, bool)> {
        let w = &self.app_window;
        (w.open && !w.dismissed && !w.beside).then(|| (t!("App window").to_owned(), w.showing))
    }

    pub(crate) fn hide_app_window(&mut self) {
        self.app_window.showing = false;
    }

    pub(crate) fn show_app_window_tab(&mut self) {
        self.app_window.over = self.docs.get(self.active).map(|d| d.uid);
        self.app_window.showing = true;
        // On a phone the panel has the whole page.
        if self.upright && self.panel_visible {
            self.panel_visible = false;
            self.app_window.panel = true;
        }
    }

    pub(crate) fn close_app_window_tab(&mut self) {
        self.app_window.showing = false;
        self.app_window.dismissed = true;
        self.app_window.typing = false;
        if std::mem::take(&mut self.app_window.panel) {
            self.panel_visible = true;
        }
    }

    /// Shows the programs' windows in place of the editor. Says whether it did.
    pub(crate) fn app_window_view(&mut self, ui: &mut egui::Ui) -> bool {
        let active = self.docs.get(self.active).map(|d| d.uid);
        if self.app_window.over != active {
            self.app_window.showing = false;
        }
        if !self.app_window.showing || !self.app_window.open || self.app_window.beside {
            return false;
        }
        self.app_window_ui(ui);
        true
    }

    /// Shows the programs' windows at the right of the code, where there's room for both.
    pub(crate) fn app_window_beside(&mut self, ui: &mut egui::Ui) {
        if !self.app_window.beside || !self.app_window.open {
            return;
        }
        let half = ui.available_width() / 2.0;
        egui::Panel::right("app_window")
            .resizable(true)
            .default_size(half)
            .size_range(240.0..=(half * 2.0 - 320.0).max(240.0))
            .frame(egui::Frame::new().fill(theme::colors().editor_bg))
            .show(ui, |ui| self.app_window_ui(ui));
    }

    fn app_window_ui(&mut self, ui: &mut egui::Ui) {
        let mut close = false;
        let room_beside = !self.docs.is_empty() && ui.ctx().content_rect().width() >= BESIDE;
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let keyboard = ui.selectable_label(self.app_window.typing, t!("Keyboard"));
            if keyboard.on_hover_text(t!("Type in the program's window")).clicked() {
                self.app_window.typing = !self.app_window.typing;
            }
            ui.with_layout(theme::from_the_end(), |ui| {
                ui.add_space(8.0);
                close = ui.button(t!("Close")).clicked();
                if room_beside {
                    let words = if self.app_window.alone { t!("Show beside the code") } else { t!("Whole page") };
                    if ui.button(words).clicked() {
                        self.app_window.alone = !self.app_window.alone;
                        ui.ctx().request_repaint();
                    }
                }
            });
        });
        let room = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(room, Sense::click_and_drag());
        self.app_window.draw(ui, &response);
        if close {
            self.app_window.close_program();
        }
    }
}

impl AppWindow {
    /// Asks the window in front to close, as its own close button would: a program with something
    /// unsaved can still ask. The tab goes with the last window.
    pub(crate) fn close_program(&self) {
        const ALT: u32 = 0xffe9;
        const F4: u32 = 0xffc1;
        self.with(|s| {
            for (key, down) in [(ALT, true), (F4, true), (F4, false), (ALT, false)] {
                s.key(key, down);
            }
        });
    }

    fn draw(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let slot = self.screen.clone();
        let slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(screen) = slot.as_ref() else { return };
        let room = response.rect;
        let (width, height, resizable) = {
            let frame = screen.frame();
            if self.drawn != frame.version || self.texture.is_none() {
                self.upload(ui.ctx(), &frame);
            }
            (frame.width, frame.height, frame.resizable)
        };
        // As large as its place. While the keyboard is up it keeps its size and moves up instead.
        let wanted = ((room.width() * SCALE) as usize & !1, (room.height() * SCALE) as usize & !1);
        // Not while the edge between it and the code is being moved: once, after.
        let settled = !ui.input(|i| i.pointer.any_down());
        if resizable && settled && !self.typing && wanted != self.asked && wanted.0 > 100 && wanted.1 > 100 {
            self.asked = wanted;
            screen.resize(wanted.0, wanted.1);
        }
        let Some(texture) = &self.texture else { return };
        let size = egui::vec2(width as f32, height as f32);
        let zoom = (room.width() / size.x).min(if self.typing { f32::MAX } else { room.height() / size.y });
        let shown = size * zoom;
        let place = if self.typing && shown.y > room.height() {
            // What is typed in is most often where the last tap was: keep that in sight.
            let tapped = ui.data(|d| d.get_temp::<f32>(response.id)).unwrap_or(0.0) * zoom;
            let top = room.top() - (tapped - room.height() * 0.5).clamp(0.0, shown.y - room.height());
            egui::Rect::from_min_size(egui::pos2(room.center().x - shown.x / 2.0, top), shown)
        } else {
            egui::Rect::from_center_size(room.center(), shown)
        };
        let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
        ui.painter().with_clip_rect(room).image(texture.id(), place, whole, egui::Color32::WHITE);

        if let Some(at) = response.interact_pointer_pos().or_else(|| response.hover_pos()) {
            let at = ((at - place.min) / zoom).max(egui::Vec2::ZERO);
            let (x, y) = ((at.x as usize).min(width.saturating_sub(1)), (at.y as usize).min(height.saturating_sub(1)));
            let down = response.is_pointer_button_down_on() && !response.long_touched();
            let buttons = u8::from(down && !ui.input(|i| i.pointer.secondary_down()));
            if buttons != self.buttons || response.hovered() || buttons != 0 {
                screen.pointer(x, y, buttons);
            }
            if self.buttons == 0 && buttons == 1 {
                ui.data_mut(|d| d.insert_temp(response.id, at.y));
            }
            self.buttons = buttons;
            if response.secondary_clicked() {
                screen.pointer(x, y, 4);
                screen.pointer(x, y, 0);
            }
            // Two fingers, or a wheel.
            self.wheel += ui.input(|i| i.smooth_scroll_delta().y);
            while self.wheel.abs() >= 20.0 {
                let up = self.wheel > 0.0;
                screen.pointer(x, y, if up { 8 } else { 16 });
                screen.pointer(x, y, 0);
                self.wheel -= if up { 20.0 } else { -20.0 };
            }
        } else if std::mem::take(&mut self.buttons) != 0 {
            let at = ui.input(|i| i.pointer.latest_pos()).unwrap_or(place.min);
            let at = ((at - place.min) / zoom).max(egui::Vec2::ZERO);
            screen.pointer(at.x as usize, at.y as usize, 0);
        }

        if response.clicked() || response.drag_started() {
            response.request_focus();
        }
        if self.typing && !response.has_focus() {
            response.request_focus();
        }
        if response.has_focus() {
            let filter = egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true };
            ui.memory_mut(|m| m.set_focus_lock_filter(response.id, filter));
            for (key, down) in ui.input(|i| i.events.iter().flat_map(typed).collect::<Vec<_>>()) {
                screen.key(key, down);
            }
        }
        if self.typing {
            ui.output_mut(|o| {
                o.ime = Some(egui::output::IMEOutput {
                    purpose: egui::IMEPurpose::Terminal,
                    rect: room,
                    cursor_rect: egui::Rect::from_min_size(room.center(), egui::vec2(1.0, 16.0)),
                    should_interrupt_composition: false,
                });
            });
        }
    }

    fn upload(&mut self, ctx: &egui::Context, frame: &Frame) {
        self.drawn = frame.version;
        if frame.width == 0 || frame.height == 0 {
            return;
        }
        let image = egui::ColorImage::from_rgba_unmultiplied([frame.width, frame.height], &frame.rgba);
        match &mut self.texture {
            Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
            None => self.texture = Some(ctx.load_texture("app_window", image, egui::TextureOptions::LINEAR)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Modifiers;

    fn press(key: Key, modifiers: Modifiers) -> Vec<(u32, bool)> {
        typed(&Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers })
    }

    #[test]
    fn keys_reach_the_program_once() {
        assert_eq!(typed(&Event::Text("a".into())), [(0x61, true), (0x61, false)]);
        assert_eq!(press(Key::A, Modifiers::NONE), [], "it comes as text");
        assert_eq!(press(Key::Enter, Modifiers::NONE), [(0xff0d, true), (0xff0d, false)]);
        assert_eq!(press(Key::F5, Modifiers::NONE), [(0xffc2, true), (0xffc2, false)]);
        assert_eq!(press(Key::S, Modifiers::CTRL), [(0xffe3, true), (0x73, true), (0x73, false), (0xffe3, false)]);
    }
}
