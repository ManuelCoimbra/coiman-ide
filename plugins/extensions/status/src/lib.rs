//! Project Status: one panel with the state of the open folder (git branch, ahead and behind,
//! uncommitted and untracked files, the last commit, languages and file counts), outdated
//! project conventions with what to use now, and suggestions about the project's structure.
//! It reads the project in steps (`continue-later`) and again when a file is saved.
//! Suggestions can be dismissed per project; the list is kept in the plugin's own storage.

// The bindings wit-bindgen writes.
#![allow(clippy::too_many_arguments)]

wit_bindgen::generate!({
    path: "../../../crates/coiman-core/wit/plugin.wit",
    world: "plugin",
});

pub mod conventions;
pub mod finding;
pub mod gitinfo;
pub mod scan;
pub mod structure;
pub mod versions;

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;

use coiman::plugin::host;
use coiman::plugin::types::{Block, Button, JobResult, Row, Span, Table};
use finding::Finding;
use gitinfo::{Commit, Status};
use scan::Scan;

const MAX_FILES: u32 = 20_000;
/// Files read per step, and bytes per step at most.
const STEP: usize = 150;
const STEP_BYTES: usize = 1 << 20;

const RED: u32 = 0xE5484D;
const AMBER: u32 = 0xE2A33D;
const GREEN: u32 = 0x3FB950;
const DIM: u32 = 0x8B949E;

/// Where `git ls-files` looks for committed build output.
const OUTPUT_PATHSPECS: [&str; 4] =
    [":(glob)**/target/**", ":(glob)**/node_modules/**", ":(glob)**/dist/**", ":(glob)**/__pycache__/**"];

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Status,
    Conventions,
    Suggestions,
}

const TABS: [(Tab, &str, &str); 3] = [
    (Tab::Status, "status", "Status"),
    (Tab::Conventions, "conventions", "Conventions"),
    (Tab::Suggestions, "suggestions", "Suggestions"),
];

#[derive(Clone, Copy)]
enum Job {
    Status,
    Log,
    Output,
}

#[derive(Default)]
struct Git {
    status: Option<Result<Status, String>>,
    commit: Option<Result<Option<Commit>, String>>,
    /// Build output folders git tracks, and how many files each.
    output: Option<Vec<(String, usize)>>,
}

#[derive(Default)]
struct State {
    /// The open folder's path: dismissals are kept per project.
    project: String,
    scan: Option<Scan>,
    queue: Vec<String>,
    next: usize,
    reading: bool,
    /// Read again once this pass ends (a file was saved during it).
    again: bool,
    /// A pass has finished: the lists below are the project's.
    read: bool,
    files: usize,
    languages: Vec<(&'static str, usize)>,
    conventions: Vec<Finding>,
    suggestions: Vec<Finding>,
    git: Git,
    jobs: HashMap<u64, Job>,
    tab: Tab,
    show_dismissed: bool,
    dismissed: BTreeSet<String>,
    /// When the last pass ended (milliseconds since 1970, local).
    refreshed: Option<i64>,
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

fn bold(text: impl Into<String>) -> Span {
    Span { text: text.into(), color: None, bold: true, monospace: false }
}

fn button(label: &str, command: &str, argument: &str) -> Button {
    Button { label: label.to_owned(), command: command.to_owned(), argument: argument.to_owned() }
}

// ----- dismissals ------------------------------------------------------------------------------

/// The plugin's storage: one dismissal per line, `project<TAB>key`.
fn load_dismissed(project: &str) -> BTreeSet<String> {
    host::storage_read()
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(p, _)| *p == project)
        .map(|(_, k)| k.to_owned())
        .collect()
}

fn save_dismissed(project: &str, keys: &BTreeSet<String>) -> Result<(), String> {
    let mut lines: Vec<String> = host::storage_read()
        .lines()
        .filter(|l| l.split_once('\t').is_some_and(|(p, _)| p != project))
        .map(str::to_owned)
        .collect();
    lines.extend(keys.iter().map(|k| format!("{project}\t{k}")));
    let mut text = lines.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    host::storage_write(&text)
}

// ----- reading ---------------------------------------------------------------------------------

fn start() -> Result<(), String> {
    let files = host::list_files("", MAX_FILES)?;
    let project = host::workspace_path().unwrap_or_default();
    let dismissed = load_dismissed(&project);
    let scan = Scan::new(files);
    let queue = scan.to_read();
    with(|s| {
        if s.project != project {
            // Another folder: what was found belongs to the last one.
            s.read = false;
            s.conventions.clear();
            s.suggestions.clear();
            s.git = Git::default();
        }
        s.project = project;
        s.dismissed = dismissed;
        s.files = scan.files.len();
        s.languages = structure::languages(&scan.files);
        s.scan = Some(scan);
        s.queue = queue;
        s.next = 0;
        s.reading = true;
        s.again = false;
        s.jobs.clear();
    });
    start_git();
    render();
    host::continue_later("scan");
    Ok(())
}

fn start_git() {
    let run = |args: Vec<String>, job: Job| match host::start_job("git", &args, "") {
        Ok(id) => {
            with(|s| s.jobs.insert(id, job));
            Ok(())
        }
        Err(e) => Err(e),
    };
    let owned = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let status = run(owned(&["status", "--porcelain=v2", "--branch"]), Job::Status);
    if let Err(e) = status {
        with(|s| {
            s.git.status = Some(Err(format!("Git can't run: {e}")));
            s.git.commit = None;
            s.git.output = None;
        });
        return;
    }
    if let Err(e) = run(owned(&gitinfo::LOG_ARGS), Job::Log) {
        with(|s| s.git.commit = Some(Err(e)));
    }
    let mut ls = owned(&["ls-files", "--"]);
    ls.extend(OUTPUT_PATHSPECS.iter().map(|s| (*s).to_owned()));
    let _ = run(ls, Job::Output);
}

fn step() {
    let done = with(|s| {
        let Some(scan) = s.scan.as_mut() else { return true };
        let mut bytes = 0;
        let end = (s.next + STEP).min(s.queue.len());
        while s.next < end && bytes < STEP_BYTES {
            let path = &s.queue[s.next];
            if let Ok(text) = host::read_file(path) {
                bytes += text.len();
                scan.read(path, &text);
            }
            s.next += 1;
        }
        s.next >= s.queue.len()
    });
    if !done {
        render();
        host::continue_later("scan");
        return;
    }
    let again = with(|s| {
        if let Some(mut scan) = s.scan.take() {
            let (c, g) = scan.finish();
            s.conventions = c;
            s.suggestions = g;
        }
        s.reading = false;
        s.read = true;
        let clock = host::now();
        s.refreshed = Some(clock.unix_millis + i64::from(clock.utc_offset_minutes) * 60_000);
        std::mem::take(&mut s.again)
    });
    if again {
        let _ = start();
        return;
    }
    render();
}

fn git_done(job: JobResult) {
    let Some(kind) = with(|s| s.jobs.remove(&job.id)) else { return };
    let ok = job.exit_code == Some(0);
    let err = || {
        let e = job.stderr.lines().find(|l| !l.trim().is_empty()).unwrap_or("git failed").trim().to_owned();
        if e.contains("not a git repository") { "Not a Git repository.".to_owned() } else { e }
    };
    with(|s| match kind {
        Job::Status => s.git.status = Some(if ok { Ok(gitinfo::parse_status(&job.stdout)) } else { Err(err()) }),
        Job::Log => s.git.commit = Some(if ok { Ok(gitinfo::parse_log(&job.stdout)) } else { Err(err()) }),
        // An empty repository or none: nothing committed.
        Job::Output => s.git.output = Some(if ok { structure::committed_output(&job.stdout) } else { Vec::new() }),
    });
    render();
}

// ----- the panel ---------------------------------------------------------------------------------

/// The suggestions, with the build output git tracks.
fn all_suggestions(s: &State) -> Vec<Finding> {
    let mut v = s.suggestions.clone();
    if let Some(out) = &s.git.output {
        structure::committed(out, &mut v);
    }
    v
}

fn render() {
    let blocks = with(|s| {
        let suggestions = all_suggestions(s);
        let live = |v: &[Finding]| v.iter().filter(|f| !s.dismissed.contains(&f.key())).count();
        let (nc, ns) = (live(&s.conventions), live(&suggestions));
        let mut tabs: Vec<Button> = TABS
            .iter()
            .map(|(tab, id, name)| {
                let n = match tab {
                    Tab::Status => 0,
                    Tab::Conventions => nc,
                    Tab::Suggestions => ns,
                };
                let mark = if *tab == s.tab { "▸ " } else { "" };
                button(&if n > 0 { format!("{mark}{name}  {n}") } else { format!("{mark}{name}") }, "tab", id)
            })
            .collect();
        tabs.push(button("Read again", "rescan", ""));
        let mut b = vec![Block::Rows(vec![Row { cells: vec![], buttons: tabs }])];
        if s.reading {
            let what = if s.read { "Reading the project again" } else { "Reading the project" };
            b.push(Block::Spans(vec![span(format!("{what}: {} of {} files…", s.next, s.queue.len()), Some(DIM))]));
            if !s.read {
                return b;
            }
        }
        match s.tab {
            Tab::Status => status(s, nc, ns, &mut b),
            Tab::Conventions => findings(s, &s.conventions, true, &mut b),
            Tab::Suggestions => findings(s, &suggestions, false, &mut b),
        }
        b
    });
    host::set_panel("status", &blocks);
}

fn status(s: &State, nc: usize, ns: usize, b: &mut Vec<Block>) {
    b.push(Block::Heading("Git".into()));
    match &s.git.status {
        None => b.push(Block::Spans(vec![span("Asking git…", Some(DIM))])),
        Some(Err(e)) => b.push(Block::Spans(vec![span(e, Some(AMBER))])),
        Some(Ok(g)) => {
            let mut line = vec![span("Branch ", Some(DIM))];
            match &g.branch {
                Some(name) => line.push(bold(name)),
                None => line.push(bold(format!("none (detached at {})", g.commit))),
            }
            match &g.upstream {
                Some(up) if g.ahead == 0 && g.behind == 0 => {
                    line.push(span(format!("  up to date with {up}"), Some(GREEN)))
                }
                Some(up) => line.push(span(
                    format!("  {} ahead, {} behind {up}", g.ahead, g.behind),
                    Some(if g.behind > 0 { AMBER } else { DIM }),
                )),
                None => line.push(span("  no upstream branch", Some(DIM))),
            }
            b.push(Block::Spans(line));
            let clean = g.changed == 0 && g.untracked == 0 && g.conflicts == 0;
            let mut work = vec![span(
                format!("{} uncommitted, {} untracked", plural(g.changed, "file"), g.untracked),
                Some(if clean { GREEN } else { AMBER }),
            )];
            if g.conflicts > 0 {
                work.push(span(format!(", {} with merge conflicts", g.conflicts), Some(RED)));
            }
            b.push(Block::Spans(work));
            match &s.git.commit {
                Some(Ok(Some(c))) => {
                    let clock = host::now();
                    let now = clock.unix_millis / 1000;
                    b.push(Block::Spans(vec![
                        span("Last commit ", Some(DIM)),
                        Span { text: c.hash.clone(), color: None, bold: false, monospace: true },
                        span(format!("  {}", c.subject), None),
                        span(
                            format!(
                                "  {}, {} ({})",
                                c.author,
                                gitinfo::date(c.time, clock.utc_offset_minutes),
                                gitinfo::ago(c.time, now)
                            ),
                            Some(DIM),
                        ),
                    ]))
                }
                Some(Ok(None)) | Some(Err(_)) => b.push(Block::Spans(vec![span("No commits yet.", Some(DIM))])),
                None => {}
            }
        }
    }

    b.push(Block::Heading("Files".into()));
    b.push(Block::Text(format!("{} (files git ignores left out).", plural(s.files, "file"))));
    if !s.languages.is_empty() {
        b.push(Block::Table(Table {
            headers: vec!["Language".into(), "Files".into()],
            rows: s.languages.iter().map(|(l, n)| vec![(*l).to_owned(), n.to_string()]).collect(),
        }));
    }

    b.push(Block::Heading("Findings".into()));
    if !s.read {
        b.push(Block::Spans(vec![span("Reading…", Some(DIM))]));
    } else {
        let dismissed = s.dismissed.len();
        b.push(Block::Rows(vec![
            Row {
                cells: vec![span(plural(nc, "outdated convention"), Some(if nc > 0 { AMBER } else { GREEN }))],
                buttons: vec![button("Show", "tab", "conventions")],
            },
            Row {
                cells: vec![span(plural(ns, "structure suggestion"), Some(if ns > 0 { AMBER } else { GREEN }))],
                buttons: vec![button("Show", "tab", "suggestions")],
            },
        ]));
        if dismissed > 0 {
            b.push(Block::Spans(vec![span(format!("{} dismissed in this project.", dismissed), Some(DIM))]));
        }
    }

    b.push(Block::Heading("Problems".into()));
    b.push(Block::Text(
        "The errors and warnings the editor and its language servers know of are in the Problems panel \
         (extensions can't read them)."
            .into(),
    ));

    b.push(Block::Heading("More".into()));
    b.push(Block::Text("From the command palette (an extension can only run its own commands):".into()));
    b.push(Block::Bullets(vec![
        "Code Health: Check Project: secrets, security, complexity, TODO notes, duplicates, dependencies".into(),
        "Project: Generate Overview: a page about the project".into(),
        "Docs: Check Links: broken links between the documents".into(),
        "Architecture: the dependency graph and its cycles".into(),
    ]));
    if let Some(t) = s.refreshed {
        let mins = t.div_euclid(60_000).rem_euclid(24 * 60);
        b.push(Block::Spans(vec![span(
            format!("Read at {:02}:{:02}; read again when a file is saved.", mins / 60, mins % 60),
            Some(DIM),
        )]));
    }
}

fn findings(s: &State, all: &[Finding], conventions: bool, b: &mut Vec<Block>) {
    if !s.read {
        return;
    }
    let (live, gone): (Vec<&Finding>, Vec<&Finding>) = all.iter().partition(|f| !s.dismissed.contains(&f.key()));
    if conventions {
        b.push(Block::Text("Settings and code written the way older tools wanted: why, and what to use now.".into()));
    } else {
        b.push(Block::Text(
            "Ways the project's layout could be easier to work in. Dismiss what doesn't fit it.".into(),
        ));
    }
    if live.is_empty() {
        b.push(Block::Spans(vec![span(if conventions { "None found." } else { "No suggestions." }, Some(GREEN))]));
    }
    for f in &live {
        let place = match (f.path.as_str(), f.line) {
            ("", _) => String::new(),
            (p, 0) => p.to_owned(),
            (p, l) => format!("{p}:{l}"),
        };
        let mut buttons = Vec::new();
        if !f.path.is_empty() && f.line > 0 {
            buttons.push(button("Open", "open", &format!("{}:{}", f.path, f.line)));
        }
        buttons.push(button("Dismiss", "dismiss", &f.key()));
        b.push(Block::Rows(vec![Row { cells: vec![bold(&f.what), span(place, Some(DIM))], buttons }]));
        b.push(Block::Spans(vec![span(format!("Why: {}", f.why), Some(DIM))]));
        let label = if conventions { "Now: " } else { "Do: " };
        b.push(Block::Spans(vec![span(label, Some(DIM)), span(&f.fix, None)]));
    }
    if !gone.is_empty() {
        b.push(Block::Separator);
        let label = if s.show_dismissed { "Hide dismissed" } else { "Show dismissed" };
        b.push(Block::Rows(vec![Row {
            cells: vec![span(format!("{} dismissed", gone.len()), Some(DIM))],
            buttons: vec![button(label, "dismissed", "")],
        }]));
        if s.show_dismissed {
            b.push(Block::Rows(
                gone.iter()
                    .map(|f| Row {
                        cells: vec![span(&f.what, Some(DIM)), span(&f.path, Some(DIM))],
                        buttons: vec![button("Restore", "restore", &f.key())],
                    })
                    .collect(),
            ));
        }
    }
    if conventions {
        b.push(Block::Heading(format!("Versions (last checked {})", versions::CHECKED)));
        b.push(Block::Table(Table {
            headers: vec!["What".into(), "Oldest not flagged".into(), "Why".into()],
            rows: versions::TABLE.iter().map(|(w, v, y)| vec![(*w).into(), (*v).into(), (*y).into()]).collect(),
        }));
    }
}

// ----- commands ----------------------------------------------------------------------------------

fn show(tab: Tab) -> Result<(), String> {
    let busy = with(|s| {
        s.tab = tab;
        s.read || s.reading
    });
    if busy {
        render()
    } else {
        start()?
    }
    Ok(())
}

fn refresh() {
    let (shown, reading) = with(|s| (s.read || s.reading, s.reading));
    if reading {
        with(|s| s.again = true);
    } else if shown {
        let _ = start();
    }
}

fn set_dismissed(key: &str, dismiss: bool) -> Result<(), String> {
    let (project, keys) = with(|s| {
        if dismiss {
            s.dismissed.insert(key.to_owned());
        } else {
            s.dismissed.remove(key);
        }
        (s.project.clone(), s.dismissed.clone())
    });
    save_dismissed(&project, &keys)?;
    render();
    Ok(())
}

fn command(id: &str, arg: &str) -> Result<(), String> {
    match id {
        "show" => show(Tab::Status)?,
        "conventions" => show(Tab::Conventions)?,
        "structure" => show(Tab::Suggestions)?,
        "rescan" => {
            if with(|s| s.reading) {
                with(|s| s.again = true);
            } else {
                start()?;
            }
        }
        "tab" => {
            if let Some((tab, ..)) = TABS.iter().find(|(_, i, _)| *i == arg) {
                with(|s| s.tab = *tab);
            }
            render();
        }
        "open" => {
            let (path, line) = arg.rsplit_once(':').ok_or("no place")?;
            host::open_location(path, line.parse().unwrap_or(1))?;
        }
        "dismiss" => set_dismissed(arg, true)?,
        "restore" => set_dismissed(arg, false)?,
        "dismissed" => {
            with(|s| s.show_dismissed = !s.show_dismissed);
            render();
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
            Event::JobFinished(job) => git_done(job),
            Event::Saved(_) | Event::Deleted(_) | Event::Renamed(_) => refresh(),
            _ => {}
        }
    }
}

export!(Plugin);
