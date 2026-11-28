//! Build Insights: the project's build and cache folders with their sizes (cleaned through
//! `cargo clean` after a yes), why cargo built crates again (`cargo build -v` with its
//! fingerprint log), and how a build used its parallel jobs (`cargo build --timings`).

// The bindings wit-bindgen writes.
#![allow(clippy::too_many_arguments)]

wit_bindgen::generate!({
    path: "../../../crates/coiman-core/wit/plugin.wit",
    world: "plugin",
});

pub mod caches;
pub mod rebuild;
pub mod timings;

use std::sync::Mutex;

use caches::{Kind, RUST_PARTS, human, join};
use coiman::plugin::host;
use coiman::plugin::types::{
    Block, Button, DirEntry, FieldKind, Form, FormField, FormValues, JobLine, JobResult, JobSpec, LogLine, LogView,
    PlotSeries, Row, Span, Table,
};
use rebuild::Why;
use timings::Timings;

const RED: u32 = 0xE5484D;
const GREEN: u32 = 0x3FB950;
const ORANGE: u32 = 0xD29922;
const DIM: u32 = 0x8B949E;
const ACCENT: u32 = 0x4493F8;
/// Output lines shown while a job runs.
const LOG_LINES: usize = 400;
/// Output lines kept for reading at the end.
const KEEP_LINES: usize = 200_000;
/// How deep the search for build folders goes.
const SEARCH_DEPTH: u32 = 6;
/// How deep a folder is walked for its size (links can make loops).
const SIZE_DEPTH: u32 = 48;
/// Milliseconds of walking per step before the editor draws a frame.
const STEP_MS: i64 = 40;
/// Samples in the plot of units running at once.
const SAMPLES: usize = 120;
/// The fingerprint log, under both names cargo has used for it.
const FINGERPRINT_LOG: &str = "cargo::compiler::fingerprint=info,cargo::core::compiler::fingerprint=info";

#[derive(Default, PartialEq, Clone, Copy)]
enum Tab {
    #[default]
    Caches,
    Rebuild,
    Timings,
}

/// A build or cache folder found, and what it holds.
struct Found {
    path: String,
    kind: Kind,
    size: u64,
    files: u64,
    /// For a Rust `target/`: bytes per part (`RUST_PARTS`).
    parts: [u64; 4],
    /// The `Cargo.toml` beside a Rust `target/`, for `cargo clean`.
    manifest: Option<String>,
    note: &'static str,
}

enum Work {
    Search { dir: String, depth: u32 },
    Size { found: usize, part: Option<usize>, dir: String, depth: u32 },
}

#[derive(Default)]
struct Scan {
    queue: Vec<Work>,
    found: Vec<Found>,
    dirs: u64,
    unreadable: u64,
    done: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Job {
    Clean,
    NpmVerify,
    Rebuild,
    /// `json`: the first try, with `--timings=html,json`.
    Timings {
        json: bool,
    },
}

/// A `cargo clean` waiting for a yes.
struct Pending {
    args: Vec<String>,
    what: String,
}

#[derive(Default)]
struct State {
    tab: Tab,
    scan: Option<Scan>,
    job: Option<(u64, Job)>,
    output: Vec<String>,
    note: Option<(String, u32)>,
    pending: Option<Pending>,
    crate_name: String,
    /// The Rust target `cargo clean -p` is for (its manifest, "" for the open folder's).
    crate_in: String,
    rebuild: Option<rebuild::Report>,
    timings: Option<Timings>,
    report: String,
    jobs: String,
    /// Crates compiled and fresh so far, and about how many there are.
    live: (usize, usize),
    expected: Option<usize>,
    /// The output of the last `npm cache verify`.
    npm: String,
    looked_for_report: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(State::default))
}

fn span(text: impl Into<String>, color: Option<u32>) -> Span {
    Span { text: text.into(), color, bold: false, monospace: false }
}

fn bold(text: impl Into<String>) -> Span {
    Span { text: text.into(), color: None, bold: true, monospace: false }
}

fn mono(text: impl Into<String>, color: Option<u32>) -> Span {
    Span { text: text.into(), color, bold: false, monospace: true }
}

fn button(label: &str, command: &str, argument: &str) -> Button {
    Button { label: label.to_owned(), command: command.to_owned(), argument: argument.to_owned() }
}

fn field(id: &str, label: &str, kind: FieldKind, value: &str, options: Vec<String>, hint: &str) -> FormField {
    FormField { id: id.into(), label: label.into(), kind, value: value.into(), options, hint: hint.into() }
}

fn note(text: impl Into<String>, color: u32) {
    with(|s| s.note = Some((text.into(), color)));
}

/// A bar of `part` out of `whole`, in block characters.
fn bar(part: u64, whole: u64) -> Span {
    const WIDTH: usize = 16;
    const EIGHTHS: [char; 8] = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉'];
    let fill = (part as f64 / whole.max(1) as f64).clamp(0.0, 1.0);
    let eighths = ((fill * (WIDTH * 8) as f64).round() as usize).max(usize::from(part > 0));
    let mut text = "█".repeat(eighths / 8);
    if eighths % 8 > 0 {
        text.push(EIGHTHS[eighths % 8]);
    }
    let used = text.chars().count();
    text.push_str(&" ".repeat(WIDTH - used));
    mono(text, Some(ACCENT))
}

fn now_ms() -> i64 {
    host::now().unix_millis
}

// ----- build caches ----------------------------------------------------------------------------

fn start_scan() {
    with(|s| {
        s.scan = Some(Scan { queue: vec![Work::Search { dir: String::new(), depth: 0 }], ..Scan::default() });
        s.pending = None;
    });
    step();
}

/// Walks for `STEP_MS`, then asks to go on after the next frame.
fn step() {
    let start = now_ms();
    loop {
        let Some(work) = with(|s| s.scan.as_mut().and_then(|scan| scan.queue.pop())) else {
            with(|s| {
                if let Some(scan) = s.scan.as_mut() {
                    scan.done = true;
                }
            });
            break;
        };
        match work {
            Work::Search { dir, depth } => search(&dir, depth),
            Work::Size { found, part, dir, depth } => size(found, part, &dir, depth),
        }
        if now_ms() - start > STEP_MS {
            host::continue_later("scan");
            break;
        }
    }
    render();
}

fn read(dir: &str) -> Option<Vec<DirEntry>> {
    let r = host::read_dir(dir);
    with(|s| {
        if let Some(scan) = s.scan.as_mut() {
            scan.dirs += 1;
            scan.unreadable += u64::from(r.is_err());
        }
    });
    r.ok()
}

fn search(dir: &str, depth: u32) {
    let Some(entries) = read(dir) else { return };
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    let mut work = Vec::new();
    let mut found = Vec::new();
    for e in entries.iter().filter(|e| e.is_dir) {
        let path = join(dir, &e.name);
        let inside =
            if caches::needs_children(&e.name) { host::read_dir(&path).unwrap_or_default() } else { Vec::new() };
        let inside_names: Vec<&str> = inside.iter().map(|e| e.name.as_str()).collect();
        match caches::classify(&e.name, &names, &inside_names) {
            Some(kind) => found.push((path, kind, inside, names.contains(&"Cargo.toml"))),
            None if !caches::skip_search(&e.name) && depth < SEARCH_DEPTH => {
                work.push(Work::Search { dir: path, depth: depth + 1 })
            }
            None => {}
        }
    }
    with(|s| {
        let Some(scan) = s.scan.as_mut() else { return };
        scan.queue.extend(work);
        for (path, kind, inside, manifest) in found {
            let index = scan.found.len();
            let mut f = Found {
                manifest: (kind == Kind::RustTarget && manifest).then(|| join(dir, "Cargo.toml")),
                path: path.clone(),
                kind,
                size: 0,
                files: 0,
                parts: [0; 4],
                note: "",
            };
            match kind {
                // Split by profile: each top-level folder counts toward its part.
                Kind::RustTarget => {
                    for e in &inside {
                        let part = RUST_PARTS.iter().position(|p| *p == caches::rust_part(&e.name)).unwrap_or(3);
                        if e.is_dir {
                            scan.queue.push(Work::Size {
                                found: index,
                                part: Some(part),
                                dir: join(&path, &e.name),
                                depth: 1,
                            });
                        } else {
                            f.size += e.size;
                            f.files += 1;
                            f.parts[part] += e.size;
                        }
                    }
                }
                // pnpm keeps the files in node_modules/.pnpm and links the rest to them.
                Kind::NodeModules if host::read_dir(&join(&path, ".pnpm")).is_ok() => {
                    f.note = "pnpm: counted in node_modules/.pnpm only, where it keeps the files";
                    scan.queue.push(Work::Size { found: index, part: None, dir: join(&path, ".pnpm"), depth: 1 });
                }
                _ => scan.queue.push(Work::Size { found: index, part: None, dir: path, depth: 0 }),
            }
            scan.found.push(f);
        }
    });
}

fn size(found: usize, part: Option<usize>, dir: &str, depth: u32) {
    let Some(entries) = read(dir) else { return };
    with(|s| {
        let Some(scan) = s.scan.as_mut() else { return };
        let mut bytes = 0;
        let mut files = 0;
        for e in &entries {
            if e.is_dir {
                if depth < SIZE_DEPTH {
                    scan.queue.push(Work::Size { found, part, dir: join(dir, &e.name), depth: depth + 1 });
                }
            } else {
                bytes += e.size;
                files += 1;
            }
        }
        let f = &mut scan.found[found];
        f.size += bytes;
        f.files += files;
        if let Some(p) = part {
            f.parts[p] += bytes;
        }
    });
}

/// Asks before a `cargo clean`: what it deletes, and that it can't be undone.
fn ask_clean(command: &str, argument: &str) -> Result<(), String> {
    let (target, manifest) = with(|s| {
        let scan = s.scan.as_ref()?;
        let f = scan.found.iter().find(|f| f.kind == Kind::RustTarget && f.path == argument)?;
        Some(((f.path.clone(), f.size, f.parts), f.manifest.clone()))
    })
    .ok_or("Scan the folder first")?;
    let manifest = manifest.ok_or("No Cargo.toml beside this target folder: delete it by hand")?;
    let (path, total, parts) = target;
    let mut args = vec!["clean".to_owned()];
    let what = match command {
        "clean" => format!("cargo clean deletes {path}/ ({}): everything cargo built here", human(total)),
        "clean-release" => {
            args.push("--release".into());
            format!("cargo clean --release deletes {path}/release ({}): the release builds", human(parts[1]))
        }
        "clean-doc" => {
            args.push("--doc".into());
            format!("cargo clean --doc deletes {path}/doc ({}): the docs cargo doc made", human(parts[2]))
        }
        _ => {
            let name = with(|s| s.crate_name.trim().to_owned());
            if !caches::valid_crate(&name) {
                return Err("Type a crate name (letters, digits, - and _)".into());
            }
            args.push("-p".into());
            args.push(name.clone());
            format!("cargo clean -p {name} deletes what was built for {name} in {path}/ (every profile)")
        }
    };
    if manifest != "Cargo.toml" {
        args.push("--manifest-path".into());
        args.push(manifest);
    }
    with(|s| {
        s.pending = Some(Pending { args, what });
        s.tab = Tab::Caches;
    });
    Ok(())
}

fn run_clean() -> Result<(), String> {
    let Some(p) = with(|s| s.pending.take()) else { return Ok(()) };
    busy()?;
    let id = host::start_job("cargo", &p.args, "").map_err(not_installed("cargo"))?;
    with(|s| {
        s.job = Some((id, Job::Clean));
        s.output = vec![format!("$ cargo {}", p.args.join(" "))];
        s.note = Some(("Cleaning…".into(), DIM));
    });
    Ok(())
}

fn npm_verify() -> Result<(), String> {
    busy()?;
    let args = ["cache".to_owned(), "verify".to_owned()];
    let id = host::start_job("npm", &args, "").map_err(not_installed("npm"))?;
    with(|s| {
        s.job = Some((id, Job::NpmVerify));
        s.npm.clear();
        s.note = Some(("Checking npm's cache…".into(), DIM));
    });
    Ok(())
}

fn busy() -> Result<(), String> {
    if with(|s| s.job.is_some()) { Err("Something is running: wait for it, or stop it".into()) } else { Ok(()) }
}

fn not_installed(program: &'static str) -> impl Fn(String) -> String {
    move |e| if e.contains("isn't on PATH") { format!("{program} isn't installed (or isn't on PATH)") } else { e }
}

// ----- cargo runs ------------------------------------------------------------------------------

fn need_cargo_project() -> Result<(), String> {
    host::read_file("Cargo.toml").map(|_| ()).map_err(|_| "No Cargo.toml at the top of the open folder".to_owned())
}

fn start_lines(job: Job, args: Vec<String>, env: Vec<(String, String)>) -> Result<(), String> {
    let spec = JobSpec { program: "cargo".into(), args: args.clone(), stdin: String::new(), env, in_own_folder: false };
    let id = host::start_job_lines_with(&spec).map_err(not_installed("cargo"))?;
    let expected = host::read_file("Cargo.lock").ok().map(|l| rebuild::lock_packages(&l)).filter(|n| *n > 0);
    with(|s| {
        s.job = Some((id, job));
        s.output = vec![format!("$ cargo {}", args.join(" "))];
        s.live = (0, 0);
        s.expected = expected;
        s.note = None;
    });
    Ok(())
}

fn start_rebuild() -> Result<(), String> {
    busy()?;
    need_cargo_project()?;
    let env = vec![("CARGO_LOG".to_owned(), FINGERPRINT_LOG.to_owned())];
    start_lines(Job::Rebuild, vec!["build".into(), "-v".into()], env)?;
    with(|s| {
        s.rebuild = None;
        s.tab = Tab::Rebuild;
    });
    Ok(())
}

fn jobs_args() -> Vec<String> {
    let jobs = with(|s| s.jobs.trim().to_owned());
    if jobs.is_empty() { Vec::new() } else { vec!["-j".into(), jobs] }
}

fn start_timings(json: bool) -> Result<(), String> {
    busy()?;
    need_cargo_project()?;
    let mut args = vec!["build".to_owned(), "-v".to_owned()];
    if json {
        args.push("--timings=html,json".into());
        args.push("-Zunstable-options".into());
    } else {
        args.push("--timings".into());
    }
    args.extend(jobs_args());
    start_lines(Job::Timings { json }, args, Vec::new())?;
    with(|s| s.tab = Tab::Timings);
    Ok(())
}

fn job_line(line: JobLine) {
    let mine = with(|s| {
        let Some((id, job)) = s.job else { return false };
        if id != line.id {
            return false;
        }
        match rebuild::progress(&line.line) {
            Some(true) => s.live.0 += 1,
            Some(false) => s.live.1 += 1,
            None => {}
        }
        if s.output.len() < KEEP_LINES {
            s.output.push(line.line);
        }
        matches!(job, Job::Rebuild | Job::Timings { .. })
    });
    if mine {
        render();
    }
}

fn job_done(r: JobResult) {
    let Some(job) = with(|s| s.job.filter(|(id, _)| *id == r.id).map(|(_, j)| j)) else { return };
    with(|s| s.job = None);
    let stopped = r.exit_code.is_none();
    match job {
        Job::Clean => {
            let said = format!("{}\n{}", r.stdout, r.stderr);
            let last = said.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("").to_owned();
            with(|s| s.output.extend(said.lines().map(str::to_owned)));
            match r.exit_code {
                Some(0) => note(format!("Cleaned. {last}"), GREEN),
                None => note("Stopped", ORANGE),
                Some(c) => note(format!("cargo clean failed (exit code {c}): {last}"), RED),
            }
            start_scan();
            return;
        }
        Job::NpmVerify => {
            with(|s| s.npm = format!("{}{}", r.stdout, r.stderr).trim().to_owned());
            match r.exit_code {
                Some(0) => note("npm's cache checked", GREEN),
                None => note("Stopped", ORANGE),
                Some(c) => note(format!("npm cache verify failed (exit code {c})"), RED),
            }
        }
        Job::Rebuild => {
            let root = host::workspace_path().unwrap_or_default();
            let report = with(|s| rebuild::parse(&s.output.join("\n"), &root));
            let msg = if stopped {
                ("Stopped: what ran so far is below".to_owned(), ORANGE)
            } else if r.exit_code != Some(0) {
                (format!("The build failed (exit code {}): see the output below", r.exit_code.unwrap_or(-1)), RED)
            } else if report.compiled.is_empty() {
                ("Nothing was built again: every crate was fresh".to_owned(), GREEN)
            } else {
                (format!("{} crates built again", report.compiled.len()), GREEN)
            };
            with(|s| {
                s.rebuild = Some(report);
                s.note = Some(msg);
            });
        }
        Job::Timings { json } => {
            let output = with(|s| s.output.join("\n"));
            let compiled = with(|s| s.live.0 + s.live.1);
            if json && r.exit_code.is_some_and(|c| c != 0) && compiled == 0 && timings::json_unsupported(&output) {
                // This cargo has no `--timings=json` (stable): plain `--timings` it is.
                if let Err(e) = start_timings(false) {
                    note(e, RED);
                }
                render();
                return;
            }
            let root = host::workspace_path().unwrap_or_default();
            let saved = timings::report_path(&output).map(|p| rebuild::relative(&p, &root));
            let mut t = read_report(saved.as_deref());
            let units = timings::parse_json_lines(&output);
            if t.is_none() && !units.is_empty() {
                t = Some(Timings { units, ..Timings::default() });
            }
            let msg = match (&t, r.exit_code) {
                (_, None) => ("Stopped".to_owned(), ORANGE),
                (Some(_), Some(0)) => ("Built with timings".to_owned(), GREEN),
                (Some(_), Some(c)) => (format!("The build failed (exit code {c}); timings of what ran are below"), RED),
                (None, Some(0)) => match &saved {
                    // CARGO_TARGET_DIR (or build.target-dir) puts it outside the open folder.
                    Some(p) if is_absolute(p) => (
                        format!("The timing report was saved outside the open folder, where it can't be read: {p}"),
                        ORANGE,
                    ),
                    _ => ("The build finished but no timing report was found".to_owned(), RED),
                },
                (None, Some(c)) => (format!("The build failed (exit code {c}): see the output below"), RED),
            };
            if t.is_some() {
                with(|s| s.timings = t);
            }
            note(msg.0, msg.1);
        }
    }
    render();
}

fn is_absolute(path: &str) -> bool {
    path.starts_with(['/', '\\']) || path.as_bytes().get(1) == Some(&b':')
}

/// Reads cargo's timing report: where the run said it saved it, else (when it didn't say) the
/// usual place. A report saved elsewhere is never stood in for by an older one.
fn read_report(saved: Option<&str>) -> Option<Timings> {
    const USUAL: &str = "target/cargo-timings/cargo-timing.html";
    let paths = match saved {
        Some(p) if is_absolute(p) => return None,
        Some(p) => vec![p],
        None => vec![USUAL],
    };
    for path in paths {
        if let Some(t) = host::read_file(path).ok().and_then(|html| timings::parse_html(&html)) {
            with(|s| s.report = path.replace('\\', "/"));
            return Some(t);
        }
    }
    None
}

// ----- the panel -------------------------------------------------------------------------------

fn log_block(s: &State) -> Block {
    let shown: Vec<&String> = s.output.iter().filter(|l| !rebuild::noisy(l)).collect();
    let from = shown.len().saturating_sub(LOG_LINES);
    let lines = shown[from..]
        .iter()
        .map(|t| {
            let t = t.trim_start();
            let color = if t.starts_with("error") {
                Some(RED)
            } else if t.starts_with("warning") {
                Some(ORANGE)
            } else if t.starts_with("Dirty") {
                Some(ACCENT)
            } else {
                None
            };
            LogLine { text: (*t).to_owned(), color, path: String::new(), line: 0 }
        })
        .collect();
    Block::Log(LogView { lines, follow: true })
}

fn caches_tab(s: &State, b: &mut Vec<Block>) {
    let scanning = s.scan.as_ref().is_some_and(|sc| !sc.done);
    let mut top = vec![];
    if scanning {
        top.push(button("Stop", "stop-scan", ""));
    } else {
        top.push(button(if s.scan.is_some() { "Scan again" } else { "Scan" }, "caches", ""));
    }
    let cells = match &s.scan {
        Some(sc) if !sc.done => vec![span(format!("Scanning… {} folders read", sc.dirs), Some(DIM))],
        _ => vec![],
    };
    b.push(Block::Rows(vec![Row { cells, buttons: top }]));
    if let Some(p) = &s.pending {
        b.push(Block::Spans(vec![span(
            format!("{}. It can't be undone; the next build compiles it again.", p.what),
            Some(RED),
        )]));
        b.push(Block::Rows(vec![Row {
            cells: vec![],
            buttons: vec![button("Delete", "confirm", ""), button("Cancel", "cancel", "")],
        }]));
    }
    let Some(scan) = &s.scan else {
        b.push(Block::Text(
            "Scan lists the build and cache folders of the open folder with their sizes: Rust's target \
             (by profile), node_modules, .next, dist, build, out, __pycache__, .pytest_cache, .venv, .gradle, \
             Maven's target and CMake build folders."
                .into(),
        ));
        return;
    };
    if scan.found.is_empty() {
        if scan.done {
            b.push(Block::Text("No build or cache folders here.".into()));
        }
        return;
    }
    // Grouped kinds (many small folders) become one row.
    struct Shown<'a> {
        label: String,
        path: String,
        size: u64,
        files: u64,
        kind: Kind,
        count: usize,
        one: Option<&'a Found>,
    }
    let mut rows: Vec<Shown> = Vec::new();
    for f in &scan.found {
        if f.kind.grouped()
            && let Some(g) = rows.iter_mut().find(|r| r.kind == f.kind)
        {
            g.size += f.size;
            g.files += f.files;
            g.count += 1;
            g.path = format!("{} folders", g.count);
            g.one = None;
            continue;
        }
        rows.push(Shown {
            label: f.kind.label().into(),
            path: f.path.clone(),
            size: f.size,
            files: f.files,
            kind: f.kind,
            count: 1,
            one: Some(f),
        });
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.size));
    let caches: u64 = rows.iter().filter(|r| !r.kind.is_environment()).map(|r| r.size).sum();
    let envs: u64 = rows.iter().filter(|r| r.kind.is_environment()).map(|r| r.size).sum();
    let largest = rows.iter().map(|r| r.size).max().unwrap_or(0);
    let mut total = vec![bold(format!("{} in build and cache folders", human(caches)))];
    if envs > 0 {
        total.push(span(format!("   plus {} in environments (not caches)", human(envs)), Some(DIM)));
    }
    if scanning {
        total.push(span("   so far", Some(DIM)));
    }
    if scan.unreadable > 0 {
        total.push(span(format!("   {} folders couldn't be read", scan.unreadable), Some(ORANGE)));
    }
    b.push(Block::Spans(total));
    let mut grid = Vec::new();
    for r in &rows {
        let files = format!("{} file{}", r.files, if r.files == 1 { "" } else { "s" });
        let mut buttons = Vec::new();
        match r.one {
            Some(f) if f.kind == Kind::RustTarget && f.manifest.is_some() => {
                buttons.push(button("cargo clean", "clean", &f.path));
                if f.parts[1] > 0 {
                    buttons.push(button("Release", "clean-release", &f.path));
                }
                if f.parts[2] > 0 {
                    buttons.push(button("Docs", "clean-doc", &f.path));
                }
            }
            Some(f) => buttons.push(button("Copy path", "copy", &f.path)),
            None => {}
        }
        let label = if r.kind.is_environment() { span(&r.label, Some(DIM)) } else { bold(&r.label) };
        grid.push(Row {
            cells: vec![
                label,
                mono(&r.path, None),
                span(human(r.size), None),
                bar(r.size, largest),
                span(files, Some(DIM)),
            ],
            buttons,
        });
        if let Some(f) = r.one.filter(|f| f.kind == Kind::RustTarget) {
            for (i, part) in RUST_PARTS.iter().enumerate().filter(|(i, _)| f.parts[*i] > 0) {
                grid.push(Row {
                    cells: vec![
                        span("", None),
                        mono(format!("  {part}"), Some(DIM)),
                        span(human(f.parts[i]), Some(DIM)),
                        bar(f.parts[i], largest),
                        span("", None),
                    ],
                    buttons: vec![],
                });
            }
        }
        if let Some(f) = r.one.filter(|f| !f.note.is_empty()) {
            grid.push(Row { cells: vec![span("", None), span(f.note, Some(DIM))], buttons: vec![] });
        }
    }
    b.push(Block::Rows(grid));
    let rust: Vec<&Found> = scan.found.iter().filter(|f| f.kind == Kind::RustTarget && f.manifest.is_some()).collect();
    if !rust.is_empty() {
        let mut fields = vec![field(
            "crate",
            "Clean one crate",
            FieldKind::Text,
            &s.crate_name,
            vec![],
            "Its name, as in Cargo.toml",
        )];
        if rust.len() > 1 {
            let options: Vec<String> = rust.iter().map(|f| f.path.clone()).collect();
            let current = if s.crate_in.is_empty() { options[0].clone() } else { s.crate_in.clone() };
            fields.push(field("in", "In", FieldKind::Choice, &current, options, ""));
        }
        b.push(Block::Form(Form { id: "crate".into(), fields, buttons: vec!["cargo clean -p".into()] }));
    }
    if scan.found.iter().any(|f| f.kind == Kind::NodeModules) {
        b.push(Block::Rows(vec![Row {
            cells: vec![span("npm's own cache (outside the project): check it and drop what is unused", Some(DIM))],
            buttons: vec![button("npm cache verify", "npm-verify", "")],
        }]));
        if !s.npm.is_empty() {
            b.push(Block::Code(s.npm.clone()));
        }
    }
    let mut kinds: Vec<Kind> =
        scan.found.iter().filter(|f| !(f.kind == Kind::RustTarget && f.manifest.is_some())).map(|f| f.kind).collect();
    kinds.sort();
    kinds.dedup();
    if !kinds.is_empty() {
        b.push(Block::Heading("Cleaning the others".into()));
        b.push(Block::Text(
            "Build Insights deletes nothing itself, and runs only cargo clean for Rust. For the others:".into(),
        ));
        b.push(Block::Bullets(kinds.iter().map(|k| format!("{}: {}", k.label(), k.by_hand())).collect()));
    }
}

fn rebuild_tab(s: &State, b: &mut Vec<Block>) {
    let running = matches!(s.job, Some((_, Job::Rebuild)));
    b.push(Block::Rows(vec![Row {
        cells: vec![],
        buttons: if running {
            vec![button("Stop", "stop", "")]
        } else {
            vec![button("Why did it rebuild?", "why", "")]
        },
    }]));
    if running {
        b.push(Block::Spans(vec![span(format!("{} compiled, {} fresh so far", s.live.0, s.live.1), Some(DIM))]));
        b.push(log_block(s));
        return;
    }
    let Some(r) = &s.rebuild else {
        b.push(Block::Text(
            "Runs cargo build -v with cargo's fingerprint log on, and lists each crate it built again and why: \
             a source file changed, a dependency was rebuilt, flags or settings changed, or a new build. \
             It builds the project (its dev profile), as cargo build does."
                .into(),
        ));
        return;
    };
    let total = r.fresh.len() + r.compiled.len();
    let mut line = vec![
        bold(format!("{} fresh", r.fresh.len())),
        span(", ", None),
        bold(format!("{} compiled", r.compiled.len())),
        span(format!(" of {total} crates"), Some(DIM)),
    ];
    if r.errors > 0 {
        line.push(span(format!("   {} errors", r.errors), Some(RED)));
    }
    b.push(Block::Spans(line));
    if !r.dirty.is_empty() {
        let mut counts: Vec<(Why, usize)> = Vec::new();
        for d in &r.dirty {
            match counts.iter_mut().find(|(w, _)| *w == d.why) {
                Some((_, n)) => *n += 1,
                None => counts.push((d.why, 1)),
            }
        }
        counts.sort();
        b.push(Block::Bullets(
            counts.iter().map(|(w, n)| format!("{}: {n} crate{}", w.label(), if *n == 1 { "" } else { "s" })).collect(),
        ));
        b.push(Block::Table(Table {
            headers: vec!["Crate".into(), "Why".into(), "File or what changed".into(), "Cargo said".into()],
            rows: r
                .dirty
                .iter()
                .map(|d| {
                    let name = if d.version.is_empty() { d.name.clone() } else { format!("{} v{}", d.name, d.version) };
                    vec![name, d.why.label().into(), d.what.clone(), d.detail.clone()]
                })
                .collect(),
        }));
        if r.dirty.iter().any(|d| d.why == Why::New) {
            b.push(Block::Spans(vec![span(
                "New build: not built before with these settings (a first build, a cleaned target, or flags \
                 that change every crate's hash, like RUSTFLAGS).",
                Some(DIM),
            )]));
        }
    }
    if s.note.as_ref().is_some_and(|(_, c)| *c != GREEN) {
        b.push(log_block(s));
    }
}

fn timings_tab(s: &State, b: &mut Vec<Block>) {
    let running = matches!(s.job, Some((_, Job::Timings { .. })));
    if running {
        b.push(Block::Rows(vec![Row { cells: vec![], buttons: vec![button("Stop", "stop", "")] }]));
        let done = s.live.0 + s.live.1;
        let of = match s.expected {
            Some(m) => format!("{done} of about {m} crates"),
            None => format!("{done} crates"),
        };
        b.push(Block::Spans(vec![bold(of), span(format!("   {} compiled, {} fresh", s.live.0, s.live.1), Some(DIM))]));
        b.push(log_block(s));
        return;
    }
    b.push(Block::Form(Form {
        id: "timings".into(),
        fields: vec![field(
            "jobs",
            "Jobs (-j)",
            FieldKind::Text,
            &s.jobs,
            vec![],
            "Empty: cargo's default, one per CPU",
        )],
        buttons: vec!["Build with timings".into(), "Read the last report".into()],
    }));
    let Some(t) = &s.timings else {
        b.push(Block::Text(
            "Build with timings runs cargo build --timings and shows how many units (crates, build scripts) ran \
             at once, the longest ones, the total time and the jobs used. Read the last report reads \
             target/cargo-timings/cargo-timing.html without building."
                .into(),
        ));
        return;
    };
    let mut line = Vec::new();
    let total = if t.total_time.is_empty() { timings::seconds(t.span()) } else { t.total_time.clone() };
    line.push(bold(format!("Total {total}")));
    if let Some(j) = t.jobs {
        let cpus = t.cpus.map(|c| format!(" of {c} CPUs")).unwrap_or_default();
        line.push(span(format!("   -j {j}{cpus}"), None));
    }
    if t.units.iter().any(|u| u.start.is_some()) {
        line.push(span(format!("   at most {} at once", t.peak()), None));
        line.push(span(format!(", {:.1} on average", t.average_parallelism()), Some(DIM)));
    }
    let units = t.total_units.map_or(t.units.len(), |n| n as usize);
    let fresh = t.fresh_units.map(|f| format!(", {f} fresh")).unwrap_or_default();
    line.push(span(format!("   {units} units{fresh}"), Some(DIM)));
    if !t.profile.is_empty() {
        line.push(span(format!("   {} profile", t.profile), Some(DIM)));
    }
    b.push(Block::Spans(line));
    let running = t.running(SAMPLES);
    if !running.is_empty() {
        b.push(Block::Heading("Units running at once, over the build".into()));
        let mut series = vec![PlotSeries { name: "Running".into(), values: running }];
        let waiting = t.waiting(SAMPLES);
        if waiting.iter().any(|w| *w > 0.0) {
            series.push(PlotSeries { name: "Waiting for a job".into(), values: waiting });
        }
        b.push(Block::Plot(series));
    }
    let longest = t.longest(15);
    if !longest.is_empty() {
        b.push(Block::Heading("Longest units".into()));
        let whole = t.units.iter().map(|u| u.duration).sum::<f64>().max(f64::MIN_POSITIVE);
        b.push(Block::Table(Table {
            headers: vec!["Unit".into(), "Time".into(), "Started at".into(), "Share of the work".into()],
            rows: longest
                .iter()
                .map(|u| {
                    vec![
                        u.label(),
                        timings::seconds(u.duration),
                        u.start.map(timings::seconds).unwrap_or_default(),
                        format!("{:.1}%", u.duration * 100.0 / whole),
                    ]
                })
                .collect(),
        }));
    }
    if !s.report.is_empty() {
        b.push(Block::Spans(vec![span(format!("From {}", s.report), Some(DIM))]));
    }
    if s.note.as_ref().is_some_and(|(_, c)| *c == RED) && !s.output.is_empty() {
        b.push(log_block(s));
    }
}

fn render() {
    let blocks = with(|s| {
        let tabs = [
            (Tab::Caches, "caches", "Build caches"),
            (Tab::Rebuild, "rebuild", "Why did it rebuild?"),
            (Tab::Timings, "timings", "Build timings"),
        ];
        let buttons = tabs
            .iter()
            .map(|(t, id, label)| {
                button(&if *t == s.tab { format!("● {label}") } else { (*label).to_owned() }, "tab", id)
            })
            .collect();
        let mut b = vec![Block::Rows(vec![Row { cells: vec![], buttons }]), Block::Separator];
        if let Some((text, color)) = &s.note {
            b.push(Block::Spans(vec![span(text, Some(*color))]));
        }
        match s.tab {
            Tab::Caches => {
                caches_tab(s, &mut b);
                if matches!(s.job, Some((_, Job::Clean)))
                    || (!s.output.is_empty()
                        && s.note.as_ref().is_some_and(|(_, c)| *c == RED)
                        && s.rebuild.is_none()
                        && s.timings.is_none())
                {
                    b.push(log_block(s));
                }
            }
            Tab::Rebuild => rebuild_tab(s, &mut b),
            Tab::Timings => timings_tab(s, &mut b),
        }
        b
    });
    host::set_panel("buildinfo", &blocks);
}

fn submitted(f: FormValues) -> Result<(), String> {
    let get = |id: &str| f.values.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone()).unwrap_or_default();
    match f.form.as_str() {
        "crate" => {
            let manifest_of = get("in");
            let path = with(|s| {
                s.crate_name = get("crate");
                s.crate_in = manifest_of.clone();
                let scan = s.scan.as_ref()?;
                let rust = scan.found.iter().filter(|f| f.kind == Kind::RustTarget && f.manifest.is_some());
                let mut rust = rust.map(|f| f.path.clone()).collect::<Vec<_>>();
                if !manifest_of.is_empty() {
                    rust.retain(|p| *p == manifest_of);
                }
                rust.into_iter().next()
            })
            .ok_or("Scan the folder first")?;
            ask_clean("clean-crate", &path)?;
        }
        "timings" => {
            let jobs = get("jobs").trim().to_owned();
            if !jobs.is_empty() && !jobs.parse::<u32>().is_ok_and(|n| (1..=1024).contains(&n)) {
                return Err("Jobs: a number from 1 to 1024, or empty".into());
            }
            with(|s| s.jobs = jobs);
            if f.button == "Read the last report" {
                read_last_report();
            } else {
                start_timings(true)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn read_last_report() {
    match read_report(None) {
        Some(t) => {
            with(|s| s.timings = Some(t));
            note("Read the last timing report", GREEN);
        }
        None => note("No timing report yet (target/cargo-timings/cargo-timing.html): build with timings first", ORANGE),
    }
}

fn command(id: &str, argument: &str) -> Result<(), String> {
    match id {
        "show" => {}
        "caches" => {
            with(|s| {
                s.tab = Tab::Caches;
                s.note = None;
            });
            start_scan();
            return Ok(());
        }
        "why" => start_rebuild()?,
        "timings" => {
            with(|s| s.tab = Tab::Timings);
            if argument == "run" {
                start_timings(true)?;
            }
        }
        "tab" => {
            let tab = match argument {
                "rebuild" => Tab::Rebuild,
                "timings" => Tab::Timings,
                _ => Tab::Caches,
            };
            with(|s| s.tab = tab);
            if tab == Tab::Caches && with(|s| s.scan.is_none()) {
                start_scan();
                return Ok(());
            }
        }
        "stop" => {
            if let Some((id, _)) = with(|s| s.job) {
                host::cancel_job(id);
            }
        }
        "stop-scan" => with(|s| {
            if let Some(scan) = s.scan.as_mut() {
                scan.queue.clear();
                scan.done = true;
            }
        }),
        "clean" | "clean-release" | "clean-doc" => ask_clean(id, argument)?,
        "confirm" => run_clean()?,
        "cancel" => with(|s| s.pending = None),
        "npm-verify" => npm_verify()?,
        "copy" => {
            let root = host::workspace_path().unwrap_or_default();
            let sep = if root.contains('\\') { "\\" } else { "/" };
            let full = format!("{}{sep}{}", root.trim_end_matches(['/', '\\']), argument.replace('/', sep));
            host::copy_text(&full);
            note(format!("Copied {full}"), DIM);
        }
        _ => return Err(format!("unknown command {id}")),
    }
    // The timings tab shows the last report there is, once.
    if with(|s| s.tab == Tab::Timings && s.timings.is_none() && !s.looked_for_report && s.job.is_none()) {
        with(|s| s.looked_for_report = true);
        if let Some(t) = read_report(None) {
            with(|s| s.timings = Some(t));
        }
    }
    render();
    Ok(())
}

struct Plugin;

impl Guest for Plugin {
    fn activate() -> Result<(), String> {
        Ok(())
    }

    fn run_command(id: String, argument: String) -> Result<(), String> {
        let r = command(&id, &argument);
        if let Err(e) = &r {
            note(e.clone(), RED);
            render();
        }
        r
    }

    fn on_event(event: Event) {
        match event {
            Event::JobFinished(job) => job_done(job),
            Event::JobLine(line) => job_line(line),
            Event::Resumed(token) if token == "scan" => step(),
            Event::FormSubmitted(f) => {
                if let Err(e) = submitted(f) {
                    note(e, RED);
                }
                render();
            }
            _ => {}
        }
    }
}

export!(Plugin);
