//! Testing Extras: mutation testing (cargo-mutants, mutmut, Stryker) with the mutants no test
//! noticed on their lines; property-based tests (proptest, quickcheck, Hypothesis) with the
//! example each failed on; fuzz targets (cargo-fuzz, Atheris) with the inputs that made them
//! fail; and named test environments. It runs the tools there are and installs none.

// The bindings wit-bindgen writes.
#![allow(clippy::too_many_arguments)]

wit_bindgen::generate!({
    path: "../../../crates/coiman-core/wit/plugin.wit",
    world: "plugin",
});

pub mod envs;
pub mod fuzz;
pub mod mutants;
pub mod props;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Mutex;

use coiman::plugin::host;
use coiman::plugin::types::{
    Block, Button, FieldKind, Form, FormField, FormValues, JobLine, JobResult, JobSpec, LogLine, LogView, Problem, Row,
    Severity, Span,
};
use envs::Environment;
use mutants::{Fate, Mutant, Report};
use props::Property;

const RED: u32 = 0xE5484D;
const AMBER: u32 = 0xE2A33D;
const GREEN: u32 = 0x3FB950;
const DIM: u32 = 0x8B949E;
const PANEL: &str = "testing-extras";
/// Rows of a list shown at most.
const ROWS: usize = 300;
/// Lines a run printed that are kept, and shown.
const KEPT_LINES: usize = 20_000;
const LOG_LINES: usize = 400;
/// Files read in one step of the scan.
const STEP: usize = 20;
/// Mutants of mutmut 2 looked up one by one (each is a start of mutmut).
const MUTMUT2_SHOWN: usize = 60;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum Tab {
    #[default]
    Mutation,
    Properties,
    Fuzz,
    Environments,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    CargoMutants,
    Mutmut,
    Stryker,
    StrykerNet,
}

impl Tool {
    fn name(self) -> &'static str {
        match self {
            Tool::CargoMutants => "cargo-mutants",
            Tool::Mutmut => "mutmut",
            Tool::Stryker => "Stryker",
            Tool::StrykerNet => "Stryker.NET",
        }
    }
}

/// A tool's results, as read.
struct Results {
    tool: Tool,
    /// The file or folder they were read from.
    from: String,
    /// When that was written, in milliseconds since 1970 (0 when not known).
    when: u64,
    report: Report,
    /// Files changed since: their lines may have moved.
    changed: BTreeSet<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Source {
    LastRun,
    /// A regression file of proptest's, or a patch of Hypothesis'.
    Kept,
}

/// A failing example, and where it's said.
#[derive(Clone)]
struct Example {
    /// The test's file and name ("" when it isn't known which).
    file: String,
    test: String,
    example: String,
    source: Source,
    /// The file that keeps it, and its line ("" for a run).
    kept: String,
    kept_line: u32,
}

/// What a running program is for.
#[derive(Clone, Debug)]
enum Run {
    Mutation(Tool),
    /// `mutmut results`, then `mutmut show` of each.
    Mutmut2Results,
    Mutmut2Show {
        left: VecDeque<(String, u32)>,
        now: (String, u32),
    },
    /// All of them, or one (its file and name).
    Properties(Option<(String, String)>),
    Fuzz(String),
    FuzzInput(String),
    Tests(&'static str),
}

struct Job {
    id: u64,
    run: Run,
    /// When it started, in milliseconds since 1970.
    started: u64,
    /// Values that mustn't be shown.
    hidden: Vec<String>,
}

#[derive(Default)]
struct State {
    tab: Tab,
    loaded: bool,
    /// The scan: suffixes still to list, then files still to read.
    suffixes: VecDeque<&'static str>,
    files: VecDeque<String>,
    metas: VecDeque<String>,
    scanning: bool,
    /// Folders with a `Cargo.toml`.
    crates: BTreeSet<String>,
    properties: BTreeMap<String, Vec<Property>>,
    regressions: BTreeSet<String>,
    examples: Vec<Example>,
    targets: Vec<fuzz::Target>,
    results: Vec<Results>,
    mutmut: Report,
    /// The folders mutation reports are looked for in.
    bases: BTreeSet<String>,
    envs: Vec<Environment>,
    envs_error: Option<String>,
    envs_there: bool,
    /// The environment the next run uses.
    env: Option<String>,
    /// What's in the open folder: which tools fit it.
    has: BTreeSet<&'static str>,
    seconds: u32,
    nightly: bool,
    arguments: String,
    job: Option<Job>,
    title: String,
    output: Vec<String>,
    /// When the panel was last sent for a line printed, in milliseconds since 1970.
    rendered: u64,
    note: Option<(String, u32)>,
    /// A failing input shown: its target and file.
    shown: Option<String>,
    /// The files with problems of ours on them.
    marked: BTreeSet<String>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(|| State { seconds: 60, nightly: true, ..State::default() }))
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

fn s(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn root() -> String {
    host::workspace_path().unwrap_or_default()
}

fn there(path: &str) -> bool {
    host::file_size(path).is_ok()
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() { name.to_owned() } else { format!("{dir}/{name}") }
}

fn note(text: impl Into<String>, color: u32) {
    with(|s| s.note = Some((text.into(), color)));
}

/// When a file last changed, in milliseconds since 1970 (0 when not known). Folders are listed
/// once per `seen`.
fn modified(path: &str, seen: &mut BTreeMap<String, BTreeMap<String, u64>>) -> u64 {
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    seen.entry(dir.to_owned())
        .or_insert_with(|| host::read_dir(dir).unwrap_or_default().into_iter().map(|e| (e.name, e.modified)).collect())
        .get(name)
        .copied()
        .unwrap_or(0)
}

fn now() -> u64 {
    host::now().unix_millis.max(0) as u64
}

/// "2026-11-28 10:15", local time.
fn when(millis: u64) -> String {
    let t = (millis / 1000) as i64 + i64::from(host::now().utc_offset_minutes) * 60;
    let z = t.div_euclid(86_400) + 719_468;
    let secs = t.rem_euclid(86_400);
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", secs / 3600, secs / 60 % 60)
}

// ----- reading the project --------------------------------------------------------------------

fn load() {
    let env = read_choice();
    let mut has = BTreeSet::new();
    for name in ["Cargo.toml", "go.mod", "package.json", "pyproject.toml", "setup.cfg", "setup.py", "pytest.ini"] {
        if there(name) {
            has.insert(if matches!(name, "Cargo.toml" | "go.mod" | "package.json") { name } else { "python" });
        }
    }
    if there(".mutmut-cache") {
        has.extend(["python", ".mutmut-cache"]);
    }
    with(|s| {
        s.env = env;
        s.has = has;
        s.loaded = true;
        s.scanning = true;
        s.suffixes = [".rs", ".py", "Cargo.toml", "package.json", ".csproj", ".proptest-regressions", ".txt"].into();
        s.files.clear();
        s.metas.clear();
        s.crates.clear();
        s.properties.clear();
        s.regressions.clear();
        s.examples.retain(|e| e.source == Source::LastRun);
        s.targets.clear();
        s.bases = [String::new()].into();
        s.mutmut = Report::default();
    });
    load_envs();
    host::continue_later("scan");
}

/// One step of the scan: a list of files, or some of them read.
fn step() {
    if let Some(suffix) = with(|s| s.suffixes.pop_front()) {
        let found = host::list_files(suffix, 10_000).unwrap_or_default();
        with(|s| match suffix {
            "package.json" => s.bases.extend(found.iter().map(|f| fuzz::folder_of(f).to_owned())),
            ".csproj" => {
                if !found.is_empty() {
                    s.has.insert("dotnet");
                }
                s.bases.extend(found.iter().map(|f| fuzz::folder_of(f).to_owned()));
            }
            ".txt" => s.regressions.extend(found.into_iter().filter(|f| f.contains("proptest-regressions/"))),
            ".proptest-regressions" => s.regressions.extend(found),
            _ => {
                if suffix == "Cargo.toml" {
                    s.crates.extend(found.iter().map(|f| fuzz::folder_of(f).to_owned()));
                }
                if suffix == ".py" && !found.is_empty() {
                    s.has.insert("python");
                }
                s.files.extend(found);
            }
        });
        host::continue_later("scan");
        return;
    }
    for _ in 0..STEP {
        let Some(path) = with(|s| s.files.pop_front()) else {
            finish_scan();
            return;
        };
        read_source(&path);
    }
    host::continue_later("scan");
}

/// What's in one file: property-based tests, fuzz targets.
fn read_source(path: &str) {
    let Ok(text) = host::read_file(path) else { return };
    let found = props::find(path, &text);
    let mut targets = Vec::new();
    if path.ends_with("Cargo.toml") {
        targets = fuzz::cargo_targets(path, &text);
    } else if path.ends_with(".py") {
        targets.extend(fuzz::atheris_target(path, &text));
    }
    with(|s| {
        if found.is_empty() {
            s.properties.remove(path);
        } else {
            s.properties.insert(path.to_owned(), found);
        }
        s.targets.retain(|t| match t.kind {
            fuzz::Kind::Atheris => t.source != path,
            fuzz::Kind::CargoFuzz => join(&t.dir, "Cargo.toml") != path,
        });
        s.targets.extend(targets);
        s.targets.sort_by(|a, b| (&a.dir, &a.name).cmp(&(&b.dir, &b.name)));
    });
}

fn finish_scan() {
    kept_examples();
    load_results();
    with(|s| s.scanning = false);
    mark();
    render();
}

/// The examples proptest and Hypothesis keep in files.
fn kept_examples() {
    let (files, properties) = with(|s| (s.regressions.clone(), s.properties.clone()));
    let mut out = Vec::new();
    for f in files {
        let Ok(text) = host::read_file(&f) else { continue };
        let source = props::regression_sources(&f)
            .into_iter()
            .find(|p| properties.contains_key(p) || there(p))
            .unwrap_or_default();
        let tests = properties.get(&source).map(Vec::as_slice).unwrap_or_default();
        for (line, example) in props::regressions(&text) {
            let fits = props::matching(&example, tests);
            // Two tests with the same arguments: it can't be told which.
            let test = if fits.len() == 1 { fits[0].name.clone() } else { String::new() };
            out.push(Example {
                file: source.clone(),
                test,
                example,
                source: Source::Kept,
                kept: f.clone(),
                kept_line: line,
            });
        }
    }
    let patches = host::read_dir(".hypothesis/patches").unwrap_or_default();
    for p in patches.into_iter().filter(|p| p.name.ends_with(".patch")).take(50) {
        let path = format!(".hypothesis/patches/{}", p.name);
        let Ok(text) = host::read_file(&path) else { continue };
        for (file, f) in props::patch(&text) {
            out.push(Example {
                file,
                test: f.test,
                example: f.example,
                source: Source::Kept,
                kept: path.clone(),
                kept_line: 1,
            });
        }
    }
    with(|s| {
        s.examples.retain(|e| e.source == Source::LastRun);
        s.examples.extend(out);
    });
}

/// The mutation tools' results in the open folder.
fn load_results() {
    let mut seen = BTreeMap::new();
    let mut out = Vec::new();
    let mut errors = Vec::new();
    let mut add = |tool, from: String, when: u64, report: Report| {
        out.push(Results { tool, from, when, report, changed: BTreeSet::new() });
    };
    let count = |p: &str| host::read_file(p).map(|t| t.lines().filter(|l| !l.trim().is_empty()).count()).unwrap_or(0);
    if there("mutants.out/outcomes.json") || there("mutants.out/missed.txt") {
        let read = host::read_file("mutants.out/outcomes.json").and_then(|t| mutants::cargo_outcomes(&t));
        let report = read.or_else(|e| {
            let missed = host::read_file("mutants.out/missed.txt").map_err(|_| e)?;
            let out = |n: &str| count(&format!("mutants.out/{n}.txt"));
            Ok::<_, String>(mutants::cargo_missed(&missed, out("caught"), out("timeout"), out("unviable")))
        });
        match report {
            Ok(r) => add(Tool::CargoMutants, "mutants.out".into(), modified("mutants.out/missed.txt", &mut seen), r),
            Err(e) => errors.push(e),
        }
    }
    let root = root();
    for base in with(|s| s.bases.clone()) {
        let path = join(&base, "reports/mutation/mutation.json");
        if there(&path) {
            match host::read_file(&path).and_then(|t| mutants::stryker(&t, &base, &root)) {
                Ok(r) => add(Tool::Stryker, path.clone(), modified(&path, &mut seen), r),
                Err(e) => errors.push(e),
            }
        }
        // Stryker.NET names a folder by the time of each run.
        let dir = join(&base, "StrykerOutput");
        let runs = host::read_dir(&dir).unwrap_or_default();
        let last = runs.into_iter().filter(|e| e.is_dir).map(|e| e.name).max();
        if let Some(run) = last {
            let path = format!("{dir}/{run}/reports/mutation-report.json");
            if there(&path) {
                match host::read_file(&path).and_then(|t| mutants::stryker(&t, &base, &root)) {
                    Ok(r) => add(Tool::StrykerNet, path.clone(), modified(&path, &mut seen), r),
                    Err(e) => errors.push(e),
                }
            }
        }
    }
    with(|s| {
        // mutmut's are read in steps of their own.
        let mutmut = s.results.iter().position(|r| r.tool == Tool::Mutmut).map(|i| s.results.remove(i));
        s.results = out;
        s.results.extend(mutmut);
    });
    if !errors.is_empty() {
        note(errors.join("; "), RED);
    }
    changed_files();
    // mutmut 3's folder: its `.meta` files, some at a time.
    let mut metas = VecDeque::new();
    let mut dirs = vec!["mutants".to_owned()];
    while let Some(dir) = dirs.pop() {
        if metas.len() > 2000 || dirs.len() > 500 {
            break;
        }
        for e in host::read_dir(&dir).unwrap_or_default() {
            let path = format!("{dir}/{}", e.name);
            if e.is_dir {
                dirs.push(path);
            } else if e.name.ends_with(".meta") {
                metas.push_back(path);
            }
        }
    }
    let any = !metas.is_empty();
    with(|s| {
        s.metas = metas;
        s.mutmut = Report::default();
    });
    if any {
        host::continue_later("mutmut");
    }
}

fn mutmut_step() {
    for _ in 0..STEP {
        let Some(meta) = with(|s| s.metas.pop_front()) else {
            let mut seen = BTreeMap::new();
            let from = "mutants".to_owned();
            let report = with(|s| std::mem::take(&mut s.mutmut));
            let when = modified("mutants", &mut seen);
            with(|s| {
                s.results.retain(|r| r.tool != Tool::Mutmut);
                s.results.push(Results { tool: Tool::Mutmut, from, when, report, changed: BTreeSet::new() });
            });
            changed_files();
            mark();
            render();
            return;
        };
        let Some(mutated) = meta.strip_suffix(".meta") else { continue };
        let Some(source) = mutated.strip_prefix("mutants/") else { continue };
        let read = |p: &str| host::read_file(p).unwrap_or_default();
        let (m, a, b) = (read(&meta), read(mutated), read(source));
        let mut report = with(|s| std::mem::take(&mut s.mutmut));
        let result = mutants::mutmut_meta(source, &m, &a, &b, &mut report);
        with(|s| s.mutmut = report);
        if let Err(e) = result {
            note(e, RED);
        }
    }
    host::continue_later("mutmut");
}

/// Which of the results' files changed after the run.
fn changed_files() {
    let wanted: Vec<(usize, u64, BTreeSet<String>)> = with(|s| {
        s.results
            .iter()
            .enumerate()
            .map(|(i, r)| (i, r.when, r.report.mutants.iter().map(|m| m.file.clone()).collect()))
            .collect()
    });
    let mut seen = BTreeMap::new();
    for (i, when, files) in wanted {
        let changed = files.into_iter().filter(|f| when > 0 && modified(f, &mut seen) > when).collect::<BTreeSet<_>>();
        with(|s| {
            if let Some(r) = s.results.get_mut(i) {
                r.changed.extend(changed);
            }
        });
    }
}

// ----- notes on lines -------------------------------------------------------------------------

/// The surviving mutants and failing examples, as problems on their lines.
fn mark() {
    let (map, gone) = with(|s| {
        let mut map: BTreeMap<String, Vec<Problem>> = BTreeMap::new();
        for r in &s.results {
            for m in r.report.mutants.iter().filter(|m| !r.changed.contains(&m.file)) {
                let message = match m.fate {
                    Fate::Survived => format!("No test notices this change ({}): {}", r.tool.name(), m.what),
                    Fate::Uncovered => format!("No test runs this ({}): {}", r.tool.name(), m.what),
                };
                map.entry(m.file.clone()).or_default().push(Problem {
                    line: m.line,
                    start: m.start,
                    end: if m.end > m.start { m.end } else { 200 },
                    severity: Severity::Information,
                    message,
                });
            }
        }
        for e in s.examples.iter().filter(|e| e.source == Source::LastRun) {
            if let Some(p) = property(s, &e.file, &e.test) {
                map.entry(e.file.clone()).or_default().push(Problem {
                    line: p.line,
                    start: 0,
                    end: 200,
                    severity: Severity::Warning,
                    message: format!("{} failed on: {}", e.test, e.example),
                });
            }
        }
        let now: BTreeSet<String> = map.keys().cloned().collect();
        let gone: Vec<String> = s.marked.difference(&now).cloned().collect();
        s.marked = now;
        (map, gone)
    });
    for path in gone {
        host::set_problems(&path, &[]);
    }
    for (path, items) in map {
        host::set_problems(&path, &items);
    }
}

fn property<'a>(s: &'a State, file: &str, test: &str) -> Option<&'a Property> {
    s.properties.get(file)?.iter().find(|p| p.name == test)
}

// ----- environments ----------------------------------------------------------------------------

fn load_envs() {
    let read = host::read_file(envs::FILE);
    let is_there = read.is_ok();
    let parsed = envs::parse(&read.unwrap_or_default());
    with(|s| {
        s.envs_there = is_there;
        match parsed {
            Ok(list) => {
                s.envs = list;
                s.envs_error = None;
            }
            Err(e) => {
                s.envs.clear();
                s.envs_error = Some(e);
            }
        }
    });
}

fn project() -> String {
    let h = root().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

/// The environment this project's runs last used.
fn read_choice() -> Option<String> {
    let project = project();
    host::storage_read().lines().find_map(|l| l.strip_prefix(&format!("{project}\t")).map(str::to_owned))
}

fn choose(env: Option<String>) {
    let project = project();
    let mut lines: Vec<String> =
        host::storage_read().lines().filter(|l| !l.starts_with(&format!("{project}\t"))).map(str::to_owned).collect();
    lines.extend(env.as_ref().map(|e| format!("{project}\t{e}")));
    // The choice still holds for this session if it can't be kept.
    let _ = host::storage_write(&lines.join("\n"));
    with(|s| s.env = env);
}

/// The variables the chosen environment gives a run, and the values never to be shown.
fn variables() -> Result<envs::Resolved, String> {
    let Some(name) = with(|s| s.env.clone()) else { return Ok(Default::default()) };
    if let Some(e) = with(|s| s.envs_error.clone()) {
        return Err(e);
    }
    let env = with(|s| s.envs.iter().find(|e| e.name == name).cloned())
        .ok_or_else(|| format!("There's no environment {name} in {} any more: choose another", envs::FILE))?;
    envs::resolve(&env, &|n| host::environment_variable(n))
}

// ----- running ---------------------------------------------------------------------------------

/// How to get a tool that isn't there.
fn install(what: &str) -> &'static str {
    match what {
        "cargo-mutants" => "cargo install --locked cargo-mutants",
        "mutmut" => "python -m pip install mutmut",
        "Stryker" => "npm install --save-dev @stryker-mutator/core (in the project's folder)",
        "Stryker.NET" => "dotnet tool install -g dotnet-stryker",
        "cargo-fuzz" => "cargo install cargo-fuzz",
        "atheris" => "python -m pip install atheris",
        "pytest" => "python -m pip install pytest",
        "hypothesis" => "python -m pip install hypothesis",
        "nightly Rust" => "rustup toolchain install nightly",
        "cargo" => "Rust, from https://rustup.rs",
        "python" => "Python, from https://www.python.org",
        "node" | "npm" => "Node.js, from https://nodejs.org",
        "go" => "Go, from https://go.dev",
        _ => "the .NET SDK, from https://dotnet.microsoft.com",
    }
}

fn not_there(what: &str) -> String {
    format!("{what} isn't installed. To install it: {}", install(what))
}

/// What a run's output says is missing.
fn missing(output: &str) -> Option<String> {
    let has = |t: &str| output.contains(t);
    for (name, tool) in [("mutants", "cargo-mutants"), ("fuzz", "cargo-fuzz")] {
        if has(&format!("no such command: `{name}`")) || has(&format!("no such subcommand: `{name}`")) {
            return Some(not_there(tool));
        }
    }
    if has("no such command: `+nightly`") || has("no such subcommand: `+nightly`") {
        return Some("This cargo doesn't come from rustup, so it has no +nightly: untick Nightly".into());
    }
    if has("toolchain 'nightly") && has("is not installed") {
        return Some(not_there("nightly Rust"));
    }
    if has("is only accepted on the nightly compiler") {
        return Some(
            "cargo-fuzz needs nightly Rust: tick Nightly (rustup toolchain install nightly, if it isn't there)".into(),
        );
    }
    for module in ["mutmut", "atheris", "pytest", "hypothesis"] {
        if has(&format!("No module named {module}")) || has(&format!("No module named '{module}'")) {
            return Some(not_there(module));
        }
    }
    (has("dotnet-stryker") && (has("does not exist") || has("command or file was not found")))
        .then(|| not_there("Stryker.NET"))
}

/// Text without the colours a terminal would show.
fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        if chars.next() == Some('[') {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        }
    }
    out
}

fn start(run: Run, title: &str, program: &str, args: Vec<String>) -> Result<(), String> {
    if with(|s| s.job.is_some()) {
        return Err("Something is running already: stop it first, or wait for it".into());
    }
    let (mut env, hidden) = variables()?;
    let chosen = with(|s| s.env.clone());
    // Plain output that reads the same everywhere, and no toolchain fetched by rustup.
    for (name, value) in
        [("CARGO_TERM_COLOR", "never"), ("NO_COLOR", "1"), ("PYTHONUTF8", "1"), ("RUSTUP_AUTO_INSTALL", "0")]
    {
        if !env.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
            env.push((name.into(), value.into()));
        }
    }
    let started = now();
    let line = format!("$ {program} {}", args.join(" "));
    let spec = JobSpec { program: program.into(), args, stdin: String::new(), env, in_own_folder: false };
    let id = host::start_job_lines_with(&spec).map_err(|e| {
        if e.contains("isn't on PATH") {
            not_there(program)
        } else if e.contains("not approved") {
            format!("{program} wasn't approved when Testing Extras was installed")
        } else {
            e
        }
    })?;
    with(|s| {
        s.job = Some(Job { id, run, started, hidden });
        s.title = match chosen {
            Some(e) => format!("{title} (environment {e})"),
            None => title.to_owned(),
        };
        s.output = vec![line];
        s.note = None;
    });
    Ok(())
}

fn job_line(l: JobLine) {
    let due = with(|s| {
        let Some(job) = s.job.as_ref().filter(|j| j.id == l.id) else { return false };
        let line = envs::mask(&plain(&l.line), &job.hidden);
        if s.output.len() >= KEPT_LINES {
            // The end says what was found: the oldest go, but for the command.
            s.output.drain(1..KEPT_LINES / 4);
        }
        s.output.push(line);
        // Not for every line: a fuzzer prints many.
        let now = now();
        let due = now >= s.rendered + 200;
        if due {
            s.rendered = now;
        }
        due
    });
    if due {
        render();
    }
}

fn job_done(result: JobResult) {
    let Some(job) = with(|s| if s.job.as_ref().is_some_and(|j| j.id == result.id) { s.job.take() } else { None })
    else {
        return;
    };
    let output = with(|s| s.output.join("\n"));
    let code = result.exit_code;
    if code != Some(0)
        && let Some(why) = missing(&output)
    {
        note(why, RED);
        render();
        return;
    }
    match job.run {
        Run::Mutation(tool) => mutation_done(tool, code, job.started),
        Run::Mutmut2Results => {
            let left: VecDeque<(String, u32)> = mutants::mutmut2_results(&output).into();
            if left.is_empty() {
                let text = if code == Some(0) { "mutmut lists no surviving mutants" } else { "mutmut results failed" };
                note(text, if code == Some(0) { GREEN } else { RED });
            }
            with(|s| {
                s.results.retain(|r| r.tool != Tool::Mutmut);
                if !left.is_empty() {
                    s.results.push(Results {
                        tool: Tool::Mutmut,
                        from: "mutmut results".into(),
                        when: now(),
                        report: Report { survived: left.len(), ..Report::default() },
                        changed: BTreeSet::new(),
                    });
                }
            });
            next_mutmut2(left, 0);
        }
        Run::Mutmut2Show { left, now } => {
            let (line, what) =
                mutants::mutmut2_show(&output).unwrap_or_else(|| (1, format!("mutant {} of mutmut", now.1)));
            add_mutmut2(now, line, what);
            next_mutmut2(left, 1);
        }
        Run::Properties(which) => properties_done(which, &output, code),
        Run::Fuzz(target) => {
            kept_examples();
            match code {
                None => note("Stopped", DIM),
                Some(0) => note(format!("{target}: no failing input found this time"), GREEN),
                Some(_) if output.contains("could not compile") => note(format!("{target} doesn't build"), RED),
                Some(c) => {
                    let found = output
                        .lines()
                        .filter_map(|l| l.split_once("Test unit written to ").map(|(_, p)| p.trim()))
                        .next_back()
                        .map(|p| p.replace('\\', "/").rsplit('/').next().unwrap_or(p).to_owned());
                    match found {
                        Some(f) => note(format!("{target} failed: the input is kept as {f}"), RED),
                        None => note(format!("{target} ended with exit code {c}: see what it printed"), RED),
                    }
                }
            }
        }
        Run::FuzzInput(file) => match code {
            None => note("Stopped", DIM),
            Some(0) => note(format!("{file}: it doesn't fail any more"), GREEN),
            Some(_) if output.contains("could not compile") => note("The target doesn't build", RED),
            Some(c) => note(format!("{file}: it still fails (exit code {c})"), RED),
        },
        Run::Tests(name) => {
            add_failures(None, &output);
            match code {
                None => note("Stopped", DIM),
                Some(0) => note(format!("{name}: passed"), GREEN),
                Some(c) => note(format!("{name}: failed (exit code {c})"), RED),
            }
        }
    }
    mark();
    render();
}

fn mutation_done(tool: Tool, code: Option<i32>, started: u64) {
    with(|s| {
        if tool == Tool::Mutmut {
            s.results.retain(|r| r.tool != Tool::Mutmut);
        }
        if there(".mutmut-cache") {
            s.has.insert(".mutmut-cache");
        }
    });
    load_results();
    // Results of an earlier run aren't this one's (a clock may be off by a little).
    let found = with(|s| {
        s.results
            .iter()
            .find(|r| r.tool == tool && r.when + 2000 >= started)
            .map(|r| (r.report.survived + r.report.uncovered, r.report.score()))
    });
    match (tool, code, found) {
        (_, None, _) => note("Stopped: what was done so far is shown", DIM),
        // What cargo-mutants says by its exit code.
        (Tool::CargoMutants, Some(4), _) => {
            note("The tests fail even without a change to the code: make them pass first", RED)
        }
        (Tool::CargoMutants, Some(1), _) => note("cargo-mutants refused its arguments: see what it printed", RED),
        // mutmut's lowest bit is an error of its own.
        (Tool::Mutmut, Some(c), _) if c & 1 == 0 => {
            let (cache, metas) = with(|s| (s.has.contains(".mutmut-cache"), !s.metas.is_empty()));
            // mutmut 2 keeps its results to itself: it's asked. mutmut 3's are being read.
            if cache
                && !metas
                && let Err(e) = command("mutmut2", "")
            {
                note(e, RED);
            }
        }
        (_, Some(_), Some((0, _))) => note("The tests noticed every change", GREEN),
        (_, Some(_), Some((n, score))) => {
            let score = score.map(|p| format!(", score {p:.0}%")).unwrap_or_default();
            note(format!("{n} change{} no test noticed{score}", s(n)), AMBER);
        }
        (_, Some(c), None) => {
            note(format!("{} ended (exit code {c}) and left no new results: see what it printed", tool.name()), RED)
        }
    }
}

fn add_mutmut2((file, id): (String, u32), line: u32, what: String) {
    with(|s| {
        if let Some(r) = s.results.iter_mut().find(|r| r.tool == Tool::Mutmut) {
            r.report.mutants.push(Mutant {
                file,
                line,
                start: 0,
                end: 0,
                what,
                fate: Fate::Survived,
                id: id.to_string(),
            });
        }
    });
}

/// Asks mutmut 2 about the next surviving mutant; after many, the rest are listed by file only.
fn next_mutmut2(mut left: VecDeque<(String, u32)>, done: usize) {
    let shown = with(|s| s.results.iter().find(|r| r.tool == Tool::Mutmut).map_or(0, |r| r.report.mutants.len()));
    let Some(now) = left.pop_front() else {
        if done > 0 {
            note(format!("{shown} surviving mutant{} read from mutmut", s(shown)), AMBER);
        }
        return;
    };
    if shown >= MUTMUT2_SHOWN {
        add_mutmut2(now.clone(), 1, format!("mutant {} (mutmut show {})", now.1, now.1));
        for m in left {
            let what = format!("mutant {} (mutmut show {})", m.1, m.1);
            add_mutmut2(m, 1, what);
        }
        return;
    }
    let args = ["-m", "mutmut", "show"].map(str::to_owned).into_iter().chain([now.1.to_string()]).collect();
    if let Err(e) = start(Run::Mutmut2Show { left, now }, "Reading mutmut's results", "python", args) {
        note(e, RED);
    }
}

/// The failing examples a run printed.
fn add_failures(which: Option<&(String, String)>, output: &str) -> usize {
    let found = props::failures(output);
    let n = found.len();
    with(|s| {
        s.examples
            .retain(|e| e.source != Source::LastRun || which.is_some_and(|(f, t)| !(e.file == *f && e.test == *t)));
        for f in found {
            // In the file that was run; else the only one with a test of that name.
            let file = which
                .filter(|(file, _)| property(s, file, &f.test).is_some())
                .map(|(file, _)| file.clone())
                .or_else(|| {
                    s.properties.iter().find(|(_, l)| l.iter().any(|p| p.name == f.test)).map(|(file, _)| file.clone())
                })
                .unwrap_or_default();
            s.examples.push(Example {
                file,
                test: f.test,
                example: f.example,
                source: Source::LastRun,
                kept: String::new(),
                kept_line: 0,
            });
        }
    });
    n
}

fn properties_done(which: Option<(String, String)>, output: &str, code: Option<i32>) {
    let n = add_failures(which.as_ref(), output);
    // A run may have kept a new example.
    for suffix in [".txt", ".proptest-regressions"] {
        let found = host::list_files(suffix, 10_000).unwrap_or_default();
        with(|s| {
            s.regressions.extend(found.into_iter().filter(|f| suffix != ".txt" || f.contains("proptest-regressions/")))
        });
    }
    kept_examples();
    match code {
        None => note("Stopped", DIM),
        Some(0) => note("Passed: no failing example found", GREEN),
        Some(_) if n > 0 => note(format!("{n} failing example{} found", s(n)), RED),
        // pytest: no tests were collected.
        Some(5) if output.contains("no tests ran") => note("pytest found no tests to run", RED),
        Some(c) => note(format!("Failed (exit code {c}), with no failing example printed: see below"), RED),
    }
}

/// The folder of the crate a Rust file is in.
fn crate_of(file: &str) -> Option<String> {
    with(|s| {
        s.crates.iter().filter(|c| c.is_empty() || file.starts_with(&format!("{c}/"))).max_by_key(|c| c.len()).cloned()
    })
}

fn extra() -> Vec<String> {
    with(|s| s.arguments.split_whitespace().map(str::to_owned).collect())
}

fn owned(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| (*a).to_owned()).collect()
}

fn run_property(file: &str, name: &str) -> Result<(), String> {
    let p = with(|s| property(s, file, name).cloned()).ok_or("That test isn't there any more")?;
    let which = Run::Properties(Some((file.to_owned(), name.to_owned())));
    let title = format!("{name} in {file}");
    if file.ends_with(".py") {
        let id = std::iter::once(file).chain(p.classes.iter().map(String::as_str)).chain([name]).collect::<Vec<_>>();
        let mut args = owned(&["-m", "pytest", "-q"]);
        args.push(id.join("::"));
        args.extend(extra());
        return start(which, &title, "python", args);
    }
    let mut args = vec!["test".to_owned()];
    if let Some(dir) = crate_of(file).filter(|d| !d.is_empty()) {
        args.extend(["--manifest-path".to_owned(), format!("{dir}/Cargo.toml")]);
    }
    args.push(name.to_owned());
    args.extend(extra());
    start(which, &title, "cargo", args)
}

fn run_properties(python: bool) -> Result<(), String> {
    let files: Vec<String> = with(|s| s.properties.keys().filter(|f| f.ends_with(".py") == python).cloned().collect());
    if python {
        let mut args = owned(&["-m", "pytest", "-q"]);
        args.extend(files);
        args.extend(extra());
        return start(Run::Properties(None), "The Hypothesis tests", "python", args);
    }
    let mut args = owned(&["test", "--workspace", "--no-fail-fast"]);
    args.extend(extra());
    start(Run::Properties(None), "The Rust tests", "cargo", args)
}

fn run_mutation(button: &str) -> Result<(), String> {
    let front = || -> Result<String, String> {
        let doc = host::active_document()?.ok_or("Open the file to change first")?;
        if doc.path.is_empty() { Err("Save the file in the open folder first".into()) } else { Ok(doc.path) }
    };
    match button {
        "Run cargo-mutants" | "Only the Rust file in front" => {
            let mut args = owned(&["mutants"]);
            if button != "Run cargo-mutants" {
                let path = front()?;
                if !path.ends_with(".rs") {
                    return Err("The file in front isn't a Rust file".into());
                }
                args.extend(["--file".to_owned(), path]);
            }
            args.extend(extra());
            start(Run::Mutation(Tool::CargoMutants), "cargo-mutants", "cargo", args)
        }
        "Run mutmut" => {
            let mut args = owned(&["-m", "mutmut", "run"]);
            args.extend(extra());
            start(Run::Mutation(Tool::Mutmut), "mutmut", "python", args)
        }
        "Run Stryker" | "Only the JavaScript file in front" => {
            // Its own program is run with node: nothing npm could fetch.
            let package =
                host::read_file("node_modules/@stryker-mutator/core/package.json").map_err(|_| not_there("Stryker"))?;
            let bin = serde_json::from_str::<serde_json::Value>(&package)
                .ok()
                .and_then(|p| p["bin"]["stryker"].as_str().or(p["bin"].as_str()).map(str::to_owned))
                .unwrap_or_else(|| "bin/stryker.js".into());
            let bin = format!("node_modules/@stryker-mutator/core/{}", bin.trim_start_matches("./"));
            let mut args = vec![bin, "run".into(), "--reporters".into(), "json,clear-text".into()];
            if button != "Run Stryker" {
                args.extend(["--mutate".to_owned(), front()?]);
            }
            args.extend(extra());
            start(Run::Mutation(Tool::Stryker), "Stryker", "node", args)
        }
        "Run Stryker.NET" => {
            let mut args = owned(&["stryker", "--reporter", "json", "--reporter", "cleartext"]);
            args.extend(extra());
            start(Run::Mutation(Tool::StrykerNet), "Stryker.NET", "dotnet", args)
        }
        _ => Err(format!("unknown button {button}")),
    }
}

/// The test runners that fit the open folder: the button, the program, its arguments.
fn runners() -> Vec<(&'static str, &'static str, Vec<String>)> {
    let has = with(|s| s.has.clone());
    let mut out = Vec::new();
    if has.contains("Cargo.toml") {
        out.push(("cargo test", "cargo", owned(&["test"])));
    }
    if has.contains("python") {
        out.push(("pytest", "python", owned(&["-m", "pytest"])));
    }
    if has.contains("package.json") {
        out.push(("npm test", "npm", owned(&["test"])));
    }
    if has.contains("go.mod") {
        out.push(("go test", "go", owned(&["test", "./..."])));
    }
    if has.contains("dotnet") {
        out.push(("dotnet test", "dotnet", owned(&["test"])));
    }
    out
}

fn target(key: &str) -> Result<fuzz::Target, String> {
    with(|s| s.targets.iter().find(|t| t.source == key).cloned()).ok_or("That target isn't there any more".into())
}

fn run_fuzz(source: &str, input: Option<&str>) -> Result<(), String> {
    let t = target(source)?;
    let (seconds, nightly) = with(|s| (s.seconds, s.nightly));
    if t.kind == fuzz::Kind::Atheris && input.is_none() {
        // Found inputs go beside the script, kept out of Git.
        let ignore = format!("{}/.gitignore", t.artifacts());
        if !there(&ignore) {
            host::write_file(&ignore, "*\n")?;
        }
    }
    let (program, mut args) = t.command(input, seconds, nightly);
    if input.is_none() {
        args.extend(extra());
    }
    match input {
        None => start(Run::Fuzz(t.name.clone()), &format!("{} for {seconds} s", t.name), program, args),
        Some(i) => {
            let file = i.rsplit('/').next().unwrap_or(i).to_owned();
            start(Run::FuzzInput(file.clone()), &format!("{} on {file}", t.name), program, args)
        }
    }
}

// ----- the panel -------------------------------------------------------------------------------

fn render() {
    let (tab, title, note, running, scanning) =
        with(|s| (s.tab, s.title.clone(), s.note.clone(), s.job.is_some(), s.scanning));
    let mark = |t: Tab, label: &str| if t == tab { format!("▸ {label}") } else { label.to_owned() };
    let mut tabs = vec![
        button(&mark(Tab::Mutation, "Mutation"), "mutation", ""),
        button(&mark(Tab::Properties, "Properties"), "properties", ""),
        button(&mark(Tab::Fuzz, "Fuzzing"), "fuzz", ""),
        button(&mark(Tab::Environments, "Environments"), "environments", ""),
    ];
    if running {
        tabs.push(button("Stop", "stop", ""));
    } else {
        tabs.push(button("Read again", "refresh", ""));
    }
    let mut b = vec![Block::Rows(vec![Row { cells: vec![], buttons: tabs }])];
    if running {
        b.push(Block::Spans(vec![span(format!("Running: {title}"), Some(DIM))]));
    } else if scanning {
        b.push(Block::Spans(vec![span("Reading the project…", Some(DIM))]));
    }
    if let Some((text, color)) = note {
        b.push(Block::Spans(vec![span(text, Some(color))]));
    }
    match tab {
        Tab::Mutation => mutation_tab(&mut b),
        Tab::Properties => properties_tab(&mut b),
        Tab::Fuzz => fuzz_tab(&mut b),
        Tab::Environments => environments_tab(&mut b),
    }
    let (output, title) = with(|s| (s.output[s.output.len().saturating_sub(LOG_LINES)..].to_vec(), s.title.clone()));
    if output.len() > 1 || running {
        b.push(Block::Heading(format!("What it printed: {title}")));
        let lines =
            output.into_iter().map(|text| LogLine { text, color: None, path: String::new(), line: 0 }).collect();
        b.push(Block::Log(LogView { lines, follow: true }));
    }
    host::set_panel(PANEL, &b);
}

/// The fields every run has: the environment and more arguments.
fn run_form(more: Vec<FormField>, buttons: Vec<String>) -> Block {
    let (envs, env, arguments) =
        with(|s| (s.envs.iter().map(|e| e.name.clone()).collect::<Vec<_>>(), s.env.clone(), s.arguments.clone()));
    let mut options = vec!["None".to_owned()];
    options.extend(envs);
    // One that's gone from the file still shows as what's chosen.
    if let Some(e) = env.as_ref().filter(|e| !options.contains(e)) {
        options.push(e.clone());
    }
    let mut fields =
        vec![field("env", "Environment", FieldKind::Choice, env.as_deref().unwrap_or("None"), options, "")];
    fields.extend(more);
    fields.push(field("args", "More arguments", FieldKind::Text, &arguments, vec![], "passed to the tool"));
    let mut all = buttons;
    all.push("Keep these".into());
    Block::Form(Form { id: "run".into(), fields, buttons: all })
}

fn mutation_tab(b: &mut Vec<Block>) {
    let has = with(|s| s.has.clone());
    let mut buttons = Vec::new();
    if has.contains("Cargo.toml") {
        buttons.extend(["Run cargo-mutants".to_owned(), "Only the Rust file in front".to_owned()]);
    }
    if has.contains("python") {
        buttons.push("Run mutmut".into());
    }
    if has.contains("package.json") {
        buttons.extend(["Run Stryker".to_owned(), "Only the JavaScript file in front".to_owned()]);
    }
    if has.contains("dotnet") {
        buttons.push("Run Stryker.NET".into());
    }
    let none = buttons.is_empty();
    b.push(Block::Text(
        "The tool changes the code a little at a time and runs the tests: a change no test notices is a gap in them."
            .into(),
    ));
    if none {
        b.push(Block::Text(
            "Nothing here to run one on: cargo-mutants needs a Cargo.toml at the top of the open folder, mutmut Python \
             files, Stryker a package.json or a .NET project."
                .into(),
        ));
    } else {
        b.push(run_form(vec![], buttons));
    }
    if has.contains(".mutmut-cache") {
        b.push(Block::Rows(vec![Row {
            cells: vec![span("mutmut 2 keeps its results in .mutmut-cache", Some(DIM))],
            buttons: vec![button("Ask mutmut for them", "mutmut2", "")],
        }]));
    }
    let blocks = with(|s| {
        let mut b = Vec::new();
        for r in &s.results {
            let rep = &r.report;
            let score = rep.score().filter(|_| rep.killed + rep.timeout > 0 || r.tool != Tool::Mutmut);
            let mut text = format!("{}: {} survived", r.tool.name(), rep.survived);
            if rep.uncovered > 0 {
                text.push_str(&format!(", {} with no test at all", rep.uncovered));
            }
            if let Some(p) = score {
                text.push_str(&format!(", {} noticed, score {p:.0}%", rep.killed + rep.timeout));
            }
            b.push(Block::Heading(text));
            let mut about = format!("From {}", r.from);
            if r.when > 0 {
                about.push_str(&format!(", {}", when(r.when)));
            }
            if rep.timeout > 0 {
                about.push_str(&format!("; {} took too long (counted as noticed)", rep.timeout));
            }
            if rep.other > 0 {
                about.push_str(&format!("; {} didn't build, were skipped or not run", rep.other));
            }
            b.push(Block::Spans(vec![span(about, Some(DIM))]));
            if rep.mutants.is_empty() && rep.survived + rep.uncovered == 0 {
                b.push(Block::Spans(vec![span("The tests noticed every change.", Some(GREEN))]));
                continue;
            }
            let rows = rep
                .mutants
                .iter()
                .take(ROWS)
                .map(|m| {
                    let mut cells = vec![
                        mono(m.what.clone(), None),
                        match m.fate {
                            Fate::Survived => span("survived", Some(AMBER)),
                            Fate::Uncovered => span("no test runs it", Some(RED)),
                        },
                        span(format!("{}:{}", m.file, m.line), Some(DIM)),
                    ];
                    if r.changed.contains(&m.file) {
                        cells.push(span("file changed since", Some(AMBER)));
                    }
                    Row { cells, buttons: vec![button("Open", "open", &format!("{}:{}", m.file, m.line))] }
                })
                .collect();
            b.push(Block::Rows(rows));
            if rep.mutants.len() > ROWS {
                b.push(Block::Spans(vec![span(format!("… and {} more", rep.mutants.len() - ROWS), Some(DIM))]));
            }
        }
        if s.results.is_empty() && !s.scanning {
            b.push(Block::Spans(vec![span("No results in the open folder yet.", Some(DIM))]));
        }
        b
    });
    b.extend(blocks);
}

fn example_row(e: &Example) -> Row {
    let (from, buttons) = match e.source {
        Source::LastRun => ("the last run".to_owned(), vec![]),
        Source::Kept => {
            (e.kept.clone(), vec![button("Open where it's kept", "open", &format!("{}:{}", e.kept, e.kept_line))])
        }
    };
    Row { cells: vec![span("   failed on", Some(RED)), mono(e.example.clone(), None), span(from, Some(DIM))], buttons }
}

fn properties_tab(b: &mut Vec<Block>) {
    let (rust, python) =
        with(|s| (s.properties.keys().any(|f| f.ends_with(".rs")), s.properties.keys().any(|f| f.ends_with(".py"))));
    let mut buttons = Vec::new();
    if rust && with(|s| s.has.contains("Cargo.toml")) {
        buttons.push("Run the Rust tests".to_owned());
    }
    if python {
        buttons.push("Run the Hypothesis tests".to_owned());
    }
    b.push(run_form(vec![], buttons));
    let blocks = with(|s| {
        let mut b = Vec::new();
        let total: usize = s.properties.values().map(Vec::len).sum();
        if total == 0 {
            if !s.scanning {
                b.push(Block::Text(
                    "No proptest, quickcheck or Hypothesis tests in the open folder's Rust and Python files.".into(),
                ));
            }
            return b;
        }
        b.push(Block::Heading(format!("{total} property-based test{}", self::s(total))));
        let mut rows = Vec::new();
        'all: for (file, list) in &s.properties {
            for p in list {
                if rows.len() >= ROWS {
                    b.push(Block::Spans(vec![span(format!("Only the first are shown, of {total}"), Some(DIM))]));
                    break 'all;
                }
                let place = format!("{file}:{}", p.line);
                rows.push(Row {
                    cells: vec![bold(p.name.clone()), span(p.kind.name(), Some(DIM)), span(place.clone(), Some(DIM))],
                    buttons: vec![
                        button("Open", "open", &place),
                        button("Run", "run-property", &format!("{file}\t{}", p.name)),
                    ],
                });
                rows.extend(s.examples.iter().filter(|e| e.file == *file && e.test == p.name).map(example_row));
            }
        }
        b.push(Block::Rows(rows));
        let known = |e: &Example| property(s, &e.file, &e.test).is_some();
        let loose: Vec<Row> = s.examples.iter().filter(|e| !known(e)).map(example_row).collect();
        if !loose.is_empty() {
            b.push(Block::Heading("Examples whose test can't be told".into()));
            b.push(Block::Rows(loose));
        }
        b
    });
    b.extend(blocks);
}

fn fuzz_tab(b: &mut Vec<Block>) {
    let (targets, seconds, nightly, shown, scanning) =
        with(|s| (s.targets.clone(), s.seconds, s.nightly, s.shown.clone(), s.scanning));
    if targets.is_empty() {
        if !scanning {
            b.push(Block::Text(
                "No fuzz targets in the open folder. cargo fuzz init makes a fuzz crate for a Rust library; an Atheris \
                 target is a Python script that calls atheris.Fuzz()."
                    .into(),
            ));
        }
        return;
    }
    let mut more = vec![field("seconds", "Seconds", FieldKind::Text, &seconds.to_string(), vec![], "60")];
    if targets.iter().any(|t| t.kind == fuzz::Kind::CargoFuzz) {
        more.push(field("nightly", "Nightly (cargo +nightly)", FieldKind::Check, &nightly.to_string(), vec![], ""));
    }
    b.push(run_form(more, vec![]));
    for t in &targets {
        let kind = match t.kind {
            fuzz::Kind::CargoFuzz => "cargo-fuzz",
            fuzz::Kind::Atheris => "Atheris",
        };
        let mut rows = vec![Row {
            cells: vec![bold(t.name.clone()), span(kind, Some(DIM)), span(t.source.clone(), Some(DIM))],
            buttons: vec![button("Fuzz", "run-fuzz", &t.source), button("Open", "open", &format!("{}:1", t.source))],
        }];
        let inputs = failing_inputs(t);
        let n = inputs.len();
        for (path, what, size) in inputs.into_iter().take(50) {
            let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
            let key = format!("{}\t{path}", t.source);
            rows.push(Row {
                cells: vec![
                    mono(format!("   {name}"), None),
                    span(what, Some(RED)),
                    span(format!("{size} byte{}", s(size as usize)), Some(DIM)),
                ],
                buttons: vec![
                    button(if shown.as_deref() == Some(path.as_str()) { "Hide" } else { "Show" }, "input", &path),
                    button("Run again", "run-input", &key),
                ],
            });
        }
        if n > 50 {
            rows.push(Row { cells: vec![span(format!("   … and {} more", n - 50), Some(DIM))], buttons: vec![] });
        }
        b.push(Block::Rows(rows));
    }
    if let Some(path) = shown {
        match host::read_bytes(&path, 0, fuzz::SHOWN as u32) {
            Err(e) => b.push(Block::Spans(vec![span(e, Some(RED))])),
            Ok(bytes) => {
                let size = host::file_size(&path).unwrap_or(bytes.len() as u64);
                b.push(Block::Heading(format!("{path} ({size} byte{})", s(size as usize))));
                if bytes.is_empty() {
                    b.push(Block::Text("The input is empty.".into()));
                } else {
                    b.push(Block::Code(fuzz::hex(&bytes)));
                    b.push(Block::Text("As text".into()));
                    b.push(Block::Code(fuzz::text(&bytes)));
                }
                if size > bytes.len() as u64 {
                    b.push(Block::Spans(vec![span(format!("Only the first {} bytes", bytes.len()), Some(DIM))]));
                }
            }
        }
    }
}

/// The inputs a target failed on, newest first: (path, what it did, bytes). Atheris also leaves
/// them where it was started: beside the script, or at the top.
fn failing_inputs(t: &fuzz::Target) -> Vec<(String, &'static str, u64)> {
    let mut dirs = vec![t.artifacts()];
    if t.kind == fuzz::Kind::Atheris {
        dirs.push(t.dir.clone());
        if !t.dir.is_empty() {
            dirs.push(String::new());
        }
    }
    let mut out = Vec::new();
    for d in dirs {
        for e in host::read_dir(&d).unwrap_or_default().into_iter().filter(|e| !e.is_dir) {
            if let Some(what) = fuzz::what(&e.name) {
                out.push((e.modified, join(&d, &e.name), what, e.size));
            }
        }
    }
    out.sort_by(|a, b| (b.0, &a.1).cmp(&(a.0, &b.1)));
    out.into_iter().map(|(_, p, w, n)| (p, w, n)).collect()
}

fn environments_tab(b: &mut Vec<Block>) {
    let buttons: Vec<String> = runners().into_iter().map(|(n, _, _)| format!("Run {n}")).collect();
    if buttons.is_empty() {
        b.push(Block::Text("No test runner fits the open folder (Cargo, pytest, npm, Go or .NET).".into()));
    }
    b.push(run_form(vec![], buttons));
    let (envs, error, is_there) = with(|s| (s.envs.clone(), s.envs_error.clone(), s.envs_there));
    b.push(Block::Rows(vec![Row {
        cells: vec![bold(envs::FILE)],
        buttons: vec![if is_there {
            button("Open", "open", &format!("{}:1", envs::FILE))
        } else {
            button("Make it", "make-envs", "")
        }],
    }]));
    if let Some(e) = error {
        b.push(Block::Spans(vec![span(e, Some(RED))]));
    }
    if is_there && envs.is_empty() {
        b.push(Block::Spans(vec![span("No environments in it yet.", Some(DIM))]));
    }
    for e in &envs {
        b.push(Block::Heading(e.name.clone()));
        let rows = e
            .vars
            .iter()
            .map(|(name, value)| {
                let mut cells = vec![mono(name.clone(), None)];
                match value {
                    envs::Value::Text(t) if envs::secret(name, t) => {
                        cells.push(span("•••", None));
                        cells.push(span(
                            "looks like a secret in the project's files: name a variable that holds it instead",
                            Some(AMBER),
                        ));
                    }
                    envs::Value::Text(t) => cells.push(mono(t.clone(), None)),
                    envs::Value::From(from) => {
                        cells.push(span(format!("read from {from}"), None));
                        cells.push(match host::environment_variable(from) {
                            Ok(Some(_)) => span("set", Some(GREEN)),
                            Ok(None) => span("not set where Coiman was started", Some(AMBER)),
                            Err(e) => span(e, Some(RED)),
                        });
                    }
                }
                Row { cells, buttons: vec![] }
            })
            .collect();
        b.push(Block::Rows(rows));
    }
    b.push(Block::Form(Form {
        id: "set".into(),
        fields: vec![
            field("env", "Environment", FieldKind::Text, "", vec![], "local"),
            field("var", "Variable", FieldKind::Text, "", vec![], "DATABASE_URL"),
            field("value", "Value", FieldKind::Text, "", vec![], ""),
            field("from", "or read it from", FieldKind::Text, "", vec![], "an environment variable"),
        ],
        buttons: vec!["Set".into()],
    }));
    b.push(Block::Spans(vec![span(
        "A secret is never written here: name the environment variable that holds it, and it's read when a run starts.",
        Some(DIM),
    )]));
}

// ----- commands --------------------------------------------------------------------------------

fn show(tab: Tab) {
    let fresh = with(|s| {
        s.tab = tab;
        !s.loaded
    });
    if fresh {
        load();
    }
}

fn command(id: &str, arg: &str) -> Result<(), String> {
    match id {
        "mutation" => show(Tab::Mutation),
        "properties" => show(Tab::Properties),
        "fuzz" => show(Tab::Fuzz),
        "environments" => show(Tab::Environments),
        "refresh" => {
            with(|s| s.note = None);
            load();
        }
        "stop" => {
            if let Some(id) = with(|s| s.job.as_ref().map(|j| j.id)) {
                host::cancel_job(id);
            }
        }
        "open" => {
            let (path, line) = arg.rsplit_once(':').ok_or("no place")?;
            return host::open_location(path, line.parse().unwrap_or(1));
        }
        "mutmut2" => start(Run::Mutmut2Results, "mutmut results", "python", owned(&["-m", "mutmut", "results"]))?,
        "run-property" => {
            let (file, name) = arg.split_once('\t').ok_or("no test")?;
            run_property(file, name)?;
        }
        "run-fuzz" => run_fuzz(arg, None)?,
        "run-input" => {
            let (source, input) = arg.split_once('\t').ok_or("no input")?;
            run_fuzz(source, Some(input))?;
        }
        "input" => with(|s| {
            s.shown = if s.shown.as_deref() == Some(arg) { None } else { Some(arg.to_owned()) };
        }),
        "make-envs" => {
            if there(envs::FILE) {
                return Err(format!("{} is there already", envs::FILE));
            }
            host::write_file(envs::FILE, envs::TEMPLATE)?;
            load_envs();
            host::open_location(envs::FILE, 1)?;
        }
        _ => return Err(format!("unknown command {id}")),
    }
    render();
    Ok(())
}

fn submitted(f: FormValues) -> Result<(), String> {
    let get = |id: &str| f.values.iter().find(|(k, _)| k == id).map(|(_, v)| v.trim().to_owned());
    if f.form == "set" {
        let v = |id: &str| get(id).unwrap_or_default();
        let value = match (v("value"), v("from")) {
            (a, b) if !a.is_empty() && !b.is_empty() => {
                return Err("Give a value or a variable to read, not both".into());
            }
            (a, b) if b.is_empty() => envs::Value::Text(a),
            (_, b) => envs::Value::From(b),
        };
        let text = host::read_file(envs::FILE);
        // A file that's there but can't be read isn't replaced.
        if let Err(e) = &text
            && there(envs::FILE)
        {
            return Err(e.clone());
        }
        let new = envs::set(&text.unwrap_or_else(|_| envs::TEMPLATE.into()), &v("env"), &v("var"), &value)?;
        host::write_file(envs::FILE, &new)?;
        load_envs();
        note(format!("{} set in {}", v("var"), v("env")), GREEN);
        return Ok(());
    }
    if f.form != "run" {
        return Ok(());
    }
    if let Some(e) = get("env") {
        choose((e != "None" && !e.is_empty()).then_some(e));
    }
    with(|s| s.arguments = get("args").unwrap_or_default());
    if let Some(n) = get("seconds") {
        let n: u32 = n.parse().ok().filter(|n| (1..=86_400).contains(n)).ok_or("Type the seconds, from 1 to 86400")?;
        with(|s| s.seconds = n);
    }
    if let Some(on) = get("nightly") {
        with(|s| s.nightly = on == "true");
    }
    match f.button.as_str() {
        "Keep these" => note("Kept for the next runs", DIM),
        "Run the Rust tests" => run_properties(false)?,
        "Run the Hypothesis tests" => run_properties(true)?,
        b => {
            if let Some((name, program, mut args)) = runners().into_iter().find(|(n, _, _)| *b == format!("Run {n}")) {
                let more = extra();
                if name == "npm test" && !more.is_empty() {
                    args.push("--".into());
                }
                args.extend(more);
                return start(Run::Tests(name), name, program, args);
            }
            run_mutation(b)?;
        }
    }
    Ok(())
}

/// A file was saved: what's known of it is read again.
fn saved(path: &str) {
    if !with(|s| s.loaded && !s.scanning) {
        return;
    }
    if path == envs::FILE {
        load_envs();
        render();
        return;
    }
    if path.ends_with(".rs") || path.ends_with(".py") || path.ends_with("Cargo.toml") {
        read_source(path);
    }
    let touched = with(|s| {
        let mut touched = false;
        for r in &mut s.results {
            if r.report.mutants.iter().any(|m| m.file == path) {
                touched |= r.changed.insert(path.to_owned());
            }
        }
        touched || s.properties.contains_key(path)
    });
    if touched {
        mark();
    }
    render();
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
            Event::Resumed(t) if t == "scan" => step(),
            Event::Resumed(t) if t == "mutmut" => mutmut_step(),
            Event::Saved(path) => saved(&path),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_tools_are_named() {
        let m = |t: &str| missing(t).unwrap_or_default();
        assert!(m("error: no such command: `mutants`\n\n\thelp: …").contains("cargo install --locked cargo-mutants"));
        assert!(m("error: no such command: `fuzz`").contains("cargo install cargo-fuzz"));
        assert!(m("/usr/bin/python: No module named mutmut").contains("python -m pip install mutmut"));
        assert!(m("ModuleNotFoundError: No module named 'atheris'").contains("pip install atheris"));
        assert!(m("error: toolchain 'nightly-x86_64-pc-windows-msvc' is not installed").contains("rustup toolchain"));
        assert!(m("error: no such command: `+nightly`").contains("untick Nightly"));
        assert!(m("Could not execute because the specified command or file was not found.\n  * You intended to execute a .NET program, but dotnet-stryker does not exist.").contains("dotnet tool install"));
        assert_eq!(missing("test result: FAILED"), None);
        assert_eq!(plain("\u{1b}[1;31merror\u{1b}[0m: x"), "error: x");
    }
}
