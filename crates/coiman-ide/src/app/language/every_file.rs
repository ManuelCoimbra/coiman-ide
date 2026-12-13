//! Problems in files that aren't open. Coiman's own checks read every file of the folder on a
//! thread. Language servers mostly speak of the files an editor holds open, so each closed file
//! is opened in its server for as long as it takes to answer, a few at a time, without a tab.

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use coiman_core::language::lsp::servers::ServerKind;
use coiman_core::language::lsp::types as lt;
use coiman_core::language::lsp::{convert, language_id};
use coiman_core::language::{likely, markup};
use coiman_core::project::trust;
use eframe::egui;
use egui::{RichText, Sense};
use serde_json::json;

use crate::app::lsp::{Pending, Setup, path_key, serves};
use crate::app::{CodeApp, repaint};
use crate::ui::theme;

/// Files open at once in one server.
const AT_ONCE: usize = 8;
/// Files handed to servers in one go; the rest keep only Coiman's own checks.
const MOST_FILES: usize = 5000;
/// Problems kept of closed files. More than this is no longer a list to work through.
const MOST_PROBLEMS: usize = 5000;
/// A file larger than this is generated more often than written.
const MOST_BYTES: u64 = 1024 * 1024;
/// How long a server may take over one file.
const ANSWER_LIMIT: Duration = Duration::from_secs(20);
/// How long a server may take to start.
const START_LIMIT: Duration = Duration::from_secs(90);
/// Files in a row without an answer before a server is left alone.
const SILENT_LIMIT: u32 = AT_ONCE as u32;
/// Some servers tell of syntax first and of types a moment later.
const SECOND_ANSWER: Duration = Duration::from_millis(500);
/// A server told that a file is closed takes back what it said of it: that isn't a fix.
const TAKEN_BACK: Duration = Duration::from_secs(5);
/// Seconds after the last save before files are checked again.
const SAVE_REST: Duration = Duration::from_millis(1500);

#[derive(Clone, Debug, PartialEq)]
struct File {
    path: PathBuf,
    lang: &'static str,
    kind: ServerKind,
}

/// What the thread reading files tells.
enum Read {
    /// The files servers know, once the folder has been walked.
    Files(Vec<File>),
    /// What Coiman's own checks found in a file. Nothing found is told too.
    Own(PathBuf, Vec<lt::Diagnostic>),
}

/// Which of Coiman's own checks are on.
#[derive(Clone, Copy)]
struct OwnChecks {
    likely: bool,
    markup: bool,
}

struct Waiting {
    file: File,
    uri: lt::Url,
    opened: Instant,
    /// It answers a question, rather than telling when it's done.
    asked: bool,
    answered: Option<Instant>,
}

type Found = HashMap<PathBuf, (PathBuf, Vec<lt::Diagnostic>)>;

#[derive(Default)]
pub(crate) struct EveryFile {
    root: Option<PathBuf>,
    trusted: bool,
    /// Every file was asked for at least once in this folder.
    ran: bool,
    /// A check is going on; `total` and `done` count its files.
    running: bool,
    total: usize,
    done: usize,
    reading: Vec<Receiver<Read>>,
    /// The folder's files a server knows.
    files: Vec<File>,
    queue: VecDeque<File>,
    waiting: Vec<Waiting>,
    /// The files in tabs, by key: what the tab's checks say counts there.
    open: HashMap<PathBuf, PathBuf>,
    /// By file: what Coiman's own checks found.
    own: Found,
    /// By file: what its server found.
    served: Found,
    /// When a file was closed in its server.
    closed: HashMap<PathBuf, Instant>,
    /// Files in a row each server said nothing of.
    silent: HashMap<ServerKind, u32>,
    /// When each server was first waited for.
    starting: HashMap<ServerKind, Instant>,
    /// Servers started only for this, stopped afterwards.
    started: Vec<(ServerKind, PathBuf)>,
    /// Languages left out: their server is missing or doesn't answer.
    left_out: BTreeSet<&'static str>,
    /// Languages to check again, and when the last save was.
    saved: HashSet<ServerKind>,
    saved_at: Option<Instant>,
    /// (errors, warnings) in closed files, until something changes: the status bar asks in
    /// every frame, and there can be thousands.
    counted: Cell<Option<(usize, usize)>>,
}

impl EveryFile {
    /// Problems kept so far.
    fn kept(&self) -> usize {
        self.own.values().chain(self.served.values()).map(|(_, d)| d.len()).sum()
    }

    /// Whether `key` (a [`path_key`]) is being read by a server right now, without a tab.
    fn reads(&self, key: &Path) -> bool {
        self.waiting.iter().any(|w| path_key(&w.file.path) == key)
    }

    /// Forgets a file that changed or went, until it's read again.
    fn forget(&mut self, key: &Path) {
        self.own.remove(key);
        self.served.remove(key);
        self.counted.take();
    }

    fn keep(&mut self, own: bool, path: PathBuf, mut found: Vec<lt::Diagnostic>) {
        // Hints aren't listed, so they needn't be kept.
        found.retain(|d| d.severity != Some(lt::DiagnosticSeverity::HINT));
        self.counted.take();
        let key = path_key(&path);
        let kept = if own { &mut self.own } else { &mut self.served };
        kept.remove(&key);
        let room = MOST_PROBLEMS.saturating_sub(self.kept());
        found.truncate(room);
        if !found.is_empty() {
            let kept = if own { &mut self.own } else { &mut self.served };
            kept.insert(key, (path, found));
        }
    }
}

/// The server that should read a closed file, if any.
fn file_for_server(path: &Path) -> Option<File> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    // A header on its own often lacks what comes before it where it's included. Its
    // mistakes show in the files that include it.
    if matches!(ext.as_str(), "h" | "hpp" | "hh" | "hxx" | "inl") {
        return None;
    }
    let lang = language_id(&ext)?;
    let kind = ServerKind::for_language(lang)?;
    // Rust is checked whole, by rust-analyzer or cargo.
    (kind != ServerKind::RustAnalyzer).then(|| File { path: path.to_path_buf(), lang, kind })
}

/// Coiman's own checks of one closed file, and whether any reads such files.
fn own_checks(path: &Path, on: OwnChecks) -> Option<Vec<lt::Diagnostic>> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    let (likely_on, markup_on) = (on.likely && likely::checks(&ext), on.markup && markup::checks(&ext));
    if !likely_on && !markup_on {
        return None;
    }
    let text = small_text(path)?;
    let mut found = Vec::new();
    if likely_on {
        found.extend(likely::check(&ext, &text).iter().map(|f| crate::app::likely::diagnostic(f, "likely")));
    }
    if markup_on {
        found.extend(markup::check(&ext, &text).iter().map(crate::app::markup::diagnostic));
    }
    Some(found)
}

/// The text of a file that isn't too large and is text.
fn small_text(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MOST_BYTES {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// Reads `root`'s files, then checks each. It stops once nobody listens.
fn read_folder(root: &Path, on: OwnChecks, tell: &Sender<Read>, wake: &dyn Fn()) {
    let paths: Vec<PathBuf> = coiman_core::analysis::project_files(root, false).map(|e| e.into_path()).collect();
    let small = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.len() <= MOST_BYTES);
    let files: Vec<File> = paths.iter().filter_map(|p| file_for_server(p)).filter(|f| small(&f.path)).collect();
    if tell.send(Read::Files(files)).is_err() {
        return;
    }
    wake();
    read_files(paths, on, tell);
    wake();
}

fn read_files(paths: Vec<PathBuf>, on: OwnChecks, tell: &Sender<Read>) {
    for path in paths {
        if let Some(found) = own_checks(&path, on)
            && tell.send(Read::Own(path, found)).is_err()
        {
            return;
        }
    }
}

impl CodeApp {
    /// `Problems: Check Every File`.
    pub(crate) fn check_every_file(&mut self, ctx: &egui::Context) {
        let Some(root) = self.explorer.root.clone() else {
            self.status = Some(t!("Open a folder to check it").to_owned());
            return;
        };
        self.check_folder(ctx, root, true);
    }

    fn check_folder(&mut self, ctx: &egui::Context, root: PathBuf, asked: bool) {
        self.stop_every_file();
        let every = &mut self.every_file;
        every.own.clear();
        every.served.clear();
        every.counted.take();
        every.files.clear();
        every.left_out.clear();
        every.silent.clear();
        (every.ran, every.running) = (true, true);
        (every.total, every.done) = (0, 0);
        let on = self.own_checks_on();
        let (tx, rx) = mpsc::channel();
        let wake = repaint(ctx);
        let folder = root.clone();
        std::thread::spawn(move || read_folder(&folder, on, &tx, &wake));
        self.every_file.reading.push(rx);
        // rust-analyzer tells of the whole workspace by itself. Without it, cargo does, unless
        // the check started on its own: a build is too much to start unasked.
        let has_analyzer = self.lsp.clients.iter().any(|c| c.kind == ServerKind::RustAnalyzer);
        if asked && !has_analyzer && !self.cargo_busy() && root.join("Cargo.toml").is_file() && trust::is_trusted(&root)
        {
            let tool = if self.settings.cargo.check_command == "clippy" { "clippy" } else { "check" };
            self.run_cargo_check(ctx, tool);
        }
    }

    fn own_checks_on(&self) -> OwnChecks {
        OwnChecks { likely: self.settings.editor.likely_problems, markup: self.settings.editor.markup_problems }
    }

    /// Stops a check going on. What it found so far stays.
    pub(crate) fn stop_every_file(&mut self) {
        self.every_file.reading.clear();
        self.every_file.queue.clear();
        for waiting in std::mem::take(&mut self.every_file.waiting) {
            self.close_in_server(&waiting);
        }
        self.every_file.saved.clear();
        self.every_file.saved_at = None;
        self.every_file.starting.clear();
        self.every_file.running = false;
        self.stop_borrowed_servers();
    }

    /// Runs every frame: starts, feeds and ends a check.
    pub(crate) fn pump_every_file(&mut self, ctx: &egui::Context) {
        let automatic = self.settings.editor.problems_in_every_file;
        if self.every_file.root != self.explorer.root {
            self.stop_every_file();
            self.every_file = EveryFile { root: self.explorer.root.clone(), ..Default::default() };
        }
        let Some(root) = self.every_file.root.clone() else { return };
        let trusted = trust::is_trusted(&root);
        let trust_came = trusted && !self.every_file.trusted;
        self.every_file.trusted = trusted;
        if automatic && (!self.every_file.ran || trust_came) {
            self.check_folder(ctx, root, false);
        }
        if !self.every_file.ran {
            return;
        }
        let open: HashMap<PathBuf, PathBuf> =
            self.docs.iter().filter_map(|d| d.path.as_ref().map(|p| (path_key(p), p.clone()))).collect();
        let shut = std::mem::replace(&mut self.every_file.open, open);
        if shut.len() != self.every_file.open.len() || shut.keys().any(|k| !self.every_file.open.contains_key(k)) {
            self.every_file.counted.take();
        }
        for (_, path) in shut.into_iter().filter(|(key, _)| !self.every_file.open.contains_key(key)).collect::<Vec<_>>()
        {
            self.every_file_closed(ctx, &path);
        }
        self.read_what_was_told();
        self.check_saved_again(automatic);
        self.take_answers();
        self.feed_servers(ctx);
        let every = &mut self.every_file;
        every.closed.retain(|_, at| at.elapsed() < TAKEN_BACK);
        if every.queue.is_empty() && every.waiting.is_empty() && every.reading.is_empty() {
            if every.running {
                every.running = false;
                every.starting.clear();
                if !automatic {
                    self.stop_borrowed_servers();
                }
                ctx.request_repaint();
            }
        } else if !every.queue.is_empty() || !every.waiting.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        if self.every_file.saved_at.is_some() {
            ctx.request_repaint_after(SAVE_REST);
        }
    }

    fn read_what_was_told(&mut self) {
        let every = &mut self.every_file;
        let mut told = Vec::new();
        every.reading.retain(|rx| {
            loop {
                match rx.try_recv() {
                    Ok(read) => told.push(read),
                    Err(mpsc::TryRecvError::Empty) => return true,
                    Err(mpsc::TryRecvError::Disconnected) => return false,
                }
            }
        });
        for read in told {
            match read {
                Read::Own(path, found) => every.keep(true, path, found),
                Read::Files(files) => {
                    every.queue.extend(files.iter().take(MOST_FILES).cloned());
                    every.total = every.queue.len();
                    every.files = files;
                }
            }
        }
    }

    /// A save can mend or break any file of its language, so those are asked about again.
    fn check_saved_again(&mut self, automatic: bool) {
        let every = &mut self.every_file;
        if !automatic {
            every.saved.clear();
            every.saved_at = None;
        }
        if every.saved_at.is_none_or(|at| at.elapsed() < SAVE_REST) {
            return;
        }
        every.saved_at = None;
        let saved = std::mem::take(&mut every.saved);
        every.queue.retain(|f| !saved.contains(&f.kind));
        let again: Vec<File> =
            every.files.iter().filter(|f| saved.contains(&f.kind)).take(MOST_FILES).cloned().collect();
        self.queue_files(again);
    }

    fn queue_files(&mut self, files: Vec<File>) {
        if files.is_empty() {
            return;
        }
        let every = &mut self.every_file;
        if !every.running {
            (every.running, every.total, every.done) = (true, 0, 0);
        }
        every.queue.extend(files);
        every.total = every.done + every.waiting.len() + every.queue.len();
    }

    /// A tab was saved.
    pub(crate) fn every_file_saved(&mut self, path: &Path) {
        if let Some(file) = file_for_server(path).filter(|_| self.every_file.ran) {
            self.every_file.saved.insert(file.kind);
            self.every_file.saved_at = Some(Instant::now());
        }
    }

    /// A tab closed: its file is checked as a closed one from now on.
    fn every_file_closed(&mut self, ctx: &egui::Context, path: &Path) {
        let inside = self.every_file.root.as_deref().is_some_and(|r| path.starts_with(r));
        if self.every_file.ran && inside {
            self.every_file.closed.insert(path_key(path), Instant::now());
            self.read_again(ctx, vec![path.to_path_buf()]);
        }
    }

    /// Files changed on the disk.
    pub(crate) fn every_file_changed(&mut self, ctx: &egui::Context, paths: &HashSet<PathBuf>) {
        if !self.every_file.ran {
            return;
        }
        // Only files the check has read: a build writes thousands that aren't the project's.
        let known: HashSet<PathBuf> = self.every_file.files.iter().map(|f| path_key(&f.path)).collect();
        let changed: Vec<PathBuf> = paths
            .iter()
            .filter(|p| {
                let key = path_key(p);
                !self.every_file.open.contains_key(&key)
                    && (known.contains(&key) || self.every_file.own.contains_key(&key))
            })
            .cloned()
            .collect();
        if !changed.is_empty() {
            self.read_again(ctx, changed);
        }
    }

    fn read_again(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        for path in &paths {
            self.every_file.forget(&path_key(path));
        }
        let there: Vec<PathBuf> = paths.into_iter().filter(|p| p.is_file()).collect();
        let files: Vec<File> = there.iter().filter_map(|p| file_for_server(p)).collect();
        let on = self.own_checks_on();
        let (tx, rx) = mpsc::channel();
        let wake = repaint(ctx);
        std::thread::spawn(move || {
            read_files(there, on, &tx);
            wake();
        });
        self.every_file.reading.push(rx);
        self.queue_files(files);
    }

    /// Opens waiting files in their servers, as many as each may hold.
    fn feed_servers(&mut self, ctx: &egui::Context) {
        if self.every_file.queue.is_empty() {
            return;
        }
        if !self.settings.lsp.enabled || !self.every_file.trusted {
            self.every_file.done += self.every_file.queue.len();
            self.every_file.queue.clear();
            return;
        }
        let mut busy: HashMap<ServerKind, usize> = HashMap::new();
        for w in &self.every_file.waiting {
            *busy.entry(w.file.kind).or_default() += 1;
        }
        // The kinds that can't take more now, so the queue is gone through once.
        let mut full: HashSet<ServerKind> = HashSet::new();
        let mut later = VecDeque::new();
        while let Some(file) = self.every_file.queue.pop_front() {
            let kind = file.kind;
            if full.contains(&kind) || busy.get(&kind).is_some_and(|n| *n >= AT_ONCE) {
                later.push_back(file);
                continue;
            }
            match self.open_in_server(ctx, file) {
                Opened::Yes => *busy.entry(kind).or_default() += 1,
                Opened::Skipped => self.every_file.done += 1,
                Opened::NotYet(file) => {
                    full.insert(kind);
                    later.push_back(file);
                }
                Opened::NoServer => {
                    self.every_file.left_out.insert(kind.languages());
                    let before = self.every_file.queue.len() + later.len();
                    self.every_file.queue.retain(|f| f.kind != kind);
                    later.retain(|f| f.kind != kind);
                    self.every_file.done += 1 + before - self.every_file.queue.len() - later.len();
                }
            }
        }
        self.every_file.queue = later;
    }

    fn open_in_server(&mut self, ctx: &egui::Context, file: File) -> Opened {
        let kind = file.kind;
        if self.every_file.silent.get(&kind).is_some_and(|n| *n >= SILENT_LIMIT) {
            return Opened::NoServer;
        }
        let key = path_key(&file.path);
        if self.every_file.open.contains_key(&key) || self.every_file.reads(&key) {
            return Opened::Skipped;
        }
        let client = self.lsp.clients.iter().position(|c| serves(c, kind, &file.path));
        let Some(ci) = client else {
            let launch = match self.lsp.setups.get(&kind) {
                Some(Setup::Ready(launch)) => launch.clone(),
                // Looking for it starts with the next frame.
                None | Some(Setup::Idle | Setup::Probing(_) | Setup::Installing(_)) => return Opened::NotYet(file),
                Some(Setup::Missing { .. } | Setup::Off) => return Opened::NoServer,
            };
            // A server another program runs (Godot's) isn't there to be started.
            if launch.tcp.is_some() {
                return Opened::NoServer;
            }
            let Some(root) = self.start_server(ctx, kind, &file.path, &launch) else { return Opened::NoServer };
            self.every_file.started.push((kind, root));
            self.every_file.starting.insert(kind, Instant::now());
            return Opened::NotYet(file);
        };
        if !self.lsp.clients[ci].is_ready() {
            let since = *self.every_file.starting.entry(kind).or_insert_with(Instant::now);
            return if since.elapsed() > START_LIMIT { Opened::NoServer } else { Opened::NotYet(file) };
        }
        let (Some(text), Some(uri)) = (small_text(&file.path), convert::uri_from_path(&file.path)) else {
            return Opened::Skipped;
        };
        let client = &mut self.lsp.clients[ci];
        client.did_open(uri.clone(), file.lang, text);
        let asked = client.capabilities().is_some_and(|c| c.diagnostic_provider.is_some());
        if asked {
            let id = client.request("textDocument/diagnostic", json!({ "textDocument": { "uri": uri } }));
            let key = (client.kind, client.root.clone(), id);
            self.lsp.pending.insert(key, Pending::PullDiagnostics { path: file.path.clone() });
        }
        self.every_file.waiting.push(Waiting { file, uri, opened: Instant::now(), asked, answered: None });
        Opened::Yes
    }

    /// A server told of `path`'s problems; `pulled` when it was asked. Says whether the news
    /// stands: a server takes back what it said of a file it's told is closed.
    pub(crate) fn every_file_answered(&mut self, path: &Path, pulled: bool, empty: bool) {
        if !self.every_file.ran {
            return;
        }
        let key = path_key(path);
        if let Some(w) = self.every_file.waiting.iter_mut().find(|w| path_key(&w.file.path) == key) {
            if w.asked == pulled {
                w.answered.get_or_insert_with(Instant::now);
            }
        } else if !(empty && self.every_file.closed.contains_key(&key)) {
            // It speaks of the file without being asked: newer than what was kept.
            self.every_file.served.remove(&key);
            self.every_file.counted.take();
        }
    }

    /// Takes what servers said of the files they were done with, and closes those there.
    fn take_answers(&mut self) {
        let mut i = 0;
        while i < self.every_file.waiting.len() {
            let w = &self.every_file.waiting[i];
            let kind = w.file.kind;
            let gone = !self.lsp.clients.iter().any(|c| serves(c, kind, &w.file.path) && c.is_open(&w.uri));
            let once = w.asked || matches!(kind, ServerKind::Clangd | ServerKind::Python);
            let rest = if once { Duration::ZERO } else { SECOND_ANSWER };
            let answered = w.answered.is_some_and(|at| at.elapsed() >= rest);
            let late = w.opened.elapsed() > ANSWER_LIMIT;
            if !gone && !answered && !late {
                i += 1;
                continue;
            }
            let w = self.every_file.waiting.swap_remove(i);
            self.every_file.done += 1;
            if answered {
                self.every_file.silent.remove(&kind);
            } else if late {
                *self.every_file.silent.entry(kind).or_default() += 1;
            }
            let key = path_key(&w.file.path);
            if !self.every_file.open.contains_key(&key) && answered {
                let mut found = self.lsp.diagnostics.remove(&key).map(|(_, d)| d).unwrap_or_default();
                found.extend(self.lsp.pulled_diagnostics.remove(&key).map(|(_, d)| d).unwrap_or_default());
                self.every_file.keep(false, w.file.path.clone(), found);
            }
            self.close_in_server(&w);
        }
    }

    /// Closes a file in its server, unless a tab has it open by now.
    fn close_in_server(&mut self, w: &Waiting) {
        if self.doc_index_by_path(&w.file.path).is_some() {
            return;
        }
        self.every_file.closed.insert(path_key(&w.file.path), Instant::now());
        if let Some(client) = self.lsp.clients.iter_mut().find(|c| serves(c, w.file.kind, &w.file.path)) {
            client.did_close(&w.uri);
        }
    }

    /// Ends the servers started only for this check, which no tab needs.
    fn stop_borrowed_servers(&mut self) {
        for (kind, root) in std::mem::take(&mut self.every_file.started) {
            let needed = self
                .docs
                .iter()
                .filter_map(crate::app::lsp::lsp_target)
                .any(|(path, _, k)| k == kind && path.starts_with(&root));
            if !needed {
                self.lsp.clients.retain(|c| !(c.kind == kind && c.root == root));
                self.lsp.pending.retain(|(k, r, _), _| !(*k == kind && *r == root));
            }
        }
    }

    /// Servers files still to be read need.
    pub(crate) fn every_file_needs(&self) -> HashSet<ServerKind> {
        if !self.every_file.trusted {
            return HashSet::new();
        }
        self.every_file.queue.iter().map(|f| f.kind).collect()
    }

    /// What was found in the closed file `key` (a [`path_key`]).
    pub(crate) fn closed_file_problems(&self, key: &Path) -> Vec<lt::Diagnostic> {
        let every = &self.every_file;
        if every.open.contains_key(key) {
            return Vec::new();
        }
        let mut found = every.own.get(key).map(|(_, d)| d.clone()).unwrap_or_default();
        // A server that tells of the whole project speaks for itself.
        if !self.lsp.diagnostics.contains_key(key) && !self.lsp.pulled_diagnostics.contains_key(key) {
            found.extend(every.served.get(key).into_iter().flat_map(|(_, d)| d.iter().cloned()));
        }
        found
    }

    /// (errors, warnings) in closed files.
    pub(crate) fn closed_file_counts(&self) -> (usize, usize) {
        let every = &self.every_file;
        let counts = every.counted.get().unwrap_or_else(|| {
            let closed = every.own.iter().chain(&every.served).filter(|(k, _)| !every.open.contains_key(*k));
            closed.flat_map(|(_, (_, d))| d).fold((0, 0), |(e, w), d| match crate::app::lsp::severity_of(d) {
                1 => (e + 1, w),
                2 => (e, w + 1),
                _ => (e, w),
            })
        });
        every.counted.set(Some(counts));
        counts
    }

    /// Closed files with problems: (key, path).
    pub(crate) fn closed_file_paths(&self) -> Vec<(PathBuf, PathBuf)> {
        let every = &self.every_file;
        every
            .own
            .iter()
            .chain(&every.served)
            .filter(|(k, _)| !every.open.contains_key(*k))
            .map(|(k, (p, _))| (k.clone(), p.clone()))
            .collect()
    }

    /// The line above the list of problems: checking every file, and how far that is.
    pub(crate) fn every_file_bar(&mut self, ui: &mut egui::Ui) {
        if self.explorer.root.is_none() {
            return;
        }
        let dim = theme::colors().text_dim;
        ui.horizontal(|ui| {
            let every = &self.every_file;
            if every.running {
                crate::ui::theme::busy(ui);
                ui.label(if every.total == 0 {
                    t!("Reading the folder…").to_owned()
                } else {
                    t!("Checking {done} of {total}", done = every.done.min(every.total), total = every.total)
                });
                if ui.button(t!("Stop")).clicked() {
                    self.stop_every_file();
                }
                return;
            }
            if ui
                .button(t!("Check every file"))
                .on_hover_text(t!("Looks for problems in files that aren't open too."))
                .clicked()
            {
                self.check_every_file(&ui.ctx().clone());
                return;
            }
            let every = &self.every_file;
            if every.ran && !every.trusted {
                ui.label(RichText::new(t!("Language servers are off in Restricted Mode")).small().color(dim));
            } else if !every.left_out.is_empty() {
                let names = every.left_out.iter().copied().collect::<Vec<_>>().join(", ");
                let label = RichText::new(t!("No language server for: {languages}", languages = names));
                ui.add(egui::Label::new(label.small().color(dim)).sense(Sense::hover()).truncate())
                    .on_hover_text(t!("Open a file of that language to install its server, or see Language: Doctor."));
            }
        });
    }
}

enum Opened {
    Yes,
    /// Nothing to ask a server about this file.
    Skipped,
    /// The server isn't ready.
    NotYet(File),
    NoServer,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;

    fn folder(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("coiman-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("node_modules")).unwrap();
        root
    }

    /// Pumps until the check is over.
    fn finish(app: &mut CodeApp, ctx: &egui::Context) {
        let start = Instant::now();
        loop {
            app.pump_every_file(ctx);
            if !app.every_file.running {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(30), "the check never ended");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn names(app: &CodeApp) -> Vec<String> {
        let mut names: Vec<String> = app
            .closed_file_paths()
            .iter()
            .map(|(_, p)| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    #[test]
    fn closed_files_are_checked_and_an_open_one_speaks_for_itself() {
        let ctx = egui::Context::default();
        let root = folder("every-file");
        std::fs::write(root.join("bad.html"), "<div><p>one</div>\n<b>two\n").unwrap();
        std::fs::write(root.join("good.html"), "<p>fine</p>\n").unwrap();
        std::fs::write(root.join("bad.xml"), "<a><b></a>\n").unwrap();
        std::fs::write(root.join("node_modules").join("other.xml"), "<a><b></a>\n").unwrap();
        let mut app = CodeApp::new(None, &ctx);
        app.settings.lsp.enabled = false;
        app.docs.clear();
        app.explorer.root = Some(root.clone());
        app.pump_every_file(&ctx);
        assert!(names(&app).is_empty(), "nothing is read before it's asked for");

        app.check_every_file(&ctx);
        finish(&mut app, &ctx);
        assert_eq!(names(&app), ["bad.html", "bad.xml"], "not the good one, nor downloaded ones");
        let listed = app.sorted_problems();
        let listed = |s: u8| listed.iter().filter(|(_, d)| crate::app::lsp::severity_of(d) == s).count();
        assert_eq!(app.problem_counts(), (listed(1), listed(2)), "the count is of what's listed");
        assert!(app.problem_counts().0 > 0);

        // In a tab, what the tab's own check says counts.
        app.docs.push(Document::open(&root.join("bad.xml")).unwrap());
        app.pump_every_file(&ctx);
        assert_eq!(names(&app), ["bad.html"]);

        // Mended by another program, and one deleted.
        app.docs.clear();
        std::fs::write(root.join("bad.html"), "<b>two</b>\n").unwrap();
        app.pump_every_file(&ctx);
        app.every_file_changed(&ctx, &HashSet::from([root.join("bad.html")]));
        while !app.every_file.reading.is_empty() {
            app.pump_every_file(&ctx);
        }
        assert_eq!(names(&app), ["bad.xml"]);
        std::fs::remove_file(root.join("bad.xml")).unwrap();
        app.every_file_changed(&ctx, &HashSet::from([root.join("bad.xml")]));
        assert!(names(&app).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn what_a_server_takes_back_on_closing_isnt_a_fix() {
        let ctx = egui::Context::default();
        let mut app = CodeApp::new(None, &ctx);
        let path = std::env::temp_dir().join("taken-back.py");
        let key = path_key(&path);
        let problem = lt::Diagnostic { message: "wrong".into(), ..Default::default() };
        app.every_file.ran = true;
        app.every_file.keep(false, path.clone(), vec![problem]);
        app.every_file.closed.insert(key.clone(), Instant::now());
        app.every_file_answered(&path, false, true);
        assert_eq!(app.closed_file_problems(&key).len(), 1);
        // Later, the same news means the file is mended.
        app.every_file.closed.clear();
        app.every_file_answered(&path, false, true);
        assert!(app.closed_file_problems(&key).is_empty());
    }

    #[test]
    fn the_list_has_an_end_and_leaves_out_hints() {
        let mut every = EveryFile::default();
        let hint = lt::Diagnostic { severity: Some(lt::DiagnosticSeverity::HINT), ..Default::default() };
        every.keep(false, PathBuf::from("a.py"), vec![hint]);
        assert_eq!(every.kept(), 0);
        for i in 0..4 {
            every.keep(false, PathBuf::from(format!("{i}.py")), vec![lt::Diagnostic::default(); 2000]);
        }
        assert_eq!(every.kept(), MOST_PROBLEMS);
    }

    #[test]
    fn headers_and_rust_arent_opened_one_by_one() {
        assert!(file_for_server(Path::new("a.h")).is_none());
        assert!(file_for_server(Path::new("a.rs")).is_none());
        assert_eq!(file_for_server(Path::new("a.cpp")).unwrap().kind, ServerKind::Clangd);
    }
}
