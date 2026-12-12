//! Colors languages with no grammar here, by reading their words.

use std::collections::HashMap;
use std::sync::Arc;

use coiman_core::appearance::theme;
use coiman_core::language::light_syntax::{self, Kind};

use crate::app::CodeApp;
use crate::ui::editor_view::{Decorations, Highlight};

type Lines = Arc<HashMap<usize, Vec<Highlight>>>;

#[derive(Default)]
pub(crate) struct LightColors {
    /// By tab: the text's version and theme it's for, and its colors.
    done: HashMap<u64, (u64, u64, Lines)>,
}

impl LightColors {
    /// Its document closed: nothing is kept of it.
    pub(crate) fn forget(&mut self, uid: u64) {
        self.done.remove(&uid);
    }
}

fn capture(kind: Kind) -> &'static str {
    match kind {
        Kind::Comment => "comment",
        Kind::Text => "string",
        Kind::Number => "number",
        Kind::Keyword => "keyword",
        Kind::Operator => "operator",
    }
}

impl CodeApp {
    pub(crate) fn light_colors_decorate(&mut self, i: usize, deco: &mut Decorations) {
        let Some(doc) = self.docs.get(i) else { return };
        let extension = doc.extension();
        if doc.large || !light_syntax::colors(&extension) {
            return;
        }
        let (uid, version, generation) = (doc.uid, doc.buffer.version(), theme::generation());
        let known = self.light_colors.done.get(&uid).filter(|(v, g, _)| (*v, *g) == (version, generation));
        if let Some((.., lines)) = known {
            deco.highlights.push(lines.clone());
            return;
        }
        let active = theme::current();
        let color = |kind: Kind| {
            theme::capture_style(&active, capture(kind)).map(|(c, italic)| (crate::ui::theme::c32(c), italic))
        };
        let mut lines: HashMap<usize, Vec<Highlight>> = HashMap::new();
        for token in light_syntax::tokens(&extension, &doc.text()) {
            let Some((foreground, italic)) = color(token.kind) else { continue };
            lines.entry(token.line).or_default().push(Highlight {
                start: token.start,
                end: token.end,
                foreground: Some(foreground),
                background: None,
                italic,
                strike: false,
                frame: None,
            });
        }
        let lines = Arc::new(lines);
        self.light_colors.done.insert(uid, (version, generation, lines.clone()));
        deco.highlights.push(lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_tab_leaves_nothing_behind() {
        let dir = std::env::temp_dir().join(format!("coiman-forget-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.hc");
        std::fs::write(&file, "U0 Main() { return; }\n").unwrap();
        let ctx = eframe::egui::Context::default();
        let mut app = CodeApp::new(Some(dir.clone()), &ctx);
        app.docs.clear();
        app.open_file(&file);
        app.light_colors_decorate(0, &mut Decorations::default());
        assert_eq!(app.light_colors.done.len(), 1);
        app.close_tab(0);
        assert!(app.light_colors.done.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
