//! What a finger needs to edit text, as in other phone apps: handles that drag the selection's
//! ends or the cursor, and a magnified piece of the line above the finger that covers it. (The
//! bar with Cut, Copy and Paste is the app's: `app::editor::touch_bar`.)

use super::theme;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Vec2, vec2};

/// How long the cursor's handle stays after a tap, in seconds.
const STAYS: f64 = 4.0;
/// A handle's ball.
const RADIUS: f32 = 9.0;
/// What a finger can take hold of, around the ball.
const REACH: f32 = 44.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    /// The selection's fixed end.
    Anchor,
    /// Its other one, where the cursor is; or the cursor alone.
    Head,
}

/// The handles of one editor.
#[derive(Default)]
pub struct Handles {
    /// A finger put the cursor or the selection where it is, at this time.
    since: Option<f64>,
    /// The one being dragged, and how far from the finger the place it points at is.
    held: Option<(End, Vec2)>,
    /// Where they were last drawn: a press there isn't one on the text.
    at: Vec<Rect>,
    /// The bar with Cut, Copy and Paste is wanted.
    pub bar: bool,
}

/// An end as it is on screen.
#[derive(Clone, Copy)]
pub struct Spot {
    pub end: End,
    /// Its line's left side there, from top to bottom.
    pub top: Pos2,
    pub row_h: f32,
    /// The selection is to its left (its handle hangs to the right), or to its right.
    pub last: bool,
}

impl Handles {
    /// A finger put the cursor (or, with `selected`, a selection) somewhere.
    pub fn placed(&mut self, now: f64, selected: bool) {
        self.since = Some(now);
        self.bar = selected;
    }

    /// Something else did: typing, a mouse.
    pub fn away(&mut self) {
        if self.held.is_none() {
            (self.since, self.bar) = (None, false);
            self.at.clear();
        }
    }

    pub fn held(&self) -> bool {
        self.held.is_some()
    }

    /// Whether a press at `p` takes a handle, and not the text under it.
    pub fn takes(&self, p: Pos2) -> bool {
        self.held.is_some() || self.at.iter().any(|r| r.contains(p))
    }

    /// Draws the handles for `spots` (the ends that are in sight, both of a selection or the
    /// cursor) and says where a finger drags one to: the end, and the point it now points at.
    pub fn show(&mut self, ui: &egui::Ui, id: egui::Id, spots: &[Spot], selected: bool) -> Option<(End, Pos2)> {
        let now = ui.input(|i| i.time);
        self.at.clear();
        let since = self.since?;
        let left = since + STAYS - now;
        if !selected && self.held.is_none() && !self.bar {
            if left <= 0.0 {
                self.since = None;
                return None;
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
        let color = theme::colors().accent;
        let mut dragged = None;
        for spot in spots {
            let tip = spot.top + vec2(0.0, spot.row_h);
            let side = match (selected, spot.last) {
                (false, _) => 0.0,
                (true, true) => RADIUS,
                (true, false) => -RADIUS,
            };
            let ball = tip + vec2(side, if selected { RADIUS } else { RADIUS * 1.4 });
            let reach = Rect::from_center_size(ball, Vec2::splat(REACH));
            self.at.push(reach);
            let response =
                ui.interact(reach, id.with(("touch_handle", spot.end == End::Head)), Sense::click_and_drag());
            let finger = ui.input(|i| i.pointer.interact_pos());
            if response.is_pointer_button_down_on() || response.dragged() {
                if let Some(finger) = finger {
                    // It points at the middle of its line, not at the ball below.
                    let to = spot.top + vec2(0.0, spot.row_h / 2.0);
                    let (_, off) = *self.held.get_or_insert((spot.end, to - finger));
                    if response.dragged() && self.held.is_some_and(|h| h.0 == spot.end) {
                        dragged = Some((spot.end, finger + off));
                    }
                }
                self.since = Some(now);
            } else if self.held.is_some_and(|h| h.0 == spot.end) {
                self.held = None;
                self.since = Some(now);
                self.bar |= selected;
            }
            if response.clicked() {
                self.bar = !self.bar || selected;
            }
            let painter = ui.painter();
            painter.circle_filled(ball, RADIUS, color);
            if selected {
                // Square towards the text, so it points at its end.
                painter.rect_filled(Rect::from_two_pos(tip, ball), 0.0, color);
            } else {
                let (a, b) = (ball + vec2(-RADIUS * 0.87, -RADIUS * 0.5), ball + vec2(RADIUS * 0.87, -RADIUS * 0.5));
                painter.add(egui::Shape::convex_polygon(vec![tip, b, a], color, egui::Stroke::NONE));
            }
        }
        // Its line scrolled out of sight while it was dragged.
        if self.held.is_some() && !ui.input(|i| i.pointer.any_down()) {
            self.held = None;
        }
        dragged
    }
}

/// The text around a place, larger, above the finger that covers it: `line` with the place at its
/// char `at`, the part of it that is selected, and the place on screen.
pub fn magnify(
    ui: &egui::Ui,
    (line, at): (&str, usize),
    selected: std::ops::Range<usize>,
    place: Pos2,
    font: f32,
    room: Rect,
) {
    let pal = theme::colors();
    let font = egui::FontId::monospace(font * 1.4);
    let (w, h) = ui.fonts_mut(|f| (f.glyph_width(&font, '0'), f.row_height(&font)));
    let size = vec2((w * 16.0).min(room.width() - 8.0), h + 12.0);
    // Clear of the finger and of the line itself; with no room above, below the hand.
    let above = place.y - size.y / 2.0 - 34.0;
    let y = if above - size.y / 2.0 < room.top() { place.y + size.y / 2.0 + 72.0 } else { above };
    let x = theme::within(place.x, room.left() + size.x / 2.0 + 4.0, room.right() - size.x / 2.0 - 4.0);
    let glass = Rect::from_center_size(Pos2::new(x, y), size);
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("magnifier")));
    painter.rect(glass, 10.0, pal.editor_bg, egui::Stroke::new(1.0, pal.accent), egui::StrokeKind::Outside);
    let painter = painter.with_clip_rect(glass.shrink(2.0));
    let x_of = |col: usize| glass.center().x + (col as f32 - at as f32) * w;
    let rows = glass.center().y - h / 2.0..=glass.center().y + h / 2.0;
    if !selected.is_empty() {
        painter.rect_filled(
            Rect::from_x_y_ranges(x_of(selected.start)..=x_of(selected.end), rows.clone()),
            2.0,
            pal.selection,
        );
    }
    // Char by char, each in its column: wide letters would carry the rest away from the middle.
    let near = at.saturating_sub(12);
    for (i, c) in line.chars().enumerate().skip(near).take(24).filter(|(_, c)| !c.is_whitespace()) {
        painter.text(Pos2::new(x_of(i), *rows.start()), egui::Align2::LEFT_TOP, c, font.clone(), pal.editor_fg);
    }
    let cursor = if pal.cursor == Color32::TRANSPARENT { pal.accent } else { pal.cursor };
    painter.vline(glass.center().x, rows, egui::Stroke::new(2.0, cursor));
}
