//! Spelling in the editor: what the core's checker finds, underlined with dots, and its
//! suggestions in the right-click menu and among the quick fixes.
//!
//! The dictionaries live on a thread of their own, started the first time the setting is
//! on and gone once it's off.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use coiman_core::language::lsp::types as lt;
use coiman_core::language::spelling::{self, Checker, Miss};
use coiman_core::{i18n, settings};

use crate::app::{CodeApp, repaint};
use crate::ui::editor_view::{Decorations, Underlines};

/// How long typing rests before a file is read again, in seconds.
const REST: f64 = 0.4;
/// How long a quick fix waits for suggestions: they take some 50 ms.
const PATIENCE: Duration = Duration::from_millis(500);
/// The quick fix that adds a word to a list; its arguments are the list's path and the word.
const ADD_WORD: &str = "coiman.spelling.addWord";
/// The quick fix that writes a word over another; its arguments are the range and the word.
const FIX_WORD: &str = "coiman.spelling.fixWord";

enum Ask {
    Check { uid: u64, version: u64, extension: String, text: String },
    Suggest(String),
}

enum Answer {
    /// Opening the dictionaries said this.
    Ready(Vec<String>),
    Checked {
        uid: u64,
        version: u64,
        misses: Vec<Miss>,
    },
    Suggested(String, Vec<String>),
}

/// What the dictionaries were opened for.
#[derive(Clone, PartialEq)]
struct Setup {
    languages: Vec<String>,
    /// The user's words and the folder's, and how often they were added to.
    lists: Vec<PathBuf>,
    added: u32,
}

struct Worker {
    setup: Setup,
    ask: Sender<Ask>,
    answers: Receiver<Answer>,
}

/// What was found in a document, where it is at `version`.
struct Found {
    version: u64,
    /// Line count and text version the checker saw; `version` moves on with typing.
    checked: u64,
    lines: usize,
    misses: Vec<Miss>,
    underlines: Underlines,
}

#[derive(Default)]
pub(crate) struct Spelling {
    worker: Option<Worker>,
    added: u32,
    /// The document being checked, if any.
    busy: Option<u64>,
    found: HashMap<u64, Found>,
    /// Since when a changed document has been at its version.
    resting: Option<(u64, u64, f64)>,
    /// Where each document was last typed in: the word there isn't finished.
    typed: HashMap<u64, usize>,
    /// The last word suggestions were asked for, and they once there.
    suggested: Option<(String, Option<Vec<String>>)>,
}

impl Spelling {
    pub(crate) fn forget(&mut self, uid: u64) {
        self.found.remove(&uid);
        self.typed.remove(&uid);
    }
}

fn by_line(misses: &[Miss]) -> Underlines {
    let mut lines: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
    for m in misses {
        lines.entry(m.line).or_default().push((m.start, m.end));
    }
    Arc::new(lines)
}

/// The languages to check in: those set, else English and the interface's.
fn languages(set: &str) -> Vec<String> {
    let mut all: Vec<String> =
        set.split([',', ';', ' ']).map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
    if all.is_empty() {
        all.push("en".to_owned());
        // "zh-Hans" and the like have no words to look up; "ar-arz" is Arabic to a dictionary.
        let own = i18n::language();
        if !own.starts_with("en") && !own.starts_with("zh") && !own.starts_with("ja") && !own.starts_with("ko") {
            all.push(if own.starts_with("ar") { "ar".to_owned() } else { own.to_owned() });
        }
    }
    all
}

fn start(setup: Setup, wake: impl Fn() + Send + 'static) -> Option<Worker> {
    let (ask, asked) = mpsc::channel();
    let (answer, answers) = mpsc::channel();
    let (tags, lists) = (setup.languages.clone(), setup.lists.clone());
    let run = move || {
        let mut checker = Checker::new(&tags, &lists);
        let _ = answer.send(Answer::Ready(std::mem::take(&mut checker.problems)));
        while let Ok(next) = asked.recv() {
            let said = match next {
                Ask::Check { uid, version, extension, text } => {
                    Answer::Checked { uid, version, misses: spelling::check(&extension, &text, &mut checker) }
                }
                Ask::Suggest(word) => {
                    let found = checker.suggest(&word);
                    Answer::Suggested(word, found)
                }
            };
            if answer.send(said).is_err() {
                return;
            }
            wake();
        }
    };
    std::thread::Builder::new().name("spelling".to_owned()).spawn(run).ok()?;
    Some(Worker { setup, ask, answers })
}

impl CodeApp {
    /// The user's own words, and this folder's.
    fn word_lists(&self) -> (Option<PathBuf>, Option<PathBuf>) {
        let own = settings::config_dir().map(|d| d.join("dictionary.txt"));
        let folder = self.explorer.root.as_deref().map(|r| settings::project_dir(r).join("dictionary.txt"));
        (own, folder)
    }

    pub(crate) fn pump_spelling(&mut self, ctx: &egui::Context) {
        if !self.settings.editor.spelling {
            if self.spelling.worker.is_some() {
                self.spelling = Spelling { added: self.spelling.added, ..Default::default() };
            }
            return;
        }
        let (own, folder) = self.word_lists();
        let setup = Setup {
            languages: languages(&self.settings.editor.spelling_languages),
            lists: own.into_iter().chain(folder).collect(),
            added: self.spelling.added,
        };
        if self.spelling.worker.as_ref().is_none_or(|w| w.setup != setup) {
            self.spelling.worker = start(setup, repaint(ctx));
            self.spelling.busy = None;
            self.spelling.suggested = None;
            // Checked again, but shown as they are until then.
            self.spelling.found.values_mut().for_each(|f| f.checked = u64::MAX);
        }
        while let Some(answer) = self.spelling.worker.as_ref().and_then(|w| w.answers.try_recv().ok()) {
            self.spelling_answer(answer);
        }
        self.spelling_follow();
        self.spelling_check_next(ctx);
        // Suggestions ready for when they're asked for.
        if let Some((_, _, word)) = self.misspelling_at_cursor() {
            self.suggest_for(&word);
        }
    }

    fn spelling_answer(&mut self, answer: Answer) {
        match answer {
            Answer::Ready(problems) => {
                if !problems.is_empty() {
                    self.status = Some(problems.join("; "));
                }
            }
            Answer::Checked { uid, version, misses } => {
                self.spelling.busy = None;
                let Some(doc) = self.docs.iter().find(|d| d.uid == uid) else { return };
                // Typed in meanwhile: what was there stays, moved along, until the next check.
                if doc.buffer.version() == version {
                    let underlines = by_line(&misses);
                    let lines = doc.buffer.len_lines();
                    self.spelling.found.insert(uid, Found { version, checked: version, lines, misses, underlines });
                }
            }
            Answer::Suggested(word, found) => {
                if let Some((asked, answer)) = &mut self.spelling.suggested
                    && *asked == word
                {
                    *answer = Some(found);
                }
            }
        }
    }

    /// Moves what was found along with text that changed since: a word stays underlined
    /// where it's still the same word.
    fn spelling_follow(&mut self) {
        for doc in &self.docs {
            let version = doc.buffer.version();
            let Some(found) = self.spelling.found.get_mut(&doc.uid).filter(|f| f.version != version) else { continue };
            let head = doc.buffer.primary().head;
            self.spelling.typed.insert(doc.uid, head);
            let lines = doc.buffer.len_lines();
            let is_at = |m: &Miss, line: usize, start: usize| {
                let from = doc.buffer.line_start(line) + start;
                let to = from + (m.end - m.start);
                to <= doc.buffer.line_end(line) && doc.buffer.rope().slice(from..to) == m.word.as_str()
            };
            let edited = doc.buffer.char_to_line(head);
            let moved = lines as isize - found.lines as isize;
            let follow = |mut m: Miss| {
                // Below the cursor lines move by as many as came or went.
                let shifted = m.line.checked_add_signed(moved).filter(|l| *l < lines && *l >= edited && moved != 0);
                let line =
                    shifted.into_iter().chain((m.line < lines).then_some(m.line)).find(|&l| is_at(&m, l, m.start));
                if let Some(line) = line {
                    m.line = line;
                    return Some(m);
                }
                // On the cursor's own line words move sideways.
                if m.line != edited || m.line >= lines {
                    return None;
                }
                let end = doc.buffer.line_end(m.line) - doc.buffer.line_start(m.line);
                let near = (m.start.saturating_sub(40)..=(m.start + 40).min(end)).filter(|&s| is_at(&m, m.line, s));
                let start = near.min_by_key(|s| s.abs_diff(m.start))?;
                (m.end, m.start) = (start + m.end - m.start, start);
                Some(m)
            };
            found.misses = std::mem::take(&mut found.misses).into_iter().filter_map(follow).collect();
            found.underlines = by_line(&found.misses);
            (found.version, found.lines) = (version, lines);
        }
    }

    /// Sends one document whose text changed, once typing has paused.
    fn spelling_check_next(&mut self, ctx: &egui::Context) {
        if self.spelling.busy.is_some() {
            return;
        }
        let Some(worker) = &self.spelling.worker else { return };
        let stale = |d: &&crate::document::Document| {
            !d.large && self.spelling.found.get(&d.uid).is_none_or(|f| f.checked != d.buffer.version())
        };
        // The one in front first.
        let active = self.docs.get(self.active).filter(stale);
        let Some(doc) = active.or_else(|| self.docs.iter().find(stale)) else { return };
        let (uid, version) = (doc.uid, doc.buffer.version());
        // A file just opened needs no rest.
        if self.spelling.found.contains_key(&uid) {
            let now = ctx.input(|i| i.time);
            let since = match self.spelling.resting {
                Some((u, v, since)) if (u, v) == (uid, version) => since,
                _ => now,
            };
            self.spelling.resting = Some((uid, version, since));
            if now - since < REST {
                ctx.request_repaint_after(Duration::from_secs_f64(REST - (now - since)));
                return;
            }
        }
        let ask = Ask::Check { uid, version, extension: doc.extension(), text: doc.text() };
        if worker.ask.send(ask).is_ok() {
            self.spelling.busy = Some(uid);
        }
    }

    pub(crate) fn spelling_decorate(&mut self, i: usize, deco: &mut Decorations) {
        let Some(doc) = self.docs.get(i) else { return };
        let Some(found) = self.spelling.found.get(&doc.uid).filter(|f| f.version == doc.buffer.version()) else {
            return;
        };
        deco.spelling = Some(found.underlines.clone());
        // The word still being typed isn't wrong yet.
        let head = doc.buffer.primary().head;
        if self.spelling.typed.get(&doc.uid) == Some(&head) {
            let line = doc.buffer.char_to_line(head);
            deco.spelling_typed = Some((line, head - doc.buffer.line_start(line)));
        }
    }

    /// The misspelled word the cursor of the document in front is on: its range and itself.
    pub(crate) fn misspelling_at_cursor(&self) -> Option<(usize, usize, String)> {
        let doc = self.docs.get(self.active)?;
        let found = self.spelling.found.get(&doc.uid).filter(|f| f.version == doc.buffer.version())?;
        let head = doc.buffer.primary().head;
        let line = doc.buffer.char_to_line(head);
        let start = doc.buffer.line_start(line);
        let on = |m: &&Miss| m.line == line && (m.start..=m.end).contains(&(head - start));
        let m = found.misses.iter().find(on)?;
        Some((start + m.start, start + m.end, m.word.clone()))
    }

    /// Asks for `word`'s suggestions, unless they're there or on their way.
    fn suggest_for(&mut self, word: &str) {
        let known = self.spelling.suggested.as_ref().is_some_and(|(w, _)| w == word);
        if let Some(worker) = &self.spelling.worker
            && !known
            && worker.ask.send(Ask::Suggest(word.to_owned())).is_ok()
        {
            self.spelling.suggested = Some((word.to_owned(), None));
        }
    }

    /// The suggestions for `word`; `None` while they're still being looked for.
    pub(crate) fn spelling_suggestions(&mut self, word: &str) -> Option<Vec<String>> {
        self.suggest_for(word);
        self.spelling.suggested.as_ref().filter(|(w, _)| w == word)?.1.clone()
    }

    /// Replaces the characters `start..end` of the document in front.
    pub(crate) fn fix_spelling(&mut self, start: usize, end: usize, with: &str) {
        let Some(doc) = self.docs.get_mut(self.active) else { return };
        doc.buffer.apply_edits(vec![(start, end, with.to_owned())]);
    }

    /// Adds the word at the cursor to the user's own list, or to this folder's.
    pub(crate) fn add_word_at_cursor(&mut self, for_folder: bool) {
        let Some((_, _, word)) = self.misspelling_at_cursor() else {
            self.status = Some(match self.settings.editor.spelling {
                true => t!("No misspelled word at the cursor").to_owned(),
                false => t!("Spelling is off").to_owned(),
            });
            return;
        };
        let (own, folder) = self.word_lists();
        if let Some(list) = if for_folder { folder } else { own } {
            self.add_word(&list, &word);
        }
    }

    fn add_word(&mut self, list: &std::path::Path, word: &str) {
        match spelling::add_word(list, word) {
            Ok(()) => {
                self.spelling.added += 1;
                // Gone at once, not after the next check.
                for found in self.spelling.found.values_mut() {
                    found.misses.retain(|m| m.word.to_lowercase() != word.to_lowercase());
                    found.underlines = by_line(&found.misses);
                }
                self.status = Some(t!("Added {word} to the dictionary", word = word));
            }
            Err(e) => self.status = Some(e),
        }
    }

    /// Quick fixes for a misspelled word at the cursor: its suggestions, then the lists.
    pub(crate) fn spelling_actions(&mut self) -> Vec<lt::CodeActionOrCommand> {
        let Some((start, end, word)) = self.misspelling_at_cursor() else { return Vec::new() };
        let until = std::time::Instant::now() + PATIENCE;
        while self.spelling_suggestions(&word).is_none() {
            let left = until.saturating_duration_since(std::time::Instant::now());
            let Some(worker) = &self.spelling.worker else { break };
            match worker.answers.recv_timeout(left) {
                Ok(answer) => self.spelling_answer(answer),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
            }
        }
        let suggestions = self.spelling_suggestions(&word).unwrap_or_default();
        let action = |title: String, command: &str, arguments: Vec<serde_json::Value>| {
            let command = lt::Command { title: title.clone(), command: command.to_owned(), arguments: Some(arguments) };
            let kind = Some(lt::CodeActionKind::QUICKFIX);
            lt::CodeActionOrCommand::CodeAction(lt::CodeAction {
                title,
                kind,
                command: Some(command),
                ..Default::default()
            })
        };
        let mut all: Vec<_> = suggestions
            .into_iter()
            .map(|s| action(t!("Change to {word}", word = s), FIX_WORD, vec![start.into(), end.into(), s.into()]))
            .collect();
        let (own, folder) = self.word_lists();
        let lists = [(own, t!("Add to dictionary")), (folder, t!("Add to this folder's dictionary"))];
        for (list, title) in lists {
            if let Some(list) = list {
                let args = vec![list.to_string_lossy().into_owned().into(), word.clone().into()];
                all.push(action(title.to_owned(), ADD_WORD, args));
            }
        }
        all
    }

    /// Does what a quick fix from [`Self::spelling_actions`] says. False for other commands.
    pub(crate) fn run_spelling_action(&mut self, command: &lt::Command) -> bool {
        let args = command.arguments.as_deref().unwrap_or_default();
        match (command.command.as_str(), args) {
            (ADD_WORD, [list, word]) => {
                if let (Some(list), Some(word)) = (list.as_str(), word.as_str()) {
                    self.add_word(&PathBuf::from(list), word);
                }
                true
            }
            (FIX_WORD, [start, end, with]) => {
                if let (Some(start), Some(end), Some(with)) = (start.as_u64(), end.as_u64(), with.as_str()) {
                    self.fix_spelling(start as usize, end as usize, with);
                }
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use coiman_core::editor::buffer::Selection;

    fn until(app: &mut CodeApp, ctx: &egui::Context, done: impl Fn(&CodeApp) -> bool) {
        for k in 0..3000 {
            let raw = egui::RawInput { time: Some(f64::from(k) * 0.1), ..Default::default() };
            ctx.run_ui(raw, |ui| app.pump_spelling(ui.ctx())).textures_delta.clear();
            if done(app) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("nothing came in time");
    }

    fn words(app: &CodeApp) -> Vec<(usize, usize, String)> {
        let all = app.spelling.found.values().flat_map(|f| f.misses.iter());
        all.map(|m| (m.line, m.start, m.word.clone())).collect()
    }

    #[test]
    fn underlined_fixed_and_learned() {
        let dir = std::env::temp_dir().join(format!("coiman-spelling-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.rs"), "// A shrot word.\nfn a() {}\n// Frobnik it.\n").unwrap();
        let ctx = egui::Context::default();
        let mut app = CodeApp::new(Some(dir.clone()), &ctx);
        app.open_file(&dir.join("a.rs"));
        app.settings.editor.spelling = true;
        app.settings.editor.spelling_languages = "en".to_owned();
        until(&mut app, &ctx, |a| !a.spelling.found.is_empty());
        assert_eq!(words(&app), [(0, 5, "shrot".to_owned()), (2, 3, "Frobnik".to_owned())]);

        // Typing above and before: the marks go with their words, with no new check.
        let i = app.active;
        app.docs[i].buffer.set_single(Selection::cursor(0));
        app.docs[i].buffer.insert("\n// x\n");
        app.spelling_follow();
        assert_eq!(words(&app), [(2, 5, "shrot".to_owned()), (4, 3, "Frobnik".to_owned())]);

        // The quick fixes: a suggestion, and this folder's own words.
        let at = app.docs[i].buffer.line_start(2) + 7;
        app.docs[i].buffer.set_single(Selection::cursor(at));
        let pick = |app: &mut CodeApp, wanted: &str| {
            let all = app.spelling_actions();
            let action = all.into_iter().find_map(|a| match a {
                lt::CodeActionOrCommand::CodeAction(a) if a.title == wanted => a.command,
                _ => None,
            });
            assert!(app.run_spelling_action(&action.expect(wanted)));
        };
        // The menu waits half a second for suggestions, which a busy computer can go past.
        app.suggest_for("shrot");
        until(&mut app, &ctx, |a| a.spelling.suggested.as_ref().is_some_and(|(_, s)| s.is_some()));
        pick(&mut app, "Change to short");
        assert!(app.docs[i].text().contains("// A short word."));
        app.spelling_follow();
        assert_eq!(words(&app), [(4, 3, "Frobnik".to_owned())]);

        let at = app.docs[i].buffer.line_start(4) + 4;
        app.docs[i].buffer.set_single(Selection::cursor(at));
        pick(&mut app, "Add to this folder's dictionary");
        assert!(words(&app).is_empty());
        assert_eq!(std::fs::read_to_string(dir.join(".coiman/dictionary.txt")).unwrap(), "Frobnik\n");
        let version = app.docs[i].buffer.version();
        until(&mut app, &ctx, |a| a.spelling.found.values().all(|f| f.checked == version));
        assert!(words(&app).is_empty(), "known from now on");

        // Off: the thread ends and nothing stays underlined.
        app.settings.editor.spelling = false;
        ctx.run_ui(egui::RawInput::default(), |ui| app.pump_spelling(ui.ctx())).textures_delta.clear();
        assert!(app.spelling.worker.is_none() && app.spelling.found.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn languages_as_written_or_the_usual() {
        assert_eq!(languages("pt-PT, fr"), ["pt-PT", "fr"]);
        assert_eq!(languages("")[0], "en");
    }
}
