//! Diagrams of the function at the cursor, as Mermaid opened with its preview: its flow, the
//! same as a UML activity diagram, what it calls (a sequence diagram) and how its data flows.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use coiman_core::analysis::{diagrams, flow};
use coiman_core::language::syntax::Lang;
use eframe::egui;

use crate::app::CodeApp;

/// A diagram being made apart from the interface: the page, or why there's none.
pub(crate) type Drawing = Receiver<Result<String, String>>;

const OUTSIDE: &str = tx!("Put the cursor inside a function first");
const LANGUAGES: &str = tx!("Drawn for Rust, Python, JavaScript, TypeScript, Java, C, C++, C# and Go");
const CUT: &str = "\n\nThere is more than is drawn here.";

/// The file in front and where the cursor is in it.
struct Spot {
    lang: Lang,
    path: Option<PathBuf>,
    file: String,
    text: String,
    offset: usize,
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

impl CodeApp {
    fn function_spot(&mut self) -> Option<Spot> {
        let doc = self.docs.get(self.active)?;
        let path = doc.path.clone();
        let ext =
            path.as_ref().and_then(|p| p.extension()).map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let Some(lang) = Lang::from_extension(&ext) else {
            self.status = Some(t!(LANGUAGES).to_owned());
            return None;
        };
        let text = doc.buffer.text();
        let head = doc.buffer.primary().head;
        let offset = text.char_indices().nth(head).map_or(text.len(), |(i, _)| i);
        let file =
            path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Some(Spot { lang, path, file, text, offset })
    }

    /// Architecture: Show Flow of Function at Cursor: a Mermaid flowchart of its ifs and loops.
    pub(crate) fn show_function_flow(&mut self) {
        let Some(s) = self.function_spot() else { return };
        match flow::function_flow(s.lang, &s.text, s.offset) {
            Some((name, line, chart)) => self.open_markdown_page(&format!(
                "# Flow of `{name}`\n\n`{}:{line}`: ifs (yes, no), matches and switches (each case), loops (each, \
                 done), returns, breaks and continues; plain statements in a row share one box.\n\n\
                 ```mermaid\n{chart}```\n",
                s.file
            )),
            None => self.status = Some(t!(OUTSIDE).to_owned()),
        }
    }

    /// Architecture: Show Activity Diagram of Function at Cursor.
    pub(crate) fn show_activity_diagram(&mut self) {
        let Some(s) = self.function_spot() else { return };
        match flow::function_activity(s.lang, &s.text, s.offset) {
            Some((name, line, chart)) => self.open_markdown_page(&format!(
                "# Activity of `{name}`\n\n`{}:{line}`, as a UML activity diagram: the dot is where it starts, the \
                 ringed one where it ends, and a diamond's ways out have their guards in brackets.\n\n\
                 ```mermaid\n{chart}```\n",
                s.file
            )),
            None => self.status = Some(t!(OUTSIDE).to_owned()),
        }
    }

    /// Architecture: Show Data Flow of Function at Cursor.
    pub(crate) fn show_data_flow(&mut self) {
        let Some(s) = self.function_spot() else { return };
        match diagrams::data_flow(s.lang, &s.text, s.offset) {
            Some(d) if d.flows == 0 => self.status = Some(t!("No data flows in {name}", name = d.name)),
            Some(d) => self.open_markdown_page(&format!(
                "# Data flow of `{}`\n\n`{}:{}`: {}. Squares are parameters and what it returns, round boxes its \
                 variables, circles the calls data goes through, and cylinders the object's fields. The order things \
                 happen in isn't shown.{}\n\n```mermaid\n{}```\n",
                d.name,
                s.file,
                d.line,
                count(d.flows, "flow"),
                if d.cut { CUT } else { "" },
                d.mermaid
            )),
            None => self.status = Some(t!(OUTSIDE).to_owned()),
        }
    }

    /// Architecture: Show Sequence Diagram of Function at Cursor. The project's files are read
    /// for the functions it calls, apart from the interface.
    pub(crate) fn show_sequence_diagram(&mut self, ctx: &egui::Context) {
        let Some(s) = self.function_spot() else { return };
        // Nothing to read the project for when the cursor isn't in a function.
        if flow::function_flow(s.lang, &s.text, s.offset).is_none() {
            self.status = Some(t!(OUTSIDE).to_owned());
            return;
        }
        let path = s.path.clone().unwrap_or_default();
        let root = self.explorer.root.clone().filter(|r| path.starts_with(r));
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let root = root.unwrap_or_else(|| path.parent().map(PathBuf::from).unwrap_or_default());
            let project = diagrams::Project::read(&root, s.lang, (&path, &s.text));
            let page = match diagrams::sequence(&project, s.offset) {
                None => Err(t!(OUTSIDE).to_owned()),
                Some(d) if d.messages == 0 => {
                    Err(t!("{name} calls no function of the project that can be told apart", name = d.name))
                }
                Some(d) => Ok(format!(
                    "# Sequence of `{}`\n\n`{}:{}`: {}, in order, followed up to four calls deep. A lifeline is a type, \
                     or a file for functions outside one. Calls are followed by name: one that could be several \
                     functions, or that isn't the project's, is left out.{}{}\n\n```mermaid\n{}```\n",
                    d.name,
                    d.path,
                    d.line,
                    count(d.messages, "call"),
                    if d.cut { CUT } else { "" },
                    if project.truncated { "\n\nThe project has more files than were read." } else { "" },
                    d.mermaid
                )),
            };
            let _ = tx.send(page);
            ctx.request_repaint();
        });
        self.drawing = Some(rx);
        self.status = Some(t!("Reading the project's functions…").to_owned());
    }

    /// Shows a diagram once it's made.
    pub(crate) fn pump_drawing(&mut self) {
        let Some(rx) = &self.drawing else { return };
        match rx.try_recv() {
            Ok(Ok(page)) => {
                self.drawing = None;
                self.status = None;
                self.open_markdown_page(&page);
            }
            Ok(Err(why)) => {
                self.drawing = None;
                self.status = Some(why);
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.drawing = None;
                self.status = Some(t!("The diagram couldn't be made").to_owned());
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
}
