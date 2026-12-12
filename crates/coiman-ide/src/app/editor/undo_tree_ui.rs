//! The undo tree in the panel: every text the file in front has had, the latest first, with
//! what each changed. A click goes to one.

use coiman_core::editor::buffer::undo_tree::{Change, Row, State, rows};
use coiman_core::project::git::relative_time;
use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, pos2};

use crate::app::{CodeApp, PanelTab};
use crate::ui::theme;

/// Lanes drawn; those past it share the last.
const LANES: usize = 12;

/// Text on one line: line ends shown, spaces at the ends too when they're all there is.
fn one_line(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    if text.trim().is_empty() {
        return text.replace('\n', "⏎").replace('\t', "→").replace(' ', "·");
    }
    text.trim_end_matches('\n').replace('\n', " ⏎ ").replace('\t', " ")
}

fn ago(state: &State) -> String {
    let past = state.at.and_then(|at| at.elapsed().ok());
    past.map(|p| relative_time(p.as_secs() as i64)).unwrap_or_default()
}

impl CodeApp {
    pub(crate) fn show_undo_tree(&mut self) {
        self.undo_tree_used = true;
        self.panel_tab = PanelTab::UndoTree;
        self.panel_visible = true;
    }

    /// `Edit: Go to Earlier Text` and `Later Text`: by when each was made, on any branch.
    pub(crate) fn go_in_time(&mut self, later: bool) {
        let Some(doc) = self.docs.get_mut(self.active) else { return };
        if doc.buffer.go_in_time(later) {
            doc.reveal = true;
        } else {
            let none = if later { t!("This is the latest text") } else { t!("There is no earlier text") };
            self.status = Some(none.to_owned());
        }
    }

    pub(crate) fn undo_tree_panel(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = self.docs.get_mut(self.active) else {
            ui.label(RichText::new(t!("Open a file first")).color(theme::colors().text_dim));
            return;
        };
        let states = doc.buffer.undo_states();
        let mut time = None;
        theme::reading_row(ui, |ui| {
            ui.label(RichText::new(doc.title()).strong());
            for (later, name) in [(false, t!("Earlier text")), (true, t!("Later text"))] {
                let there = states
                    .iter()
                    .any(|s| if later { s.version > doc.buffer.version() } else { s.version < doc.buffer.version() });
                if ui.add_enabled(there, egui::Button::new(name)).clicked() {
                    time = Some(later);
                }
            }
        });
        let layout = rows(&states);
        let lanes = layout.iter().map(|r| r.lane + 1).max().unwrap_or(1).min(LANES);
        let height = ui.text_style_height(&egui::TextStyle::Body) + 8.0;
        let mut go = None;
        let shows = (doc.uid, doc.buffer.version());
        let moved = std::mem::replace(&mut self.undo_tree_seen, shows) != shows;
        egui::ScrollArea::vertical().id_salt(("undo_tree", doc.uid)).auto_shrink([false, false]).show_rows(
            ui,
            height,
            states.len(),
            |ui, shown| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if moved && let Some(at) = states.iter().position(|s| s.version == shows.1) {
                    let top = ui.max_rect().top() + (at as f32 - shown.start as f32) * height;
                    let place = Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=top + height);
                    ui.scroll_to_rect(place, None);
                }
                for i in shown {
                    let state = &states[i];
                    let change = state.parent.and_then(|p| doc.buffer.change_between(p, state.version));
                    let here = state.version == doc.buffer.version();
                    if row(ui, height, lanes, state, &layout[i], change.as_ref(), here) {
                        go = Some(state.version);
                    }
                }
            },
        );
        if let Some(version) = go {
            doc.buffer.go_to_state(version);
            doc.reveal = true;
        }
        if let Some(later) = time {
            self.go_in_time(later);
        }
        // Relative times change: refresh now and then.
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(30));
    }
}

/// One text. Says whether it was clicked.
fn row(
    ui: &mut egui::Ui,
    height: f32,
    lanes: usize,
    state: &State,
    row: &Row,
    change: Option<&Change>,
    here: bool,
) -> bool {
    let pal = theme::colors();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::click());
    let first = t!("The oldest text kept");
    let place = change.map_or_else(|| first.to_owned(), |c| t!("Line {line}", line = c.line + 1));
    let when = ago(state);
    resp.widget_info(|| {
        let added = change.map(|c| one_line(&c.added)).unwrap_or_default();
        egui::WidgetInfo::selected(egui::Role::Button, true, here, format!("{place} {added} {when}"))
    });
    if here {
        ui.painter().rect_filled(rect, 4.0, pal.selection);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, pal.hover_bg);
    }

    // The lanes, from the side the interface is read from.
    let step = height * 0.6;
    let rtl = coiman_core::i18n::right_to_left();
    let inward = |by: f32| if rtl { rect.right() - by } else { rect.left() + by };
    let lane_x = |lane: usize| inward(step * (lane.min(LANES - 1) as f32 + 0.8));
    let color = |lane: usize| if lane == 0 { pal.accent } else { pal.text_dim };
    let (dot, y) = (lane_x(row.lane), rect.center().y);
    for lane in &row.through {
        ui.painter().vline(lane_x(*lane), rect.y_range(), Stroke::new(1.5, color(*lane)));
    }
    for lane in &row.from_above {
        ui.painter().line_segment([pos2(lane_x(*lane), rect.top()), pos2(dot, y)], Stroke::new(1.5, color(*lane)));
    }
    if row.down {
        ui.painter().vline(dot, y..=rect.bottom(), Stroke::new(1.5, color(row.lane)));
    }
    let radius = if here { 5.0 } else { 3.5 };
    ui.painter().circle_filled(pos2(dot, y), radius, color(row.lane));

    // Where, what went, what came, and how long ago at the end.
    let font = egui::TextStyle::Body.resolve(ui.style());
    let align = |start: bool| if start == rtl { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER };
    let end = if rtl { rect.left() + 8.0 } else { rect.right() - 8.0 };
    let time = ui.painter().text(pos2(end, y), align(false), when, font.clone(), pal.text_dim);
    let start = inward(step * (lanes as f32 + 0.8));
    let room = if rtl {
        Rect::from_x_y_ranges(time.right() + 12.0..=start, rect.y_range())
    } else {
        Rect::from_x_y_ranges(start..=time.left() - 12.0, rect.y_range())
    };
    let painter = ui.painter().with_clip_rect(room.intersect(ui.clip_rect()));
    let mut x = start;
    let mut put = |text: String, font: egui::FontId, color: Color32| {
        let drawn = painter.text(pos2(x, y), align(true), text, font, color);
        x = if rtl { drawn.left() - 12.0 } else { drawn.right() + 12.0 };
    };
    put(place, font.clone(), if here { pal.text } else { pal.text_dim });
    let code = egui::FontId::monospace(font.size);
    if let Some(change) = change {
        for (sign, text, color) in [('−', &change.removed, pal.removed), ('+', &change.added, pal.added)] {
            if !text.is_empty() {
                put(format!("{sign} {}", one_line(text)), code.clone(), color);
            }
        }
    }
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_show_on_one_line() {
        assert_eq!(one_line("a\r\nb\n"), "a ⏎ b");
        assert_eq!(one_line("\n  "), "⏎··");
        assert_eq!(one_line("\tx"), " x");
    }

    /// Every text has its row, and earlier and later go through them all.
    #[test]
    fn the_panel_shows_what_was_undone() {
        let ctx = egui::Context::default();
        let mut texts = Vec::new();
        // The first app made on a thread paints no text (its fonts come later): one to warm up.
        for _ in 0..2 {
            let mut app = CodeApp::new(None, &ctx);
            app.docs.clear();
            app.add_doc(coiman_core::editor::document::Document::untitled(1));
            let buffer = &mut app.docs[0].buffer;
            buffer.insert("first");
            buffer.undo();
            buffer.insert("second");
            app.show_undo_tree();
            for _ in 0..6 {
                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(raw, |ui| app.draw_frame(ui));
                for clipped in &output.shapes {
                    if let egui::epaint::Shape::Text(t) = &clipped.shape {
                        texts.push(t.galley.text().to_owned());
                    }
                }
                output.textures_delta.clear();
            }
            app.go_in_time(false);
            assert_eq!(app.docs[0].buffer.text(), "first");
            app.go_in_time(true);
            assert_eq!(app.docs[0].buffer.text(), "second");
        }
        for wanted in ["+ first", "+ second", "The oldest text kept"] {
            assert!(texts.iter().any(|t| t == wanted), "{wanted}");
        }
    }
}
