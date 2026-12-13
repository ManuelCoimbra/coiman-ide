//! The keys a phone's keyboard lacks, in a row above it: Esc, Tab, Ctrl, Alt and the arrows. And
//! below that row, when wanted, a whole keyboard of Coiman's own, made for code: brackets and
//! symbols have keys, and each key's small mark is typed by sliding up or holding.
//!
//! Fingers on the keys are taken out of the input before egui sees them, so that what is typed in
//! keeps the keyboard.

use egui::{Align2, Event, Key, Modifiers, Pos2, Rect, Stroke, TouchPhase, Vec2, pos2, vec2};

use crate::ui::editor_view::ZoomPart;
use crate::ui::theme;

/// The height of the row above a keyboard.
const HEIGHT: f32 = 40.0;
/// Of a row of the code keyboard, at most.
const KEY_HEIGHT: f32 = 37.0;
/// No wider on a tablet: thumbs have to reach.
const MAX_WIDTH: f32 = 760.0;
/// Seconds until a held key types its small mark, or repeats.
const HOLD: f64 = 0.35;
const REPEAT: f64 = 0.05;
/// How far a finger slides up for the small mark.
const SLIDE: f32 = 13.0;
/// How far it slides along the space bar for each step of the cursor.
const STEP: f32 = 9.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cap {
    Press(Key),
    /// Held for the next key.
    Ctrl,
    Alt,
    /// Held for the next letter; twice, until it is pressed again.
    Shift,
    /// The phone's own keyboard, or Coiman's.
    Swap,
    /// Types the first; the second by sliding up or holding.
    Text(&'static str, &'static str),
}

const ROW: [(&str, Cap); 9] = [
    ("Esc", Cap::Press(Key::Escape)),
    ("Tab", Cap::Press(Key::Tab)),
    ("Ctrl", Cap::Ctrl),
    ("Alt", Cap::Alt),
    ("", Cap::Press(Key::ArrowLeft)),
    ("", Cap::Press(Key::ArrowDown)),
    ("", Cap::Press(Key::ArrowUp)),
    ("", Cap::Press(Key::ArrowRight)),
    ("", Cap::Swap),
];

/// The code keyboard's rows: the keys, one space between, each with its small mark after it.
const KEYS: [&[(f32, Cap)]; 6] = [
    &[
        k("(", ""),
        k(")", ""),
        k("{", ""),
        k("}", ""),
        k("[", ""),
        k("]", ""),
        k("<", ""),
        k(">", ""),
        k("=", ""),
        k(";", ""),
    ],
    &[
        k("1", "!"),
        k("2", "@"),
        k("3", "#"),
        k("4", "$"),
        k("5", "%"),
        k("6", "^"),
        k("7", "&"),
        k("8", "*"),
        k("9", "~"),
        k("0", "`"),
    ],
    &[
        k("q", "+"),
        k("w", "-"),
        k("e", "_"),
        k("r", "/"),
        k("t", "\\"),
        k("y", "|"),
        k("u", ":"),
        k("i", "'"),
        k("o", "\""),
        k("p", "?"),
    ],
    &[
        k("a", "&&"),
        k("s", "||"),
        k("d", "=="),
        k("f", "!="),
        k("g", "=>"),
        k("h", "->"),
        k("j", "::"),
        k("k", "//"),
        k("l", "+="),
    ],
    &[
        (1.5, Cap::Shift),
        k("z", "<="),
        k("x", ">="),
        k("c", "++"),
        k("v", "--"),
        k("b", "/*"),
        k("n", "*/"),
        k("m", "#"),
        (1.5, Cap::Press(Key::Backspace)),
    ],
    &[
        k("_", "-"),
        k("\"", "'"),
        k(",", ":"),
        (3.8, Cap::Text(" ", "")),
        k(".", "!"),
        k("/", "\\"),
        (1.2, Cap::Press(Key::Enter)),
    ],
];

/// A key one key wide.
const fn k(main: &'static str, small: &'static str) -> (f32, Cap) {
    (1.0, Cap::Text(main, small))
}

#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Shift {
    #[default]
    Off,
    /// For one letter. Since when: pressed again soon, it stays.
    Once(f64),
    Locked,
}

/// A finger on a key, until it is lifted.
#[derive(Debug)]
struct Finger {
    /// The touch, or none for a mouse.
    id: Option<u64>,
    cap: Cap,
    key: Rect,
    start: Pos2,
    now: Pos2,
    since: f64,
    repeats: u32,
    /// Its text is typed, or it moved the cursor instead.
    done: bool,
}

impl Finger {
    /// What lifting it now types.
    fn text(&self, time: f64) -> Option<&'static str> {
        let Cap::Text(main, small) = self.cap else { return None };
        let up = self.start.y - self.now.y > SLIDE || time - self.since > HOLD;
        Some(if up && !small.is_empty() { small } else { main })
    }
}

#[derive(Default)]
pub(crate) struct PhoneKeys {
    /// Where the keys were drawn last, when they were.
    caps: Vec<(Rect, Cap)>,
    fingers: Vec<Finger>,
    /// The pointer egui makes of the first finger went down on the keys.
    on_row: bool,
    ctrl: bool,
    alt: bool,
    shift: Shift,
    /// Coiman's keyboard is wanted, rather than the phone's (`workbench.code_keyboard`).
    own: bool,
    /// Coiman's keyboard is up for what takes text.
    up: bool,
    /// Something took text in the last frame.
    wanted: bool,
    /// The page was touched since Coiman started: no keyboard comes up before that.
    touched: bool,
    /// The key to change keyboards was pressed.
    swap: bool,
    time: f64,
}

impl PhoneKeys {
    pub(crate) fn own_up(&self) -> bool {
        self.own && self.up
    }

    /// Puts Coiman's keyboard away, until something is tapped to type in. Says whether it was up.
    fn put_away(&mut self) -> bool {
        let was = self.own_up();
        self.up = false;
        was
    }

    /// The part of the page above the keys, for what floats near the cursor.
    pub(crate) fn above(&self, page: Rect) -> Rect {
        let top = self.caps.iter().map(|(r, _)| r.top()).fold(page.bottom(), f32::min);
        Rect::from_min_max(page.min, pos2(page.right(), top))
    }

    /// The height of it all, in a page this high.
    pub(crate) fn height(&self, page: f32) -> f32 {
        let rows = KEYS.len() as f32;
        HEIGHT + if self.own_up() { rows * ((page * 0.55 - HEIGHT) / rows).clamp(20.0, KEY_HEIGHT) + 4.0 } else { 0.0 }
    }

    /// Draws the keys in all of `ui`.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        self.caps.clear();
        let mut room = ui.max_rect().shrink2(vec2(4.0, 0.0));
        let row = Rect::from_min_size(room.min, vec2(room.width(), HEIGHT)).shrink2(vec2(0.0, 1.5));
        let width = row.width() / ROW.len() as f32;
        for (i, (label, cap)) in ROW.into_iter().enumerate() {
            let at = pos2(row.left() + i as f32 * width, row.top());
            self.key(ui, Rect::from_min_size(at, vec2(width, row.height())), cap, label);
        }
        if self.own_up() {
            room.min.y += HEIGHT;
            room.max.y -= 4.0;
            let room = Rect::from_center_size(room.center(), vec2(room.width().min(MAX_WIDTH), room.height()));
            let (unit, high) = (room.width() / 10.0, room.height() / KEYS.len() as f32);
            for (i, keys) in KEYS.into_iter().enumerate() {
                let wide: f32 = keys.iter().map(|k| k.0).sum();
                let mut x = room.center().x - wide * unit / 2.0;
                for (wide, cap) in keys {
                    let size = vec2(wide * unit, high);
                    self.key(ui, Rect::from_min_size(pos2(x, room.top() + i as f32 * high), size), *cap, "");
                    x += size.x;
                }
            }
        }
        // What a finger is about to type, above it.
        for finger in self.fingers.iter().filter(|f| !f.done) {
            let Some(text) = finger.text(self.time).filter(|t| *t != " ") else { continue };
            let pal = theme::colors();
            let at = Rect::from_center_size(finger.key.center_top() - vec2(0.0, 24.0), vec2(44.0, 40.0));
            let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("phone_key"));
            let painter = ui.ctx().layer_painter(layer);
            painter.rect(at, 8.0, pal.widget_bg, Stroke::new(1.0, pal.accent), egui::StrokeKind::Inside);
            let font = egui::FontId::monospace(20.0);
            painter.text(at.center(), Align2::CENTER_CENTER, self.cased(text), font, pal.text);
        }
    }

    fn key(&mut self, ui: &egui::Ui, rect: Rect, cap: Cap, label: &str) {
        let (pal, face) = (theme::colors(), rect.shrink(1.75));
        let on = match cap {
            Cap::Ctrl => self.ctrl,
            Cap::Alt => self.alt,
            Cap::Shift => self.shift != Shift::Off,
            Cap::Swap => self.own_up(),
            _ => false,
        };
        let held = on || self.fingers.iter().any(|f| f.key == rect);
        let p = ui.painter();
        p.rect_filled(face, 7.0, if held { pal.accent.gamma_multiply(0.35) } else { pal.widget_bg });
        self.caps.push((rect, cap));
        let (c, stroke) = (rect.center(), Stroke::new(1.5, pal.text));
        // Drawn: Android's fonts have no arrows.
        let arrow = |towards: Vec2| {
            let (tip, side) = (c + towards * 6.0, towards.rot90() * 4.0);
            p.line_segment([c - towards * 6.0, tip], stroke);
            p.line_segment([tip - towards * 4.0 + side, tip], stroke);
            p.line_segment([tip - towards * 4.0 - side, tip], stroke);
        };
        let outline = |points: &[(f32, f32)]| {
            p.add(egui::Shape::closed_line(points.iter().map(|(x, y)| c + vec2(*x, *y)).collect(), stroke));
        };
        match cap {
            Cap::Press(Key::ArrowLeft) => arrow(vec2(-1.0, 0.0)),
            Cap::Press(Key::ArrowRight) => arrow(vec2(1.0, 0.0)),
            Cap::Press(Key::ArrowUp) => arrow(vec2(0.0, -1.0)),
            Cap::Press(Key::ArrowDown) => arrow(vec2(0.0, 1.0)),
            Cap::Press(Key::Enter) => {
                arrow(vec2(-1.0, 0.0));
                p.line_segment([c + vec2(6.0, 0.0), c + vec2(6.0, -6.0)], stroke);
            }
            Cap::Press(Key::Backspace) => {
                outline(&[(-10.0, 0.0), (-4.0, -6.0), (9.0, -6.0), (9.0, 6.0), (-4.0, 6.0)]);
                p.line_segment([c + vec2(0.0, -2.5), c + vec2(5.0, 2.5)], stroke);
                p.line_segment([c + vec2(0.0, 2.5), c + vec2(5.0, -2.5)], stroke);
            }
            Cap::Shift => {
                outline(&[(0.0, -7.0), (7.0, 0.0), (3.0, 0.0), (3.0, 6.0), (-3.0, 6.0), (-3.0, 0.0), (-7.0, 0.0)]);
                if self.shift == Shift::Locked {
                    p.line_segment([c + vec2(-5.0, 9.5), c + vec2(5.0, 9.5)], stroke);
                }
            }
            Cap::Swap => {
                p.rect_stroke(Rect::from_center_size(c, vec2(20.0, 13.0)), 2.0, stroke, egui::StrokeKind::Middle);
                for x in [-5.5, 0.0, 5.5] {
                    p.circle_filled(c + vec2(x, -2.0), 1.2, pal.text);
                }
                p.line_segment([c + vec2(-5.0, 3.0), c + vec2(5.0, 3.0)], stroke);
            }
            Cap::Text(" ", _) => {
                p.line_segment([c + vec2(-22.0, 3.0), c + vec2(22.0, 3.0)], Stroke::new(1.5, pal.text_dim));
            }
            Cap::Text(main, small) => {
                let size = (rect.height() * 0.5).min(18.0);
                // A mark of two characters needs more of the key: the letter makes room.
                let aside = match small.len() {
                    0 => vec2(0.0, 0.0),
                    1 => vec2(-2.5, 2.5),
                    _ => vec2(-6.0, 5.0),
                };
                let font = egui::FontId::monospace(size);
                p.text(c + aside, Align2::CENTER_CENTER, self.cased(main), font, pal.text);
                let font = egui::FontId::monospace((size * if small.len() > 1 { 0.5 } else { 0.6 }).max(8.0));
                p.text(face.right_top() + vec2(-3.0, 2.0), Align2::RIGHT_TOP, small, font, pal.text_dim);
            }
            _ => {
                p.text(c, Align2::CENTER_CENTER, label, egui::FontId::proportional(14.0), pal.text);
            }
        }
    }

    /// No keyboard is on screen.
    pub(crate) fn hide(&mut self) {
        *self = Self { own: self.own, up: self.up, wanted: self.wanted, touched: self.touched, ..Self::default() };
    }

    /// Takes the fingers on the keys out of the input, and puts in what they type.
    pub(crate) fn input(&mut self, events: &mut Vec<Event>, time: f64) {
        self.time = time;
        if self.caps.is_empty() {
            return;
        }
        // The character of a key that was typed with Ctrl or Alt: it isn't text then.
        let mut no_text = false;
        for event in std::mem::take(events) {
            if self.on_keys(&event, events) {
                continue;
            }
            if !(self.ctrl || self.alt || no_text) {
                events.push(event);
                continue;
            }
            match event {
                Event::Key { key, physical_key, pressed: true, repeat, modifiers: m } => {
                    let m = self.held(m);
                    events.push(with(key, physical_key, repeat, m));
                    self.release();
                    no_text = true;
                }
                Event::Text(_) if no_text => {}
                // A keyboard that sends text only.
                Event::Text(text) => match Key::from_name(&text.to_uppercase()) {
                    Some(key) => {
                        let m = self.held(Modifiers::NONE);
                        events.push(with(key, None, false, m));
                        self.release();
                    }
                    None => events.push(Event::Text(text)),
                },
                other => events.push(other),
            }
        }
        // Held: the arrows and Backspace repeat.
        for i in 0..self.fingers.len() {
            let f = &mut self.fingers[i];
            let Cap::Press(key) = f.cap else { continue };
            if key != Key::Escape && time >= f.since + HOLD + REPEAT * f64::from(f.repeats) {
                f.repeats += 1;
                self.press(key, events);
            }
        }
    }

    /// Whether the event is a finger's on the keys: what it types goes into `events`.
    fn on_keys(&mut self, event: &Event, events: &mut Vec<Event>) -> bool {
        let mouse = self.fingers.iter().position(|f| f.id.is_none());
        match event {
            Event::Touch { phase, id, pos, .. } => {
                let known = self.fingers.iter().position(|f| f.id == Some(id.0));
                match (phase, known) {
                    (TouchPhase::Start, _) => return self.finger_down(Some(id.0), *pos, events),
                    (TouchPhase::Move, Some(i)) => self.finger_moved(i, *pos, events),
                    (TouchPhase::End, Some(i)) => self.finger_up(i, events),
                    (TouchPhase::Cancel, Some(i)) => drop(self.fingers.remove(i)),
                    _ => return false,
                }
                true
            }
            // What egui makes of the first finger, which is seen to already; or a mouse.
            Event::PointerButton { pressed: true, pos, .. } => {
                let seen = self.fingers.iter().any(|f| f.start.distance(*pos) < 1.0);
                self.on_row = seen || self.finger_down(None, *pos, events);
                self.on_row
            }
            Event::PointerMoved(pos) if self.on_row => {
                if let Some(i) = mouse {
                    self.finger_moved(i, *pos, events);
                }
                true
            }
            Event::PointerButton { pressed: false, .. } if self.on_row => {
                self.on_row = false;
                if let Some(i) = mouse {
                    self.finger_up(i, events);
                }
                true
            }
            Event::PointerGone => {
                self.on_row = false;
                false
            }
            _ => false,
        }
    }

    /// A finger comes down. Says whether on a key.
    fn finger_down(&mut self, id: Option<u64>, pos: Pos2, events: &mut Vec<Event>) -> bool {
        let Some((key, cap)) = self.at(pos) else { return false };
        // Typing fast, the next finger comes before the last one is lifted.
        for i in 0..self.fingers.len() {
            self.type_finger(i, events);
        }
        // One whose end never came.
        self.fingers.retain(|f| f.id != id);
        let since = self.time;
        self.fingers.push(Finger { id, cap, key, start: pos, now: pos, since, repeats: 0, done: false });
        match cap {
            Cap::Ctrl => self.ctrl = !self.ctrl,
            Cap::Alt => self.alt = !self.alt,
            Cap::Shift => {
                self.shift = match self.shift {
                    Shift::Off => Shift::Once(self.time),
                    Shift::Once(since) if self.time - since < HOLD => Shift::Locked,
                    _ => Shift::Off,
                }
            }
            Cap::Swap => self.swap = true,
            Cap::Press(key) => {
                self.press(key, events);
                self.release();
            }
            Cap::Text(..) => {}
        }
        true
    }

    fn finger_moved(&mut self, i: usize, pos: Pos2, events: &mut Vec<Event>) {
        let f = &mut self.fingers[i];
        f.now = pos;
        // Along the space bar: the cursor moves, and no space is typed.
        let typed = f.done && f.repeats == 0;
        if f.cap != Cap::Text(" ", "") || typed {
            return;
        }
        let along = pos.x - f.start.x;
        let steps = (along.abs() / STEP) as u32;
        if steps == 0 {
            return;
        }
        f.done = true;
        f.repeats += steps;
        f.start.x += steps as f32 * STEP * along.signum();
        for _ in 0..steps {
            self.press(if along > 0.0 { Key::ArrowRight } else { Key::ArrowLeft }, events);
        }
    }

    fn finger_up(&mut self, i: usize, events: &mut Vec<Event>) {
        self.type_finger(i, events);
        self.fingers.remove(i);
    }

    /// Types what finger `i` is on, once.
    fn type_finger(&mut self, i: usize, events: &mut Vec<Event>) {
        let f = &mut self.fingers[i];
        let Some(text) = f.text(self.time) else { return };
        if std::mem::replace(&mut f.done, true) {
            return;
        }
        let text = self.cased(text);
        if self.ctrl || self.alt {
            let key = if text == " " { Some(Key::Space) } else { Key::from_name(&text.to_uppercase()) };
            events.extend(key.map(|key| with(key, None, false, self.held(Modifiers::NONE))));
            self.release();
        } else {
            // One by one, as if typed: a bracket gets its other half.
            events.extend(text.chars().map(|c| Event::Text(c.into())));
        }
        if matches!(self.shift, Shift::Once(_)) {
            self.shift = Shift::Off;
        }
    }

    fn press(&self, key: Key, events: &mut Vec<Event>) {
        let modifiers = self.held(Modifiers::NONE);
        for pressed in [true, false] {
            events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
        }
    }

    fn cased(&self, text: &str) -> String {
        if self.shift == Shift::Off { text.to_owned() } else { text.to_uppercase() }
    }

    /// The key at `pos`; between keys, the nearest.
    fn at(&self, pos: Pos2) -> Option<(Rect, Cap)> {
        let all = self.caps.iter().fold(Rect::NOTHING, |all, (r, _)| all.union(*r));
        let far = |r: &Rect| r.distance_sq_to_pos(pos);
        self.caps.iter().filter(|_| all.contains(pos)).min_by(|a, b| far(&a.0).total_cmp(&far(&b.0))).copied()
    }

    fn held(&self, m: Modifiers) -> Modifiers {
        let (ctrl, shift) = (m.ctrl || self.ctrl, m.shift || self.shift != Shift::Off);
        Modifiers { alt: m.alt || self.alt, ctrl, shift, command: m.command || ctrl, ..m }
    }

    fn release(&mut self) {
        (self.ctrl, self.alt) = (false, false);
    }
}

/// A key as winit would have sent it: Ctrl+C, Ctrl+X and Ctrl+V come as copy, cut and paste.
fn with(key: Key, physical_key: Option<Key>, repeat: bool, modifiers: Modifiers) -> Event {
    match key {
        Key::C if modifiers.ctrl && !modifiers.alt && !modifiers.shift => Event::Copy,
        Key::X if modifiers.ctrl && !modifiers.alt && !modifiers.shift => Event::Cut,
        // The text comes from the clipboard after this.
        Key::V if modifiers.ctrl && !modifiers.alt && !modifiers.shift => Event::Paste(String::new()),
        _ => Event::Key { key, physical_key, pressed: true, repeat, modifiers },
    }
}

impl crate::app::CodeApp {
    /// Android's Back: closes what is on top, one thing at a time. What Escape closes gets Escape.
    pub(crate) fn back_button(&mut self, ctx: &egui::Context, events: &mut [Event]) {
        for event in events {
            let Event::Key { key, pressed, .. } = event else { continue };
            if *key != Key::BrowserBack {
                continue;
            }
            if *pressed && self.phone_keys.put_away() {
                // The keyboard, and nothing else this time.
                *key = Key::F35;
                continue;
            }
            let floats = self.palette.open || egui::Popup::is_any_open(ctx);
            if floats || !(self.panel_visible || self.sidebar_shown()) {
                *key = Key::Escape;
            } else if *pressed {
                if self.sidebar_shown() {
                    self.sidebar_visible = false;
                } else {
                    self.panel_visible = false;
                }
            }
        }
    }

    /// Coiman's keyboard or the phone's, for what takes text now. Called after each frame.
    pub(crate) fn which_keyboard(&mut self, ctx: &egui::Context) {
        let keys = &mut self.phone_keys;
        if std::mem::take(&mut keys.swap) {
            let own = !keys.own;
            (keys.up, keys.shift) = (true, Shift::Off);
            if let Err(e) = self.write_user_setting(ctx, "workbench", "code_keyboard", &own.to_string()) {
                self.status = Some(e);
            }
            ctx.request_repaint();
        }
        let keys = &mut self.phone_keys;
        if crate::hooks::has_clear_area() && !keys.touched {
            keys.touched = ctx.input(|i| i.pointer.any_pressed());
            if !keys.touched {
                ctx.output_mut(|o| o.ime.take());
                return;
            }
        }
        keys.own = self.settings.workbench.code_keyboard && crate::hooks::has_clear_area();
        if !keys.own {
            return;
        }
        // Left there, it brings the phone's own.
        let wanted = ctx.output_mut(|o| o.ime.take()).is_some();
        let tapped = ctx.input(|i| i.pointer.any_click());
        let up = wanted && (keys.up || !keys.wanted || tapped);
        keys.wanted = wanted;
        if up != keys.up {
            keys.up = up;
            ctx.request_repaint();
        }
        if !keys.fingers.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(REPEAT));
        }
    }

    /// Two fingers apart or together: larger or smaller code, or terminal.
    pub(crate) fn pinch(&mut self, ctx: &egui::Context) {
        let Some(touch) = ctx.input(|i| i.multi_touch()) else {
            self.pinched = None;
            return;
        };
        let terminal = self.panel_visible && self.panel_tab == crate::app::PanelTab::Terminal;
        let (part, now) =
            if terminal { (ZoomPart::Terminal, self.terminal_font()) } else { (ZoomPart::Code, self.font_size) };
        let reached = self.pinched.unwrap_or(now) * touch.zoom_delta;
        self.pinched = Some(reached);
        // Half points: each size is drawn anew.
        let size = (reached * 2.0).round() / 2.0;
        if size != now {
            self.change_font_zoom(ctx, part, size);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{PointerButton, TouchDeviceId, TouchId};

    fn row() -> PhoneKeys {
        let caps = ROW
            .into_iter()
            .enumerate()
            .map(|(i, (_, c))| (Rect::from_min_size(pos2(i as f32 * 50.0, 700.0), vec2(50.0, 34.0)), c))
            .collect();
        PhoneKeys { caps, ..Default::default() }
    }

    fn tap(x: f32, y: f32) -> Vec<Event> {
        let pos = pos2(x, y);
        let button =
            |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        vec![Event::PointerMoved(pos), button(true), button(false), Event::PointerGone]
    }

    fn typed(key: Key, text: &str) -> Vec<Event> {
        let m = Modifiers::NONE;
        vec![
            Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m },
            Event::Text(text.into()),
        ]
    }

    fn after(keys: &mut PhoneKeys, mut events: Vec<Event>) -> Vec<Event> {
        let time = keys.time;
        keys.input(&mut events, time);
        events
    }

    #[test]
    fn taps_on_the_row_become_keys_and_never_reach_the_page() {
        let mut keys = row();
        let events = after(&mut keys, tap(75.0, 710.0));
        assert!(!events.iter().any(|e| matches!(e, Event::PointerButton { .. })), "{events:?}");
        assert!(events.iter().any(|e| matches!(e, Event::Key { key: Key::Tab, pressed: true, .. })), "{events:?}");
        // Elsewhere, a tap is a tap.
        assert_eq!(after(&mut keys, tap(75.0, 300.0)), tap(75.0, 300.0));
        // With no row on screen, so is one where it was.
        keys.hide();
        assert_eq!(after(&mut keys, tap(75.0, 710.0)), tap(75.0, 710.0));
    }

    #[test]
    fn ctrl_is_held_for_one_key() {
        let mut keys = row();
        after(&mut keys, tap(110.0, 710.0));
        assert!(keys.ctrl);
        assert_eq!(after(&mut keys, typed(Key::C, "c")), vec![Event::Copy], "no letter typed too");
        assert_eq!(after(&mut keys, typed(Key::C, "c")), typed(Key::C, "c"), "the next is plain again");

        after(&mut keys, tap(110.0, 710.0));
        let events = after(&mut keys, vec![Event::Text("d".into())]);
        assert!(matches!(&events[..], [Event::Key { key: Key::D, modifiers, .. }] if modifiers.ctrl), "{events:?}");

        // A second tap lets go of it.
        after(&mut keys, tap(110.0, 710.0));
        after(&mut keys, tap(110.0, 710.0));
        assert!(!keys.ctrl);
        // With an arrow of the row.
        after(&mut keys, tap(110.0, 710.0));
        let events = after(&mut keys, tap(210.0, 710.0));
        assert!(
            events.iter().any(|e| matches!(e, Event::Key { key: Key::ArrowLeft, modifiers, .. } if modifiers.ctrl)),
            "{events:?}"
        );
    }

    fn touch(id: u64, phase: TouchPhase, pos: Pos2) -> Event {
        Event::Touch { device_id: TouchDeviceId(0), id: TouchId(id), phase, pos, force: None }
    }

    /// The code keyboard, each key 30 wide and 40 high.
    fn board() -> PhoneKeys {
        let mut caps = Vec::new();
        for (row, keys) in KEYS.into_iter().enumerate() {
            let mut x = 0.0;
            for (wide, cap) in keys {
                caps.push((Rect::from_min_size(pos2(x, row as f32 * 40.0), vec2(wide * 30.0, 40.0)), *cap));
                x += wide * 30.0;
            }
        }
        PhoneKeys { caps, own: true, up: true, ..Default::default() }
    }

    fn place(keys: &PhoneKeys, of: impl Fn(&Cap) -> bool) -> Pos2 {
        keys.caps.iter().find(|(_, c)| of(c)).unwrap().0.center()
    }

    fn letter(keys: &PhoneKeys, text: &str) -> Pos2 {
        place(keys, |c| matches!(c, Cap::Text(t, _) if *t == text))
    }

    fn text(events: &[Event]) -> String {
        events.iter().filter_map(|e| if let Event::Text(t) = e { Some(t.as_str()) } else { None }).collect()
    }

    fn presses(events: &[Event], of: Key) -> usize {
        events.iter().filter(|e| matches!(e, Event::Key { key, pressed: true, .. } if *key == of)).count()
    }

    fn touched(keys: &mut PhoneKeys, what: &str) -> String {
        let p = letter(keys, what);
        text(&after(keys, vec![touch(1, TouchPhase::Start, p), touch(1, TouchPhase::End, p)]))
    }

    #[test]
    fn the_code_keyboard_types() {
        let mut keys = board();
        assert_eq!(touched(&mut keys, "a"), "a");
        assert_eq!(touched(&mut keys, "{"), "{");
        // Fingers that overlap: in the order they came, each once.
        let (q, w) = (letter(&keys, "q"), letter(&keys, "w"));
        let events = vec![
            touch(1, TouchPhase::Start, q),
            touch(2, TouchPhase::Start, w),
            touch(1, TouchPhase::End, q),
            touch(2, TouchPhase::End, w),
        ];
        assert_eq!(text(&after(&mut keys, events)), "qw");
        // Sliding up, or holding, types the small mark.
        let up = q - vec2(0.0, 30.0);
        assert_eq!(text(&after(&mut keys, vec![touch(1, TouchPhase::Start, q), touch(1, TouchPhase::Move, up)])), "");
        assert_eq!(text(&after(&mut keys, vec![touch(1, TouchPhase::End, up)])), "+");
        after(&mut keys, vec![touch(1, TouchPhase::Start, q)]);
        keys.time = 1.0;
        assert_eq!(text(&after(&mut keys, vec![touch(1, TouchPhase::End, q)])), "+");
        assert!(keys.fingers.is_empty());
    }

    #[test]
    fn shift_is_for_one_letter_and_twice_for_all() {
        let mut keys = board();
        let shift = place(&keys, |c| *c == Cap::Shift);
        let press = || vec![touch(1, TouchPhase::Start, shift), touch(1, TouchPhase::End, shift)];
        after(&mut keys, press());
        assert_eq!(touched(&mut keys, "a") + &touched(&mut keys, "a"), "Aa");
        after(&mut keys, press());
        after(&mut keys, press());
        assert_eq!(touched(&mut keys, "a") + &touched(&mut keys, "a"), "AA");
        after(&mut keys, press());
        assert_eq!(touched(&mut keys, "a"), "a");
    }

    #[test]
    fn backspace_repeats_and_the_space_bar_moves_the_cursor() {
        let mut keys = board();
        let back = place(&keys, |c| *c == Cap::Press(Key::Backspace));
        let events = after(&mut keys, vec![touch(1, TouchPhase::Start, back)]);
        assert_eq!(presses(&events, Key::Backspace), 1);
        for (time, more) in [(0.2, 0), (0.36, 1), (0.37, 0), (0.41, 1)] {
            keys.time = time;
            assert_eq!(presses(&after(&mut keys, vec![]), Key::Backspace), more, "at {time}");
        }
        after(&mut keys, vec![touch(1, TouchPhase::End, back)]);
        keys.time = 2.0;
        assert_eq!(presses(&after(&mut keys, vec![]), Key::Backspace), 0);

        assert_eq!(touched(&mut keys, " "), " ");
        let space = letter(&keys, " ");
        let left = space - vec2(30.0, 0.0);
        let events =
            vec![touch(1, TouchPhase::Start, space), touch(1, TouchPhase::Move, left), touch(1, TouchPhase::End, left)];
        let events = after(&mut keys, events);
        assert_eq!((presses(&events, Key::ArrowLeft), text(&events).as_str()), (3, ""));
    }
}
