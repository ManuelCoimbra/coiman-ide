//! Problems and suggestions. They come from the language servers that Coiman uses too, with the client of `coiman-core`. All
//! that needs the whole text, as the servers do, is done in a thread of its own, so that no key waits for it: the text is
//! sent, what comes back is read, and the words of files without a server are found there.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use coiman_core::editor::buffer::Buffer;
use coiman_core::editor::changed::changed;
use coiman_core::editor::document::Document;
use coiman_core::language::lsp::servers::{self, Found, Launch, ServerKind};
use coiman_core::language::lsp::types as lt;
use coiman_core::language::lsp::{Client, Event, convert, language_id, suggest, wait_for_stopped};
use coiman_core::language::own_service;
use coiman_core::project::trust;
use ropey::Rope;
use serde_json::{Value, json};

/// How long a change waits for the next one before the server gets it. A request does not wait.
const QUIET: Duration = Duration::from_millis(60);
/// A server that stops so often within a minute stays off.
const STOPS: usize = 3;
/// As many suggestions as Coiman shows at most.
const SHOWN: usize = 120;
/// As many words as Coiman offers of a file without a server.
const WORDS: usize = 60;

/// What there is to say about the server of a file. The numbers are the same in `src/engine.cm`.
pub mod state {
    /// None is known for this kind of file, or servers are off.
    pub const NONE: i32 = 0;
    pub const STARTING: i32 = 1;
    pub const READY: i32 = 2;
    /// It runs code of the project, and nobody said yet that this may be.
    pub const UNTRUSTED: i32 = 3;
    pub const MISSING: i32 = 4;
    pub const STOPPED: i32 = 5;
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Server {
    pub state: i32,
    /// What it does at the moment, what is missing, or the folder that is not trusted.
    pub line: String,
    /// The characters after which it has suggestions.
    pub triggers: String,
    /// Whether it tells more about a suggestion when it is asked.
    pub resolves: bool,
}

/// A problem in the text. The places count characters.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub start: usize,
    pub end: usize,
    /// 1 error, 2 warning, 3 information.
    pub severity: u8,
    pub message: String,
}

pub enum Ask {
    /// Turns the servers on. `commands` has those that are not where they usually are.
    Serve {
        folder: PathBuf,
        commands: HashMap<String, String>,
        guard: bool,
    },
    Text {
        id: usize,
        path: PathBuf,
        rope: Rope,
    },
    Close(usize),
    Saved(usize),
    Suggest {
        id: usize,
        number: u64,
        pos: usize,
        trigger: Option<char>,
    },
    Words {
        id: usize,
        number: u64,
        rope: Rope,
        prefix: String,
    },
    /// Fills in a suggestion. `line_start` is there if it was taken already, and is where its line starts.
    Resolve {
        id: usize,
        item: Box<lt::CompletionItem>,
        line_start: Option<usize>,
    },
    Run {
        id: usize,
        command: lt::Command,
    },
    Trust(usize),
    /// A server wrote something.
    Look,
    End,
}

pub enum Told {
    Server { id: usize, server: Server },
    Problems { id: usize, rope: Rope, all: Vec<Problem> },
    Suggested { id: usize, number: u64, items: Vec<lt::CompletionItem>, incomplete: bool },
    Resolved { id: usize, item: Box<lt::CompletionItem>, line_start: Option<usize> },
    Error(String),
}

/// The thread, as the engine sees it.
pub struct Language {
    pub ask: Sender<Ask>,
    pub told: Receiver<Told>,
    ended: Receiver<()>,
}

impl Language {
    pub fn spawn(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let (ask, asks) = channel();
        let (tell, told) = channel();
        let (end, ended) = channel();
        let look = ask.clone();
        std::thread::spawn(move || {
            let mut w = Worker {
                serve: None,
                kinds: HashMap::new(),
                running: Vec::new(),
                texts: HashMap::new(),
                tell,
                look,
                wake: Arc::new(wake),
            };
            w.run(&asks);
            drop(w);
            // The servers are programs of their own, and would go on without this.
            wait_for_stopped();
            let _ = end.send(());
        });
        Self { ask, told, ended }
    }
}

impl Drop for Language {
    fn drop(&mut self) {
        let _ = self.ask.send(Ask::End);
        let _ = self.ended.recv_timeout(Duration::from_secs(2));
    }
}

struct Serve {
    folder: PathBuf,
    commands: HashMap<String, String>,
    guard: bool,
}

enum Setup {
    Ready(Launch),
    Missing(String),
    Stopped(String),
}

/// What a request was for.
enum For {
    Problems(usize),
    Suggest(usize, u64),
    Resolve(usize, Option<usize>),
    Nothing,
}

struct Running {
    client: Client,
    asked: HashMap<i64, For>,
    /// What it works on: names by their token, and how far it is.
    work: Vec<(String, String, String)>,
}

struct Text {
    path: PathBuf,
    kind: ServerKind,
    language: &'static str,
    rope: Rope,
    /// The text that the server has, and since when it is another one.
    sent: Option<Rope>,
    since: Option<Instant>,
    /// Some servers tell about problems themselves, and some when they are asked. Some do both, about different ones.
    pushed: Vec<lt::Diagnostic>,
    pulled: Vec<lt::Diagnostic>,
    server: Server,
}

struct Worker {
    serve: Option<Serve>,
    kinds: HashMap<ServerKind, (Option<Setup>, Vec<Instant>)>,
    running: Vec<Running>,
    texts: HashMap<usize, Text>,
    tell: Sender<Told>,
    look: Sender<Ask>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

/// The language and the kind of server of a file, if there is one.
pub fn served(doc: &Document) -> Option<(&'static str, ServerKind)> {
    if doc.large || doc.buffer.read_only || doc.path.is_none() {
        return None;
    }
    let language = language_id(&doc.extension())?;
    Some((language, ServerKind::for_language(language)?))
}

fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) { a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase() } else { a == b }
}

impl Worker {
    fn run(&mut self, asks: &Receiver<Ask>) {
        loop {
            let wait = self.texts.values().filter_map(|t| t.since).min();
            let first = match wait {
                Some(since) => match asks.recv_timeout((since + QUIET).saturating_duration_since(Instant::now())) {
                    Ok(ask) => Some(ask),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                None => match asks.recv() {
                    Ok(ask) => Some(ask),
                    Err(_) => return,
                },
            };
            // Of several requests for suggestions only the last one is still wanted.
            let mut wanted = HashMap::new();
            let mut words = HashMap::new();
            for ask in first.into_iter().chain(asks.try_iter()) {
                match ask {
                    Ask::End => return,
                    Ask::Suggest { id, number, pos, trigger } => drop(wanted.insert(id, (number, pos, trigger))),
                    // The whole text is read for them, which takes longer than a letter in a long one.
                    Ask::Words { id, number, rope, prefix } => drop(words.insert(id, (number, rope, prefix))),
                    ask => self.take(ask),
                }
            }
            self.hear();
            self.start();
            let now = Instant::now();
            let ids: Vec<usize> = self.texts.keys().copied().collect();
            for id in &ids {
                if self.texts[id].since.is_some_and(|s| now >= s + QUIET || wanted.contains_key(id)) {
                    self.send(*id);
                }
            }
            for (id, (number, pos, trigger)) in wanted {
                self.suggest(id, number, pos, trigger);
            }
            for (id, (number, rope, prefix)) in words {
                self.words(id, number, &rope, &prefix);
            }
            for id in ids {
                self.tell_server(id);
            }
        }
    }

    /// The words of a file, as suggestions.
    fn words(&self, id: usize, number: u64, rope: &Rope, prefix: &str) {
        let words = own_service::completions(&rope.to_string(), prefix, WORDS);
        let item = |(n, label): (usize, String)| lt::CompletionItem {
            label,
            kind: Some(lt::CompletionItemKind::TEXT),
            sort_text: Some(format!("{n:05}")),
            ..Default::default()
        };
        let items = words.into_iter().enumerate().map(item).collect();
        self.tell(Told::Suggested { id, number, items, incomplete: false });
    }

    fn tell(&self, what: Told) {
        if self.tell.send(what).is_ok() {
            (self.wake)();
        }
    }

    fn take(&mut self, ask: Ask) {
        match ask {
            Ask::Serve { folder, commands, guard } => {
                if guard {
                    trust::enforce();
                }
                self.serve = Some(Serve { folder, commands, guard });
            }
            Ask::Text { id, path, rope } => {
                if let Some(t) = self.texts.get_mut(&id)
                    && t.path == path
                {
                    t.rope = rope;
                    t.since.get_or_insert_with(Instant::now);
                    return;
                }
                self.close(id);
                let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                let Some(language) = language_id(&ext) else { return };
                let Some(kind) = ServerKind::for_language(language) else { return };
                self.texts.insert(
                    id,
                    Text {
                        path,
                        kind,
                        language,
                        rope,
                        sent: None,
                        since: Some(Instant::now()),
                        pushed: Vec::new(),
                        pulled: Vec::new(),
                        server: Server::default(),
                    },
                );
            }
            Ask::Close(id) => self.close(id),
            Ask::Saved(id) => {
                self.send(id);
                if let Some((t, r)) = self.of(id)
                    && let Some(uri) = convert::uri_from_path(&t.path)
                {
                    r.client.did_save(&uri);
                }
            }
            Ask::Resolve { id, item, line_start } => {
                let Some((_, r)) = self.of(id) else { return };
                let params = serde_json::to_value(&*item).unwrap_or_default();
                let n = r.client.request("completionItem/resolve", params);
                r.asked.insert(n, For::Resolve(id, line_start));
            }
            Ask::Run { id, command } => {
                let Some((_, r)) = self.of(id) else { return };
                let params = json!({ "command": command.command, "arguments": command.arguments.unwrap_or_default() });
                let n = r.client.request("workspace/executeCommand", params);
                r.asked.insert(n, For::Nothing);
            }
            Ask::Trust(id) => {
                let (Some(t), Some(serve)) = (self.texts.get(&id), &self.serve) else { return };
                if let Err(why) = trust::trust(&root(t, serve)) {
                    self.tell(Told::Error(format!("cannot keep that the folder is trusted: {why}")));
                }
            }
            Ask::Suggest { .. } | Ask::Words { .. } | Ask::Look | Ask::End => {}
        }
    }

    fn close(&mut self, id: usize) {
        if let Some((t, r)) = self.of(id)
            && let Some(uri) = convert::uri_from_path(&t.path)
        {
            r.client.did_close(&uri);
        }
        self.texts.remove(&id);
    }

    /// A text with its server, if that runs.
    fn of(&mut self, id: usize) -> Option<(&mut Text, &mut Running)> {
        let t = self.texts.get_mut(&id)?;
        let r = self.running.iter_mut().find(|r| serves(r, t))?;
        Some((t, r))
    }

    /// Starts the servers that the texts need and that do not run yet.
    fn start(&mut self) {
        let Some(serve) = &self.serve else { return };
        for t in self.texts.values_mut() {
            if self.running.iter().any(|r| serves(r, t)) {
                continue;
            }
            let (setup, _) = self.kinds.entry(t.kind).or_default();
            let setup = setup.get_or_insert_with(|| {
                let command = serve.commands.get(t.kind.id()).map_or("", String::as_str);
                match servers::find(t.kind, command) {
                    Found::Server(launch) => Setup::Ready(launch),
                    Found::Missing { note, .. } => Setup::Missing(note),
                }
            });
            let Setup::Ready(launch) = setup else { continue };
            let root = root(t, serve);
            if serve.guard && !trust::is_trusted(&root) {
                continue;
            }
            let launch = servers::for_root(t.kind, launch.clone(), &root);
            let options = options(t.kind, &launch, &root);
            let (look, name) = (std::sync::Mutex::new(self.look.clone()), t.kind.name());
            let wake = move || {
                let _ = look.lock().unwrap_or_else(|e| e.into_inner()).send(Ask::Look);
            };
            match Client::start(t.kind, &launch, &root, options, wake) {
                Ok(client) => {
                    self.running.push(Running { client, asked: HashMap::new(), work: Vec::new() });
                    (t.sent, t.since) = (None, Some(Instant::now()));
                }
                Err(why) => *setup = Setup::Stopped(format!("cannot start {name}: {why}")),
            }
        }
    }

    /// Gives the server the text as it is now, and asks for the problems if it does not tell them by itself.
    fn send(&mut self, id: usize) {
        let Some((t, r)) = self.of(id) else {
            // It is sent once there is a server.
            if let Some(t) = self.texts.get_mut(&id) {
                t.since = None;
            }
            return;
        };
        if t.since.take().is_none() {
            return;
        }
        let Some(uri) = convert::uri_from_path(&t.path) else { return };
        let text = t.rope.to_string();
        if r.client.is_open(&uri) {
            r.client.did_change(&uri, text);
        } else {
            r.client.did_open(uri, t.language, text);
        }
        t.sent = Some(t.rope.clone());
        self.pull(id);
    }

    fn pull(&mut self, id: usize) {
        let Some((t, r)) = self.of(id) else { return };
        if t.sent.is_none() || r.client.capabilities().is_none_or(|c| c.diagnostic_provider.is_none()) {
            return;
        }
        let Some(uri) = convert::uri_from_path(&t.path) else { return };
        let n = r.client.request("textDocument/diagnostic", json!({ "textDocument": { "uri": uri } }));
        r.asked.insert(n, For::Problems(id));
    }

    fn suggest(&mut self, id: usize, number: u64, pos: usize, trigger: Option<char>) {
        let Some((t, r)) = self.of(id) else {
            return self.tell(Told::Suggested { id, number, items: Vec::new(), incomplete: false });
        };
        let Some(uri) = convert::uri_from_path(&t.path) else { return };
        let context = match trigger {
            Some(c) => json!({ "triggerKind": 2, "triggerCharacter": c.to_string() }),
            None => json!({ "triggerKind": 1 }),
        };
        let position = convert::position_of(&t.rope, pos.min(t.rope.len_chars()));
        let params = json!({ "textDocument": { "uri": uri }, "position": position, "context": context });
        let n = r.client.request("textDocument/completion", params);
        r.asked.insert(n, For::Suggest(id, number));
    }

    /// Takes what the servers wrote.
    fn hear(&mut self) {
        for i in 0..self.running.len() {
            let r = &mut self.running[i];
            let before = r.client.is_ready();
            let events = r.client.poll();
            if !before && r.client.is_ready() {
                let ids: Vec<usize> =
                    self.texts.iter().filter(|(_, t)| serves(&self.running[i], t)).map(|t| *t.0).collect();
                ids.into_iter().for_each(|id| self.pull(id));
            }
            for event in events {
                self.event(i, event);
            }
        }
        let gone: Vec<Running> = self.running.extract_if(.., |r| r.client.has_exited()).collect();
        for r in gone {
            for t in self.texts.values_mut().filter(|t| serves(&r, t)) {
                (t.sent, t.since) = (None, Some(Instant::now()));
            }
        }
    }

    fn event(&mut self, i: usize, event: Event) {
        let r = &mut self.running[i];
        let kind = r.client.kind;
        match event {
            Event::Notification { method, params } => match method.as_str() {
                "textDocument/publishDiagnostics" => {
                    let Ok(p) = serde_json::from_value::<lt::PublishDiagnosticsParams>(params) else { return };
                    let Some(path) = convert::path_from_uri(&p.uri) else { return };
                    let all = self.texts.iter_mut().filter(|(_, t)| t.kind == kind && same_path(&t.path, &path));
                    let ids: Vec<usize> = all
                        .map(|(id, t)| {
                            t.pushed.clone_from(&p.diagnostics);
                            *id
                        })
                        .collect();
                    ids.into_iter().for_each(|id| self.tell_problems(id));
                }
                "$/progress" => progress(&mut r.work, &params),
                "window/showMessage" if params["type"].as_i64().is_some_and(|t| t <= 2) => {
                    let text = params["message"].as_str().unwrap_or("");
                    self.tell(Told::Error(format!("{}: {text}", kind.name())));
                }
                _ => {}
            },
            Event::Request { id, method, params } => {
                let mut again = false;
                let result = match method.as_str() {
                    "workspace/configuration" => {
                        let items = params["items"].as_array().cloned().unwrap_or_default();
                        let answer = |item: &Value| match item["section"].as_str() {
                            Some("rust-analyzer") => rust_options(),
                            // The CSS server checks nothing when it is told `null`.
                            Some("css" | "scss" | "less") => json!({}),
                            _ => Value::Null,
                        };
                        Ok(items.iter().map(answer).collect())
                    }
                    "workspace/applyEdit" => Ok(json!({ "applied": false })),
                    "window/showDocument" => Ok(json!({ "success": false })),
                    "window/workDoneProgress/create"
                    | "client/registerCapability"
                    | "client/unregisterCapability"
                    | "window/showMessageRequest" => Ok(Value::Null),
                    m if m.ends_with("/refresh") => {
                        again = m == "workspace/diagnostic/refresh";
                        Ok(Value::Null)
                    }
                    _ => Err((-32601, format!("{method} is not supported"))),
                };
                r.client.respond(id, result);
                if again {
                    let ids: Vec<usize> = self.texts.iter().filter(|(_, t)| t.kind == kind).map(|t| *t.0).collect();
                    ids.into_iter().for_each(|id| self.pull(id));
                }
            }
            Event::Response { id, result } => {
                let Some(what) = r.asked.remove(&id) else { return };
                self.answer(what, result);
            }
            Event::Exited(why) => {
                let (setup, stops) = self.kinds.entry(kind).or_default();
                stops.retain(|at| at.elapsed() < Duration::from_secs(60));
                stops.push(Instant::now());
                if stops.len() >= STOPS {
                    let why = if why.is_empty() { String::new() } else { format!(": {why}") };
                    *setup = Some(Setup::Stopped(format!("{} stopped{why}", kind.name())));
                }
            }
        }
    }

    fn answer(&mut self, what: For, result: Result<Value, String>) {
        match what {
            For::Problems(id) => {
                let Ok(value) = result else { return };
                let Some(t) = self.texts.get_mut(&id).filter(|_| value["kind"] == "full") else { return };
                t.pulled = serde_json::from_value(value["items"].clone()).unwrap_or_default();
                self.tell_problems(id);
            }
            For::Suggest(id, number) => {
                // That it fails is common: the text was changed before the server was done.
                let value = result.unwrap_or_default();
                let (incomplete, items) = match serde_json::from_value::<Option<lt::CompletionResponse>>(value) {
                    Ok(Some(lt::CompletionResponse::Array(items))) => (false, items),
                    Ok(Some(lt::CompletionResponse::List(list))) => (list.is_incomplete, list.items),
                    _ => (false, Vec::new()),
                };
                self.tell(Told::Suggested { id, number, items, incomplete });
            }
            For::Resolve(id, line_start) => {
                if let Some(item) = result.ok().and_then(|v| serde_json::from_value(v).ok()) {
                    self.tell(Told::Resolved { id, item: Box::new(item), line_start });
                }
            }
            For::Nothing => {}
        }
    }

    fn tell_problems(&self, id: usize) {
        let Some(t) = self.texts.get(&id) else { return };
        let Some(rope) = &t.sent else { return };
        let mut all: Vec<lt::Diagnostic> = t.pushed.iter().chain(&t.pulled).cloned().collect();
        suggest::without_repeats(&mut all);
        let mut all: Vec<Problem> = all
            .into_iter()
            .filter(|d| suggest::severity(d) <= 3)
            .map(|d| {
                let (start, end) = convert::chars_of(rope, d.range);
                Problem { start, end, severity: suggest::severity(&d), message: d.message }
            })
            .collect();
        all.sort_by_key(|p| (p.start, p.severity));
        self.tell(Told::Problems { id, rope: rope.clone(), all });
    }

    /// Tells how it is with the server of a text, if that is another way than before.
    fn tell_server(&mut self, id: usize) {
        let Some(t) = self.texts.get(&id) else { return };
        let server = self.server(t);
        if server != t.server {
            // What a server said that is gone is not known to be true any more.
            let gone = t.server.state == state::READY && server.state != state::READY;
            self.texts.get_mut(&id).expect("it was there").server = server.clone();
            self.tell(Told::Server { id, server });
            if gone {
                let t = self.texts.get_mut(&id).expect("it was there");
                (t.pushed, t.pulled) = (Vec::new(), Vec::new());
                let rope = t.rope.clone();
                self.tell(Told::Problems { id, rope, all: Vec::new() });
            }
        }
    }

    fn server(&self, t: &Text) -> Server {
        let plain = |state, line| Server { state, line, ..Server::default() };
        let Some(serve) = &self.serve else { return plain(state::NONE, String::new()) };
        if let Some(r) = self.running.iter().find(|r| serves(r, t)) {
            let Some(caps) = r.client.capabilities() else {
                return plain(state::STARTING, format!("{} is starting", t.kind.name()));
            };
            let work =
                r.work.first().map(|(_, what, far)| format!("{}: {what} {far}", t.kind.name()).trim().to_owned());
            return Server {
                state: state::READY,
                line: work.unwrap_or_default(),
                triggers: r.client.completion_triggers().into_iter().collect(),
                resolves: caps.completion_provider.as_ref().and_then(|p| p.resolve_provider) == Some(true),
            };
        }
        match self.kinds.get(&t.kind).and_then(|k| k.0.as_ref()) {
            Some(Setup::Missing(note)) => plain(state::MISSING, format!("{} is not installed. {note}", t.kind.name())),
            Some(Setup::Stopped(why)) => plain(state::STOPPED, why.clone()),
            _ => plain(state::UNTRUSTED, root(t, serve).display().to_string()),
        }
    }
}

fn serves(r: &Running, t: &Text) -> bool {
    r.client.kind == t.kind && t.path.starts_with(&r.client.root)
}

/// The folder that the server of a text works in.
fn root(t: &Text, serve: &Serve) -> PathBuf {
    if t.kind == ServerKind::RustAnalyzer {
        servers::workspace_root(&t.path, Some(&serve.folder))
    } else {
        servers::root_for(t.kind, &t.path, Some(&serve.folder))
    }
}

/// As in Coiman without settings.
fn rust_options() -> Value {
    servers::rust_analyzer_options("check", "default", false)
}

fn options(kind: ServerKind, launch: &Launch, root: &Path) -> Value {
    if kind == ServerKind::RustAnalyzer { rust_options() } else { servers::init_options(kind, launch, root, None) }
}

fn progress(work: &mut Vec<(String, String, String)>, params: &Value) {
    let (token, value) = (params["token"].to_string(), &params["value"]);
    let far = || match (value["message"].as_str().unwrap_or(""), value["percentage"].as_u64()) {
        ("", Some(part)) => format!("{part} %"),
        (text, _) => text.to_owned(),
    };
    match value["kind"].as_str() {
        Some("begin") => work.push((token, value["title"].as_str().unwrap_or("").to_owned(), far())),
        Some("report") => work.iter_mut().filter(|w| w.0 == token).for_each(|w| w.2 = far()),
        Some("end") => work.retain(|w| w.0 != token),
        _ => {}
    }
}

/// What a text has from its server.
#[derive(Default)]
pub struct Help {
    pub server: Server,
    pub problems: Vec<Problem>,
    /// The text that the places of the problems are in.
    of: Rope,
    /// What the thread has: the path, and the version of the text.
    sent: Option<(PathBuf, u64)>,
    pub list: Option<List>,
    last: u64,
}

/// The list of suggestions.
pub struct List {
    /// The request that it waits for, or that it is from.
    number: u64,
    pub waiting: bool,
    pub incomplete: bool,
    /// Where the word starts that it is for.
    pub start: usize,
    items: Vec<lt::CompletionItem>,
    /// Those that fit, by their place in `items`, and the one that is chosen of them.
    shown: Vec<usize>,
    /// Those that fitted what was typed before, so that a letter more or less does not look at thousands again.
    fitted: HashMap<String, Vec<usize>>,
    pub chosen: usize,
    /// The name of the one that somebody chose, which stays chosen.
    name: Option<String>,
    of: Option<(u64, usize)>,
    /// What the server told when it was asked, by name, and the name that it was asked for.
    filled: HashMap<String, lt::CompletionItem>,
    asked: Option<String>,
}

impl List {
    /// Those that fit what is typed, by their place in `items`.
    fn fitting(&mut self, typed: &str) -> Vec<usize> {
        if let Some(known) = self.fitted.get(typed) {
            return known.clone();
        }
        let shorter =
            typed.char_indices().rev().find_map(|(end, _)| self.fitted.get(&typed[..end]).filter(|_| end > 0));
        let found = match shorter {
            Some(some) => {
                // In their order in `items`, which decides between equal ones.
                let mut some = some.clone();
                some.sort_unstable();
                suggest::matching(some.iter().map(|i| &self.items[*i]), typed).into_iter().map(|i| some[i]).collect()
            }
            None => suggest::matching(self.items.iter(), typed),
        };
        self.fitted.insert(typed.to_owned(), found.clone());
        found
    }

    pub fn count(&self) -> usize {
        self.shown.len().min(SHOWN)
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn item(&self, i: usize) -> Option<&lt::CompletionItem> {
        self.items.get(*self.shown.get(i)?)
    }

    pub fn choose(&mut self, i: usize) {
        self.chosen = i.min(self.count().saturating_sub(1));
        self.name = self.item(self.chosen).map(|item| item.label.clone());
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Where the word before a place starts.
pub fn word_start(rope: &Rope, pos: usize) -> usize {
    pos - rope.chars_at(pos).reversed().take_while(|c| is_word(*c)).count()
}

impl Help {
    /// Has to be called after each change of the text or its path.
    pub fn sync(&mut self, id: usize, doc: &Document, ask: &Sender<Ask>) {
        let b = &doc.buffer;
        if self.sent.as_ref().is_some_and(|(path, version)| *version == b.version() && doc.path.as_ref() == Some(path))
        {
            return;
        }
        self.move_problems(b.rope());
        let path = doc.path.clone().filter(|_| served(doc).is_some());
        match path {
            Some(path) => {
                // The servers and their folders need all of it.
                let whole = std::path::absolute(&path).unwrap_or_else(|_| path.clone());
                let _ = ask.send(Ask::Text { id, path: whole, rope: b.rope().clone() });
                self.sent = Some((path, b.version()));
            }
            None if self.sent.is_some() => {
                let _ = ask.send(Ask::Close(id));
                (self.sent, self.server, self.problems) = (None, Server::default(), Vec::new());
            }
            None => {}
        }
    }

    /// The problems stay at their words until the server tells new ones.
    fn move_problems(&mut self, new: &Rope) {
        if !self.problems.is_empty() {
            let c = changed(&self.of, new);
            let (start, old_end) = (self.of.byte_to_char(c.start), self.of.byte_to_char(c.old_end));
            let new_end = new.byte_to_char(c.new_end);
            self.problems.retain_mut(|p| {
                if p.start < p.end && start <= p.start && p.end <= old_end {
                    return false;
                }
                if p.start >= old_end {
                    p.start = p.start - old_end + new_end;
                } else if p.start > start {
                    p.start = new_end;
                }
                if p.end >= old_end && (p.end > start || p.start > p.end) {
                    p.end = p.end - old_end + new_end;
                } else if p.end > start {
                    p.end = start;
                }
                p.end = p.end.max(p.start);
                true
            });
        }
        self.of = new.clone();
    }

    pub fn take_problems(&mut self, rope: Rope, all: Vec<Problem>, now: &Rope) {
        (self.of, self.problems) = (rope, all);
        self.move_problems(now);
    }

    /// Asks for suggestions at the cursor: of the server, or the words of the file if there is none that is ready.
    pub fn suggest(&mut self, id: usize, b: &Buffer, trigger: Option<char>, ask: &Sender<Ask>) {
        let head = b.primary().head;
        let start = if trigger.is_some() { head } else { word_start(b.rope(), head) };
        self.last += 1;
        let number = self.last;
        let what = if self.server.state == state::READY {
            Ask::Suggest { id, number, pos: head, trigger }
        } else {
            let prefix = b.slice_string(start, head);
            Ask::Words { id, number, rope: b.rope().clone(), prefix }
        };
        let _ = ask.send(what);
        match &mut self.list {
            Some(list) if list.start == start => (list.waiting, list.number) = (true, number),
            list => {
                *list = Some(List {
                    number,
                    waiting: true,
                    incomplete: false,
                    start,
                    items: Vec::new(),
                    shown: Vec::new(),
                    fitted: HashMap::new(),
                    chosen: 0,
                    name: None,
                    of: None,
                    filled: HashMap::new(),
                    asked: None,
                });
            }
        }
    }

    /// Takes an answer, if it is the one that the list waits for.
    pub fn suggested(&mut self, number: u64, items: Vec<lt::CompletionItem>, incomplete: bool, b: &Buffer) {
        let Some(list) = self.list.as_mut().filter(|l| l.number == number) else { return };
        // What was told about one before is kept.
        list.items = items.into_iter().map(|item| list.filled.get(&item.label).cloned().unwrap_or(item)).collect();
        (list.incomplete, list.waiting, list.of) = (incomplete, false, None);
        list.fitted.clear();
        self.fit(b);
    }

    /// Leaves in the list what fits what is typed now, and closes it if that is nothing or the cursor left the word.
    pub fn fit(&mut self, b: &Buffer) {
        let Some(list) = &mut self.list else { return };
        let head = b.primary().head;
        if list.of == Some((b.version(), head)) {
            return;
        }
        list.of = Some((b.version(), head));
        if head < list.start || b.char_to_line(head) != b.char_to_line(list.start) {
            self.list = None;
            return;
        }
        list.shown = list.fitting(&b.slice_string(list.start, head));
        let kept = list.name.as_ref().and_then(|name| list.shown.iter().position(|i| list.items[*i].label == *name));
        // The one that the server finds the best, as long as all are there.
        let best = || list.items.iter().position(|item| item.preselect == Some(true));
        let best = if list.shown.len() == list.items.len() { best() } else { None };
        let best = best.and_then(|best| list.shown.iter().position(|i| *i == best));
        list.chosen = kept.or(best).unwrap_or(0).min(list.count().saturating_sub(1));
        if list.shown.is_empty() && !list.waiting {
            self.list = None;
        }
    }

    /// Asks the server to tell more about the one that is chosen.
    pub fn fill_in(&mut self, id: usize, ask: &Sender<Ask>) {
        let Some(list) = self.list.as_mut().filter(|_| self.server.resolves) else { return };
        let Some(item) = list.item(list.chosen) else { return };
        if list.asked.as_ref() == Some(&item.label) || list.filled.contains_key(&item.label) {
            return;
        }
        let item = item.clone();
        list.asked = Some(item.label.clone());
        let _ = ask.send(Ask::Resolve { id, item: Box::new(item), line_start: None });
    }

    pub fn filled_in(&mut self, item: lt::CompletionItem) {
        let Some(list) = &mut self.list else { return };
        if let Some(old) = list.items.iter_mut().find(|old| old.label == item.label) {
            *old = item.clone();
        }
        list.filled.insert(item.label.clone(), item);
    }

    /// Writes the chosen one, and behind it `commit`, with which it can be taken too if it says so.
    pub fn accept(&mut self, id: usize, b: &mut Buffer, commit: &str, ask: &Sender<Ask>) -> bool {
        let Some(list) = &self.list else { return false };
        let Some(item) = list.item(list.chosen).cloned() else { return false };
        if !commit.is_empty() && !item.commit_characters.iter().flatten().any(|c| c == commit) {
            return false;
        }
        let (start, known) = (list.start, list.filled.contains_key(&item.label));
        self.list = None;
        let line_start = b.line_start(b.char_to_line(start));
        let head = b.primary().head;
        let take = suggest::Take { item: &item, start, head, commit, snippets: true, imports: true };
        let taken = suggest::take(b.rope(), b.line_ending, &take);
        b.apply_edits(taken.edits);
        b.set_single(coiman_core::editor::buffer::Selection::new(taken.anchor, taken.head));
        if !known && self.server.resolves {
            // The imports that it needs come later.
            let _ = ask.send(Ask::Resolve { id, item: Box::new(item.clone()), line_start: Some(line_start) });
        }
        if let Some(command) = item.command {
            let _ = ask.send(Ask::Run { id, command });
        }
        true
    }
}
