//! Last time's tabs on their way back: the one that was in front first, so that what is typed
//! goes into it from the start, and the others around it, a few per frame.

use std::collections::VecDeque;
use std::path::Path;

use crate::document::Document;
use crate::watcher::same_path;

#[derive(Default)]
pub(crate) struct Restoring {
    docs: VecDeque<Document>,
    /// The place among them of the tab in front, until it is taken.
    front: Option<usize>,
    /// How many of `docs` go left of the tab in front.
    left: usize,
    /// Where the next one goes.
    at: usize,
}

impl Restoring {
    pub(crate) fn new(docs: Vec<Document>, front: usize) -> Self {
        let front = (!docs.is_empty()).then(|| front.min(docs.len() - 1));
        Self { docs: docs.into(), front, left: 0, at: 0 }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.docs.is_empty()
    }

    /// Another file was asked for. It is in front if it's one of these; if not, it was opened
    /// already, and these all go left of it. Returns whether it's one of these.
    pub(crate) fn asked_for(&mut self, path: &Path) -> bool {
        let found = self.docs.iter().position(|d| d.path.as_deref().is_some_and(|p| same_path(p, path)));
        if let Some(i) = found {
            self.front = Some(i);
        }
        found.is_some()
    }

    /// A file was opened before these, and stays in front.
    pub(crate) fn go_left(&mut self) {
        (self.front, self.left) = (None, self.docs.len());
    }

    /// The next tab, its place, and whether it is the one in front.
    pub(crate) fn next(&mut self) -> Option<(Document, usize, bool)> {
        if let Some(front) = self.front.take() {
            self.left = front;
            self.at = usize::from(front == 0);
            return Some((self.docs.remove(front)?, 0, true));
        }
        let (doc, at) = (self.docs.pop_front()?, self.at);
        self.at += 1;
        if self.left > 0 {
            self.left -= 1;
            // Past the one in front.
            self.at += usize::from(self.left == 0);
        }
        Some((doc, at, false))
    }
}

#[cfg(test)]
mod tests {
    use egui::{Event, Rect, Vec2};

    use super::*;
    use crate::app::CodeApp;

    fn docs(names: &[&str]) -> Vec<Document> {
        names.iter().map(|n| Document::restored(Some(n.into()), 0, String::new(), String::new())).collect()
    }

    fn name(doc: &Document) -> String {
        doc.path.as_ref().unwrap().display().to_string()
    }

    /// Draws frames, each with a letter typed, until all tabs are back.
    fn type_while_restoring(app: &mut CodeApp, ctx: &egui::Context) {
        for i in 0..8 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1200.0, 800.0))),
                time: Some(f64::from(i) / 60.0),
                focused: true,
                events: if i > 0 { vec![Event::Text("x".into())] } else { Vec::new() },
                ..Default::default()
            };
            ctx.run_ui(input, |ui| app.draw_frame(ui)).textures_delta.clear();
        }
    }

    #[test]
    fn letters_go_into_the_tab_that_was_in_front() {
        let names = ["/r/a.txt", "/r/b.txt", "/r/c.txt", "/r/d.txt", "/r/e.txt"];
        for front in 0..names.len() {
            let ctx = egui::Context::default();
            let mut app = CodeApp::new(None, &ctx);
            app.docs.clear();
            app.pending_docs = Restoring::new(docs(&names), front);
            type_while_restoring(&mut app, &ctx);
            assert_eq!(app.docs.iter().map(name).collect::<Vec<_>>(), names, "the order stays");
            assert_eq!(app.active, front);
            for (i, doc) in app.docs.iter().enumerate() {
                assert_eq!(doc.text().contains('x'), i == front, "{} with {front} in front", name(doc));
            }
        }
    }

    #[test]
    fn closed_at_once_it_keeps_all_tabs() {
        let mut app = CodeApp::new(None, &egui::Context::default());
        app.docs.clear();
        app.pending_docs = Restoring::new(docs(&["/r/a.txt", "/r/b.txt", "/r/c.txt", "/r/d.txt", "/r/e.txt"]), 3);
        app.pump_session();
        assert_eq!(app.docs.len(), 3, "not all are back yet");
        app.save_session();
        assert_eq!((app.docs.len(), app.active), (5, 3));
    }

    #[test]
    fn a_file_asked_for_stays_in_front() {
        let ctx = egui::Context::default();
        let mut app = CodeApp::new(None, &ctx);
        app.docs = docs(&["/r/new.txt"]);
        app.docs[0].uid = 999;
        app.pending_docs = Restoring::new(docs(&["/r/a.txt", "/r/b.txt", "/r/c.txt", "/r/d.txt"]), 1);
        assert!(!app.pending_docs.asked_for(Path::new("/r/new.txt")));
        app.pending_docs.go_left();
        type_while_restoring(&mut app, &ctx);
        let order: Vec<_> = app.docs.iter().map(name).collect();
        assert_eq!(order, ["/r/a.txt", "/r/b.txt", "/r/c.txt", "/r/d.txt", "/r/new.txt"]);
        assert_eq!(app.active, 4);

        // One of last time's: its own tab, not a second one.
        let mut back = Restoring::new(docs(&["/r/a.txt", "/r/b.txt", "/r/c.txt"]), 0);
        assert!(back.asked_for(Path::new("/r/c.txt")));
        assert_eq!(back.next().map(|(d, _, front)| (name(&d), front)), Some(("/r/c.txt".into(), true)));
    }
}
