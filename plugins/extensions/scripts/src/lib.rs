//! Scripts and Settings: what shell scripts delete or overwrite, what breaks them in plain sh or on
//! another system, cron lines in words with their next runs, and settings files side by side.
//! Everything is read while you type; nothing is run.

// The bindings wit-bindgen writes.
#![allow(clippy::too_many_arguments)]

wit_bindgen::generate!({
    path: "../../../crates/coiman-core/wit/plugin.wit",
    world: "plugin",
});

pub mod checks;
pub mod cron;
pub mod settings;
pub mod shell;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use checks::{Act, Dialect};
use coiman::plugin::host;
use coiman::plugin::types::{Block, Button, CodeLens, FileLink, Problem, Row, Severity, Span};
use settings::Reader;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
    Information,
}

/// A problem in a text: places count characters from its start.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub start: usize,
    pub end: usize,
    pub level: Level,
    pub message: String,
}

const MAX_FILES: u32 = 20_000;
/// Files read per step, and bytes of one at most.
const STEP: usize = 60;
const MAX_TEXT: usize = 1 << 20;
const MAX_FOLDERS: usize = 200;
const MAX_ROWS: usize = 300;
const RED: u32 = 0xE5484D;
const AMBER: u32 = 0xE2A33D;
const GREEN: u32 = 0x3FB950;
const DIM: u32 = 0x8B949E;

/// What a file turned out to be.
#[derive(Default)]
struct Read {
    script: Option<Dialect>,
    /// (line, what it does, to what).
    effects: Vec<(usize, Act, String)>,
    elsewhere: Vec<(usize, String)>,
    crons: Vec<cron::Line>,
    problems: usize,
    /// Its lines end as Windows ends them.
    crlf: bool,
}

#[derive(Default)]
struct State {
    files: BTreeMap<String, Read>,
    folders: BTreeSet<String>,
    queue: Vec<String>,
    next: usize,
    reading: bool,
    scanned: bool,
    settings_shown: bool,
    groups: Vec<settings::Group>,
    /// Keys the editor's own environment has.
    here: BTreeSet<String>,
    /// The files given problems or lenses, so that they can be taken away.
    marked: BTreeSet<String>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(State::default))
}

fn plural(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

fn span(text: impl Into<String>, color: Option<u32>) -> Span {
    Span { text: text.into(), color, bold: false, monospace: false }
}

fn button(label: &str, command: &str, argument: &str) -> Button {
    Button { label: label.to_owned(), command: command.to_owned(), argument: argument.to_owned() }
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// A file's text: the active editor's (unsaved changes too) when it's that file, else as saved.
fn text_of(path: &str) -> Option<String> {
    let mut text = match host::active_document() {
        Ok(Some(doc)) if doc.path == path => doc.text,
        _ => host::read_file(path).ok()?,
    };
    if text.len() > MAX_TEXT {
        let mut at = MAX_TEXT;
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        text.truncate(at);
    }
    Some(text)
}

/// Whether a file could hold a script or cron lines, by its name.
fn candidate(path: &str) -> bool {
    let name = file_name(path);
    name.ends_with(".sh") || name.ends_with(".bash") || cron::kind(path).is_some() || !name.contains('.')
}

// ----- reading -------------------------------------------------------------------------------

/// Turns places in a text into the editor's: 1-based lines, 0-based columns.
fn problems(text: &str, found: &[Found]) -> Vec<Problem> {
    let starts: Vec<usize> =
        std::iter::once(0).chain(text.chars().enumerate().filter(|(_, c)| *c == '\n').map(|(i, _)| i + 1)).collect();
    let length = text.chars().count();
    found
        .iter()
        .map(|f| {
            let line = starts.partition_point(|s| *s <= f.start) - 1;
            let line_end = starts.get(line + 1).map_or(length, |next| next - 1);
            Problem {
                line: line as u32 + 1,
                start: (f.start - starts[line]) as u32,
                end: (f.end.min(line_end).max(f.start + 1) - starts[line]) as u32,
                severity: match f.level {
                    Level::Error => Severity::Error,
                    Level::Warning => Severity::Warning,
                    Level::Information => Severity::Information,
                },
                message: f.message.clone(),
            }
        })
        .collect()
}

fn mark(path: &str, text: &str, found: &[Found], lenses: &[CodeLens]) {
    let nothing = found.is_empty() && lenses.is_empty();
    if nothing && !with(|s| s.marked.remove(path)) {
        return;
    }
    if !nothing {
        with(|s| s.marked.insert(path.to_owned()));
    }
    host::set_problems(path, &problems(text, found));
    host::set_code_lenses(path, lenses);
}

/// Minutes since 1970, in UTC and as this computer's clock has them.
fn now() -> (i64, i64) {
    let c = host::now();
    let utc = c.unix_millis.div_euclid(60_000);
    (utc, utc + i64::from(c.utc_offset_minutes))
}

fn next_run(line: &cron::Line, count: usize) -> Vec<String> {
    let (utc, local) = now();
    let zone = if line.utc { " UTC" } else { "" };
    line.cron.next(if line.utc { utc } else { local }, count).into_iter().map(|t| cron::when(t) + zone).collect()
}

/// Reads one file: its problems go to the editor, the rest is kept for the panel.
fn read(path: &str, text: &str) {
    let mut r = Read::default();
    let mut found = Vec::new();
    let mut lenses = Vec::new();
    if let Some(kind) = cron::kind(path) {
        let (lines, bad) = cron::read(text, kind);
        for l in &lines {
            let title = match next_run(l, 1).first() {
                Some(next) => format!("{} · next {next}", l.cron.words()),
                None => l.cron.words(),
            };
            lenses.push(CodeLens { line: l.line as u32, title, command: "show".into(), argument: String::new() });
        }
        r.crons = lines;
        found = bad;
    } else if let Some(dialect) = checks::dialect(path, text) {
        let report = checks::check(text, dialect);
        let mut lines = LineOf::new(text);
        r.effects = report.effects.into_iter().map(|e| (lines.of(e.at), e.act, e.what)).collect();
        r.elsewhere = report.elsewhere.into_iter().map(|(at, what)| (lines.of(at), what)).collect();
        r.script = Some(dialect);
        r.crlf = text.lines().count() > 1 && text.split('\n').next().is_some_and(|l| l.ends_with('\r'));
        found = report.found;
    }
    r.problems = found.len();
    mark(path, text, &found, &lenses);
    with(|s| {
        if r.script.is_some() || !r.crons.is_empty() || r.problems > 0 {
            s.files.insert(path.to_owned(), r);
        } else {
            s.files.remove(path);
        }
    });
}

struct LineOf(Vec<usize>);

impl LineOf {
    fn new(text: &str) -> Self {
        LineOf(text.chars().enumerate().filter(|(_, c)| *c == '\n').map(|(i, _)| i).collect())
    }
    fn of(&mut self, at: usize) -> usize {
        self.0.partition_point(|n| *n < at) + 1
    }
}

fn scan() -> Result<(), String> {
    let all = host::list_files("", MAX_FILES)?;
    let mut folders: BTreeSet<String> = BTreeSet::from([String::new()]);
    for p in &all {
        let name = file_name(p);
        let project = ["package.json", "pyproject.toml", "Cargo.toml", "go.mod", "composer.json", "Gemfile"];
        let compose = name.starts_with("docker-compose") || name.starts_with("compose.");
        if project.contains(&name) || compose || name.starts_with("appsettings") || settings::is_env(name) {
            folders.insert(folder_of(p).to_owned());
        }
    }
    with(|s| {
        s.files.clear();
        s.folders = folders.into_iter().take(MAX_FOLDERS).collect();
        s.queue = all.into_iter().filter(|p| candidate(p)).collect();
        s.next = 0;
        s.reading = true;
    });
    render();
    host::continue_later("scan");
    Ok(())
}

fn step() {
    let (paths, done) = with(|s| {
        let end = (s.next + STEP).min(s.queue.len());
        let paths = s.queue[s.next..end].to_vec();
        s.next = end;
        (paths, end >= s.queue.len())
    });
    for path in paths {
        if let Some(text) = text_of(&path) {
            read(&path, &text);
        }
    }
    if !done {
        host::continue_later("scan");
        return;
    }
    with(|s| {
        s.reading = false;
        s.scanned = true;
    });
    if with(|s| s.settings_shown) {
        read_settings();
    }
    render();
}

/// The `.env` and `appsettings` files, folder by folder. Git mostly ignores the first, so the
/// folders are read rather than the project's list of files.
fn read_settings() {
    let mut groups = Vec::new();
    for folder in with(|s| s.folders.clone()) {
        let Ok(entries) = host::read_dir(if folder.is_empty() { "." } else { &folder }) else { continue };
        let at = |name: &str| if folder.is_empty() { name.to_owned() } else { format!("{folder}/{name}") };
        let mut names: Vec<String> = entries.into_iter().filter(|e| !e.is_dir).map(|e| e.name).collect();
        names.sort();
        let mut envs = Vec::new();
        for name in names.iter().filter(|n| settings::is_env(n)) {
            let Some(text) = text_of(&at(name)) else { continue };
            let (file, found) = settings::env(&at(name), &text);
            mark(&at(name), &text, &found, &[]);
            envs.push(file);
        }
        if !envs.is_empty() {
            let package = host::read_file(&at("package.json")).ok();
            let reader = settings::reader(package.as_deref());
            groups.push(settings::Group { folder: folder.clone(), reader, files: envs });
        }
        let apps: Vec<settings::File> = names
            .iter()
            .filter(|n| settings::is_app(n))
            .filter_map(|n| Some(settings::app(&at(n), &text_of(&at(n))?)))
            .collect();
        if !apps.is_empty() {
            groups.push(settings::Group { folder, reader: Reader::DotNet, files: apps });
        }
    }
    let keys: BTreeSet<String> =
        groups.iter().flat_map(|g| g.files.iter().flat_map(|f| f.keys.iter().map(|k| k.0.clone()))).collect();
    // .NET reads `A:B` from the variable `A__B`.
    let here =
        keys.into_iter().filter(|k| matches!(host::environment_variable(&k.replace(':', "__")), Ok(Some(_)))).collect();
    with(|s| {
        s.groups = groups;
        s.here = here;
    });
}

/// A file changed (opened, edited, saved): read it again.
fn changed(path: &str) {
    if path.is_empty() || with(|s| s.reading) {
        return;
    }
    let name = file_name(path);
    if settings::is_env(name) || settings::is_app(name) {
        let compared = with(|s| {
            s.folders.insert(folder_of(path).to_owned());
            s.scanned && s.settings_shown
        });
        if compared {
            read_settings();
            render();
        } else if settings::is_env(name)
            && let Some(text) = text_of(path)
        {
            let (_, found) = settings::env(path, &text);
            mark(path, &text, &found, &[]);
        }
        return;
    }
    if candidate(path)
        && let Some(text) = text_of(path)
    {
        read(path, &text);
        if with(|s| s.scanned) {
            render();
        }
    }
}

fn gone(paths: &[String]) {
    for p in paths {
        let under = format!("{p}/");
        let mine = |f: &String| f == p || f.starts_with(&under);
        let marked: Vec<String> = with(|s| {
            s.files.retain(|f, _| !mine(f));
            s.marked.iter().filter(|f| mine(f)).cloned().collect()
        });
        for m in marked {
            mark(&m, "", &[], &[]);
        }
    }
    if with(|s| s.scanned) {
        if with(|s| s.settings_shown) {
            read_settings();
        }
        render();
    }
}

// ----- the panel -----------------------------------------------------------------------------

fn link(text: String, detail: String, path: &str, line: usize) -> FileLink {
    FileLink { text, detail, path: path.to_owned(), line: line.max(1) as u32 }
}

fn scripts_blocks(s: &State, b: &mut Vec<Block>) {
    let scripts: Vec<(&String, &Read)> = s.files.iter().filter(|(_, r)| r.script.is_some()).collect();
    let crons: Vec<(&String, &cron::Line)> =
        s.files.iter().flat_map(|(p, r)| r.crons.iter().map(move |c| (p, c))).collect();
    if scripts.is_empty() && crons.is_empty() {
        b.push(Block::Text("No shell scripts and no cron lines in this folder.".into()));
        return;
    }
    if !crons.is_empty() {
        b.push(Block::Heading(format!("Cron lines ({})", crons.len())));
        let links = crons.iter().map(|(path, c)| {
            let next = next_run(c, 3);
            let next = if next.is_empty() { String::new() } else { format!(" · next: {}", next.join(", ")) };
            link(format!("{} ({})", c.cron.words(), c.text), format!("{path}:{}{next}", c.line), path, c.line)
        });
        b.push(Block::Links(links.collect()));
    }
    if !scripts.is_empty() {
        b.push(Block::Heading(format!("Scripts ({})", scripts.len())));
    }
    for (path, r) in scripts {
        let what = match r.script {
            Some(Dialect::Sh) => "sh",
            Some(Dialect::Bash) => "bash",
            _ => "shell, no first line that says which",
        };
        let state = if r.problems > 0 { plural(r.problems, "problem") } else { "no problems".into() };
        let mut links = vec![link(path.clone(), format!("{what} · {state}"), path, 1)];
        for (line, act, what) in &r.effects {
            let act = if *act == Act::Deletes { "Deletes" } else { "Overwrites" };
            links.push(link(format!("    {act} {what}"), format!("line {line}"), path, *line));
        }
        for (line, what) in &r.elsewhere {
            links.push(link(format!("    {what}"), format!("line {line}"), path, *line));
        }
        if r.crlf {
            let text = "    Its lines end as on Windows: Linux and macOS can't start it like this".to_owned();
            links.push(link(text, "unless Git changes them".into(), path, 1));
        }
        b.push(Block::Links(links));
    }
}

fn settings_blocks(s: &State, b: &mut Vec<Block>) {
    if s.groups.is_empty() {
        b.push(Block::Text("No .env files and no appsettings.json in this folder.".into()));
        return;
    }
    b.push(Block::Text("Secrets are hidden, and told apart only by whether they are the same.".into()));
    for g in &s.groups {
        b.push(Block::Heading(if g.folder.is_empty() { "The open folder".into() } else { g.folder.clone() }));
        b.push(Block::Spans(vec![span(g.reader.says(), Some(DIM))]));
        for (path, keys) in g.missing() {
            let text = format!("{} lacks {}, which the example has", file_name(&path), keys.join(", "));
            b.push(Block::Spans(vec![span(text, Some(AMBER))]));
        }
        let bold = |t: &str| Span { text: t.to_owned(), color: None, bold: true, monospace: false };
        let mut head = vec![bold("Key")];
        head.extend(g.files.iter().map(|f| bold(f.name())));
        head.push(bold(""));
        head.extend(g.modes().iter().map(|m| bold(&if m.is_empty() { "Wins".into() } else { format!("Wins in {m}") })));
        let mut rows = vec![Row { cells: head, buttons: Vec::new() }];
        let all = g.rows();
        for r in all.iter().take(MAX_ROWS) {
            let mut cells = vec![Span { text: r.key.clone(), color: None, bold: false, monospace: true }];
            cells.extend(r.cells.iter().map(|c| match c {
                Some(v) if v == "hidden" || v == "empty" => span(v.clone(), Some(DIM)),
                Some(v) => Span { text: v.clone(), color: None, bold: false, monospace: true },
                None => span("—", Some(DIM)),
            }));
            let real = g.files.iter().zip(&r.cells).filter(|(f, c)| !f.example() && c.is_some()).count();
            cells.push(match real {
                0 | 1 => span("", None),
                _ if r.differs => span("differs", Some(AMBER)),
                _ => span("the same", Some(GREEN)),
            });
            cells.extend(r.wins.iter().map(|(_, file)| match file {
                _ if s.here.contains(&r.key) => span("the environment", Some(AMBER)),
                Some(f) => span(f.clone(), None),
                None => span("not set", Some(RED)),
            }));
            rows.push(Row { cells, buttons: vec![button("Open", "open", &format!("{}:{}", r.path, r.line))] });
        }
        b.push(Block::Rows(rows));
        if all.len() > MAX_ROWS {
            b.push(Block::Text(format!("{} more keys", all.len() - MAX_ROWS)));
        }
    }
}

fn render() {
    let mut blocks = Vec::new();
    with(|s| {
        let here = |shown: bool, label: &str| if shown { format!("▸ {label}") } else { label.to_owned() };
        blocks.push(Block::Rows(vec![Row {
            cells: Vec::new(),
            buttons: vec![
                button(&here(!s.settings_shown, "Scripts and cron lines"), "show", ""),
                button(&here(s.settings_shown, "Settings files"), "settings", ""),
                button("Read again", "rescan", ""),
            ],
        }]));
        if s.reading {
            blocks.push(Block::Text(format!("Reading the files: {} of {}…", s.next, s.queue.len())));
        } else if s.settings_shown {
            settings_blocks(s, &mut blocks);
        } else {
            scripts_blocks(s, &mut blocks);
        }
    });
    host::set_panel("scripts", &blocks);
}

fn command(id: &str, argument: &str) -> Result<(), String> {
    match id {
        "show" | "settings" => {
            let (scanned, reading) = with(|s| {
                s.settings_shown = id == "settings";
                (s.scanned, s.reading)
            });
            if reading {
                render();
            } else if scanned {
                if id == "settings" {
                    read_settings();
                }
                render();
            } else {
                scan()?;
            }
        }
        "rescan" => scan()?,
        "open" => {
            let (path, line) = argument.rsplit_once(':').ok_or("no place")?;
            host::open_location(path, line.parse().unwrap_or(1))?;
        }
        _ => return Err(format!("unknown command {id}")),
    }
    Ok(())
}

struct Plugin;

impl Guest for Plugin {
    fn activate() -> Result<(), String> {
        Ok(())
    }

    fn run_command(id: String, argument: String) -> Result<(), String> {
        command(&id, &argument)
    }

    fn on_event(event: Event) {
        match event {
            Event::Resumed(t) if t == "scan" => step(),
            Event::Opened(p) | Event::Saved(p) | Event::Edited(p) | Event::ActiveChanged(p) => changed(&p),
            Event::Deleted(paths) => gone(&paths),
            Event::Renamed((from, to)) => {
                gone(&[from]);
                changed(&to);
            }
            _ => {}
        }
    }
}

export!(Plugin);
