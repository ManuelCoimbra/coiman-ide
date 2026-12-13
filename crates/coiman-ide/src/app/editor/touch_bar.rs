//! The small bar over text a finger selected: Cut, Copy, Paste, Select all, and the rest of the
//! right-click menu.

use crate::CodeApp;
use crate::ui::editor_view;
use coiman_core::t;
use eframe::egui::{self, Rect, vec2};

/// What the bar needs of a finger's height, in points.
const HEIGHT: f32 = 36.0;

impl CodeApp {
    /// Shows the bar by the selection at `at` (its rows on screen, as the editor left them).
    pub(crate) fn touch_bar_ui(&mut self, ctx: &egui::Context, at: Option<Rect>, room: Rect) {
        let Some(at) = at.filter(|_| self.editor_menu.is_none()) else { return };
        let Some(doc) = self.docs.get(self.active) else { return };
        let (uid, selected) = (doc.uid, !doc.buffer.primary().is_empty());
        // Above the text; under its handles when there's no room there.
        let above = at.top() - HEIGHT - 18.0;
        let y = if above < room.top() { (at.bottom() + 30.0).min(room.bottom() - HEIGHT - 8.0) } else { above };
        #[derive(Clone, Copy)]
        enum Act {
            Cut,
            Copy,
            Paste,
            All,
            More,
        }
        let mut chosen = None;
        let bar = egui::Area::new(egui::Id::unique("touch_bar"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(at.center().x, y))
            .pivot(egui::Align2::CENTER_TOP)
            .constrain_to(room)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).inner_margin(2).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.horizontal(|ui| {
                        let mut acts =
                            vec![(Act::Paste, t!("Paste")), (Act::All, t!("Select all")), (Act::More, "...")];
                        if selected {
                            acts.splice(0..0, [(Act::Cut, t!("Cut")), (Act::Copy, t!("Copy"))]);
                        }
                        for (act, label) in acts {
                            let button =
                                egui::Button::new(label).frame_when_inactive(false).min_size(vec2(44.0, HEIGHT));
                            if ui.add(button).clicked() {
                                chosen = Some(act);
                            }
                        }
                    });
                });
            });
        let Some(act) = chosen else { return };
        // The tap on the bar took the keyboard; the editor gets it back to act on it.
        ctx.memory_mut(|m| m.request_focus(editor_view::editor_id(uid, 0)));
        let view = self.views.entry(uid).or_default();
        view.handles.bar = matches!(act, Act::All);
        match act {
            Act::Cut => ctx.send_viewport_cmd(egui::ViewportCommand::RequestCut),
            Act::Copy => ctx.send_viewport_cmd(egui::ViewportCommand::RequestCopy),
            Act::Paste => crate::hooks::paste(ctx),
            Act::All => {
                if let Some(doc) = self.docs.get_mut(self.active) {
                    let end = doc.buffer.len_chars();
                    doc.buffer.set_single(coiman_core::editor::buffer::Selection::new(0, end));
                }
            }
            Act::More => self.open_editor_menu(bar.response.rect.left_bottom()),
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::super::macros::tests::frame_at;
    use crate::document::Document;
    use crate::ui::editor_view::{Output, ViewState};
    use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase};

    struct Finger {
        ctx: egui::Context,
        doc: Document,
        view: ViewState,
        time: f64,
    }

    impl Finger {
        fn frame(&mut self, events: Vec<Event>) -> Output {
            self.time += 0.05;
            frame_at(&self.ctx, &mut self.doc, &mut self.view, events, self.time)
        }

        /// What Android's finger becomes: a touch, and the pointer it moves.
        fn event(&self, phase: TouchPhase, pos: Pos2) -> Vec<Event> {
            let (device_id, id) = (TouchDeviceId(0), TouchId(1));
            let mut all = vec![Event::Touch { device_id, id, phase, pos, force: None }, Event::PointerMoved(pos)];
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            match phase {
                TouchPhase::Start => all.push(button(true)),
                TouchPhase::End => all.extend([button(false), Event::PointerGone]),
                _ => {}
            }
            all
        }

        fn selected(&self) -> String {
            let s = self.doc.buffer.primary();
            self.doc.buffer.rope().slice(s.start()..s.end()).to_string()
        }
    }

    /// A long press selects a word and brings the bar; each handle then moves its own end.
    #[test]
    fn handles_drag_the_ends_of_what_a_finger_selected() {
        let (ctx, doc) = (egui::Context::default(), Document::untitled_with(1, "one two three four\nfive six\n"));
        let mut f = Finger { ctx, doc, view: ViewState::default(), time: 0.0 };
        // Where a char is, from where the cursor is drawn.
        let place = |f: &mut Finger, at: usize| {
            f.doc.buffer.set_single(crate::buffer::Selection::cursor(at));
            f.frame(vec![]).cursor_rect
        };
        place(&mut f, 0);
        let (two, after_two, after_three, one) =
            (place(&mut f, 5), place(&mut f, 7), place(&mut f, 13), place(&mut f, 0));
        let down = f.event(TouchPhase::Start, two.center());
        assert!(f.frame(down).touch_bar.is_none());
        for _ in 0..14 {
            f.frame(vec![]);
        }
        assert_eq!(f.selected(), "two");
        let up = f.event(TouchPhase::End, two.center());
        f.frame(up);
        assert!(f.frame(vec![]).touch_bar.is_some(), "the bar shows");
        let drag = |f: &mut Finger, from: Pos2, to: Pos2| {
            let down = f.event(TouchPhase::Start, from);
            f.frame(down);
            for step in 1..=4 {
                let there = f.event(TouchPhase::Move, from + (to - from) * (step as f32 / 4.0));
                assert!(f.frame(there).touch_bar.is_none(), "no bar while a handle moves");
            }
            let up = f.event(TouchPhase::End, to);
            f.frame(up);
            f.frame(vec![]);
        };
        // The balls hang under the ends, to the outside.
        let right = after_two.left_bottom() + egui::vec2(9.0, 9.0);
        drag(&mut f, right, right + egui::vec2(after_three.left() - after_two.left(), 0.0));
        assert_eq!(f.selected(), "two three");
        let left = place_of(&f, 4, one) + egui::vec2(-9.0, 9.0);
        let to = left - egui::vec2(place_of(&f, 4, one).x - one.left(), 0.0);
        drag(&mut f, left, to);
        assert_eq!(f.selected(), "one two three");
        assert!(f.frame(vec![]).touch_bar.is_some(), "and back it is");
        // Typing is done with fingers no more.
        f.frame(vec![Event::Text("x".into())]);
        assert!(f.frame(vec![]).touch_bar.is_none());
    }

    fn place_of(f: &Finger, col: usize, first: egui::Rect) -> Pos2 {
        let font = egui::FontId::monospace(14.0);
        let w = f.ctx.fonts_mut(|x| x.glyph_width(&font, '0'));
        first.left_bottom() + egui::vec2(w * col as f32, 0.0)
    }
}
