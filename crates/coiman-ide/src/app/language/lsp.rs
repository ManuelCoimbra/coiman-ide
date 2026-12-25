//! Language servers: finding and starting them (asking before any download),
//! keeping them in sync with open documents, and the features built on them:
//! diagnostics, completion, hover, go to definition/implementation, find
//! references, rename, code actions and formatting.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use coiman_core::editor::buffer::minimal_edits;
use coiman_core::editor::emoji_names;
use coiman_core::language::html_complete;
use coiman_core::language::lsp::servers::{self, Found, Installer, Launch, ServerKind};
use coiman_core::language::lsp::status::{Health, ServerStatus};
use coiman_core::language::lsp::types as lt;
use coiman_core::language::lsp::{Client, Event, convert, language_id};
use coiman_core::platform::SMALL;
use coiman_core::project::trust;
use egui::{Align, Key, Modifiers, Pos2, Rect, RichText, Sense};
use nucleo::pattern::{CaseMatching, Normalization, Pattern};
use nucleo::{Config, Matcher, Utf32Str};
use serde_json::{Value, json};

use crate::document::Document;
use crate::ui::editor_view::{Decorations, Mark, Output, Severity, severity_color};
use crate::ui::lsp_ui;
use crate::ui::palette::{InputKind, PickerKind};
use crate::ui::theme;
use crate::watcher::same_path;

use crate::app::{CodeApp, PanelTab, repaint};

/// Seconds the pointer rests on a word before hover info is requested.
const HOVER_DELAY: f64 = 0.35;
/// Seconds to wait for format-on-save before saving unformatted.
const FORMAT_ON_SAVE_TIMEOUT: f64 = 2.0;
/// Completion rows visible without scrolling.
/// Rows visible at once; more completions are reached by scrolling.
const COMPLETION_ROWS: usize = 12;
/// The completion list stays narrow so it doesn't cover the line being typed.
const COMPLETION_WIDTH: f32 = 360.0;

/// Where we are in finding one kind of server.
pub(crate) enum Setup {
    /// Not looked for yet (no file that needs one).
    Idle,
    Probing(Receiver<Found>),
    Ready(Launch),
    Missing {
        installer: Option<Installer>,
        note: String,
    },
    Installing(Receiver<Result<(), String>>),
    /// Stopped (crashed, failed to start or install) until restarted.
    Off,
}

/// What a request in flight was for.
pub(crate) enum Pending {
    SemanticTokens {
        uid: u64,
        ci: usize,
        lines: usize,
    },
    InlayHints {
        uid: u64,
        lines: usize,
    },
    SymbolHighlights {
        uid: u64,
        version: u64,
    },
    Signature {
        uid: u64,
    },
    WorkspaceSymbols,
    Completion {
        uid: u64,
        request: CompletionRequest,
        /// Whether the server was asked through a trigger character rather than typing or Ctrl+Space.
        trigger: bool,
    },
    /// A completion item filled in: its docs while the list shows, or, once accepted
    /// (`apply_at`: the start of its line then), the imports it adds above it.
    CompletionResolve {
        uid: u64,
        idx: usize,
        apply_at: Option<usize>,
    },
    /// `anchor` is the pointer position, or `None` when asked from the keyboard.
    Hover {
        uid: u64,
        pos: usize,
        anchor: Option<Pos2>,
    },
    Locations {
        title: &'static str,
        word: String,
    },
    Rename {
        name: String,
    },
    SwitchHeader {
        path: PathBuf,
    },
    CodeActions,
    /// Whether to show the light bulb, for this cursor.
    Bulb {
        key: BulbKey,
    },
    Format {
        uid: u64,
        version: u64,
        save: bool,
    },
    Execute,
    PullDiagnostics {
        path: PathBuf,
    },
    /// Asked by a plugin, which gets the answer as it is.
    Plugin {
        plugin: String,
        id: u64,
    },
    CodeLens {
        uid: u64,
    },
    VirtualDocument {
        uri: lt::Url,
        range: lt::Range,
    },
    CodeLensResolve {
        uid: u64,
        index: usize,
    },
    HierarchyPrepare {
        hierarchy: crate::app::lsp_extra::Hierarchy,
        word: String,
    },
    HierarchyItems {
        hierarchy: crate::app::lsp_extra::Hierarchy,
        node: usize,
        tree: u64,
    },
    AtCursor {
        pin: Option<u64>,
        ask: u64,
        part: crate::app::at_cursor::Part,
        prover: Option<coiman_core::language::goals::Prover>,
    },
}

pub(crate) struct CompletionEntry {
    label: String,
    detail: String,
    item: lt::CompletionItem,
    /// Filled in by the server (`completionItem/resolve`).
    resolved: bool,
    /// Not from the file's own server (file and folder names): kept when its answer comes.
    companion: bool,
}

pub(crate) struct Completion {
    uid: u64,
    /// Where the word being completed starts.
    start: usize,
    entries: Vec<CompletionEntry>,
    /// Indices into `entries` matching what has been typed, best first.
    shown: Vec<usize>,
    selected: usize,
    incomplete: bool,
    waiting: bool,
    /// (buffer version, cursor) the list was filtered for.
    filtered_for: (u64, usize),
    scroll_to_selected: bool,
    /// The label whose docs were asked for.
    docs_asked: Option<String>,
    /// The label selected before the latest re-filter, kept selected while it still matches.
    selected_label: Option<String>,
    /// The id of the request this list was fetched for: a newer request must not replace it.
    requested: Option<u64>,
    /// The list was opened by a trigger character (`.` / `:`), so typing a word can filter it.
    triggered: bool,
    /// Items the server filled in, by label: the list is fetched again as you type, so
    /// an answer can come for an entry that has since been replaced.
    resolved: HashMap<String, lt::CompletionItem>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct CompletionRequest {
    id: u64,
    version: u64,
    head: usize,
    trigger: Option<char>,
}

pub(crate) struct Hover {
    uid: u64,
    /// Buffer version it was made for: editing closes it.
    version: u64,
    pos: usize,
    anchor: Pos2,
    markdown: String,
    problems: Vec<(Severity, String)>,
    /// Opened from the keyboard: stays until the cursor moves or Escape.
    sticky: Option<usize>,
    rect: Option<Rect>,
}

pub(crate) struct LocationItem {
    path: PathBuf,
    range: lt::Range,
    preview: String,
}

#[derive(Default)]
pub(crate) struct LspState {
    /// Each kind of server's state; absent means not looked for yet.
    pub(crate) setups: HashMap<ServerKind, Setup>,
    /// Recent stops of each kind of server: how many, and when the last was.
    exits: HashMap<ServerKind, (u32, f64)>,
    /// Servers whose install offer was dismissed for this session.
    offer_dismissed: HashSet<ServerKind>,
    pub(crate) clients: Vec<Client>,
    /// On a phone: when each server last had the file in front, as (kind, root).
    in_front: HashMap<(ServerKind, PathBuf), f64>,
    /// Servers that were missing, looked for again: since when, and the answer.
    look_again: HashMap<ServerKind, (f64, mpsc::Receiver<Found>)>,
    /// Requests in flight, by (server, server root, request id).
    pub(crate) pending: HashMap<(ServerKind, PathBuf, i64), Pending>,
    /// Source of ids for completion requests; the latest answer wins.
    next_completion: u64,
    pub(crate) extra: crate::app::lsp_extra::LspExtra,
    pub(crate) room: crate::app::lsp_room::Room,
    /// Diagnostics by file (key: [`path_key`]), with the path as reported.
    pub(crate) diagnostics: HashMap<PathBuf, (PathBuf, Vec<lt::Diagnostic>)>,
    /// The same, from `textDocument/diagnostic`. Kept apart because a server can
    /// use both for different checks, and each answer replaces only its own kind.
    pub(crate) pulled_diagnostics: HashMap<PathBuf, (PathBuf, Vec<lt::Diagnostic>)>,
    /// A local page a server asked to show, opened when a context is at hand.
    pub(crate) open_url: Option<String>,
    /// Buffer version last sent to the server, per document uid.
    pub(crate) synced: HashMap<u64, u64>,
    /// Work-done progress by token: (title, latest message, started).
    pub(crate) progress: HashMap<String, (String, String, std::time::Instant)>,
    completion: Option<Completion>,
    hover: Option<Hover>,
    /// The word the pointer rests on: (doc uid, char, since, request sent).
    hover_rest: Option<(u64, usize, f64, bool)>,
    code_actions: Vec<lt::CodeActionOrCommand>,
    /// Actions made here (getters, NULL checks), shown with the server's when it answers.
    local_actions: Vec<lt::CodeActionOrCommand>,
    /// Code actions asked for: whether the server's answer is still to come, and whether
    /// the list has been shown.
    actions_main_waiting: bool,
    actions_shown: bool,
    /// A line known to offer actions, and whether any is a fix.
    bulb: Option<(BulbKey, bool)>,
    bulb_asked: Option<BulbKey>,
    /// Whether actions made here are on the bulb's line: `Some(true)` when one's a fix.
    bulb_local: Option<bool>,
    bulb_seen: Option<(BulbKey, f64)>,
    locations: Vec<LocationItem>,
    /// Tabs of documents only a server can read, by [`path_key`]: their real address,
    /// and which server, so language features can ask it about them.
    virtual_docs: HashMap<PathBuf, (lt::Url, ServerKind, PathBuf)>,
    locations_title: String,
    /// Waiting for formatting before saving: (doc uid, started at).
    format_save: Option<(u64, f64)>,
    rename_at: Option<(u64, usize)>,
    /// Last screen rectangle of the primary cursor.
    pub(crate) cursor_rect: Option<Rect>,
    /// Where the completion list was last drawn, while it shows.
    completion_rect: Option<Rect>,
    /// Show the problems under the cursor after the next editor frame (F8).
    show_problem_at_cursor: bool,
}

/// A server stopping this many times, each within the window of the last, stays off.
const SERVER_CRASH_LIMIT: u32 = 3;
const SERVER_CRASH_WINDOW: f64 = 60.0;
/// Seconds a phone keeps a server whose files aren't in front: each takes hundreds of megabytes.
const SERVER_UNUSED: f64 = 45.0;
/// The same while the device runs short of memory, or another app is in front.
const SERVER_UNUSED_SHORT: f64 = 10.0;

/// Seconds between looks for a server that was missing: it may have been installed since, in the
/// terminal.
const LOOK_AGAIN: f64 = 10.0;

/// How many emojis a colon in prose offers.
const EMOJIS_OFFERED: usize = 40;

/// Text written to be read, not run: words aren't suggested while typing it (Ctrl+Space still
/// offers them).
fn is_prose(doc: &Document) -> bool {
    matches!(doc.extension().as_str(), "" | "txt" | "text" | "md" | "markdown" | "rst" | "adoc" | "log" | "csv" | "tsv")
}

/// Path, LSP language id and server of a document a server should handle.
pub(crate) fn lsp_target(doc: &Document) -> Option<(PathBuf, &'static str, ServerKind)> {
    let lang = language_id(&doc.extension())?;
    let kind = ServerKind::for_language(lang)?;
    Some((doc.path.clone().filter(|_| !doc.large && !doc.buffer.read_only)?, lang, kind))
}

/// Whether `client` is the server for a file of `kind` at `path`.
/// Larger files take a server's edits as they come: comparing lines costs too much.
const MINIMAL_EDIT_BYTES: usize = 4 * 1024 * 1024;

/// A cursor: its document, the text's version, its line, and how many problems the
/// server has told of. Those arrive after an edit, and can bring fixes with them.
type BulbKey = (u64, u64, usize, usize);
/// Seconds the cursor must stay before asking about its line.
const BULB_REST: f64 = 0.4;

pub(crate) fn serves(client: &Client, kind: ServerKind, path: &Path) -> bool {
    client.kind == kind && path.starts_with(&client.root)
}

/// Key for comparing paths (case-insensitive on Windows).
pub(crate) fn path_key(path: &Path) -> PathBuf {
    if cfg!(windows) { PathBuf::from(path.to_string_lossy().to_lowercase()) } else { path.to_path_buf() }
}

/// The folder a server should be started in for `path`: the open folder if
/// it is a Cargo project containing the file, else the outermost Cargo
/// workspace above the file, else the nearest Cargo package, else its folder.
fn workspace_root(path: &Path, open_folder: Option<&Path>) -> PathBuf {
    if let Some(root) = open_folder.filter(|r| path.starts_with(r) && r.join("Cargo.toml").exists()) {
        return root.to_path_buf();
    }
    let mut nearest = None;
    let mut workspace = None;
    for dir in path.ancestors().skip(1) {
        let manifest = dir.join("Cargo.toml");
        if manifest.exists() {
            nearest.get_or_insert_with(|| dir.to_path_buf());
            if std::fs::read_to_string(&manifest).is_ok_and(|t| t.lines().any(|l| l.trim() == "[workspace]")) {
                workspace = Some(dir.to_path_buf());
            }
        }
        if open_folder.is_some_and(|r| dir == r) {
            break;
        }
    }
    workspace.or(nearest).unwrap_or_else(|| path.parent().unwrap_or(path).to_path_buf())
}

pub(crate) fn severity_of(d: &lt::Diagnostic) -> Severity {
    match d.severity {
        Some(s) if s == lt::DiagnosticSeverity::WARNING => 2,
        Some(s) if s == lt::DiagnosticSeverity::INFORMATION => 3,
        Some(s) if s == lt::DiagnosticSeverity::HINT => 4,
        _ => 1,
    }
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Start of the identifier ending at `pos`.
fn word_start(doc: &Document, pos: usize) -> usize {
    let rope = doc.buffer.rope();
    let mut start = pos;
    while start > 0 && is_word_char(rope.char(start - 1)) {
        start -= 1;
    }
    start
}

/// Rows drawn in a scroll area at once: never more than fit in a short list.
fn completion_visible_rows(shown: usize, cap: usize) -> usize {
    shown.min(cap).min(COMPLETION_ROWS)
}

fn completion_list_height(rows: usize, row_h: f32, gap: f32) -> f32 {
    (row_h + gap) * rows as f32 - gap
}

/// Text in one line at most this wide, cut with an ellipsis; nothing when there's no room to say
/// anything with it.
fn one_line(
    p: &egui::Painter,
    text: &str,
    font: &egui::FontId,
    color: egui::Color32,
    width: f32,
) -> Option<std::sync::Arc<egui::Galley>> {
    if text.is_empty() || width < font.size * 2.0 {
        return None;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font.clone(), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    Some(p.layout_job(job))
}

/// How many rows of the completion list fit on the roomier side of the cursor's line.
fn completion_rows_that_fit(cursor: Rect, room: Rect, row_h: f32) -> usize {
    let space = (room.bottom() - cursor.bottom()).max(cursor.top() - room.top()) - 10.0;
    ((space / row_h) as usize).max(2)
}

/// Where to put the completion list: under the current line while it fits,
/// over it when there is no room below.
fn completion_anchor(cursor: Rect, screen: Rect, height: f32) -> Pos2 {
    let below = cursor.left_bottom() + egui::vec2(0.0, 2.0);
    if below.y + height <= screen.bottom() { below } else { cursor.left_top() - egui::vec2(0.0, height + 2.0) }
}

/// Whether a completion item is marked deprecated by the server.
fn completion_deprecated(item: &lt::CompletionItem) -> bool {
    item.deprecated == Some(true)
        || item.tags.as_ref().is_some_and(|tags| tags.contains(&lt::CompletionItemTag::DEPRECATED))
}

pub(crate) fn hover_markdown(value: Value) -> String {
    let Ok(Some(hover)) = serde_json::from_value::<Option<lt::Hover>>(value) else { return String::new() };
    let marked = |m: lt::MarkedString| match m {
        lt::MarkedString::String(s) => s,
        lt::MarkedString::LanguageString(l) => format!("```{}\n{}\n```", l.language, l.value),
    };
    match hover.contents {
        lt::HoverContents::Markup(m) => m.value,
        lt::HoverContents::Scalar(m) => marked(m),
        lt::HoverContents::Array(v) => v.into_iter().map(marked).collect::<Vec<_>>().join("\n\n---\n\n"),
    }
}

/// Text edits of a document edit, without annotations.
fn plain_edits(edits: &[lt::OneOf<lt::TextEdit, lt::AnnotatedTextEdit>]) -> Vec<lt::TextEdit> {
    edits
        .iter()
        .map(|e| match e {
            lt::OneOf::Left(t) => t.clone(),
            lt::OneOf::Right(a) => a.text_edit.clone(),
        })
        .collect()
}

/// One step of a workspace edit, in order.
enum Step {
    Edit(lt::Url, Vec<lt::TextEdit>),
    Create(lt::Url),
    Rename(lt::Url, lt::Url),
    Delete(lt::Url),
}

impl CodeApp {
    // ----- servers and document sync -----------------------------------------------

    /// Runs every frame: advances setup, syncs documents, handles messages.
    pub(crate) fn pump_lsp(&mut self, ctx: &egui::Context) {
        if !self.settings.lsp.enabled {
            if !self.lsp.clients.is_empty() {
                self.restart_lsp();
            }
            return;
        }
        self.advance_setup(ctx);
        self.sync_documents(ctx);
        if SMALL {
            self.stop_unused_servers(ctx);
        }
        let mut batch = Vec::new();
        for client in &mut self.lsp.clients {
            for ev in client.poll() {
                batch.push((client.kind, client.root.clone(), ev));
            }
        }
        for (kind, root, ev) in batch {
            self.handle_event(kind, &root, ev);
        }
        let gone: Vec<(ServerKind, PathBuf)> =
            self.lsp.clients.iter().filter(|c| c.has_exited()).map(|c| (c.kind, c.root.clone())).collect();
        self.lsp.clients.retain(|c| !c.has_exited());
        for (kind, root) in gone {
            self.on_server_gone(kind, &root, ctx.input(|i| i.time));
        }
        if let Some(url) = self.lsp.open_url.take() {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        self.refresh_lsp_views(ctx);

        let now = ctx.input(|i| i.time);
        if let Some((uid, started)) = self.lsp.format_save {
            if now - started > FORMAT_ON_SAVE_TIMEOUT {
                self.lsp.format_save = None;
                if let Some(i) = self.doc_index(uid) {
                    self.save_doc(i);
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
    }

    /// A server stopped: what it said no longer stands. It's started again when a file
    /// needs it, unless it keeps stopping, which would otherwise go on for ever.
    fn on_server_gone(&mut self, kind: ServerKind, root: &Path, now: f64) {
        if !self.lsp.clients.iter().any(|c| c.root == root) {
            self.lsp.diagnostics.retain(|_, (path, _)| !path.starts_with(root));
            self.lsp.pulled_diagnostics.retain(|_, (path, _)| !path.starts_with(root));
        }
        self.lsp.progress.clear();
        let (count, last) = self.lsp.exits.entry(kind).or_insert((0, now));
        *count = if now - *last < SERVER_CRASH_WINDOW { *count + 1 } else { 1 };
        *last = now;
        if *count >= SERVER_CRASH_LIMIT {
            self.lsp.setups.insert(kind, Setup::Off);
            self.lsp.exits.remove(&kind);
            self.status =
                Some(t!("{kind} keeps stopping, so it was left off: Language: Doctor can retry", kind = kind.name()));
        } else {
            self.status = Some(t!("{kind} stopped: starting it again", kind = kind.name()));
        }
    }

    /// The command configured for a server (`[lsp.paths]`, or
    /// `lsp.rust_analyzer_path` for Rust).
    pub(crate) fn configured_server(&self, kind: ServerKind) -> String {
        let path = self.settings.lsp.paths.get(kind.id()).cloned().unwrap_or_default();
        if path.trim().is_empty() && kind == ServerKind::RustAnalyzer {
            self.settings.lsp.rust_analyzer_path.clone()
        } else {
            path
        }
    }

    fn advance_setup(&mut self, ctx: &egui::Context) {
        // Look for the servers open documents need.
        let open = self.docs.iter().enumerate().filter(|(i, _)| !SMALL || *i == self.active);
        let mut needed: HashSet<ServerKind> = open.filter_map(|(_, d)| lsp_target(d)).map(|(_, _, k)| k).collect();
        needed.extend(self.every_file_needs());
        for kind in needed {
            if matches!(self.lsp.setups.get(&kind), None | Some(Setup::Idle)) {
                let configured = self.configured_server(kind);
                let (tx, rx) = mpsc::channel();
                let wake = repaint(ctx);
                std::thread::spawn(move || {
                    let _ = tx.send(servers::find(kind, &configured));
                    wake();
                });
                self.lsp.setups.insert(kind, Setup::Probing(rx));
            }
        }
        self.look_again(ctx);
        let kinds: Vec<ServerKind> = self.lsp.setups.keys().copied().collect();
        for kind in kinds {
            let next = match &self.lsp.setups[&kind] {
                Setup::Probing(rx) => rx.try_recv().ok().map(|found| match found {
                    Found::Server(launch) => Setup::Ready(launch),
                    Found::Missing { installer, note } => Setup::Missing { installer, note },
                }),
                Setup::Installing(rx) => match rx.try_recv() {
                    Ok(Ok(())) => {
                        self.status = Some(format!("{} installed", kind.name()));
                        Some(Setup::Idle)
                    }
                    Ok(Err(e)) => {
                        self.status = Some(t!("Could not install {kind}: {e}", kind = kind.name(), e = e));
                        Some(Setup::Off)
                    }
                    Err(_) => None,
                },
                _ => None,
            };
            if let Some(next) = next {
                self.lsp.setups.insert(kind, next);
            }
        }
    }

    /// Looks again for the server the file in front lacks.
    fn look_again(&mut self, ctx: &egui::Context) {
        let Some((_, _, kind)) = self.docs.get(self.active).and_then(lsp_target) else { return };
        if !matches!(self.lsp.setups.get(&kind), Some(Setup::Missing { .. })) {
            self.lsp.look_again.remove(&kind);
            return;
        }
        let now = ctx.input(|i| i.time);
        if let Some((since, answer)) = self.lsp.look_again.get(&kind) {
            if let Ok(Found::Server(launch)) = answer.try_recv() {
                self.lsp.setups.insert(kind, Setup::Ready(launch));
                self.lsp.look_again.remove(&kind);
                return;
            }
            if now - since < LOOK_AGAIN {
                return;
            }
        }
        let configured = self.configured_server(kind);
        let (tx, rx) = mpsc::channel();
        let wake = repaint(ctx);
        std::thread::spawn(move || {
            let found = servers::find(kind, &configured);
            let came = matches!(found, Found::Server(_));
            if tx.send(found).is_ok() && came {
                wake();
            }
        });
        self.lsp.look_again.insert(kind, (now, rx));
    }

    /// Starts servers for documents that need one and sends new text.
    fn sync_documents(&mut self, ctx: &egui::Context) {
        for i in 0..self.docs.len() {
            let Some((path, _, kind)) = lsp_target(&self.docs[i]) else { continue };
            let Some(Setup::Ready(launch)) = self.lsp.setups.get(&kind) else { continue };
            if !self.lsp.clients.iter().any(|c| serves(c, kind, &path)) {
                // A phone has no memory for a server for each file that's open.
                if SMALL && i != self.active {
                    continue;
                }
                let launch = launch.clone();
                if self.start_server(ctx, kind, &path, &launch).is_none() {
                    continue;
                }
            }
            self.sync_doc(i);
        }
    }

    /// Stops the servers whose files haven't been in front for a while. What they said stays;
    /// coming back to such a file starts its server again.
    fn stop_unused_servers(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let front = self.docs.get(self.active).and_then(lsp_target);
        let in_front = &mut self.lsp.in_front;
        let mut next: Option<f64> = None;
        let pressed = !ctx.input(|i| i.focused) || coiman_core::platform::memory_short();
        let keep = if pressed { SERVER_UNUSED_SHORT } else { SERVER_UNUSED };
        let unused = self.lsp.clients.iter().position(|c| {
            let last = in_front.entry((c.kind, c.root.clone())).or_insert(now);
            if front.as_ref().is_some_and(|(path, _, kind)| serves(c, *kind, path)) {
                *last = now;
                return false;
            }
            let left = keep - (now - *last);
            next = Some(next.map_or(left, |n| n.min(left)));
            left <= 0.0
        });
        if let Some(i) = unused {
            let client = self.lsp.clients.remove(i);
            let (kind, root) = (client.kind, client.root.clone());
            coiman_core::applog::info(&format!("lsp: stopped {}, unused for a while", kind.name()));
            drop(client);
            self.lsp.in_front.remove(&(kind, root.clone()));
            self.lsp.pending.retain(|(k, r, _), _| !(*k == kind && *r == root));
            self.lsp.synced.clear();
            self.lsp.progress.clear();
        }
        if let Some(left) = next {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left.clamp(0.5, SERVER_UNUSED_SHORT)));
        }
    }

    /// Starts the server `kind` for the file at `path`, and says in which folder. `None` when
    /// the folder isn't trusted or the server doesn't start.
    pub(crate) fn start_server(
        &mut self,
        ctx: &egui::Context,
        kind: ServerKind,
        path: &Path,
        launch: &Launch,
    ) -> Option<PathBuf> {
        let (root, options) = if kind == ServerKind::RustAnalyzer {
            let root = workspace_root(path, self.explorer.root.as_deref());
            (root, self.rust_analyzer_settings())
        } else {
            let root = servers::root_for(kind, path, self.explorer.root.as_deref());
            let typescript = self.settings.lsp.typescript_path.trim();
            let typescript = (!typescript.is_empty()).then(|| PathBuf::from(typescript));
            let options = servers::init_options(kind, launch, &root, typescript.as_deref());
            if kind == ServerKind::TypeScript && options.is_null() {
                coiman_core::applog::info(
                    "lsp: no TypeScript found for typescript-language-server; install it (`npm install -g typescript`) or set lsp.typescript_path",
                );
            }
            (root, options)
        };
        // Servers run a project's code (build scripts, its own TypeScript).
        if !trust::is_trusted(&root) {
            return None;
        }
        let mut launch = servers::for_root(kind, launch.clone(), &root);
        if kind == ServerKind::Python {
            launch.env = self.environment_variables();
        }
        if kind == ServerKind::Clangd {
            let extra = self.clangd_arguments(&root);
            launch.args.extend(extra);
        }
        match Client::start(kind, &launch, &root, options.clone(), repaint(ctx)) {
            Ok(client) => {
                let tsserver = options
                    .pointer("/tsserver/fallbackPath")
                    .or_else(|| options.pointer("/tsserver/path"))
                    .and_then(|v| v.as_str())
                    .unwrap_or(t!("(none)"));
                coiman_core::applog::info(&format!(
                    "lsp: started {} for {} (root {}, tsserver={tsserver})",
                    kind.name(),
                    path.display(),
                    root.display()
                ));
                self.lsp.clients.push(client);
                Some(root)
            }
            Err(e) => {
                coiman_core::applog::info(&format!("lsp: could not start {}: {e}", kind.name()));
                self.status = Some(t!("Could not start {kind}: {e}", kind = kind.name(), e = e));
                self.lsp.setups.insert(kind, Setup::Off);
                None
            }
        }
    }

    /// Sends document `i`'s latest text to its server (opening it there first).
    /// Returns the server index and the document's URI.
    fn sync_doc(&mut self, i: usize) -> Option<(usize, lt::Url)> {
        let doc = self.docs.get(i)?;
        // The server knows it by its own address, and it never changes here.
        if let Some(ci) = self.virtual_client(doc) {
            let (uri, ..) = self.lsp.virtual_docs.get(&path_key(doc.path.as_deref()?))?.clone();
            let language = language_id(&doc.extension()).unwrap_or("plaintext");
            let client = &mut self.lsp.clients[ci];
            if !client.is_open(&uri) {
                client.did_open(uri.clone(), language, doc.text());
            }
            return Some((ci, uri));
        }
        let (path, lang, kind) = lsp_target(doc)?;
        let ci = self.lsp.clients.iter().position(|c| serves(c, kind, &path))?;
        let uri = convert::uri_from_path(&path)?;
        let version = doc.buffer.version();
        let client = &mut self.lsp.clients[ci];
        if !client.is_open(&uri) {
            client.did_open(uri.clone(), lang, doc.text());
            self.lsp.synced.insert(doc.uid, version);
        } else if self.lsp.synced.get(&doc.uid) != Some(&version) {
            client.did_change(&uri, doc.text());
            self.lsp.synced.insert(doc.uid, version);
        }
        Some((ci, uri))
    }

    pub(crate) fn lsp_did_save(&mut self, i: usize) {
        if let Some((ci, uri)) = self.sync_doc(i) {
            self.lsp.clients[ci].did_save(&uri);
        }
        if let Some(path) = self.docs.get(i).and_then(|d| d.path.clone()) {
            self.every_file_saved(&path);
        }
    }

    /// Which server answers for a tab holding one of its own documents.
    fn virtual_client(&self, doc: &Document) -> Option<usize> {
        let (_, kind, root) = self.lsp.virtual_docs.get(&path_key(doc.path.as_deref()?))?;
        self.lsp.clients.iter().position(|c| c.kind == *kind && c.root == *root)
    }

    /// The ready server for document `i`.
    pub(crate) fn doc_client(&self, i: usize) -> Option<usize> {
        let doc = self.docs.get(i)?;
        if let Some(ci) = self.virtual_client(doc) {
            return self.lsp.clients[ci].is_ready().then_some(ci);
        }
        let (path, _, kind) = lsp_target(doc)?;
        self.lsp.clients.iter().position(|c| serves(c, kind, &path) && c.is_ready())
    }

    /// Notes that the active tab's server is the one holding `uri`.
    pub(crate) fn remember_virtual(&mut self, uri: &lt::Url) {
        let Some(path) = convert::virtual_path(uri) else { return };
        let key = path_key(&path);
        if self.lsp.virtual_docs.contains_key(&key) {
            return;
        }
        let Some(ci) = self.doc_client(self.active) else { return };
        let client = &self.lsp.clients[ci];
        self.lsp.virtual_docs.insert(key, (uri.clone(), client.kind, client.root.clone()));
    }

    /// Goes to a place: a server's own document is asked for again, a file just opens.
    fn go_to_location(&mut self, path: &Path, range: lt::Range, select: bool) {
        match self.lsp.virtual_docs.get(&path_key(path)).map(|(uri, ..)| uri.clone()) {
            Some(uri) => self.request_virtual_document(uri, range),
            None => self.jump_to(path, range, select),
        }
    }

    pub(crate) fn lsp_did_close(&mut self, doc: &Document) {
        if let Some(ci) = self.virtual_client(doc)
            && let Some((uri, ..)) = doc.path.as_deref().and_then(|p| self.lsp.virtual_docs.get(&path_key(p))).cloned()
        {
            self.lsp.clients[ci].did_close(&uri);
            return;
        }
        self.lsp.synced.remove(&doc.uid);
        let Some((path, _, kind)) = lsp_target(doc) else { return };
        let Some(uri) = convert::uri_from_path(&path) else { return };
        if let Some(client) = self.lsp.clients.iter_mut().find(|c| serves(c, kind, &path)) {
            client.did_close(&uri);
        }
    }

    /// Stops all servers; they start again (after a new search) on the next frame.
    pub(crate) fn restart_lsp(&mut self) {
        self.lsp.clients.clear();
        self.lsp.room.last_stop = None;
        self.lsp.pending.clear();
        self.lsp.synced.clear();
        self.lsp.progress.clear();
        self.lsp.diagnostics.clear();
        self.lsp.pulled_diagnostics.clear();
        self.lsp.completion = None;
        self.lsp.hover = None;
        self.lsp.setups.clear();
    }

    pub(crate) fn doc_index(&self, uid: u64) -> Option<usize> {
        self.docs.iter().position(|d| d.uid == uid)
    }

    pub(crate) fn doc_index_by_path(&self, path: &Path) -> Option<usize> {
        self.docs.iter().position(|d| d.path.as_deref().is_some_and(|p| same_path(p, path)))
    }

    fn handle_event(&mut self, kind: ServerKind, root: &Path, ev: Event) {
        match ev {
            Event::Notification { method, params } => match method.as_str() {
                "textDocument/publishDiagnostics" => {
                    let Ok(p) = serde_json::from_value::<lt::PublishDiagnosticsParams>(params) else { return };
                    let Some(path) = convert::path_from_uri(&p.uri) else { return };
                    self.every_file_answered(&path, false, p.diagnostics.is_empty());
                    if p.diagnostics.is_empty() {
                        self.lsp.diagnostics.remove(&path_key(&path));
                    } else {
                        self.lsp.diagnostics.insert(path_key(&path), (path, p.diagnostics));
                    }
                }
                "$/progress" => self.on_progress(&params),
                "textDocument/clangd.fileStatus" => self.on_clangd_file_status(&params),
                "experimental/serverStatus" => {
                    if let Some(client) = self.lsp.clients.iter_mut().find(|c| c.kind == kind && c.root == root) {
                        client.status = Some(ServerStatus::parse(&params));
                    }
                }
                // Errors and warnings only.
                "window/showMessage" if params["type"].as_i64().is_some_and(|t| t <= 2) => {
                    self.status = Some(format!("{}: {}", kind.name(), params["message"].as_str().unwrap_or("")));
                }
                _ => {}
            },
            Event::Request { id, method, params } => {
                let result = match method.as_str() {
                    // Defaults for every setting asked for.
                    // Defaults, except what rust-analyzer's settings here cover.
                    "workspace/configuration" => {
                        let check = self.rust_analyzer_settings();
                        let python = self.python_env().map(|env| env.python.to_string_lossy().into_owned());
                        let items = params["items"].as_array().cloned().unwrap_or_default();
                        let answers = items
                            .iter()
                            .map(|i| match i["section"].as_str() {
                                Some("rust-analyzer") => check.clone(),
                                // Pyright asks here which Python to read imports from.
                                Some("python") if python.is_some() => json!({ "pythonPath": python }),
                                // The CSS server fails to check anything when told `null`.
                                Some("css" | "scss" | "less") => json!({}),
                                _ => Value::Null,
                            })
                            .collect();
                        Ok(Value::Array(answers))
                    }
                    "workspace/applyEdit" => {
                        let edit = serde_json::from_value::<lt::WorkspaceEdit>(params["edit"].clone());
                        let applied = edit.is_ok_and(|e| self.apply_workspace_edit(&e).is_ok());
                        Ok(json!({ "applied": applied }))
                    }
                    "window/showDocument" => Ok(json!({ "success": self.on_show_document(kind, &params) })),
                    "window/workDoneProgress/create"
                    | "client/registerCapability"
                    | "client/unregisterCapability"
                    | "window/showMessageRequest" => Ok(Value::Null),
                    m if m.ends_with("/refresh") => {
                        self.lsp_views_stale();
                        Ok(Value::Null)
                    }
                    _ => Err((-32601, t!("{method} is not supported", method = method))),
                };
                if let Some(client) = self.lsp.clients.iter_mut().find(|c| c.kind == kind && c.root == root) {
                    client.respond(id, result);
                }
            }
            Event::Response { id, result } => {
                if let Some(pending) = self.lsp.pending.remove(&(kind, root.to_path_buf(), id)) {
                    if let Pending::PullDiagnostics { path } = &pending {
                        let empty = result.as_ref().is_ok_and(|v| v["items"].as_array().is_none_or(Vec::is_empty));
                        self.every_file_answered(&path.clone(), true, empty);
                    }
                    self.on_response(kind, pending, result);
                }
            }
            Event::Exited(why) => {
                let why = if why.is_empty() { String::new() } else { t!(" Last output: {why}", why = why) };
                let detail = format!("{} stopped.{why}", kind.name());
                self.lsp.room.last_stop = Some(detail.clone());
                self.status = Some(t!("{detail} Click Language Servers for details.", detail = detail));
                coiman_core::applog::info(&format!("lsp: {detail}"));
                self.lsp.pending.retain(|(k, r, _), _| !(*k == kind && r == root));
                self.lsp.progress.clear();
            }
        }
    }

    fn on_progress(&mut self, params: &Value) {
        let token = match &params["token"] {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        let value = &params["value"];
        let message = || {
            let msg = value["message"].as_str().unwrap_or("");
            match value["percentage"].as_u64() {
                Some(p) if msg.is_empty() => format!("{p}%"),
                Some(p) => format!("{msg} ({p}%)"),
                None => msg.to_owned(),
            }
        };
        match value["kind"].as_str() {
            Some("begin") => {
                let title = value["title"].as_str().unwrap_or("").to_owned();
                self.lsp.progress.insert(token, (title, message(), std::time::Instant::now()));
            }
            Some("report") => {
                if let Some(p) = self.lsp.progress.get_mut(&token) {
                    p.1 = message();
                }
            }
            Some("end") => {
                self.lsp.progress.remove(&token);
            }
            _ => {}
        }
    }

    fn on_response(&mut self, kind: ServerKind, pending: Pending, result: Result<Value, String>) {
        if let Pending::Plugin { plugin, id } = &pending {
            self.plugin_server_answer(plugin, *id, result);
            return;
        }
        if let Pending::AtCursor { pin, ask, part, prover } = pending {
            self.on_at_cursor(pin, ask, part, prover, result);
            return;
        }
        let value = match result {
            Ok(v) => v,
            Err(e) => {
                match pending {
                    // Routine: the text changed before the server answered.
                    Pending::Completion { .. } => {
                        if let Some(c) = &mut self.lsp.completion {
                            c.waiting = false;
                        }
                    }
                    // Routine too, and the user didn't ask for these.
                    Pending::Hover { .. }
                    | Pending::SemanticTokens { .. }
                    | Pending::InlayHints { .. }
                    | Pending::SymbolHighlights { .. }
                    | Pending::Signature { .. }
                    | Pending::PullDiagnostics { .. }
                    | Pending::CodeLens { .. }
                    | Pending::CodeLensResolve { .. }
                    | Pending::Bulb { .. }
                    | Pending::WorkspaceSymbols => {}
                    Pending::Format { uid, save: true, .. } => self.finish_format_save(uid, None),
                    Pending::SwitchHeader { path } => self.switch_by_name(&path),
                    _ => self.status = Some(format!("{}: {e}", kind.name())),
                }
                return;
            }
        };
        match pending {
            Pending::Completion { uid, request, trigger } => self.on_completion(uid, request, trigger, value),
            Pending::CompletionResolve { uid, idx, apply_at } => self.on_completion_resolved(uid, idx, apply_at, value),
            Pending::Hover { uid, pos, anchor } => self.on_hover(uid, pos, anchor, value),
            Pending::Locations { title, word } => self.on_locations(title, &word, value),
            Pending::Rename { name } => match serde_json::from_value::<Option<lt::WorkspaceEdit>>(value) {
                Ok(Some(edit)) => match self.apply_workspace_edit(&edit) {
                    Ok(files) => {
                        self.status = Some(t!("Renamed to '{name}' in {files} file(s)", name = name, files = files))
                    }
                    Err(e) => self.status = Some(t!("Rename failed: {e}", e = e)),
                },
                _ => self.status = Some(t!("Nothing to rename here").to_owned()),
            },
            Pending::SwitchHeader { path } => self.on_switch_header(&path, &value),
            Pending::CodeActions => self.on_code_actions(value),
            Pending::Bulb { key } => self.on_bulb(key, value),
            Pending::Format { uid, version, save } => {
                let edits = serde_json::from_value::<Option<Vec<lt::TextEdit>>>(value).ok().flatten();
                if save {
                    self.finish_format_save(uid, edits);
                } else if let Some(i) = self.doc_index(uid)
                    && self.docs[i].buffer.version() == version
                {
                    self.apply_text_edits(i, edits.unwrap_or_default());
                }
            }
            Pending::Execute => {}
            Pending::SemanticTokens { uid, ci, lines } => self.on_semantic_tokens(uid, ci, lines, value),
            Pending::InlayHints { uid, lines } => self.on_inlay_hints(uid, lines, value),
            Pending::SymbolHighlights { uid, version } => self.on_symbol_highlights(uid, version, value),
            Pending::Signature { uid } => self.on_signature(uid, value),
            Pending::WorkspaceSymbols => self.on_workspace_symbols(value),
            Pending::PullDiagnostics { path } => self.on_pulled_diagnostics(path, value),
            Pending::VirtualDocument { uri, range } => self.on_virtual_document(&uri, range, &value),
            Pending::Plugin { .. } | Pending::AtCursor { .. } => {}
            Pending::CodeLens { uid } => self.on_code_lens(uid, value),
            Pending::CodeLensResolve { uid, index } => self.on_code_lens_resolved(uid, index, value),
            Pending::HierarchyPrepare { hierarchy, word } => self.on_hierarchy_prepared(hierarchy, word, value),
            Pending::HierarchyItems { hierarchy, node, tree } => self.on_hierarchy_items(hierarchy, node, tree, value),
        }
    }

    /// Whether a running server handles document `i`.
    pub(crate) fn server_ready_for(&self, i: usize) -> bool {
        self.doc_client(i).is_some()
    }

    /// Sends a request about document `i`. `params` gets the document and its
    /// `textDocument` identifier. Returns false when no server handles it.
    pub(crate) fn request_for(
        &mut self,
        i: usize,
        method: &str,
        pending: Pending,
        params: impl FnOnce(&Document, Value) -> Value,
    ) -> bool {
        let Some((ci, uri)) = self.sync_doc(i) else {
            self.status = Some(self.unavailable_reason());
            return false;
        };
        let p = params(&self.docs[i], json!({ "uri": uri }));
        let client = &mut self.lsp.clients[ci];
        let id = client.request(method, p);
        self.lsp.pending.insert((client.kind, client.root.clone(), id), pending);
        true
    }

    fn unavailable_reason(&self) -> String {
        let Some((_, _, kind)) = self.docs.get(self.active).and_then(lsp_target) else {
            return t!("No language server for this file").to_owned();
        };
        if self.restricted_folder().is_some() {
            return t!("Language servers are off in Restricted Mode").to_owned();
        }
        let name = kind.name();
        match self.lsp.setups.get(&kind) {
            _ if !self.settings.lsp.enabled => t!("Language servers are turned off (lsp.enabled)").to_owned(),
            None | Some(Setup::Probing(_) | Setup::Idle | Setup::Ready(_)) => t!("{name} is starting…", name = name),
            Some(Setup::Missing { .. }) => t!("{name} is not installed", name = name),
            Some(Setup::Installing(_)) => t!("{name} is being installed…", name = name),
            Some(Setup::Off) => t!("{name} is stopped (run \"Language Servers: Restart\")", name = name),
        }
    }

    pub(crate) fn position_params(doc: &Document, td: Value, pos: usize) -> Value {
        json!({ "textDocument": td, "position": convert::position_of(doc.buffer.rope(), pos) })
    }

    // ----- diagnostics -------------------------------------------------------------

    /// A file's diagnostics from the language server and the last cargo check.
    fn diagnostics_for(&self, path: &Path) -> Vec<lt::Diagnostic> {
        let k = path_key(path);
        let mut all = self.lsp.diagnostics.get(&k).map(|(_, d)| d.clone()).unwrap_or_default();
        all.extend(self.lsp.pulled_diagnostics.get(&k).into_iter().flat_map(|(_, d)| d.iter().cloned()));
        // rust-analyzer passes on `rustc`'s word as well as its own, which says more.
        let own: Vec<(u32, Option<lt::NumberOrString>)> = all
            .iter()
            .filter(|d| d.source.as_deref() == Some("rust-analyzer") && d.code.is_some())
            .map(|d| (d.range.start.line, d.code.clone()))
            .collect();
        all.retain(|d| d.source.as_deref() != Some("rustc") || !own.contains(&(d.range.start.line, d.code.clone())));
        all.extend(self.plugin_problems(&k));
        all.extend(self.run_problems(&k));
        all.extend(self.constant_problems(&k));
        all.extend(self.likely_problems(&k));
        all.extend(self.markup_problems(&k));
        all.extend(self.preview_problems(&k));
        all.extend(self.baseline_problems(&k));
        all.extend(self.tree_rule_problems(&k));
        all.extend(self.test_problems(&k));
        let fresh = !self.cargo.stale_problems.contains(&k);
        for d in self.cargo.diagnostics.get(&k).filter(|_| fresh).into_iter().flat_map(|(_, d)| d) {
            // The same compiler message may come from rust-analyzer's own check.
            let first = |m: &str| m.lines().next().unwrap_or("").to_owned();
            let same_code =
                |a: &lt::Diagnostic| a.code.is_some() && a.code == d.code && a.range.start.line == d.range.start.line;
            if !all
                .iter()
                .any(|a| (a.range.start == d.range.start && first(&a.message) == first(&d.message)) || same_code(a))
            {
                all.push(d.clone());
            }
        }
        all
    }

    /// Every file with diagnostics, from every source, closed files' included when `closed`.
    fn all_diagnostics(&self, closed: bool) -> Vec<(PathBuf, Vec<lt::Diagnostic>)> {
        let mut plugin_paths = self.plugin_problem_paths();
        plugin_paths.extend(self.run_problem_paths());
        plugin_paths.extend(self.constant_problem_paths());
        plugin_paths.extend(self.likely_problem_paths());
        plugin_paths.extend(self.markup_problem_paths());
        plugin_paths.extend(self.preview_problem_paths());
        plugin_paths.extend(self.baseline_problem_paths());
        plugin_paths.extend(self.tree_rule_paths());
        plugin_paths.extend(self.test_problem_paths());
        if closed {
            plugin_paths.extend(self.closed_file_paths());
        }
        let plugin_paths: HashMap<PathBuf, PathBuf> = plugin_paths.into_iter().collect();
        let mut keys: Vec<&PathBuf> = self
            .lsp
            .diagnostics
            .keys()
            .chain(self.lsp.pulled_diagnostics.keys())
            .chain(self.cargo.diagnostics.keys())
            .chain(plugin_paths.keys())
            .collect();
        keys.sort();
        keys.dedup();
        keys.into_iter()
            .filter_map(|k| {
                let path = self
                    .lsp
                    .diagnostics
                    .get(k)
                    .or_else(|| self.lsp.pulled_diagnostics.get(k))
                    .or_else(|| self.cargo.diagnostics.get(k))
                    .map(|(p, _)| p)
                    .or_else(|| plugin_paths.get(k))?
                    .clone();
                let mut diags = self.diagnostics_for(&path);
                if closed {
                    diags.extend(self.closed_file_problems(k));
                }
                Some((path, diags))
            })
            .collect()
    }

    /// Squiggles for document `i`.
    pub(crate) fn lsp_decorations(&self, i: usize) -> Decorations {
        let Some(doc) = self.docs.get(i) else { return Decorations::default() };
        let Some(path) = &doc.path else { return Decorations::default() };
        let rope = doc.buffer.rope();
        let mut marks: Vec<Mark> = self
            .diagnostics_for(path)
            .iter()
            .map(|d| {
                let (start, end) = convert::chars_of(rope, d.range);
                Mark {
                    start,
                    end,
                    line: rope.char_to_line(start),
                    severity: severity_of(d),
                    message: d.message.clone(),
                }
            })
            .collect();
        marks.sort_by_key(|m| (m.start, m.severity));
        Decorations { marks, ..Decorations::default() }
    }

    /// (errors, warnings) across all files.
    pub(crate) fn problem_counts(&self) -> (usize, usize) {
        let all = self.all_diagnostics(false);
        let severities = all.iter().flat_map(|(_, d)| d.iter().map(severity_of));
        severities.fold(self.closed_file_counts(), |(e, w), s| (e + usize::from(s == 1), w + usize::from(s == 2)))
    }

    /// Problems at char `pos` of document `uid`.
    pub(crate) fn problems_at(&self, uid: u64, pos: usize) -> Vec<(Severity, String)> {
        let Some(doc) = self.doc_index(uid).map(|i| &self.docs[i]) else { return Vec::new() };
        let Some(path) = &doc.path else { return Vec::new() };
        let rope = doc.buffer.rope();
        let mut found: Vec<(Severity, String)> = self
            .diagnostics_for(path)
            .iter()
            .filter(|d| {
                let (a, b) = convert::chars_of(rope, d.range);
                a <= pos && pos <= b.max(a + 1) && severity_of(d) <= 3
            })
            .map(|d| (severity_of(d), d.message.clone()))
            .collect();
        found.sort_by_key(|p| p.0);
        found
    }

    /// All problems (no hints), sorted by file then position.
    pub(crate) fn sorted_problems(&self) -> Vec<(PathBuf, lt::Diagnostic)> {
        let all = self.all_diagnostics(true);
        let mut files: Vec<&(PathBuf, Vec<lt::Diagnostic>)> = all.iter().collect();
        files.sort_by(|a, b| a.0.cmp(&b.0));
        let mut out = Vec::new();
        for (path, diags) in files {
            let mut diags: Vec<&lt::Diagnostic> = diags.iter().filter(|d| severity_of(d) <= 3).collect();
            diags.sort_by_key(|d| (d.range.start.line, d.range.start.character));
            out.extend(diags.into_iter().map(|d| (path.clone(), d.clone())));
        }
        out
    }

    /// F8 / Shift+F8: moves to the next/previous problem, across files.
    pub(crate) fn next_problem(&mut self, forward: bool) {
        let problems = self.sorted_problems();
        if problems.is_empty() {
            self.status = Some(t!("No problems have been detected").to_owned());
            return;
        }
        let here = self.docs.get(self.active).and_then(|d| {
            let path = d.path.clone()?;
            Some((path, convert::position_of(d.buffer.rope(), d.buffer.primary().head)))
        });
        let key = |path: &Path, p: lt::Position| (path_key(path), p.line, p.character);
        let target = match &here {
            Some((path, pos)) => {
                let cur = key(path, *pos);
                if forward {
                    problems.iter().find(|(p, d)| key(p, d.range.start) > cur).or(problems.first())
                } else {
                    problems.iter().rev().find(|(p, d)| key(p, d.range.start) < cur).or(problems.last())
                }
            }
            None => problems.first(),
        };
        if let Some((path, d)) = target.cloned() {
            self.jump_to(&path, d.range, false);
            self.lsp.show_problem_at_cursor = true;
        }
    }

    /// Opens `path` and moves the cursor to `range` (selecting it if `select`).
    pub(crate) fn jump_to(&mut self, path: &Path, range: lt::Range, select: bool) {
        match self.doc_index_by_path(path) {
            Some(i) => self.active = i,
            None => self.open_file(path),
        }
        if let Some(doc) = self.docs.get_mut(self.active)
            && doc.path.as_deref().is_some_and(|p| same_path(p, path))
        {
            let (a, b) = convert::chars_of(doc.buffer.rope(), range);
            doc.select(a, if select { b } else { a });
        }
    }

    // ----- editing from the server -------------------------------------------------

    /// Applies LSP text edits to document `i` as one undo step.
    pub(crate) fn apply_text_edits(&mut self, i: usize, edits: Vec<lt::TextEdit>) {
        let Some(doc) = self.docs.get_mut(i) else { return };
        let rope = doc.buffer.rope();
        let mut edits: Vec<(usize, usize, String)> = edits
            .into_iter()
            .map(|e| {
                let (a, b) = convert::chars_of(rope, e.range);
                (a, b, e.new_text.replace("\r\n", "\n").replace('\n', doc.buffer.line_ending))
            })
            .collect();
        // What the server's edits add up to, as what really differs.
        if rope.len_bytes() <= MINIMAL_EDIT_BYTES {
            edits.sort_by_key(|(a, b, _)| (*a, *b));
            let mut new = String::new();
            let mut at = 0;
            for (a, b, text) in &edits {
                new.extend(rope.slice(at..(*a).max(at)).chunks());
                new.push_str(text);
                at = (*b).max(at);
            }
            new.extend(rope.slice(at..).chunks());
            edits = minimal_edits(&doc.text(), &new);
        }
        doc.buffer.apply_edits(edits);
    }

    /// Applies a workspace edit (rename, code action). Files that aren't open
    /// are opened in tabs and left unsaved, so every change can be reviewed
    /// and undone. Returns how many files changed.
    pub(crate) fn apply_workspace_edit(&mut self, edit: &lt::WorkspaceEdit) -> Result<usize, String> {
        let mut steps = Vec::new();
        if let Some(changes) = &edit.document_changes {
            match changes {
                lt::DocumentChanges::Edits(edits) => {
                    for e in edits {
                        steps.push(Step::Edit(e.text_document.uri.clone(), plain_edits(&e.edits)));
                    }
                }
                lt::DocumentChanges::Operations(ops) => {
                    for op in ops {
                        steps.push(match op {
                            lt::DocumentChangeOperation::Edit(e) => {
                                Step::Edit(e.text_document.uri.clone(), plain_edits(&e.edits))
                            }
                            lt::DocumentChangeOperation::Op(lt::ResourceOp::Create(c)) => Step::Create(c.uri.clone()),
                            lt::DocumentChangeOperation::Op(lt::ResourceOp::Rename(r)) => {
                                Step::Rename(r.old_uri.clone(), r.new_uri.clone())
                            }
                            lt::DocumentChangeOperation::Op(lt::ResourceOp::Delete(d)) => Step::Delete(d.uri.clone()),
                        });
                    }
                }
            }
        } else if let Some(changes) = &edit.changes {
            for (uri, edits) in changes {
                steps.push(Step::Edit(uri.clone(), edits.clone()));
            }
        }

        let active_uid = self.docs.get(self.active).map(|d| d.uid);
        let mut touched: Vec<PathBuf> = Vec::new();
        let to_path = |uri: &lt::Url| convert::path_from_uri(uri).ok_or_else(|| format!("unsupported URI {uri}"));
        for step in steps {
            match step {
                Step::Edit(uri, edits) => {
                    let path = to_path(&uri)?;
                    let i = match self.doc_index_by_path(&path) {
                        Some(i) => i,
                        None => {
                            let doc = Document::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                            self.watcher.watch_file(&path);
                            self.add_doc(doc);
                            let last = self.docs.len() - 1;
                            self.docs[last].request_focus = false;
                            last
                        }
                    };
                    self.apply_text_edits(i, edits);
                    touched.push(path);
                }
                Step::Create(uri) => {
                    let path = to_path(&uri)?;
                    if !path.exists() {
                        if let Some(dir) = path.parent() {
                            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                        }
                        std::fs::File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                    }
                    touched.push(path);
                }
                Step::Rename(old, new) => {
                    let (old, new) = (to_path(&old)?, to_path(&new)?);
                    std::fs::rename(&old, &new).map_err(|e| format!("{}: {e}", old.display()))?;
                    if let Some(i) = self.doc_index_by_path(&old) {
                        self.docs[i].path = Some(new.clone());
                    }
                    self.explorer.refresh();
                    touched.push(new);
                }
                Step::Delete(uri) => {
                    let path = to_path(&uri)?;
                    if self.doc_index_by_path(&path).is_some_and(|i| self.docs[i].is_dirty()) {
                        return Err(t!("{path} has unsaved changes", path = path.display()));
                    }
                    std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                    self.explorer.refresh();
                    touched.push(path);
                }
            }
        }
        if let Some(i) = active_uid.and_then(|uid| self.doc_index(uid)) {
            self.active = i;
        }
        touched.sort();
        touched.dedup();
        Ok(touched.len())
    }

    // ----- completion --------------------------------------------------------------

    /// Asks for completions at the cursor (`trigger`: the character typed).
    pub(crate) fn request_completion(&mut self, trigger: Option<char>) {
        if trigger.is_some() && !self.settings.lsp.completion_trigger_characters {
            return;
        }
        if !self.settings.lsp.completion && !self.settings.lsp.completion_trigger_characters {
            self.lsp.completion = None;
            return;
        }
        if self.path_completion() {
            return;
        }
        if let Some(flavor) = self.markup_flavor_unserved()
            && (self.markup_completion(flavor) || !self.in_component())
        {
            return;
        }
        let i = self.active;
        let Some(doc) = self.docs.get(i) else { return };
        let uid = doc.uid;
        let (head, version) = (doc.buffer.primary().head, doc.buffer.version());
        let start = if trigger.is_some() { head } else { word_start(doc, head) };
        let context = match trigger {
            Some(c) => json!({ "triggerKind": 2, "triggerCharacter": c.to_string() }),
            None => json!({ "triggerKind": 1 }),
        };
        self.lsp.next_completion = self.lsp.next_completion.wrapping_add(1);
        let id = self.lsp.next_completion;
        let request = CompletionRequest { id, version, head, trigger };
        let sent = self.request_for(
            i,
            "textDocument/completion",
            Pending::Completion { uid, request, trigger: trigger.is_some() },
            |doc, td| {
                let mut p = Self::position_params(doc, td, head);
                p["context"] = context;
                p
            },
        );
        if !sent {
            // No server: the words of the file, as an editor without one would offer.
            if lsp_target(&self.docs[i]).is_none() || trigger.is_none() {
                self.own_completion();
            }
            return;
        }
        match &mut self.lsp.completion {
            Some(c) if c.uid == uid && c.start == start => {
                c.waiting = true;
                c.requested = Some(request.id);
                c.triggered = trigger.is_some();
            }
            _ => {
                self.lsp.completion = Some(Completion {
                    uid,
                    start,
                    entries: Vec::new(),
                    shown: Vec::new(),
                    selected: 0,
                    incomplete: false,
                    waiting: true,
                    filtered_for: (u64::MAX, 0),
                    scroll_to_selected: true,
                    docs_asked: None,
                    selected_label: None,
                    requested: Some(request.id),
                    triggered: trigger.is_some(),
                    resolved: HashMap::new(),
                });
            }
        }
    }

    /// The active file's markup, when it's HTML, Vue or Svelte and no ready server serves it.
    fn markup_flavor_unserved(&self) -> Option<html_complete::Flavor> {
        let doc = self.docs.get(self.active)?;
        let flavor = match doc.extension().as_str() {
            "vue" => html_complete::Flavor::Vue,
            "html" | "htm" | "xhtml" | "svelte" | "jinja" | "jinja2" | "j2" | "njk" | "hbs" | "handlebars" | "ejs"
            | "twig" | "liquid" | "php" => html_complete::Flavor::Html,
            _ => return None,
        };
        let served = lsp_target(doc)
            .is_some_and(|(path, _, kind)| self.lsp.clients.iter().any(|c| serves(c, kind, &path) && c.is_ready()));
        (!served).then_some(flavor)
    }

    /// Whether the active file is a Vue or Svelte component: where its markup has nothing to
    /// suggest, as in `<script>`, it's completed like code, from the file's own words.
    fn in_component(&self) -> bool {
        self.docs.get(self.active).is_some_and(|doc| matches!(doc.extension().as_str(), "vue" | "svelte"))
    }

    /// Suggestions from what the cursor is in: an element's name, its attributes, or a
    /// value: after typing, or when asked for. Says whether there were any.
    fn markup_completion(&mut self, flavor: html_complete::Flavor) -> bool {
        let Some(doc) = self.docs.get(self.active) else { return false };
        let (uid, head) = (doc.uid, doc.buffer.primary().head);
        let rope = doc.buffer.rope();
        let before = rope.slice(head.saturating_sub(16_384)..head).to_string();
        let Some(found) = html_complete::suggest(flavor, &before).filter(|s| !s.items.is_empty()) else {
            self.lsp.completion = None;
            return false;
        };
        let start = head - found.back;
        // Still the same word: the open list narrows. A word's first character can change
        // the list: `@` in Vue turns attributes into events.
        if found.back > 1 && self.lsp.completion.as_ref().is_some_and(|c| c.uid == uid && c.start == start) {
            self.refilter_completion();
            return true;
        }
        let entries = found
            .items
            .into_iter()
            .enumerate()
            .map(|(n, s)| {
                let kind = match s.kind {
                    html_complete::Kind::Element => lt::CompletionItemKind::CLASS,
                    html_complete::Kind::Attribute => lt::CompletionItemKind::PROPERTY,
                    html_complete::Kind::Value => lt::CompletionItemKind::VALUE,
                };
                let item = lt::CompletionItem {
                    label: s.label.clone(),
                    kind: Some(kind),
                    insert_text: Some(s.insert),
                    insert_text_format: Some(lt::InsertTextFormat::SNIPPET),
                    // The order given: an element's own attributes first.
                    sort_text: Some(format!("{n:05}")),
                    ..Default::default()
                };
                CompletionEntry { label: s.label, detail: s.detail.to_owned(), item, resolved: true, companion: false }
            })
            .collect();
        self.lsp.completion = Some(Completion {
            uid,
            start,
            entries,
            shown: Vec::new(),
            selected: 0,
            incomplete: false,
            waiting: false,
            filtered_for: (u64::MAX, 0),
            scroll_to_selected: true,
            docs_asked: None,
            selected_label: None,
            requested: None,
            triggered: false,
            resolved: HashMap::new(),
        });
        self.refilter_completion();
        true
    }

    /// Completion without a language server: the words the file uses that start like the one
    /// being typed, the most used first (`coiman_core::language::own_service`).
    fn own_completion(&mut self) {
        let Some(doc) = self.docs.get(self.active) else { return };
        let (uid, head) = (doc.uid, doc.buffer.primary().head);
        let start = word_start(doc, head);
        let prefix = doc.buffer.slice_string(start, head);
        let words = coiman_core::language::own_service::completions(&doc.buffer.rope().to_string(), &prefix, 60);
        if words.is_empty() {
            self.lsp.completion = None;
            return;
        }
        let entries = words
            .into_iter()
            .enumerate()
            .map(|(n, w)| {
                let item = lt::CompletionItem {
                    label: w.clone(),
                    kind: Some(lt::CompletionItemKind::TEXT),
                    sort_text: Some(format!("{n:05}")),
                    ..Default::default()
                };
                CompletionEntry { label: w, detail: String::new(), item, resolved: true, companion: false }
            })
            .collect();
        self.lsp.completion = Some(Completion {
            uid,
            start,
            entries,
            shown: Vec::new(),
            selected: 0,
            incomplete: false,
            waiting: false,
            filtered_for: (u64::MAX, 0),
            scroll_to_selected: true,
            docs_asked: None,
            selected_label: None,
            requested: None,
            triggered: false,
            resolved: HashMap::new(),
        });
        self.refilter_completion();
    }

    fn on_completion(&mut self, uid: u64, request: CompletionRequest, _trigger: bool, value: Value) {
        let Some(c) = self.lsp.completion.as_mut().filter(|c| c.uid == uid && c.requested == Some(request.id)) else {
            return;
        };
        let (incomplete, items) = match serde_json::from_value::<Option<lt::CompletionResponse>>(value) {
            Ok(Some(lt::CompletionResponse::Array(items))) => (false, items),
            Ok(Some(lt::CompletionResponse::List(list))) => (list.is_incomplete, list.items),
            _ => (false, Vec::new()),
        };
        let resolved = &c.resolved;
        let from_companions: Vec<CompletionEntry> = c.entries.drain(..).filter(|e| e.companion).collect();
        c.entries = items
            .into_iter()
            .map(|item| {
                let detail = item
                    .label_details
                    .as_ref()
                    .and_then(|d| d.description.clone().or_else(|| d.detail.clone()))
                    .or_else(|| item.detail.clone())
                    .unwrap_or_default();
                // Filled in before, for an earlier list: keep what the server said.
                match resolved.get(&item.label) {
                    Some(done) => CompletionEntry {
                        label: item.label.clone(),
                        detail,
                        item: done.clone(),
                        resolved: true,
                        companion: false,
                    },
                    None => {
                        CompletionEntry { label: item.label.clone(), detail, item, resolved: false, companion: false }
                    }
                }
            })
            .collect();
        c.entries.extend(from_companions);
        c.incomplete = incomplete;
        c.waiting = false;
        c.filtered_for = (u64::MAX, 0);
        self.refilter_completion();
    }

    /// Re-filters the list for what has been typed since it opened; closes it
    /// when the cursor leaves the word or nothing matches.
    fn refilter_completion(&mut self) {
        let max_rows = self.settings.lsp.completion_max_rows.clamp(1, COMPLETION_ROWS * 10);
        let Some(c) = &mut self.lsp.completion else { return };
        let Some(doc) = self.docs.iter().find(|d| d.uid == c.uid) else {
            self.lsp.completion = None;
            return;
        };
        let head = doc.buffer.primary().head;
        let key = (doc.buffer.version(), head);
        if c.filtered_for == key {
            return;
        }
        c.filtered_for = key;
        if head < c.start || doc.buffer.char_to_line(head) != doc.buffer.char_to_line(c.start) {
            self.lsp.completion = None;
            return;
        }
        let typed = doc.buffer.slice_string(c.start, head).to_lowercase();
        if typed.is_empty() {
            let mut entries: Vec<(usize, String)> = c
                .entries
                .iter()
                .enumerate()
                .map(|(i, e)| (i, e.item.sort_text.clone().unwrap_or_else(|| e.label.clone())))
                .collect();
            entries.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
            c.shown = entries.into_iter().map(|s| s.0).collect();
        } else {
            let pattern = Pattern::parse(&typed, CaseMatching::Smart, Normalization::Smart);
            let mut matcher = Matcher::new(Config::DEFAULT);
            let mut buf = Vec::new();
            let mut scored: Vec<(u32, bool, String, usize)> = c
                .entries
                .iter()
                .enumerate()
                .filter_map(|(i, e)| {
                    let filter = e.item.filter_text.as_deref().unwrap_or(&e.label);
                    let score = pattern.score(Utf32Str::new(filter, &mut buf), &mut matcher)?;
                    let prefix = filter.to_lowercase().starts_with(&typed);
                    let sort = e.item.sort_text.clone().unwrap_or_else(|| e.label.clone());
                    Some((score, prefix, sort, i))
                })
                .collect();
            scored.sort_by(|a, b| {
                b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)).then_with(|| a.2.cmp(&b.2)).then_with(|| a.3.cmp(&b.3))
            });
            c.shown = scored.into_iter().map(|s| s.3).collect();
        }
        let keep = c.selected_label.as_deref().and_then(|label| {
            c.shown.iter().position(|&idx| c.entries[idx].item.label == label).filter(|_| !c.shown.is_empty())
        });
        let preselect = (!c.shown.is_empty() && c.shown.len() == c.entries.len())
            .then(|| c.entries.iter().position(|e| e.item.preselect == Some(true)))
            .flatten();
        c.selected = keep.or(preselect).unwrap_or(0).min(c.shown.len().saturating_sub(1).min(max_rows - 1));
        c.scroll_to_selected = true;
        if c.shown.is_empty() && !c.waiting {
            self.lsp.completion = None;
        }
    }

    /// Whether the server for document `i` fills in completion items on request.
    fn resolves_completions(&self, i: usize) -> bool {
        let Some(doc) = self.docs.get(i) else { return false };
        lsp_target(doc).is_some_and(|(path, _, kind)| {
            self.lsp.clients.iter().any(|c| {
                serves(c, kind, &path)
                    && c.capabilities()
                        .and_then(|caps| caps.completion_provider.as_ref())
                        .and_then(|p| p.resolve_provider)
                        .unwrap_or(false)
            })
        })
    }

    /// Asks the server to fill in completion item `idx`.
    fn resolve_completion(
        &mut self,
        i: usize,
        uid: u64,
        idx: usize,
        item: &lt::CompletionItem,
        apply_at: Option<usize>,
    ) {
        let value = serde_json::to_value(item).unwrap_or_default();
        self.request_for(
            i,
            "completionItem/resolve",
            Pending::CompletionResolve { uid, idx, apply_at },
            move |_, _| value,
        );
    }

    /// The picked entry's docs, asked for once it's been picked.
    fn resolve_selected_completion(&mut self) {
        let Some(c) = &mut self.lsp.completion else { return };
        let Some(&idx) = c.shown.get(c.selected) else { return };
        let label = c.entries[idx].item.label.clone();
        if c.docs_asked.as_ref() == Some(&label) || c.entries[idx].resolved || c.resolved.contains_key(&label) {
            return;
        }
        let (uid, item) = (c.uid, c.entries[idx].item.clone());
        let Some(i) = self.doc_index(uid) else { return };
        if !self.resolves_completions(i) {
            if let Some(c) = &mut self.lsp.completion {
                c.docs_asked = Some(item.label.clone());
            }
            return;
        }
        if let Some(c) = &mut self.lsp.completion {
            c.docs_asked = Some(item.label.clone());
        }
        self.resolve_completion(i, uid, idx, &item, None);
    }

    fn on_completion_resolved(&mut self, uid: u64, idx: usize, apply_at: Option<usize>, value: Value) {
        let Ok(item) = serde_json::from_value::<lt::CompletionItem>(value) else { return };
        let Some(line_start) = apply_at else {
            // Docs for the list: kept on the entry with that label, which may since have
            // moved in a list fetched again.
            let _ = idx;
            if let Some(c) = self.lsp.completion.as_mut().filter(|c| c.uid == uid) {
                if let Some(entry) = c.entries.iter_mut().find(|e| e.item.label == item.label) {
                    entry.item = item.clone();
                    entry.resolved = true;
                }
                c.resolved.insert(item.label.clone(), item);
            }
            return;
        };
        // Accepted already: add the imports, which go above its line, so the text there
        // is as the server saw it.
        let Some(i) = self.doc_index(uid) else { return };
        if !self.settings.lsp.completion_auto_import {
            return;
        }
        let doc = &mut self.docs[i];
        let rope = doc.buffer.rope();
        let edits: Vec<(usize, usize, String)> = item
            .additional_text_edits
            .iter()
            .flatten()
            .map(|e| {
                let (a, b) = convert::chars_of(rope, e.range);
                (a, b, e.new_text.replace("\r\n", "\n").replace('\n', doc.buffer.line_ending))
            })
            .filter(|(_, b, _)| *b <= line_start)
            .collect();
        if edits.is_empty() {
            return;
        }
        let shift: isize = edits.iter().map(|(a, b, t)| t.chars().count() as isize - (b - a) as isize).sum();
        let sel = doc.buffer.primary();
        let moved = |p: usize| (p as isize + shift).max(0) as usize;
        doc.buffer.apply_edits(edits);
        doc.buffer.set_single(crate::buffer::Selection::new(moved(sel.anchor), moved(sel.head)));
        self.status = Some(t!("Added the import this completion needs").to_owned());
    }

    fn accept_completion(&mut self) {
        self.accept_completion_with_commit(None)
    }

    /// Accepts the selected completion, optionally typing `commit` after it as VS Code
    /// does for a completion item's commit characters.
    fn accept_completion_with_commit(&mut self, commit: Option<String>) {
        let Some(c) = self.lsp.completion.take() else { return };
        let Some(&idx) = c.shown.get(c.selected) else { return };
        let Some(i) = self.doc_index(c.uid) else { return };
        let item = c.entries[idx].item.clone();
        // Not filled in yet: the imports it adds come after, from the server, unless the
        // user turned auto-import off.
        let resolve_later = (self.settings.lsp.completion_auto_import
            && !c.entries[idx].resolved
            && self.resolves_completions(i))
        .then(|| (c.uid, item.clone(), self.docs[i].buffer.line_start(self.docs[i].buffer.char_to_line(c.start))));
        // A folder in a path: what's in it comes next.
        let into_folder = c.entries[idx].companion
            && item.kind == Some(lt::CompletionItemKind::FOLDER)
            && item.insert_text.as_deref().is_some_and(|t| t.ends_with('/'));
        let doc = &mut self.docs[i];
        let rope = doc.buffer.rope();
        let head = doc.buffer.primary().head;
        let (text, start, end) = match &item.text_edit {
            Some(lt::CompletionTextEdit::Edit(e)) => {
                let (a, b) = convert::chars_of(rope, e.range);
                (e.new_text.clone(), a, b)
            }
            Some(lt::CompletionTextEdit::InsertAndReplace(e)) => {
                let (a, b) = convert::chars_of(rope, e.replace);
                (e.new_text.clone(), a, b)
            }
            None => (item.insert_text.clone().unwrap_or_else(|| item.label.clone()), c.start, head),
        };
        // The user may have typed more since the request: replace up to the cursor.
        let (start, end) = (start.min(head), end.max(head));
        let snippet =
            self.settings.lsp.completion_snippets && item.insert_text_format == Some(lt::InsertTextFormat::SNIPPET);
        let (mut text, mut sel) = if snippet {
            convert::expand_snippet(&text)
        } else {
            let n = text.chars().count();
            (text, (n, n))
        };
        if text.contains('\n') && doc.buffer.line_ending != "\n" {
            text = text.replace('\n', doc.buffer.line_ending);
        }
        let commit = commit.filter(|s| !s.is_empty());
        let mut edits: Vec<(usize, usize, String)> = Vec::new();
        if self.settings.lsp.completion_auto_import {
            edits.extend(
                item.additional_text_edits
                    .iter()
                    .flatten()
                    .map(|e| {
                        let (a, b) = convert::chars_of(rope, e.range);
                        (a, b, e.new_text.replace("\r\n", "\n").replace('\n', doc.buffer.line_ending))
                    })
                    .filter(|(a, b, _)| *b <= start || *a >= end),
            );
        }
        // Edits before the completion shift where it lands.
        let shift: isize = edits
            .iter()
            .filter(|(_, b, _)| *b <= start)
            .map(|(a, b, t)| t.chars().count() as isize - (b - a) as isize)
            .sum();
        let mut after = String::new();
        if let Some(commit) = commit {
            after = commit;
        }
        if !after.is_empty() {
            text.push_str(&after);
            // The commit character is typed, so the caret belongs after it.
            // A snippet keeps its first tab stop instead.
            if !snippet {
                sel.0 = text.chars().count();
                sel.1 = sel.0;
            }
        }
        edits.push((start, end, text));
        // Apply as one undo step, like a single completion action.
        doc.buffer.apply_edits(edits);
        let base = (start as isize + shift) as usize;
        doc.buffer.set_single(crate::buffer::Selection::new(base + sel.0, base + sel.1));
        doc.reveal = true;
        if let Some((uid, item, line_start)) = resolve_later {
            self.resolve_completion(i, uid, idx, &item, Some(line_start));
        }
        if let Some(command) = item.command.filter(|_| !c.entries[idx].companion) {
            let args = command.arguments.unwrap_or_default();
            self.request_for(
                i,
                "workspace/executeCommand",
                Pending::Execute,
                |_, _| json!({ "command": command.command, "arguments": args }),
            );
        }
        if into_folder {
            self.path_completion();
        }
    }

    /// Where the cursor was drawn last.
    pub(crate) fn cursor_on_screen(&self) -> Option<egui::Rect> {
        self.lsp.cursor_rect
    }

    /// Where the hover box is on screen, while one shows.
    pub(crate) fn hover_rect(&self) -> Option<Rect> {
        self.lsp.hover.as_ref().and_then(|h| h.rect)
    }

    pub(crate) fn completion_open(&self) -> bool {
        self.lsp.completion.is_some()
    }

    pub(crate) fn close_completion(&mut self) {
        self.lsp.completion = None;
    }

    /// Keys for open popups, taken before the editor sees them.
    pub(crate) fn lsp_keys(&mut self, ctx: &egui::Context) {
        if self.lsp.hover.as_ref().is_some_and(|h| h.sticky.is_some())
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.lsp.hover = None;
        }
        let Some(c) = &mut self.lsp.completion else { return };
        if c.shown.is_empty() {
            return;
        }
        let n = c.shown.len().min(self.settings.lsp.completion_max_rows.clamp(1, COMPLETION_ROWS * 10));
        c.selected = c.selected.min(n - 1);
        let (up, down, page_up, page_down, accept, escape, commit) = ctx.input_mut(|i| {
            let commit = i.events.iter().find_map(|e| match e {
                egui::Event::Text(text) if text.chars().all(|ch| !ch.is_control()) => {
                    text.chars().find(|ch| !ch.is_control())
                }
                _ => None,
            });
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::PageUp),
                i.consume_key(Modifiers::NONE, Key::PageDown),
                i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::Tab),
                i.consume_key(Modifiers::NONE, Key::Escape),
                commit,
            )
        });
        let old = c.selected;
        if up {
            c.selected = c.selected.checked_sub(1).unwrap_or(n - 1);
        }
        if down {
            c.selected = (c.selected + 1) % n;
        }
        if page_up {
            c.selected = c.selected.saturating_sub(COMPLETION_ROWS);
        }
        if page_down {
            c.selected = (c.selected + COMPLETION_ROWS).min(n - 1);
        }
        if c.selected != old {
            c.selected_label = c.shown.get(c.selected).map(|&idx| c.entries[idx].item.label.clone());
        }
        let item = c.shown.get(c.selected).map(|&idx| &c.entries[idx].item);
        let commit = commit.filter(|ch| {
            item.is_some_and(|item| {
                item.commit_characters.as_ref().is_some_and(|chars| chars.iter().any(|s| s == &ch.to_string()))
            })
        });
        c.scroll_to_selected |= up || down || page_up || page_down;
        if escape {
            self.lsp.completion = None;
        } else if accept {
            self.accept_completion();
        } else if let Some(ch) = commit {
            ctx.input_mut(|i| {
                i.events.retain(|e| !matches!(e, egui::Event::Text(text) if text.contains(ch)));
            });
            self.accept_completion_with_commit(Some(ch.to_string()));
        }
    }

    /// The path being typed in a string at the cursor, if one is: what to offer there.
    fn path_offer(&self) -> Option<(usize, coiman_core::language::path_complete::Offer)> {
        if !self.settings.editor.path_completion {
            return None;
        }
        let doc = self.docs.get(self.active)?;
        let dir = doc.path.as_deref()?.parent()?;
        let head = doc.buffer.primary().head;
        let line_start = doc.buffer.line_start(doc.buffer.char_to_line(head));
        let before = doc.buffer.slice_string(line_start, head);
        let offer = coiman_core::language::path_complete::complete(&before, dir, self.explorer.root.as_deref())?;
        Some((line_start + offer.start, offer))
    }

    /// Shows file and folder names when a path is being typed. Returns whether it did.
    fn path_completion(&mut self) -> bool {
        let Some((start, offer)) = self.path_offer() else { return false };
        let Some(doc) = self.docs.get(self.active) else { return false };
        let entries: Vec<CompletionEntry> = offer
            .entries
            .into_iter()
            .map(|(name, folder)| {
                let item = lt::CompletionItem {
                    label: name.clone(),
                    // Folders first.
                    sort_text: Some(format!("{}{}", if folder { 0 } else { 1 }, name.to_lowercase())),
                    kind: Some(if folder { lt::CompletionItemKind::FOLDER } else { lt::CompletionItemKind::FILE }),
                    insert_text: Some(if folder { format!("{name}/") } else { name.clone() }),
                    ..Default::default()
                };
                let detail = if folder { "folder" } else { "file" }.to_owned();
                CompletionEntry { label: name, detail, item, resolved: true, companion: true }
            })
            .collect();
        if entries.is_empty() {
            return false;
        }
        self.lsp.completion = Some(Completion {
            uid: doc.uid,
            start,
            entries,
            shown: Vec::new(),
            selected: 0,
            incomplete: true,
            waiting: false,
            filtered_for: (u64::MAX, 0),
            scroll_to_selected: true,
            docs_asked: None,
            selected_label: None,
            requested: None,
            triggered: false,
            resolved: HashMap::new(),
        });
        self.refilter_completion();
        true
    }

    /// Shows emojis and flags when a text asks for one with a colon, as `:rock` does. Returns
    /// whether it did. Only in prose: in code, a colon starts too many other things.
    fn emoji_completion(&mut self) -> bool {
        let Some(doc) = self.docs.get(self.active).filter(|d| is_prose(d) && !d.buffer.read_only) else { return false };
        let head = doc.buffer.primary().head;
        let line_start = doc.buffer.line_start(doc.buffer.char_to_line(head));
        let before = doc.buffer.slice_string(line_start, head);
        let Some((colon, name)) = emoji_names::asked_by_colon(&before) else { return false };
        let start = line_start + colon;
        let typed = doc.buffer.slice_string(start, head);
        let choices = emoji_names::Choices::load();
        let entries: Vec<CompletionEntry> = choices
            .search(&name)
            .into_iter()
            .take(EMOJIS_OFFERED)
            .enumerate()
            .map(|(i, named)| {
                let emoji = named.spelled(&choices.tone);
                let label = format!("{emoji}  {}", named.name());
                let item = lt::CompletionItem {
                    label: label.clone(),
                    // The search has put them in order already.
                    sort_text: Some(format!("{i:03}")),
                    filter_text: Some(typed.clone()),
                    insert_text: Some(emoji),
                    ..Default::default()
                };
                CompletionEntry { label, detail: String::new(), item, resolved: true, companion: true }
            })
            .collect();
        if entries.is_empty() {
            return false;
        }
        self.lsp.completion = Some(Completion {
            uid: doc.uid,
            start,
            entries,
            shown: Vec::new(),
            selected: 0,
            incomplete: true,
            waiting: false,
            filtered_for: (u64::MAX, 0),
            scroll_to_selected: true,
            docs_asked: None,
            selected_label: None,
            requested: None,
            triggered: false,
            resolved: HashMap::new(),
        });
        self.refilter_completion();
        true
    }

    /// Opens, updates or closes completion after the user typed `typed`.
    fn completion_after_typing(&mut self, typed: &str, focused: bool) {
        if !self.settings.lsp.completion && !self.settings.lsp.completion_trigger_characters {
            self.lsp.completion = None;
            return;
        }
        let Some(doc) = self.docs.get(self.active) else { return };
        let uid = doc.uid;
        if !focused || self.lsp.completion.as_ref().is_some_and(|c| c.uid != uid) {
            self.lsp.completion = None;
        }
        // A path in a string: its folder's names, read again at each `/`.
        if focused && !typed.is_empty() && self.path_offer().is_some() {
            let refresh = typed.ends_with(['/', '"', '\'', '(']) || self.lsp.completion.is_none();
            if refresh {
                self.path_completion();
            } else {
                self.refilter_completion();
            }
            return;
        }
        if focused && !typed.is_empty() && self.settings.lsp.completion && self.emoji_completion() {
            return;
        }
        // HTML, Vue and Svelte with no server get tags, attributes and values from here.
        if focused && let Some(flavor) = self.markup_flavor_unserved() {
            // Only typing looks again; otherwise the open list follows the cursor.
            if typed.is_empty() {
                self.refilter_completion();
                return;
            }
            if self.markup_completion(flavor) || !self.in_component() {
                return;
            }
        }
        let Some(doc) = self.docs.get(self.active) else { return };
        // A language no server knows: the file's own words, from the third letter of a word.
        if focused && lsp_target(doc).is_none() && !is_prose(doc) && self.settings.lsp.completion {
            let head = doc.buffer.primary().head;
            match typed.chars().last() {
                Some(ch) if is_word_char(ch) && head - word_start(doc, head) >= 3 => self.own_completion(),
                Some(_) => self.lsp.completion = None,
                None => self.refilter_completion(),
            }
            return;
        }
        let main = lsp_target(doc).and_then(|(p, _, k)| {
            self.lsp.clients.iter().position(|c| serves(c, k, &p) && c.is_ready()).map(|ci| (ci, p))
        });
        let Some((ci, _)) = main else { return };
        let triggers = self.lsp.clients[ci].completion_triggers();
        let open = self.lsp.completion.is_some();
        if let Some(ch) = typed.chars().last() {
            if triggers.contains(&ch) && self.settings.lsp.completion_trigger_characters {
                self.request_completion(Some(ch));
                return;
            }
            if is_word_char(ch)
                && (self.settings.lsp.completion || self.lsp.completion.as_ref().is_some_and(|c| c.triggered))
            {
                let needs_items =
                    self.lsp.completion.as_ref().is_some_and(|c| c.waiting || c.entries.is_empty() || c.incomplete);
                if !open || needs_items {
                    self.request_completion(None);
                    return;
                }
            } else if open {
                self.lsp.completion = None;
                return;
            }
        }
        self.refilter_completion();
    }

    // ----- hover -------------------------------------------------------------------

    fn same_word(&self, uid: u64, a: usize, b: usize) -> bool {
        a == b
            || self.doc_index(uid).is_some_and(|i| {
                let buf = &self.docs[i].buffer;
                buf.word_at(a).is_some_and(|w| Some(w) == buf.word_at(b))
            })
    }

    /// Whether a server is up for this document, so asking won't complain.
    pub(crate) fn has_ready_server(&self, i: usize) -> bool {
        self.doc_client(i).is_some()
    }

    /// Ctrl+K Ctrl+I: hover info at the cursor.
    pub(crate) fn show_hover_at_cursor(&mut self) {
        let i = self.active;
        let Some(doc) = self.docs.get(i) else { return };
        let (uid, pos) = (doc.uid, doc.buffer.primary().head);
        if lsp_target(doc).is_none() {
            self.lsp.show_problem_at_cursor = true;
            return;
        }
        self.request_for(i, "textDocument/hover", Pending::Hover { uid, pos, anchor: None }, |doc, td| {
            Self::position_params(doc, td, pos)
        });
    }

    fn on_hover(&mut self, uid: u64, pos: usize, anchor: Option<Pos2>, value: Value) {
        let mut markdown = hover_markdown(value);
        let ours = self.web_hover(uid, pos, &markdown);
        if !ours.is_empty() {
            let gap = if markdown.trim().is_empty() { "" } else { "\n\n---\n\n" };
            markdown = format!("{markdown}{gap}{ours}");
        }
        let problems = self.problems_at(uid, pos);
        if markdown.trim().is_empty() && problems.is_empty() {
            if anchor.is_none() {
                self.status = Some(t!("No hover information").to_owned());
            }
            return;
        }
        // A pointer hover only shows if the pointer is still on that word.
        if anchor.is_some() && !self.lsp.hover_rest.is_some_and(|(u, p, ..)| u == uid && self.same_word(uid, p, pos)) {
            return;
        }
        let sticky = anchor.is_none().then_some(pos);
        let Some(anchor) = anchor.or_else(|| self.lsp.cursor_rect.map(|r| r.left_bottom())) else { return };
        let version = self.doc_index(uid).map_or(0, |i| self.docs[i].buffer.version());
        self.lsp.hover = Some(Hover { uid, version, pos, anchor, markdown, problems, sticky, rect: None });
    }

    /// Hover bookkeeping after the editor ran: rest timer, closing, F8 popup.
    fn update_hover(&mut self, ctx: &egui::Context, uid: u64, hover: Option<(usize, Pos2)>, head: usize) {
        let now = ctx.input(|i| i.time);
        let version = self.doc_index(uid).map(|i| self.docs[i].buffer.version());
        if let Some(h) = &self.lsp.hover {
            let keep = Some(h.version) == version
                && match h.sticky {
                    Some(at) => h.uid == uid && at == head,
                    None => {
                        let pointer = ctx.pointer_hover_pos();
                        let over_popup = h.rect.zip(pointer).is_some_and(|(r, p)| r.expand(10.0).contains(p));
                        let same_word = hover.is_some_and(|(pos, _)| h.uid == uid && self.same_word(uid, h.pos, pos));
                        over_popup || same_word
                    }
                };
            if !keep {
                self.lsp.hover = None;
            }
        }
        if std::mem::take(&mut self.lsp.show_problem_at_cursor) {
            let problems = self.problems_at(uid, head);
            if let (false, Some(rect)) = (problems.is_empty(), self.lsp.cursor_rect) {
                self.lsp.hover = Some(Hover {
                    uid,
                    version: version.unwrap_or(0),
                    pos: head,
                    anchor: rect.left_bottom(),
                    markdown: String::new(),
                    problems,
                    sticky: Some(head),
                    rect: None,
                });
            }
        }
        let Some((pos, pointer)) = hover else {
            self.lsp.hover_rest = None;
            return;
        };
        let resting = self.lsp.hover_rest.filter(|&(u, p, ..)| u == uid && self.same_word(uid, p, pos));
        match resting {
            None => {
                self.lsp.hover_rest = Some((uid, pos, now, false));
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(HOVER_DELAY));
            }
            Some((_, _, since, false)) if self.lsp.hover.is_none() => {
                if now - since < HOVER_DELAY {
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(HOVER_DELAY - (now - since)));
                    return;
                }
                self.lsp.hover_rest = Some((uid, pos, since, true));
                let i = self.active;
                if self.doc_client(i).is_some() {
                    let anchor = Some(pointer);
                    self.request_for(i, "textDocument/hover", Pending::Hover { uid, pos, anchor }, |doc, td| {
                        Self::position_params(doc, td, pos)
                    });
                } else {
                    let problems = self.problems_at(uid, pos);
                    let markdown = self.web_hover(uid, pos, "");
                    if !problems.is_empty() || !markdown.is_empty() {
                        self.lsp.hover = Some(Hover {
                            uid,
                            version: version.unwrap_or(0),
                            pos,
                            anchor: pointer,
                            markdown,
                            problems,
                            sticky: None,
                            rect: None,
                        });
                    }
                }
            }
            _ => {}
        }
    }

    /// Everything to do after the editor ran this frame.
    pub(crate) fn after_editor(&mut self, ctx: &egui::Context, out: Output, typed: &str) {
        let Some(doc) = self.docs.get(self.active) else { return };
        let (uid, head) = (doc.uid, doc.buffer.primary().head);
        self.lsp.cursor_rect = Some(out.cursor_rect);
        // Pressing on the completion list takes focus from the editor, and would close the list
        // before the click that picks from it.
        let on_list = self
            .lsp
            .completion_rect
            .is_some_and(|r| ctx.input(|i| i.pointer.interact_pos().is_some_and(|p| r.contains(p))));
        let focused = self.editor_focused(ctx) || on_list;
        match self.pasted.take() {
            Some(pasted) => self.symbols_after_typing(&pasted),
            None => self.symbols_after_typing(typed),
        }
        self.completion_after_typing(typed, focused);
        self.signature_after_typing(typed);
        self.update_hover(ctx, uid, out.hover, head);
        self.font_preview_hover(ctx, out.hover);
        if let Some(pos) = out.ctrl_click {
            self.request_locations("textDocument/definition", t!("Definitions"), Some(pos));
        }
    }

    // ----- navigation --------------------------------------------------------------

    /// Go to Definition / Implementations / References at `pos` (default: cursor).
    pub(crate) fn request_locations(&mut self, method: &str, title: &'static str, pos: Option<usize>) {
        let i = self.active;
        let Some(doc) = self.docs.get(i) else { return };
        let pos = pos.unwrap_or(doc.buffer.primary().head);
        let word = doc.buffer.word_at(pos).map(|(a, b)| doc.buffer.slice_string(a, b)).unwrap_or_default();
        let references = title == t!("References");
        let definition = method == "textDocument/definition";
        // No server knows this language: Coiman's own reading of the text answers.
        if definition && lsp_target(doc).is_none() {
            self.own_definitions(title, &word);
            return;
        }
        let sent = self.request_for(i, method, Pending::Locations { title, word: word.clone() }, |doc, td| {
            let mut p = Self::position_params(doc, td, pos);
            if references {
                p["context"] = json!({ "includeDeclaration": true });
            }
            p
        });
        if !sent && definition {
            self.own_definitions(title, &word);
        }
    }

    /// Go to Definition without a language server: the lines that declare the word, in this
    /// file and the project's files of its kind (`coiman_core::language::own_service`).
    fn own_definitions(&mut self, title: &'static str, word: &str) {
        let Some(doc) = self.docs.get(self.active) else { return };
        if word.is_empty() {
            return;
        }
        let path = doc.path.clone().unwrap_or_default();
        let text = doc.buffer.rope().to_string();
        let found = coiman_core::language::own_service::definitions(self.explorer.root.as_deref(), &path, &text, word);
        let at = |line: usize, column: usize| lt::Position { line: line as u32, character: column as u32 };
        let found = found
            .into_iter()
            .map(|d| {
                (d.path, lt::Range { start: at(d.line, d.column), end: at(d.line, d.column + word.chars().count()) })
            })
            .collect();
        self.show_locations(title, word, found);
    }

    pub(crate) fn on_locations(&mut self, title: &'static str, word: &str, value: Value) {
        self.lsp.extra.tree = None;
        let locations = match serde_json::from_value::<Option<lt::GotoDefinitionResponse>>(value) {
            Ok(Some(lt::GotoDefinitionResponse::Scalar(l))) => vec![l],
            Ok(Some(lt::GotoDefinitionResponse::Array(v))) => v,
            Ok(Some(lt::GotoDefinitionResponse::Link(links))) => {
                links.into_iter().map(|l| lt::Location { uri: l.target_uri, range: l.target_selection_range }).collect()
            }
            _ => Vec::new(),
        };
        // Some may be inside what only the server holds, like a jar.
        let mut found: Vec<(PathBuf, lt::Range)> = Vec::new();
        for l in &locations {
            let path = if l.uri.scheme() == "file" {
                convert::path_from_uri(&l.uri)
            } else {
                self.remember_virtual(&l.uri);
                convert::virtual_path(&l.uri)
            };
            found.extend(path.map(|p| (p, l.range)));
        }
        self.show_locations(title, word, found);
    }

    fn show_locations(&mut self, title: &'static str, word: &str, mut found: Vec<(PathBuf, lt::Range)>) {
        if found.is_empty() {
            self.status = Some(t!("{title}: nothing found for '{word}'", title = t!(title), word = word));
            return;
        }
        found.sort_by_key(|(path, r)| (path_key(path), r.start.line, r.start.character));
        if title != "References" && found.len() == 1 {
            let (path, range) = &found[0];
            self.go_to_location(path, *range, false);
            return;
        }
        let mut files: HashMap<PathBuf, Vec<String>> = HashMap::new();
        self.lsp.locations = found
            .into_iter()
            .map(|(path, range)| {
                let line = range.start.line as usize;
                let preview = match self.doc_index_by_path(&path) {
                    Some(i) if line < self.docs[i].buffer.len_lines() => self.docs[i].buffer.line_text(line),
                    _ => files
                        .entry(path.clone())
                        .or_insert_with(|| {
                            std::fs::read_to_string(&path)
                                .map(|t| t.lines().map(str::to_owned).collect())
                                .unwrap_or_default()
                        })
                        .get(line)
                        .cloned()
                        .unwrap_or_default(),
                };
                let held = self.lsp.virtual_docs.contains_key(&path_key(&path));
                let preview =
                    if preview.is_empty() && held { t!("(held by the language server)") } else { preview.trim() };
                LocationItem { path, range, preview: preview.to_owned() }
            })
            .collect();
        self.lsp.locations_title =
            t!("{title} of '{word}': {n}", n = self.lsp.locations.len(), title = title, word = word);
        self.panel_tab = PanelTab::References;
        self.panel_visible = true;
    }

    // ----- rename, code actions, formatting -----------------------------------------

    pub(crate) fn start_rename(&mut self) {
        let Some(doc) = self.docs.get(self.active) else { return };
        let head = doc.buffer.primary().head;
        let Some((a, b)) = doc.buffer.word_at(head).or_else(|| doc.buffer.word_at(head.saturating_sub(1))) else {
            self.status = Some(t!("Nothing to rename here").to_owned());
            return;
        };
        if lsp_target(doc).is_none() {
            self.status = Some(self.unavailable_reason());
            return;
        }
        let word = doc.buffer.slice_string(a, b);
        self.lsp.rename_at = Some((doc.uid, a));
        self.palette.show_input(InputKind::Rename, &word, t!("Rename symbol: type the new name and press Enter"));
    }

    pub(crate) fn finish_rename(&mut self, name: &str) {
        let Some((uid, pos)) = self.lsp.rename_at.take() else { return };
        let Some(i) = self.doc_index(uid) else { return };
        let name = name.to_owned();
        self.request_for(i, "textDocument/rename", Pending::Rename { name: name.clone() }, |doc, td| {
            let mut p = Self::position_params(doc, td, pos);
            p["newName"] = json!(name);
            p
        });
    }

    /// What's selected in document `i`, and the problems on those lines.
    fn code_action_target(&self, i: usize) -> Option<(lt::Range, Vec<lt::Diagnostic>)> {
        let doc = self.docs.get(i)?;
        let sel = doc.buffer.primary();
        let range = convert::range_of(doc.buffer.rope(), sel.start(), sel.end());
        let diagnostics = doc
            .path
            .as_deref()
            .map(|p| self.diagnostics_for(p))
            .unwrap_or_default()
            .into_iter()
            .filter(|d| d.range.start.line <= range.end.line && d.range.end.line >= range.start.line)
            .collect();
        Some((range, diagnostics))
    }

    pub(crate) fn request_code_actions(&mut self) {
        let i = self.active;
        let Some((range, diagnostics)) = self.code_action_target(i) else { return };
        self.lsp.local_actions = self.spelling_actions();
        let local = self.local_code_actions(i);
        self.lsp.local_actions.extend(local);
        self.lsp.actions_shown = false;
        let sent = self.request_for(i, "textDocument/codeAction", Pending::CodeActions, |_, td| {
            json!({ "textDocument": td, "range": range, "context": { "diagnostics": diagnostics, "triggerKind": 1 } })
        });
        self.lsp.actions_main_waiting = sent;
        // No server to ask: what's made here is all there is.
        if !sent {
            self.on_code_actions(Value::Null);
        }
    }

    /// Code actions made here for document `i` at its cursor: Java and C# members, C and
    /// C++ NULL checks.
    pub(crate) fn local_code_actions(&self, i: usize) -> Vec<lt::CodeActionOrCommand> {
        let Some(doc) = self.docs.get(i) else { return Vec::new() };
        let Some(path) = doc.path.as_deref() else { return Vec::new() };
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !matches!(ext.as_str(), "java" | "cs" | "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "hh") {
            return Vec::new();
        }
        let Some(uri) = convert::uri_from_path(path) else { return Vec::new() };
        let rope = doc.buffer.rope();
        let source = doc.text();
        let cursor = rope.char_to_byte(doc.buffer.primary().head.min(rope.len_chars()));
        let indent = doc.buffer.indent;
        let unit = if indent.use_tabs { "\t".to_owned() } else { " ".repeat(indent.size.max(1)) };
        let nullable = ext == "cs" && csharp_nullable(path, &source);
        let style = coiman_core::editor::generate::Style { unit: &unit, nl: "\n", nullable };
        coiman_core::editor::generate::actions(&ext, &source, cursor, style)
            .into_iter()
            .map(|a| {
                let edits = a
                    .edits
                    .iter()
                    .map(|e| {
                        let (s, t) = (rope.byte_to_char(e.start), rope.byte_to_char(e.end));
                        lt::TextEdit { range: convert::range_of(rope, s, t), new_text: e.text.clone() }
                    })
                    .collect();
                let kind = match a.kind {
                    coiman_core::editor::generate::Kind::Generate => lt::CodeActionKind::SOURCE,
                    coiman_core::editor::generate::Kind::QuickFix => lt::CodeActionKind::QUICKFIX,
                };
                lt::CodeActionOrCommand::CodeAction(lt::CodeAction {
                    title: a.title,
                    kind: Some(kind),
                    edit: Some(lt::WorkspaceEdit {
                        changes: Some(std::iter::once((uri.clone(), edits)).collect()),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
            })
            .collect()
    }

    /// The light bulb for document `i`, if the cursor is where the server said.
    pub(crate) fn bulb_at(&self, i: usize) -> Option<(usize, egui::Color32)> {
        let doc = self.docs.get(i)?;
        let line = doc.buffer.char_to_line(doc.buffer.primary().head);
        let ((uid, version, at, _), fix) = self.lsp.bulb?;
        (uid == doc.uid && version == doc.buffer.version() && at == line).then(|| {
            let color = if fix { egui::Color32::from_rgb(0xFF, 0xCC, 0x00) } else { egui::Color32::from_gray(0x99) };
            (line, color)
        })
    }

    /// Asks whether the cursor's line has actions, once it has stayed there a moment.
    pub(crate) fn pump_bulb(&mut self, ctx: &egui::Context) {
        let i = self.active;
        let Some(doc) = self.docs.get(i) else { return };
        let told = doc.path.as_deref().map(path_key).map_or(0, |k| {
            let pushed = self.lsp.diagnostics.get(&k).map_or(0, |(_, d)| d.len());
            pushed + self.lsp.pulled_diagnostics.get(&k).map_or(0, |(_, d)| d.len())
        });
        let key = (doc.uid, doc.buffer.version(), doc.buffer.char_to_line(doc.buffer.primary().head), told);
        if self.lsp.bulb_asked == Some(key) {
            return;
        }
        let now = ctx.input(|inp| inp.time);
        let since = match self.lsp.bulb_seen {
            Some((seen, since)) if seen == key => since,
            _ => {
                self.lsp.bulb_seen = Some((key, now));
                now
            }
        };
        let left = BULB_REST - (now - since);
        if left > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
            return;
        }
        self.lsp.bulb_asked = Some(key);
        // Actions made here light it too, a fix in yellow.
        let local = self.local_code_actions(i);
        self.lsp.bulb_local = (!local.is_empty()).then(|| {
            local.iter().any(
                |a| matches!(a, lt::CodeActionOrCommand::CodeAction(c) if c.kind == Some(lt::CodeActionKind::QUICKFIX)),
            )
        });
        if let Some(fix) = self.lsp.bulb_local {
            self.lsp.bulb = Some((key, fix));
        } else {
            self.lsp.bulb = None;
        }
        let Some(doc) = self.docs.get(i) else { return };
        // It isn't asked for, so a missing server has nothing to say about it.
        let offers = lsp_target(doc).is_some_and(|(p, _, k)| {
            self.lsp.clients.iter().any(|c| {
                serves(c, k, &p)
                    && c.is_ready()
                    && c.capabilities().is_some_and(|caps| {
                        !matches!(
                            caps.code_action_provider,
                            None | Some(lt::CodeActionProviderCapability::Simple(false))
                        )
                    })
            })
        });
        if !offers {
            return;
        }
        let Some((range, diagnostics)) = self.code_action_target(i) else { return };
        self.request_for(i, "textDocument/codeAction", Pending::Bulb { key }, |_, td| {
            json!({ "textDocument": td, "range": range, "context": { "diagnostics": diagnostics, "triggerKind": 2 } })
        });
    }

    fn on_bulb(&mut self, key: BulbKey, value: Value) {
        let actions: Vec<lt::CodeActionOrCommand> =
            serde_json::from_value::<Option<Vec<_>>>(value).ok().flatten().unwrap_or_default();
        let usable: Vec<&lt::CodeActionOrCommand> = actions
            .iter()
            .filter(|a| !matches!(a, lt::CodeActionOrCommand::CodeAction(c) if c.disabled.is_some()))
            .collect();
        if usable.is_empty() {
            self.lsp.bulb = self.lsp.bulb_local.map(|fix| (key, fix));
            return;
        }
        let fix = usable.iter().any(|a| match a {
            lt::CodeActionOrCommand::CodeAction(c) => {
                c.kind.as_ref().is_some_and(|k| k.as_str().starts_with("quickfix"))
                    || c.diagnostics.as_ref().is_some_and(|d| !d.is_empty())
                    || c.is_preferred == Some(true)
            }
            lt::CodeActionOrCommand::Command(_) => false,
        });
        self.lsp.bulb = Some((key, fix || self.lsp.bulb_local == Some(true)));
    }

    fn on_code_actions(&mut self, value: Value) {
        self.lsp.actions_main_waiting = false;
        self.lsp.actions_shown = true;
        let from_server = serde_json::from_value::<Option<Vec<_>>>(value)
            .ok()
            .flatten()
            .unwrap_or_default()
            .into_iter()
            .filter(|a| !matches!(a, lt::CodeActionOrCommand::CodeAction(c) if c.disabled.is_some()));
        // The server's own first: it knows the language better.
        let mut actions: Vec<lt::CodeActionOrCommand> = from_server.collect();
        let titles: std::collections::HashSet<String> = actions
            .iter()
            .map(|a| match a {
                lt::CodeActionOrCommand::Command(c) => c.title.clone(),
                lt::CodeActionOrCommand::CodeAction(c) => c.title.clone(),
            })
            .collect();
        for local in std::mem::take(&mut self.lsp.local_actions) {
            if let lt::CodeActionOrCommand::CodeAction(c) = &local
                && !titles.contains(&c.title)
            {
                actions.push(local);
            }
        }
        if actions.is_empty() {
            self.status = Some(t!("No code actions available").to_owned());
            return;
        }
        let titles = actions
            .iter()
            .map(|a| match a {
                lt::CodeActionOrCommand::Command(c) => c.title.clone(),
                lt::CodeActionOrCommand::CodeAction(c) => c.title.clone(),
            })
            .collect();
        self.lsp.code_actions = actions;
        self.palette.show_picker(PickerKind::CodeAction, titles, "", t!("Select a code action"));
    }

    pub(crate) fn pick_code_action(&mut self, title: &str) {
        let actions = std::mem::take(&mut self.lsp.code_actions);
        let Some(action) = actions.into_iter().find(|a| match a {
            lt::CodeActionOrCommand::Command(c) => c.title == title,
            lt::CodeActionOrCommand::CodeAction(c) => c.title == title,
        }) else {
            return;
        };
        let command = match action {
            lt::CodeActionOrCommand::Command(c) => Some(c),
            lt::CodeActionOrCommand::CodeAction(a) => {
                if let Some(edit) = &a.edit
                    && let Err(e) = self.apply_workspace_edit(edit)
                {
                    self.status = Some(t!("Code action failed: {e}", e = e));
                    return;
                }
                a.command
            }
        };
        if let Some(cmd) = command.filter(|c| !self.run_spelling_action(c)) {
            let args = cmd.arguments.unwrap_or_default();
            self.request_for(
                self.active,
                "workspace/executeCommand",
                Pending::Execute,
                |_, _| json!({ "command": cmd.command, "arguments": args }),
            );
        }
    }

    /// Asks the server to format document `i` (then save it, if `save`).
    /// Returns false if no server can format it.
    pub(crate) fn request_format(&mut self, ctx: &egui::Context, i: usize, save: bool) -> bool {
        let Some(doc) = self.docs.get(i) else { return false };
        let (uid, version) = (doc.uid, doc.buffer.version());
        let can_format = lsp_target(doc).is_some_and(|(p, _, k)| {
            self.lsp.clients.iter().any(|c| {
                serves(c, k, &p)
                    && c.capabilities()
                        .and_then(|caps| caps.document_formatting_provider.as_ref())
                        .is_some_and(|f| !matches!(f, lt::OneOf::Left(false)))
            })
        });
        if !can_format {
            return false;
        }
        let sent = self.request_for(i, "textDocument/formatting", Pending::Format { uid, version, save }, |doc, td| {
            let indent = doc.buffer.indent;
            json!({ "textDocument": td, "options": { "tabSize": indent.size, "insertSpaces": !indent.use_tabs } })
        });
        if sent && save {
            self.lsp.format_save = Some((uid, ctx.input(|inp| inp.time)));
        }
        sent
    }

    /// Format-on-save finished (or failed): apply the edits, then save.
    fn finish_format_save(&mut self, uid: u64, edits: Option<Vec<lt::TextEdit>>) {
        if self.lsp.format_save.map(|f| f.0) != Some(uid) {
            return; // Timed out and already saved.
        }
        self.lsp.format_save = None;
        let Some(i) = self.doc_index(uid) else { return };
        if let Some(edits) = edits {
            self.apply_text_edits(i, edits);
        }
        self.save_doc(i);
    }

    // ----- UI ------------------------------------------------------------------------

    /// Offer to install the active file's missing server (nothing is
    /// downloaded without a yes).
    pub(crate) fn lsp_offer_bar(&mut self, ui: &mut egui::Ui) {
        let Some((_, _, kind)) = self.docs.get(self.active).and_then(lsp_target) else { return };
        let Some(Setup::Missing { installer, note }) = self.lsp.setups.get(&kind) else { return };
        if self.restricted_folder().is_some() {
            return;
        }
        if self.lsp.offer_dismissed.contains(&kind) || !self.settings.lsp.ask_to_install {
            return;
        }
        let (installer, note) = (installer.clone(), note.clone());
        let (name, langs) = (kind.name(), kind.languages());
        let mut choice = None;
        egui::Frame::new().fill(theme::colors().hover_bg).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| match &installer {
                Some(installer) => {
                    ui.label(t!("{name} is not installed. It provides errors, completion, hover and go to definition for {langs}. Install it? This will {describe}.", name = name, langs = langs, describe = installer.describe()));
                    if ui.button(t!("Install")).clicked() {
                        choice = Some(0);
                    }
                    if ui.button(t!("Not Now")).clicked() {
                        choice = Some(1);
                    }
                    if ui.button(t!("Don't Ask Again")).clicked() {
                        choice = Some(2);
                    }
                }
                None => {
                    ui.label(t!("No language server for {langs} was found, so its language features are off. {note} Or set lsp.paths.{id} in settings.", langs = langs, note = note, id = kind.id()));
                    if ui.button(t!("OK")).clicked() {
                        choice = Some(1);
                    }
                }
            });
        });
        // The banner took the keyboard for its button: it goes back to the code.
        if choice.is_some()
            && let Some(doc) = self.docs.get_mut(self.active)
        {
            doc.request_focus = true;
        }
        match (choice, installer) {
            (Some(0), Some(installer)) => {
                let (tx, rx) = mpsc::channel();
                let wake = repaint(ui.ctx());
                std::thread::spawn(move || {
                    let _ = tx.send(servers::install(kind, &installer));
                    wake();
                });
                self.lsp.setups.insert(kind, Setup::Installing(rx));
            }
            (Some(2), _) => {
                self.lsp.offer_dismissed.insert(kind);
                let ctx = ui.ctx().clone();
                if let Err(e) = self.write_user_setting(&ctx, "lsp", "ask_to_install", "false") {
                    self.status = Some(e);
                }
            }
            (Some(_), _) => {
                self.lsp.offer_dismissed.insert(kind);
            }
            _ => {}
        }
    }

    /// The active file's server state for the status bar.
    pub(crate) fn lsp_status_text(&self) -> Option<String> {
        let (_, _, kind) = self.docs.get(self.active).and_then(lsp_target)?;
        if !self.settings.lsp.enabled {
            return None;
        }
        if self.restricted_folder().is_some() {
            return None;
        }
        let name = kind.name();
        let starting = || t!("{name}: starting", name = name);
        Some(match self.lsp.setups.get(&kind) {
            Some(Setup::Installing(_)) => format!("Installing {name}…"),
            Some(Setup::Missing { .. }) => t!("{name}: not installed", name = name),
            Some(Setup::Off) => t!("{name}: stopped", name = name),
            None | Some(Setup::Idle | Setup::Probing(_)) => starting(),
            Some(Setup::Ready(_)) => match self.lsp.progress.values().next() {
                Some((title, msg, _)) => {
                    // Messages can hold long paths; the window shows them whole.
                    let text = format!("{name}: {title} {msg}");
                    let cut: String = text.trim_end().chars().take(70).collect();
                    if cut.len() < text.trim_end().len() { format!("{cut}…") } else { cut }
                }
                None if self.lsp.clients.iter().any(|c| c.kind == kind && !c.is_ready()) => starting(),
                None => {
                    let status = self.lsp.clients.iter().find(|c| c.kind == kind).and_then(|c| c.status.as_ref());
                    // Outside any Cargo project, this is expected and not a failure.
                    let file = self.docs.get(self.active).and_then(|d| d.path.as_deref());
                    let loose_rust = file.is_some_and(|f| {
                        f.extension().is_some_and(|e| e == "rs")
                            && !f.ancestors().skip(1).any(|d| d.join("Cargo.toml").is_file())
                    });
                    match status.map(|s| s.health) {
                        Some(Health::Error | Health::Warning) if loose_rust => {
                            t!("{name}: no Cargo project here", name = name)
                        }
                        Some(Health::Error) => format!("{name}: error"),
                        Some(Health::Warning) => format!("{name}: warning"),
                        _ => name.to_owned(),
                    }
                }
            },
        })
    }

    /// Completion list and hover popups, drawn over everything.
    pub(crate) fn lsp_popups(&mut self, ctx: &egui::Context) {
        self.signature_popup(ctx);
        self.resolve_selected_completion();
        let active_uid = self.docs.get(self.active).map(|d| d.uid);
        let font = egui::FontId::monospace(self.font_size * 0.85);
        let mut accept = None;
        self.lsp.completion_rect = None;
        if let (Some(c), Some(rect)) = (&mut self.lsp.completion, self.lsp.cursor_rect)
            && Some(c.uid) == active_uid
            && !c.shown.is_empty()
        {
            let mut hovered = None;
            // Only twelve rows fit on screen at once; the rest of the list is
            // still drawn, so it can be reached by scrolling.
            let cap = self.settings.lsp.completion_max_rows.clamp(1, COMPLETION_ROWS * 10);
            let row_h = ctx.fonts_mut(|f| f.row_height(&font)) + 1.0;
            // A phone's keys stay clear of it.
            let room = self.phone_keys.above(ctx.content_rect());
            let visible = completion_visible_rows(c.shown.len(), cap).min(completion_rows_that_fit(rect, room, row_h));
            let gap = 0.0;
            let list_h = completion_list_height(visible, row_h, gap);
            let at = completion_anchor(rect, room, list_h + 6.0);
            let shown = egui::Area::new(egui::Id::unique("lsp_completion"))
                .order(egui::Order::Foreground)
                .fixed_pos(at)
                .constrain_to(room)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).fill(theme::colors().sidebar_bg).inner_margin(2.0).show(ui, |ui| {
                        // A phone held upright is narrower.
                        ui.set_width(COMPLETION_WIDTH.min(ctx.content_rect().width() - 16.0));
                        // The height must follow the rows shown now: a scroll
                        // area otherwise keeps the height of an earlier, shorter list.
                        let scroll = egui::ScrollArea::vertical().max_height(list_h).min_scrolled_height(list_h);
                        scroll.show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for (row, &idx) in c.shown.iter().take(cap).enumerate() {
                                let e = &c.entries[idx];
                                let selected = row == c.selected;
                                let (rect, resp) =
                                    ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), Sense::click());
                                if selected {
                                    ui.painter().rect_filled(rect, 2.0, theme::colors().selection);
                                    if c.scroll_to_selected {
                                        resp.scroll_to_me(Some(Align::Center));
                                    }
                                } else if resp.hovered() {
                                    ui.painter().rect_filled(rect, 2.0, theme::colors().hover_bg);
                                }
                                let deprecated = completion_deprecated(&e.item);
                                let (glyph, color) = lsp_ui::kind_glyph(e.item.kind);
                                let y = rect.center().y;
                                let p = ui.painter();
                                let ring = font.size * 1.15;
                                let at = rect.left_center() + egui::vec2(4.0 + ring / 2.0, 0.0);
                                // An emoji is its own picture.
                                let pictured = e.item.filter_text.as_deref().is_some_and(|t| t.starts_with(':'))
                                    && e.item.kind.is_none();
                                match lsp_ui::completion_color(&e.item) {
                                    _ if pictured => {}
                                    Some(swatch) => {
                                        p.circle_filled(at, ring * 0.46, swatch);
                                    }
                                    None => crate::ui::icons::paint_ring(
                                        p,
                                        egui::Rect::from_center_size(at, egui::Vec2::splat(ring)),
                                        glyph,
                                        color,
                                    ),
                                }
                                let label_color =
                                    if deprecated { theme::colors().text_dim } else { theme::colors().text };
                                let label_pos = egui::pos2(rect.left() + if pictured { 4.0 } else { 24.0 }, y);
                                p.text(label_pos, egui::Align2::LEFT_CENTER, &e.label, font.clone(), label_color);
                                if deprecated {
                                    let width =
                                        p.layout_no_wrap(e.label.clone(), font.clone(), label_color).rect.width();
                                    p.line_segment(
                                        [label_pos, label_pos + egui::vec2(width, 0.0)],
                                        egui::Stroke::new(1.0, label_color),
                                    );
                                }
                                let small = egui::FontId::proportional(self.font_size * 0.74);
                                let label_w = p.layout_no_wrap(e.label.clone(), font.clone(), label_color).rect.width();
                                let after_label = label_pos.x + label_w + 4.0;
                                let extra = e.item.label_details.as_ref();
                                let extra = |f: fn(&lt::CompletionItemLabelDetails) -> Option<&String>| {
                                    extra.and_then(f).map(String::as_str).unwrap_or_default()
                                };
                                let parameters = extra(|d| d.detail.as_ref());
                                let description = extra(|d| d.description.as_ref());
                                // What the right edge says isn't said twice.
                                let middle = match (parameters == e.detail, description == e.detail) {
                                    (true, true) => String::new(),
                                    (true, false) => description.to_owned(),
                                    (false, true) => parameters.to_owned(),
                                    (false, false) => format!("{parameters} {description}").trim().to_owned(),
                                };
                                // The right edge gets what the label leaves, and up to half the row; the
                                // parameters the rest. What doesn't fit ends in an ellipsis.
                                let dim = theme::colors().text_dim;
                                let free = (rect.right() - 6.0 - after_label).max(0.0);
                                let most = if middle.is_empty() { free } else { free.min(rect.width() * 0.5) };
                                let right = one_line(p, &e.detail, &small, dim, most);
                                let right_w = right.as_ref().map_or(0.0, |g| g.rect.width() + 6.0);
                                if let Some(g) = right {
                                    p.galley(
                                        egui::pos2(rect.right() - 6.0 - g.rect.width(), y - g.rect.height() / 2.0),
                                        g,
                                        dim,
                                    );
                                }
                                if let Some(g) = one_line(p, &middle, &small, dim, free - right_w) {
                                    p.galley(egui::pos2(after_label, y - g.rect.height() / 2.0), g, dim);
                                }
                                if resp.hovered() && c.selected != row {
                                    hovered = Some(row);
                                }
                                if resp.clicked() {
                                    c.selected_label = Some(e.item.label.clone());
                                    accept = Some(row);
                                }
                            }
                        });
                        if let Some(row) = hovered {
                            c.selected = row;
                            c.selected_label = c.shown.get(row).map(|&idx| c.entries[idx].item.label.clone());
                        }
                        c.scroll_to_selected = false;
                    });
                });
            self.lsp.completion_rect = Some(shown.response.rect);
            // The picked entry's signature and docs beside the list, as VS Code shows them.
            if let Some(entry) = c.shown.get(c.selected).map(|&idx| &c.entries[idx]) {
                let docs = match &entry.item.documentation {
                    Some(lt::Documentation::String(s)) => s.clone(),
                    Some(lt::Documentation::MarkupContent(m)) => m.value.clone(),
                    None => String::new(),
                };
                let label_detail = entry.item.label_details.as_ref().and_then(|d| d.detail.as_deref()).unwrap_or("");
                let label_description =
                    entry.item.label_details.as_ref().and_then(|d| d.description.as_deref()).unwrap_or("");
                let detail = entry.item.detail.clone().unwrap_or_default();
                let says_more = !docs.trim().is_empty()
                    || !detail.trim().is_empty()
                    || !label_detail.is_empty()
                    || !label_description.is_empty();
                'docs: {
                    if !says_more {
                        break 'docs;
                    }
                    // Right of the list if there's room, else left of it, else under it.
                    const DOCS_W: f32 = 396.0;
                    let list = shown.response.rect;
                    let screen = ctx.content_rect();
                    let top_left = egui::Align2::LEFT_TOP;
                    let (at, pivot, docs_h) = if list.right() + 4.0 + DOCS_W <= screen.right() {
                        (list.right_top() + egui::vec2(4.0, 0.0), top_left, 300.0)
                    } else if list.left() - 4.0 - DOCS_W >= screen.left() {
                        (list.left_top() - egui::vec2(4.0 + DOCS_W, 0.0), top_left, 300.0)
                    } else {
                        // Under the list and the line, or over both: the side with more room.
                        let (over, under) = (list.top().min(rect.top()) - 4.0, list.bottom().max(rect.bottom()) + 4.0);
                        let (above, below) = (over - room.top(), room.bottom() - under);
                        if below >= above {
                            (egui::pos2(list.left(), under), top_left, below - 20.0)
                        } else {
                            (egui::pos2(list.left(), over), egui::Align2::LEFT_BOTTOM, above - 20.0)
                        }
                    };
                    let code_size = self.font_size * 0.95;
                    // No room for one line: the list alone.
                    if docs_h < row_h {
                        break 'docs;
                    }
                    egui::Area::new(egui::Id::unique("lsp_completion_docs"))
                        .order(egui::Order::Foreground)
                        .pivot(pivot)
                        .fixed_pos(at)
                        .constrain(true)
                        .show(ctx, |ui| {
                            egui::Frame::popup(ui.style()).fill(theme::colors().sidebar_bg).inner_margin(8.0).show(
                                ui,
                                |ui| {
                                    ui.set_max_width(380.0_f32.min(screen.width() - 28.0));
                                    egui::ScrollArea::vertical()
                                        .id_salt("lsp_completion_docs_scroll")
                                        .max_height(docs_h.clamp(0.0, 300.0))
                                        .show(ui, |ui| {
                                            if !detail.trim().is_empty() {
                                                ui.label(RichText::new(&detail).monospace().size(code_size));
                                            } else if !label_detail.trim().is_empty()
                                                || !label_description.trim().is_empty()
                                            {
                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new(label_detail).monospace().size(code_size));
                                                    if !label_description.trim().is_empty() {
                                                        ui.label(
                                                            RichText::new(label_description)
                                                                .size(code_size)
                                                                .color(theme::colors().text_dim),
                                                        );
                                                    }
                                                });
                                            }
                                            if ((detail.trim().is_empty()
                                                && (!label_detail.trim().is_empty()
                                                    || !label_description.trim().is_empty()))
                                                || !detail.trim().is_empty())
                                                && !docs.trim().is_empty()
                                            {
                                                ui.separator();
                                            }
                                            lsp_ui::markdown(ui, &docs, code_size);
                                        });
                                },
                            );
                        });
                }
            }
        }
        if let Some(row) = accept {
            if let Some(c) = &mut self.lsp.completion {
                c.selected = row.min(
                    c.shown
                        .len()
                        .saturating_sub(1)
                        .min(self.settings.lsp.completion_max_rows.clamp(1, COMPLETION_ROWS * 10) - 1),
                );
                c.selected_label = c.shown.get(c.selected).map(|&idx| c.entries[idx].item.label.clone());
            }
            self.accept_completion();
            // The click took focus from the editor: typing goes on there.
            if let Some(doc) = self.docs.get_mut(self.active) {
                doc.request_focus = true;
            }
        }

        let code_size = self.font_size * 0.95;
        if let Some(h) = &mut self.lsp.hover
            && Some(h.uid) == active_uid
        {
            let resp = egui::Area::new(egui::Id::unique("lsp_hover"))
                .order(egui::Order::Foreground)
                .fixed_pos(h.anchor + egui::vec2(0.0, 14.0))
                .constrain(true)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).fill(theme::colors().sidebar_bg).inner_margin(8.0).show(ui, |ui| {
                        ui.set_max_width(560.0_f32.min(ctx.content_rect().width() - 28.0));
                        // Its own scroll state: the last hover's size would clip this one.
                        let salt = ("lsp_hover_scroll", h.uid, h.pos);
                        egui::ScrollArea::vertical().id_salt(salt).max_height(320.0).show(ui, |ui| {
                            for (sev, msg) in &h.problems {
                                ui.horizontal_wrapped(|ui| {
                                    lsp_ui::severity_icon(ui, *sev, severity_color(*sev));
                                    ui.label(msg);
                                });
                            }
                            if !h.problems.is_empty() && !h.markdown.trim().is_empty() {
                                ui.separator();
                            }
                            lsp_ui::markdown(ui, &h.markdown, code_size);
                        });
                    });
                });
            // A new or resized popup needs another frame to lay out fully.
            if h.rect != Some(resp.response.rect) {
                ctx.request_repaint();
            }
            h.rect = Some(resp.response.rect);
        }
    }

    /// The Problems panel: every diagnostic, grouped by file.
    pub(crate) fn problems_panel(&mut self, ui: &mut egui::Ui) {
        self.every_file_bar(ui);
        let problems = self.sorted_problems();
        if problems.is_empty() {
            ui.label(
                RichText::new(t!("No problems have been detected in the workspace.")).color(theme::colors().text_dim),
            );
            return;
        }
        // A row naming each file, above its problems.
        let mut rows: Vec<(bool, &(PathBuf, lt::Diagnostic))> = Vec::with_capacity(problems.len());
        for (i, problem) in problems.iter().enumerate() {
            if i == 0 || problems[i - 1].0 != problem.0 {
                rows.push((true, problem));
            }
            rows.push((false, problem));
        }
        let mut jump = None;
        let height = ui.spacing().interact_size.y.max(ui.text_style_height(&egui::TextStyle::Body));
        // Only the rows in view are drawn: a whole project can have thousands.
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, height, rows.len(), |ui, seen| {
            for (is_file, (path, d)) in &rows[seen] {
                if *is_file {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let root = self.explorer.root.as_deref();
                    let dir = path.parent().map(|p| root.and_then(|r| p.strip_prefix(r).ok()).unwrap_or(p));
                    let dir = dir.map(|p| p.display().to_string()).unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).strong());
                        ui.add(egui::Label::new(RichText::new(dir).small().color(theme::colors().text_dim)).truncate());
                    });
                    continue;
                }
                let source = match (&d.source, &d.code) {
                    (Some(s), Some(lt::NumberOrString::String(c))) => format!("{s}({c})"),
                    (Some(s), Some(lt::NumberOrString::Number(c))) => format!("{s}({c})"),
                    (Some(s), None) => s.clone(),
                    _ => String::new(),
                };
                let resp = ui
                    .horizontal(|ui| {
                        ui.add_space(14.0);
                        let sev = severity_of(d);
                        lsp_ui::severity_icon(ui, sev, severity_color(sev));
                        let msg = d.message.lines().next().unwrap_or_default();
                        if self.upright {
                            let at = format!("{}:{}", d.range.start.line + 1, d.range.start.character + 1);
                            ui.label(RichText::new(at).small().color(theme::colors().text_dim));
                            return ui.add(egui::Label::new(msg).sense(Sense::click()).truncate());
                        }
                        let r = ui.add(egui::Label::new(msg).sense(Sense::click()).truncate());
                        ui.label(
                            RichText::new(t!(
                                "{source}  [Ln {line}, Col {col}]",
                                source = source,
                                line = d.range.start.line + 1,
                                col = d.range.start.character + 1
                            ))
                            .small()
                            .color(theme::colors().text_dim),
                        );
                        r
                    })
                    .inner;
                if resp.clicked() {
                    jump = Some((path.clone(), d.range));
                }
            }
        });
        if let Some((path, range)) = jump {
            self.jump_to(&path, range, true);
        }
    }

    /// The References panel: results of Find References / multiple definitions.
    pub(crate) fn references_panel(&mut self, ui: &mut egui::Ui) {
        if self.hierarchy_panel(ui) {
            return;
        }
        let mut jump = None;
        ui.label(RichText::new(&self.lsp.locations_title).strong());
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if self.lsp.locations.is_empty() {
                ui.label(
                    RichText::new(t!("Use Go to References (Shift+F12) to list where a symbol is used."))
                        .color(theme::colors().text_dim),
                );
            }
            let mut last_file: Option<&Path> = None;
            for item in &self.lsp.locations {
                if last_file != Some(item.path.as_path()) {
                    last_file = Some(&item.path);
                    let name = item.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let dir = item.path.parent().map(|p| p.display().to_string()).unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).strong());
                        ui.label(RichText::new(dir).small().color(theme::colors().text_dim));
                    });
                }
                let resp = ui
                    .horizontal(|ui| {
                        ui.add_space(14.0);
                        ui.label(
                            RichText::new(format!("{}", item.range.start.line + 1))
                                .small()
                                .color(theme::colors().text_dim),
                        );
                        ui.add(
                            egui::Label::new(RichText::new(&item.preview).monospace()).sense(Sense::click()).truncate(),
                        )
                    })
                    .inner;
                if resp.clicked() {
                    jump = Some((item.path.clone(), item.range));
                }
            }
        });
        if let Some((path, range)) = jump {
            self.go_to_location(&path, range, true);
        }
    }

    pub(crate) fn problems_tab_label(&self) -> String {
        let (e, w) = self.problem_counts();
        if e + w == 0 { t!("Problems").to_owned() } else { format!("{} {}", t!("Problems"), e + w) }
    }
}

/// Whether nullable reference types are on for a C# file: `#nullable enable` in it, or
/// `<Nullable>enable</Nullable>` in the nearest project file.
fn csharp_nullable(path: &Path, source: &str) -> bool {
    if source.contains("#nullable enable") {
        return true;
    }
    path.ancestors()
        .skip(1)
        .take(8)
        .find_map(|dir| {
            let project = std::fs::read_dir(dir)
                .ok()?
                .filter_map(Result::ok)
                .map(|e| e.path())
                .find(|p| p.extension().is_some_and(|x| x == "csproj"))?;
            Some(std::fs::read_to_string(project).is_ok_and(|t| t.contains("<Nullable>enable</Nullable>")))
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A language no server knows (HolyC): completion from the file's words, and Go to
    /// Definition to the line in another file of the project that declares the name.
    #[test]
    fn a_language_without_a_server_gets_coimans_own_service() {
        let ctx = egui::Context::default();
        let root = std::env::temp_dir().join(format!("coiman-own-service-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("shapes.hc"), "U0 Draw()\n{\n}\nF64 AreaOf(F64 r)\n{\n}\n").unwrap();
        let main = root.join("main.hc");
        std::fs::write(&main, "U0 Main()\n{\n  F64 total = AreaOf(2.0) + AreaOf(3.0);\n  Ar\n}\n").unwrap();
        let mut app = CodeApp::new(None, &ctx);
        app.explorer.root = Some(root.clone());
        app.docs.clear();
        app.docs.push(Document::open(&main).unwrap());
        app.active = 0;
        let text = app.docs[0].buffer.rope().to_string();
        let after_ar = text.find("  Ar").unwrap() + 4;
        app.docs[0].buffer.set_selections(vec![coiman_core::editor::buffer::Selection::cursor(after_ar)], 0);

        app.request_completion(None);
        let labels: Vec<String> = app
            .lsp
            .completion
            .as_ref()
            .map(|c| c.entries.iter().map(|e| e.label.clone()).collect())
            .unwrap_or_default();
        assert_eq!(labels, ["AreaOf"], "the file's own words");

        let on_call = text.find("AreaOf").unwrap() + 2;
        app.request_locations("textDocument/definition", t!("Definitions"), Some(on_call));
        let open = app.docs[app.active].path.clone().unwrap();
        assert_eq!(open.file_name().unwrap(), "shapes.hc", "{:?}", app.status);
        assert_eq!(app.docs[app.active].buffer.primary().head, app.docs[app.active].buffer.rope().line_to_char(3) + 4);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A Vue or Svelte component: its markup's suggestions in a tag, and the file's own words
    /// in its script, where the markup has none.
    #[test]
    fn components_get_tags_attributes_and_their_own_words() {
        let ctx = egui::Context::default();
        let root = std::env::temp_dir().join(format!("coiman-components-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut app = CodeApp::new(None, &ctx);
        app.explorer.root = Some(root.clone());
        // `|` is the cursor, after the last of `typed` (or on Ctrl+Space, when that's empty).
        // A server set for a language in the user's `languages.toml`, running or not, is left to
        // offer words while typing; Ctrl+Space offers them either way.
        let no_server = |name: &str| language_id(name.rsplit('.').next().unwrap()).is_none();
        let mut offered = |name: &str, text: &str, typed: &str| -> Vec<String> {
            let path = root.join(name);
            let cursor = text.find('|').unwrap();
            std::fs::write(&path, text.replacen('|', "", 1)).unwrap();
            app.docs.clear();
            app.docs.push(Document::open(&path).unwrap());
            app.active = 0;
            app.lsp.completion = None;
            app.docs[0].buffer.set_selections(vec![coiman_core::editor::buffer::Selection::cursor(cursor)], 0);
            if typed.is_empty() {
                app.request_completion(None);
            } else {
                app.completion_after_typing(typed, true);
            }
            app.lsp.completion.iter().flat_map(|c| c.entries.iter().map(|e| e.label.clone())).collect()
        };
        let has = |labels: &[String], label: &str| labels.iter().any(|l| l == label);
        for typed in ["", "i"] {
            assert!(has(&offered("a.vue", "<template>\n  <div v-i|\n</template>\n", typed), "v-if"));
            assert!(has(&offered("a.vue", "<template>\n  <button @cl|\n</template>\n", typed), "@click"));
            assert!(has(&offered("a.vue", "<template>\n  <tran|\n</template>\n", typed), "transition"));
            let svelte = offered("a.svelte", "{#if ok}\n  <input ty|\n{/if}\n", typed);
            assert!(has(&svelte, "type") && !has(&svelte, "v-if"), "{svelte:?}");
            let script = "<script>\nlet total = 1;\ntot|\n</script>\n";
            for name in ["a.vue", "a.svelte"].into_iter().filter(|n| typed.is_empty() || no_server(n)) {
                assert_eq!(offered(name, script, typed), ["total"], "{name}, typed {typed:?}");
            }
            // A page's script is the HTML server's, so nothing is offered there.
            assert!(offered("a.html", script, typed).is_empty());
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn twelve_rows_show_at_once_and_the_rest_stay_scrollable() {
        assert_eq!(completion_visible_rows(120, 120), COMPLETION_ROWS);
        assert_eq!(completion_visible_rows(4, 120), 4);
        assert_eq!(completion_visible_rows(40, 4), 4);
        let height = completion_list_height(COMPLETION_ROWS, 20.0, 4.0);
        assert_eq!(height, 12.0 * 24.0 - 4.0);
    }

    #[test]
    fn a_long_completion_list_stays_narrow_and_scrolls() {
        let ctx = egui::Context::default();
        let root = std::env::temp_dir().join(format!("coiman-completion-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("main.js");
        std::fs::write(&path, "cons").unwrap();
        let mut doc = Document::open(&path).unwrap();
        doc.uid = 1;
        let entries = (0..100)
            .map(|i| {
                let label = format!("item{i:03}");
                CompletionEntry {
                    label: label.clone(),
                    detail: String::new(),
                    item: lt::CompletionItem::new_simple(label, String::new()),
                    resolved: false,
                    companion: false,
                }
            })
            .collect();
        let mut app = CodeApp::new(None, &ctx);
        app.docs.clear();
        app.docs.push(doc);
        app.active = 0;
        app.lsp.completion = Some(Completion {
            uid: 1,
            start: 0,
            entries,
            shown: (0..100).collect(),
            selected: 0,
            incomplete: false,
            waiting: false,
            filtered_for: (u64::MAX, 0),
            scroll_to_selected: false,
            docs_asked: None,
            selected_label: None,
            requested: None,
            triggered: false,
            resolved: HashMap::new(),
        });
        app.lsp.cursor_rect = Some(Rect::from_min_size(Pos2::new(100.0, 300.0), egui::vec2(2.0, 20.0)));
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 800.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(raw, |_ui| app.lsp_popups(&ctx));
        output.textures_delta.clear();
        let rect =
            ctx.memory(|m| m.area_rect(egui::Id::unique("lsp_completion"))).expect("the completion list was drawn");
        assert!(rect.width() > 340.0 && rect.width() < 400.0, "the list is wider than before: {rect:?}");
        assert!(rect.height() < 300.0, "twelve small rows fit before scrolling: {rect:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn completion_shows_below_the_line_until_there_is_no_room() {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0));
        let cursor = Rect::from_min_size(Pos2::new(100.0, 300.0), egui::vec2(2.0, 20.0));
        let at = completion_anchor(cursor, screen, 200.0);
        assert_eq!(at, cursor.left_bottom() + egui::vec2(0.0, 2.0));

        let near_bottom = Rect::from_min_size(Pos2::new(100.0, 500.0), egui::vec2(2.0, 20.0));
        let at = completion_anchor(near_bottom, screen, 200.0);
        assert_eq!(at.y, near_bottom.top() - 202.0);
        assert_eq!(at.x, near_bottom.left());
    }

    #[test]
    fn completion_keeps_clear_of_a_phones_keys() {
        // A phone's page with its keys up: the list has the rows that fit on the roomier side.
        let room = Rect::from_min_max(Pos2::new(0.0, 40.0), Pos2::new(411.0, 510.0));
        for top in [60.0, 200.0, 350.0, 480.0] {
            let cursor = Rect::from_min_size(Pos2::new(100.0, top), egui::vec2(2.0, 20.0));
            let rows = completion_visible_rows(100, 100).min(completion_rows_that_fit(cursor, room, 20.0));
            let height = completion_list_height(rows, 20.0, 0.0) + 6.0;
            let at = completion_anchor(cursor, room, height);
            let list = Rect::from_min_size(at, egui::vec2(380.0, height));
            assert!(list.top() >= room.top() && list.bottom() <= room.bottom(), "{top}: {list:?}");
            assert!(!list.y_range().contains(cursor.center().y), "{top}: {list:?}");
            assert!(rows >= 8, "{top}: {rows}");
        }
    }

    #[test]
    fn completion_deprecated_reads_the_tag_and_legacy_flag() {
        let mut item = lt::CompletionItem::new_simple("old".to_owned(), String::new());
        assert!(!completion_deprecated(&item));
        item.deprecated = Some(true);
        assert!(completion_deprecated(&item));
        item.deprecated = None;
        item.tags = Some(vec![lt::CompletionItemTag::DEPRECATED]);
        assert!(completion_deprecated(&item));
    }

    #[test]
    fn a_completion_answer_is_used_only_for_the_request_it_was_asked_for() {
        let root = std::env::temp_dir().join(format!("coiman-completion-answer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("main.js");
        std::fs::write(&path, "cons").unwrap();
        let mut doc = Document::open(&path).unwrap();
        doc.uid = 1;
        doc.buffer.set_single(crate::buffer::Selection::cursor(4));

        let ctx = egui::Context::default();
        let mut app = CodeApp::new(None, &ctx);
        app.docs.clear();
        app.docs.push(doc);
        app.active = 0;
        app.lsp.completion = Some(Completion {
            uid: 1,
            start: 0,
            entries: Vec::new(),
            shown: Vec::new(),
            selected: 0,
            incomplete: false,
            waiting: true,
            filtered_for: (u64::MAX, 0),
            scroll_to_selected: true,
            docs_asked: None,
            selected_label: None,
            requested: Some(7),
            triggered: false,
            resolved: HashMap::new(),
        });

        let asked = CompletionRequest { id: 7, version: 0, head: 4, trigger: None };
        app.on_completion(1, asked, false, json!([{ "label": "console" }]));
        let list = app.lsp.completion.as_ref().expect("the answer fills the open list");
        assert!(list.entries.iter().any(|e| e.label == "console"));
        assert!(!list.shown.is_empty(), "the typed prefix must match the answer");
        assert!(!list.waiting);

        // An answer to an older request must not replace the list.
        app.lsp.completion.as_mut().unwrap().requested = Some(8);
        app.on_completion(1, asked, false, json!([{ "label": "conflict" }]));
        let list = app.lsp.completion.as_ref().expect("the newer list stays");
        assert!(list.entries.iter().any(|e| e.label == "console"));
        assert!(!list.entries.iter().any(|e| e.label == "conflict"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_commit_character_leaves_the_caret_after_it() {
        let root = std::env::temp_dir().join(format!("coiman-completion-commit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("main.js");
        std::fs::write(&path, "cons").unwrap();
        let mut doc = Document::open(&path).unwrap();
        doc.uid = 1;
        doc.buffer.set_single(crate::buffer::Selection::cursor(4));
        let mut item = lt::CompletionItem::new_simple("console".to_owned(), String::new());
        item.commit_characters = Some(vec![".".to_owned()]);
        let mut app = CodeApp::new(None, &egui::Context::default());
        app.docs.clear();
        app.docs.push(doc);
        app.active = 0;
        app.lsp.completion = Some(Completion {
            uid: 1,
            start: 0,
            entries: vec![CompletionEntry {
                label: "console".to_owned(),
                detail: String::new(),
                item,
                resolved: false,
                companion: false,
            }],
            shown: vec![0],
            selected: 0,
            incomplete: false,
            waiting: false,
            filtered_for: (u64::MAX, 0),
            scroll_to_selected: false,
            docs_asked: None,
            selected_label: None,
            requested: None,
            triggered: false,
            resolved: HashMap::new(),
        });
        app.accept_completion_with_commit(Some(".".to_owned()));
        assert_eq!(app.docs[0].text(), "console.");
        assert_eq!(app.docs[0].buffer.primary().head, 8);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_colon_in_prose_offers_emojis() {
        let ctx = egui::Context::default();
        let root = std::env::temp_dir().join(format!("coiman-colon-emoji-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut app = CodeApp::new(None, &ctx);
        let typed = |app: &mut CodeApp, name: &str, text: &str| {
            let path = root.join(name);
            std::fs::write(&path, text).unwrap();
            app.docs.clear();
            app.docs.push(Document::open(&path).unwrap());
            app.active = 0;
            app.lsp.completion = None;
            app.docs[0].buffer.set_single(crate::buffer::Selection::cursor(text.chars().count()));
            app.completion_after_typing(&text[text.len() - 1..], true);
            app.lsp.completion.is_some()
        };
        assert!(typed(&mut app, "a.md", "Olá :rocke"));
        app.accept_completion();
        assert_eq!(app.docs[0].buffer.rope().to_string(), "Olá 🚀");
        assert!(typed(&mut app, "a.txt", ":portugal"));
        app.accept_completion();
        assert_eq!(app.docs[0].buffer.rope().to_string(), "🇵🇹");
        assert!(!typed(&mut app, "a.txt", "see:rocke"));
        assert!(!typed(&mut app, "a.txt", ":qqqq"));
        assert!(!typed(&mut app, "a.zzz", " :rocke"), "not in code");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn typing_while_completion_is_empty_requests_again() {
        let root = std::env::temp_dir().join(format!("coiman-completion-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("main.js");
        std::fs::write(&path, "cons").unwrap();
        let mut doc = Document::open(&path).unwrap();
        doc.uid = 1;
        doc.buffer.set_single(crate::buffer::Selection::cursor(4));

        let ctx = egui::Context::default();
        let mut app = CodeApp::new(None, &ctx);
        app.docs.clear();
        app.docs.push(doc);
        app.active = 0;
        app.lsp.completion = Some(Completion {
            uid: 1,
            start: 0,
            entries: Vec::new(),
            shown: Vec::new(),
            selected: 0,
            incomplete: false,
            waiting: true,
            filtered_for: (u64::MAX, 0),
            scroll_to_selected: true,
            docs_asked: None,
            selected_label: None,
            requested: None,
            triggered: false,
            resolved: HashMap::new(),
        });

        // No server is running in the fixture, so this exercises the request path without
        // doing transport: an empty/loading list must be refreshed as the word grows.
        app.completion_after_typing("s", true);
        let completion = app.lsp.completion.as_ref().expect("the loading list stays open while waiting for items");
        assert!(completion.waiting);
        assert!(completion.entries.is_empty());

        let _ = std::fs::remove_dir_all(&root);
    }
}
