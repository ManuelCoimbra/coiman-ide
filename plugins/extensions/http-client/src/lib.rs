//! HTTP Client: `.http` files get "▶ Send" and "Copy as curl" above each request; the panel
//! shows the response, the environment used, the file's history of responses, and two
//! compared. `# @assert` lines are checked against each response, and every request of a file
//! can be sent one after the other, with a summary. Requests go out through `curl`, run as an approved job.

// The bindings wit-bindgen writes.
#![allow(clippy::too_many_arguments)]

wit_bindgen::generate!({
    path: "../../../crates/coiman-core/wit/plugin.wit",
    world: "plugin",
});

mod assert;
mod request;

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Mutex;

use assert::Check;
use coiman::plugin::host;
use coiman::plugin::types::{Block, Button, CodeLens, JobResult, Problem, Row, Severity, Span};
use request::{Entry, History, Response};

const RED: u32 = 0xE5484D;
const GREEN: u32 = 0x57C06A;
const AMBER: u32 = 0xF29E4C;
const DIM: u32 = 0x8B949E;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Body,
    Headers,
    History,
    Compare,
    /// Every request of the file, sent one after the other.
    All,
}

/// A request's assertions: the line and text of each, and it with its variables filled in (or
/// why they can't be).
type Asserts = Vec<(usize, String, Result<String, String>)>;

/// A request on its way.
struct Sending {
    job: u64,
    file: String,
    name: Option<String>,
    label: String,
    line: usize,
    method: String,
    url: String,
    asserts: Asserts,
}

/// What one request of the file came to, when all are sent.
struct Outcome {
    label: String,
    line: usize,
    /// What came, or why nothing did.
    result: Result<Entry, String>,
}

impl Outcome {
    /// A request with no assertions passes unless the server says it's wrong.
    fn passed(&self) -> bool {
        match &self.result {
            Ok(e) if e.checks.is_empty() => e.response.status < 400,
            Ok(e) => e.checks.iter().all(Check::passed),
            Err(_) => false,
        }
    }
}

/// Every request of a file, being sent.
struct All {
    path: String,
    file: request::File,
    left: VecDeque<request::Request>,
    running: bool,
    stopped: bool,
    done: Vec<Outcome>,
}

#[derive(Default)]
struct State {
    /// The `.http` file the panel is about.
    file: Option<String>,
    /// The environment chosen, by the file's folder.
    env: HashMap<String, String>,
    envs: request::Environments,
    /// Responses of named requests this session, by file: what `{{name.response…}}` reads.
    named: HashMap<String, HashMap<String, Response>>,
    sending: Option<Sending>,
    shown: Option<Entry>,
    error: Option<String>,
    history: Vec<Entry>,
    tab: Tab,
    /// Two history entries to compare (indexes).
    pick: (Option<usize>, Option<usize>),
    all: Option<All>,
    /// Assertions that failed, shown on their lines: by file, then by the request's line.
    failed: HashMap<String, BTreeMap<usize, Vec<Check>>>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(State::default))
}

struct Editor;

impl request::Outside for Editor {
    fn now_millis(&self) -> i64 {
        host::now().unix_millis
    }

    fn random(&self) -> u64 {
        host::random()
    }

    fn env_var(&self, name: &str) -> Result<Option<String>, String> {
        host::environment_variable(name)
    }
}

fn read(path: &str) -> Option<String> {
    host::read_file(path).ok()
}

// ----- lenses -------------------------------------------------------------------------------

/// "▶ Send" and "Copy as curl" above each request of the active `.http` file.
fn lenses() {
    let Ok(Some(doc)) = host::active_document() else { return };
    if doc.path.is_empty() || !request::is_http_file(&doc.path) {
        return;
    }
    let file = request::parse(&doc.text);
    let mut lenses: Vec<CodeLens> = file
        .requests
        .iter()
        .flat_map(|r| {
            let line = r.line as u32 + 1;
            [
                CodeLens { line, title: "▶ Send".into(), command: "send".into(), argument: r.line.to_string() },
                CodeLens { line, title: "Copy as curl".into(), command: "curl".into(), argument: r.line.to_string() },
            ]
        })
        .collect();
    if file.requests.len() > 1 || file.requests.iter().any(|r| !r.asserts.is_empty()) {
        lenses.push(CodeLens {
            line: 1,
            title: "▶ Run all".into(),
            command: "run-all".into(),
            argument: String::new(),
        });
    }
    host::set_code_lenses(&doc.path, &lenses);
}

// ----- sending ------------------------------------------------------------------------------

/// The active `.http` file's path, parsed text and the request at `line` (or the cursor).
fn request_at(line: &str) -> Result<(String, request::File, request::Request), String> {
    let doc = host::active_document()?.ok_or("Open a .http file first")?;
    if !request::is_http_file(&doc.path) {
        return Err("Put the cursor in a request of a .http file".into());
    }
    let line = line.parse::<usize>().unwrap_or(doc.line.saturating_sub(1) as usize);
    let file = request::parse(&doc.text);
    let req = request::request_at(&file, line).ok_or("There's no request in this file")?.clone();
    Ok((doc.path, file, req))
}

/// The request with its values filled in, and its assertions too.
fn ready(path: &str, file: &request::File, req: &request::Request) -> Result<(request::Ready, Asserts), String> {
    let envs = request::environments(path, &read);
    let env_name = with(|s| {
        s.envs = envs.clone();
        s.env.get(&request::folder_of(path)).cloned()
    });
    let env = env_name.as_ref().and_then(|n| envs.iter().find(|(e, _)| e == n)).map(|(_, v)| v);
    let named = with(|s| s.named.get(path).cloned().unwrap_or_default());
    let values = request::Values {
        file_vars: &file.vars,
        env,
        responses: &named,
        dotenv: request::dotenv(path, &read),
        outside: &Editor,
    };
    let ready = request::prepare(req, &values, path, &|p| host::read_file(p))?;
    let asserts = req.asserts.iter().map(|(line, text)| (*line, text.clone(), values.fill(text))).collect();
    Ok((ready, asserts))
}

fn show_file(path: &str) {
    let history = History::read(&host::storage_read()).of(path);
    with(|s| {
        if s.file.as_deref() != Some(path) {
            s.pick = (None, None);
        }
        s.file = Some(path.to_owned());
        s.history = history;
    });
}

fn send(line: &str) -> Result<(), String> {
    let (path, file, req) = request_at(line)?;
    if with(|s| s.all.as_ref().is_some_and(|a| a.running)) {
        return Err("The file's requests are being sent: stop them first, or wait".into());
    }
    show_file(&path);
    if let Err(e) = start(&path, &file, &req) {
        with(|s| s.error = Some(e));
    }
    Ok(())
}

fn start(path: &str, file: &request::File, req: &request::Request) -> Result<(), String> {
    let (ready, asserts) = ready(path, file, req)?;
    let (args, stdin) = request::curl_args(&ready);
    let job = host::start_job("curl", &args, &stdin)?;
    with(|s| {
        s.error = None;
        s.sending = Some(Sending {
            job,
            file: path.to_owned(),
            name: req.name.clone(),
            label: req.label(),
            line: req.line,
            method: ready.method,
            url: ready.url,
            asserts,
        });
    });
    Ok(())
}

/// Sends every request of the file in front, one after the other: later ones may use the
/// responses of those before.
fn run_all() -> Result<(), String> {
    let doc = host::active_document()?.ok_or("Open a .http file first")?;
    if !request::is_http_file(&doc.path) {
        return Err("Open a .http file first".into());
    }
    if with(|s| s.sending.is_some() || s.all.as_ref().is_some_and(|a| a.running)) {
        return Err("A request is on its way: wait for it, or stop it".into());
    }
    let file = request::parse(&doc.text);
    if file.requests.is_empty() {
        return Err("There's no request in this file".into());
    }
    show_file(&doc.path);
    let left = file.requests.iter().cloned().collect();
    with(|s| {
        s.error = None;
        s.tab = Tab::All;
        // Responses of an earlier run don't stand in for this one's.
        s.named.remove(&doc.path);
        s.failed.remove(&doc.path);
        s.all = Some(All { path: doc.path.clone(), file, left, running: true, stopped: false, done: Vec::new() });
    });
    mark(&doc.path);
    next();
    Ok(())
}

/// Starts the next request of a run of all; one that can't be sent is noted and passed over.
fn next() {
    loop {
        let Some((path, file, req)) = with(|s| {
            let all = s.all.as_mut().filter(|a| a.running)?;
            let req = if all.stopped { None } else { all.left.pop_front() };
            if req.is_none() {
                all.running = false;
            }
            Some((all.path.clone(), all.file.clone(), req))
        }) else {
            return;
        };
        let Some(req) = req else {
            let text = with(|s| s.all.as_ref().map(|a| summary(a).0)).unwrap_or_default();
            host::show_message(&text);
            return;
        };
        match start(&path, &file, &req) {
            Ok(()) => return,
            Err(e) => with(|s| {
                if let Some(all) = &mut s.all {
                    all.done.push(Outcome { label: req.label(), line: req.line, result: Err(e) });
                }
            }),
        }
    }
}

/// How a run of all went, in words, and its colour.
fn summary(all: &All) -> (String, u32) {
    let passed = all.done.iter().filter(|o| o.passed()).count();
    let failed = all.done.len() - passed;
    let checks = || all.done.iter().filter_map(|o| o.result.as_ref().ok()).flat_map(|e| &e.checks);
    let (held, asked) = (checks().filter(|c| c.passed()).count(), checks().count());
    let mut text = format!("{passed} of {} requests passed", all.done.len());
    if failed > 0 {
        text.push_str(&format!(", {failed} failed"));
    }
    text.push_str(&format!("; {held} of {asked} assertions hold"));
    if all.running {
        return (format!("{text}, {} to go", all.left.len() + 1), DIM);
    }
    if !all.left.is_empty() {
        text.push_str(&format!("; stopped with {} not sent", all.left.len()));
    }
    (
        text,
        if failed > 0 {
            RED
        } else if all.left.is_empty() {
            GREEN
        } else {
            AMBER
        },
    )
}

/// The assertions of a file that failed, as problems on their lines.
fn mark(path: &str) {
    let items: Vec<Problem> = with(|s| {
        s.failed
            .get(path)
            .into_iter()
            .flat_map(|requests| requests.values().flatten())
            .map(|c| Problem {
                line: c.line as u32 + 1,
                start: 0,
                end: 200,
                severity: Severity::Error,
                message: format!("{}: {}", c.text, c.error.as_deref().unwrap_or_default()),
            })
            .collect()
    });
    host::set_problems(path, &items);
}

fn checks(asserts: Asserts, r: &Response) -> Vec<Check> {
    asserts
        .into_iter()
        .map(|(line, text, filled)| Check { line, text, error: filled.and_then(|t| assert::check(&t, r)).err() })
        .collect()
}

fn finished(job: JobResult) {
    let Some(sent) =
        with(|s| if s.sending.as_ref().is_some_and(|x| x.job == job.id) { s.sending.take() } else { None })
    else {
        return;
    };
    let running = with(|s| s.all.as_ref().is_some_and(|a| a.running));
    let result = match request::read_curl(job.exit_code, &job.stdout, &job.stderr, &sent.url) {
        Ok(resp) => {
            let checks = checks(sent.asserts, &resp);
            let entry = Entry {
                when: host::now().unix_millis,
                request: sent.label.clone(),
                method: sent.method,
                url: sent.url,
                response: resp,
                checks,
            };
            let mut all = History::read(&host::storage_read());
            let text = all.remember(&sent.file, entry.clone());
            if let Err(e) = host::storage_write(&text) {
                host::show_message(&format!("Couldn't keep the response: {e}"));
            }
            let r = &entry.response;
            let failed: Vec<Check> = entry.checks.iter().filter(|c| !c.passed()).cloned().collect();
            if !running {
                let mut text = format!("{} {} in {:.0} ms", r.status, r.reason, r.millis);
                if !entry.checks.is_empty() {
                    let held = entry.checks.len() - failed.len();
                    text.push_str(&format!("; {held} of {} assertions hold", entry.checks.len()));
                }
                host::show_message(&text);
            }
            with(|s| {
                if let Some(name) = &sent.name {
                    s.named.entry(sent.file.clone()).or_default().insert(name.clone(), entry.response.clone());
                }
                s.failed.entry(sent.file.clone()).or_default().insert(sent.line, failed);
                if s.file.as_deref() == Some(sent.file.as_str()) {
                    s.history = all.of(&sent.file);
                    // Older picks now point one further down.
                    let shift = |p: Option<usize>| p.map(|i| i + 1);
                    s.pick = (shift(s.pick.0), shift(s.pick.1));
                }
                s.shown = Some(entry.clone());
                if !running && matches!(s.tab, Tab::History | Tab::Compare | Tab::All) {
                    s.tab = Tab::Body;
                }
            });
            mark(&sent.file);
            Ok(entry)
        }
        Err(e) => Err(e),
    };
    if running {
        let stopped = job.exit_code.is_none();
        with(|s| {
            if let Some(all) = &mut s.all {
                let result = result.map_err(|e| if stopped { "Stopped".to_owned() } else { e });
                all.done.push(Outcome { label: sent.label, line: sent.line, result });
            }
        });
        next();
    } else if let Err(e) = result {
        with(|s| s.error = Some(e));
    }
    render();
}

// ----- the panel ----------------------------------------------------------------------------

fn span(text: impl Into<String>, color: Option<u32>) -> Span {
    Span { text: text.into(), color, bold: false, monospace: false }
}

fn button(label: &str, command: &str, argument: &str) -> Button {
    Button { label: label.to_owned(), command: command.to_owned(), argument: argument.to_owned() }
}

fn bar(buttons: Vec<Button>) -> Block {
    Block::Rows(vec![Row { cells: vec![], buttons }])
}

fn status_color(status: u16) -> u32 {
    match status {
        200..=299 => GREEN,
        300..=399 => AMBER,
        _ => RED,
    }
}

fn size(n: usize) -> String {
    match n {
        0..1024 => format!("{n} B"),
        1024..1_048_576 => format!("{:.1} KB", n as f64 / 1024.0),
        _ => format!("{:.1} MB", n as f64 / 1_048_576.0),
    }
}

/// The local time of day of a moment.
fn time_of_day(millis: i64) -> String {
    let offset = i64::from(host::now().utc_offset_minutes) * 60;
    let (_, _, _, h, m, s, _) = request::civil(millis.div_euclid(1000) + offset);
    format!("{h:02}:{m:02}:{s:02}")
}

/// An assertion: ✓, or ✗ and what's wrong.
fn check_row(c: &Check) -> Row {
    let (mark, color) = if c.passed() { ("✓", GREEN) } else { ("✗", RED) };
    let mut cells =
        vec![span(mark, Some(color)), Span { text: c.text.clone(), color: None, bold: false, monospace: true }];
    cells.extend(c.error.as_ref().map(|e| span(e, Some(RED))));
    Row { cells, buttons: vec![] }
}

/// A request of a run of all, and its assertions that failed.
fn outcome_rows(index: usize, o: &Outcome) -> Vec<Row> {
    let (mark, color) = if o.passed() { ("✓", GREEN) } else { ("✗", RED) };
    let mut cells =
        vec![span(mark, Some(color)), Span { text: o.label.clone(), color: None, bold: true, monospace: false }];
    let mut buttons = vec![button("Go to it", "go", &(o.line + 1).to_string())];
    let mut rows = Vec::new();
    match &o.result {
        Err(e) => cells.push(span(e, Some(RED))),
        Ok(e) => {
            let held = e.checks.iter().filter(|c| c.passed()).count();
            cells.push(span(e.response.status.to_string(), Some(status_color(e.response.status))));
            cells.push(span(format!("{:.0} ms", e.response.millis), Some(DIM)));
            let text = match e.checks.len() {
                0 => "no assertions".to_owned(),
                n => format!("{held} of {n}"),
            };
            cells.push(span(text, Some(DIM)));
            buttons.push(button("Show", "all-show", &index.to_string()));
            rows.extend(e.checks.iter().filter(|c| !c.passed()).map(check_row));
        }
    }
    rows.insert(0, Row { cells, buttons });
    rows
}

fn render() {
    let blocks = with(|s| {
        let mut b = Vec::new();
        let name = s.file.clone().unwrap_or_else(|| "No .http file yet".into());
        let running = s.all.as_ref().is_some_and(|a| a.running);
        let mut top = if running {
            vec![button("Stop", "stop", "")]
        } else {
            vec![button("Send", "send", ""), button("Run all", "run-all", "")]
        };
        if let Some(file) = &s.file {
            // The environments, the chosen one marked.
            let current = s.env.get(&request::folder_of(file)).cloned();
            let mark = |on: bool, label: &str| if on { format!("▸ {label}") } else { label.to_owned() };
            top.push(button(&mark(current.is_none(), "No environment"), "env", ""));
            for (env, _) in &s.envs {
                top.push(button(&mark(current.as_ref() == Some(env), env), "env", env));
            }
        }
        b.push(Block::Spans(vec![Span { text: name, color: None, bold: true, monospace: false }]));
        b.push(bar(top));
        if let Some(sending) = &s.sending {
            b.push(Block::Spans(vec![span(format!("Sending {} {}…", sending.method, sending.url), Some(DIM))]));
        }
        if let Some(e) = &s.error {
            b.push(Block::Spans(vec![span(e, Some(RED))]));
        }
        let tabs = [
            (Tab::Body, "Body".to_owned(), "body"),
            (Tab::Headers, "Headers".to_owned(), "headers"),
            (Tab::History, format!("History  {}", s.history.len()), "history"),
            (Tab::Compare, "Compare".to_owned(), "compare"),
            (Tab::All, "All requests".to_owned(), "all"),
        ];
        b.push(bar(tabs
            .iter()
            .map(|(t, label, id)| button(&if *t == s.tab { format!("▸ {label}") } else { label.clone() }, "tab", id))
            .collect()));
        if let Some(entry) = &s.shown
            && matches!(s.tab, Tab::Body | Tab::Headers)
        {
            let r = &entry.response;
            b.push(Block::Spans(vec![
                Span {
                    text: format!("{} {}", r.status, r.reason),
                    color: Some(status_color(r.status)),
                    bold: true,
                    monospace: false,
                },
                span(
                    format!(
                        "   {:.0} ms · {} · {}   {} {}",
                        r.millis,
                        size(r.body.len()),
                        r.version,
                        entry.method,
                        r.url
                    ),
                    Some(DIM),
                ),
            ]));
            if !entry.checks.is_empty() {
                b.push(Block::Rows(entry.checks.iter().map(check_row).collect()));
            }
        }
        match s.tab {
            Tab::Body => match &s.shown {
                None => b.push(Block::Spans(vec![span(
                    "Send a request: ▶ Send above it in a .http file, or Send here with the cursor in it.",
                    Some(DIM),
                )])),
                Some(entry) => {
                    b.push(bar(vec![button("Copy", "copy-body", ""), button("Open in a tab", "open-body", "")]));
                    let text = entry.response.pretty();
                    b.push(Block::Code(if text.is_empty() { "(no body)".to_owned() } else { text }));
                }
            },
            Tab::Headers => {
                if let Some(entry) = &s.shown {
                    let rows = entry
                        .response
                        .headers
                        .iter()
                        .map(|(k, v)| Row {
                            cells: vec![
                                Span { text: k.clone(), color: None, bold: true, monospace: true },
                                Span { text: v.clone(), color: None, bold: false, monospace: true },
                            ],
                            buttons: vec![],
                        })
                        .collect();
                    b.push(Block::Rows(rows));
                }
            }
            Tab::History => {
                if s.history.is_empty() {
                    b.push(Block::Spans(vec![span(
                        "Responses to this file's requests are kept here (the last 30).",
                        Some(DIM),
                    )]));
                } else {
                    b.push(Block::Spans(vec![span("Show one; A and B choose two to compare.", Some(DIM))]));
                    let rows = s
                        .history
                        .iter()
                        .enumerate()
                        .map(|(i, e)| {
                            let a = if s.pick.0 == Some(i) { "▸ A" } else { "A" };
                            let bb = if s.pick.1 == Some(i) { "▸ B" } else { "B" };
                            Row {
                                cells: vec![
                                    span(time_of_day(e.when), Some(DIM)),
                                    span(e.response.status.to_string(), Some(status_color(e.response.status))),
                                    Span {
                                        text: format!("{} {}", e.method, e.url),
                                        color: None,
                                        bold: false,
                                        monospace: true,
                                    },
                                    span(format!("{:.0} ms", e.response.millis), Some(DIM)),
                                ],
                                buttons: vec![
                                    button("Show", "history-show", &i.to_string()),
                                    button(a, "pick-a", &i.to_string()),
                                    button(bb, "pick-b", &i.to_string()),
                                ],
                            }
                        })
                        .collect();
                    b.push(Block::Rows(rows));
                    b.push(bar(vec![button("Forget this file's history", "forget", "")]));
                }
            }
            Tab::Compare => {
                let get = |p: Option<usize>| p.and_then(|i| s.history.get(i));
                match (get(s.pick.0), get(s.pick.1)) {
                    (Some(a), Some(bb)) => {
                        b.push(Block::Spans(vec![span(
                            format!(
                                "A: {} {} at {}   B: {} {} at {}",
                                a.method,
                                a.url,
                                time_of_day(a.when),
                                bb.method,
                                bb.url,
                                time_of_day(bb.when)
                            ),
                            Some(DIM),
                        )]));
                        let lines = request::compare(&a.response, &bb.response);
                        if lines.iter().all(|(m, _)| *m == ' ') {
                            b.push(Block::Spans(vec![span("The same, but for dates and request ids.", Some(GREEN))]));
                        }
                        let text: Vec<String> = lines.iter().map(|(m, l)| format!("{m}{l}")).collect();
                        b.push(Block::Diff(text.join("\n")));
                    }
                    _ => b.push(Block::Spans(vec![span("Choose A and B in History.", Some(DIM))])),
                }
            }
            Tab::All => match &s.all {
                None => b.push(Block::Spans(vec![span(
                    "Run all sends every request of the file in front, one after the other, and checks their \
                     # @assert lines.",
                    Some(DIM),
                )])),
                Some(all) => {
                    let (text, color) = summary(all);
                    b.push(Block::Spans(vec![
                        Span { text: text.clone(), color: Some(color), bold: true, monospace: false },
                        span(format!("   {}", all.path), Some(DIM)),
                    ]));
                    b.push(Block::Rows(all.done.iter().enumerate().flat_map(|(i, o)| outcome_rows(i, o)).collect()));
                }
            },
        }
        b
    });
    host::set_panel("http", &blocks);
}

// ----- commands -----------------------------------------------------------------------------

fn command(id: &str, arg: &str) -> Result<(), String> {
    match id {
        "send" => send(arg)?,
        "curl" => {
            let (path, file, req) = request_at(arg)?;
            let (ready, _) = ready(&path, &file, &req)?;
            host::copy_text(&request::curl_line(&ready));
            host::show_message("Copied the request as a curl command");
            return Ok(());
        }
        "run-all" => {
            if let Err(e) = run_all() {
                with(|s| s.error = Some(e));
            }
        }
        "stop" => {
            let job = with(|s| {
                let all = s.all.as_mut().filter(|a| a.running)?;
                all.stopped = true;
                s.sending.as_ref().map(|x| x.job)
            });
            if let Some(job) = job {
                host::cancel_job(job);
            }
        }
        "go" => {
            if let Some(path) = with(|s| s.all.as_ref().map(|a| a.path.clone())) {
                return host::open_location(&path, arg.parse().unwrap_or(1));
            }
        }
        "all-show" => with(|s| {
            let i = arg.parse::<usize>().unwrap_or(usize::MAX);
            let entry = s.all.as_ref().and_then(|a| a.done.get(i)).and_then(|o| o.result.as_ref().ok()).cloned();
            if let Some(e) = entry {
                s.shown = Some(e);
                s.tab = Tab::Body;
            }
        }),
        "show" => {
            if let Ok(Some(doc)) = host::active_document()
                && request::is_http_file(&doc.path)
            {
                show_file(&doc.path);
                let envs = request::environments(&doc.path, &read);
                with(|s| s.envs = envs);
            }
        }
        "env" => with(|s| {
            if let Some(file) = &s.file {
                let key = request::folder_of(file);
                if arg.is_empty() {
                    s.env.remove(&key);
                } else {
                    s.env.insert(key, arg.to_owned());
                }
            }
        }),
        "tab" => with(|s| {
            s.tab = match arg {
                "headers" => Tab::Headers,
                "history" => Tab::History,
                "compare" => Tab::Compare,
                "all" => Tab::All,
                _ => Tab::Body,
            }
        }),
        "copy-body" => {
            if let Some(text) = with(|s| s.shown.as_ref().map(|e| e.response.pretty())) {
                host::copy_text(&text);
            }
            return Ok(());
        }
        "open-body" => {
            if let Some(text) = with(|s| s.shown.as_ref().map(|e| e.response.pretty())) {
                host::open_text(&text);
            }
            return Ok(());
        }
        "history-show" => with(|s| {
            if let Some(e) = arg.parse::<usize>().ok().and_then(|i| s.history.get(i)) {
                s.shown = Some(e.clone());
                s.tab = Tab::Body;
            }
        }),
        "pick-a" => with(|s| s.pick.0 = arg.parse().ok()),
        "pick-b" => with(|s| s.pick.1 = arg.parse().ok()),
        "forget" => {
            let file = with(|s| s.file.clone()).ok_or("no file")?;
            let mut all = History::read(&host::storage_read());
            all.files.remove(&file);
            host::storage_write(&serde_json::to_string(&all).unwrap_or_default())?;
            with(|s| {
                s.history.clear();
                s.pick = (None, None);
            });
        }
        _ => return Err(format!("unknown command {id}")),
    }
    render();
    Ok(())
}

struct Plugin;

impl Guest for Plugin {
    fn activate() -> Result<(), String> {
        lenses();
        Ok(())
    }

    fn run_command(id: String, argument: String) -> Result<(), String> {
        command(&id, &argument)
    }

    fn on_event(event: Event) {
        match event {
            Event::JobFinished(job) => finished(job),
            Event::Opened(_) | Event::ActiveChanged(_) => lenses(),
            Event::Edited(path) => {
                // Lines move as it's edited: what failed is said again at the next run.
                if with(|s| s.failed.remove(&path).is_some()) {
                    mark(&path);
                }
                lenses();
            }
            _ => {}
        }
    }
}

export!(Plugin);
