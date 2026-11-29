//! Data Viewers: data files looked into without writing code. Delimited text is read here, in
//! steps; Parquet (and a pickle, only after a warning) by the user's own Python; NumPy arrays
//! here, by place. Pictures saved by plotting code are listed, newest first. Nothing is fetched,
//! and nothing of the user's runs but the Python reading a file they asked for.

// The bindings wit-bindgen writes.
#![allow(clippy::too_many_arguments)]

wit_bindgen::generate!({
    path: "../../../crates/coiman-core/wit/plugin.wit",
    world: "plugin",
});

pub mod chart;
pub mod history;
pub mod matrix;
pub mod npy;
pub mod plot;
pub mod python;
pub mod table;

mod array_view;
mod plots_view;
mod table_view;

use std::sync::Mutex;

use coiman::plugin::host;
use coiman::plugin::types::{Block, Button, FieldKind, Form, FormField, FormValues, JobResult, Row, Span};

pub(crate) const RED: u32 = 0xE5484D;
pub(crate) const AMBER: u32 = 0xE2A33D;
pub(crate) const DIM: u32 = 0x8B949E;
/// Bytes read of a file in one step.
pub(crate) const PIECE: u64 = 4 << 20;
/// Data files listed at most.
const MAX_FILES: usize = 60;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(crate) enum Tab {
    #[default]
    Table,
    Matrix,
    Plots,
}

#[derive(Default)]
struct State {
    tab: Tab,
    error: Option<String>,
    note: Option<String>,
    /// Long work goes on in steps; those of work given up since have another number.
    work: u64,
    table: table_view::View,
    array: array_view::View,
    plots: plots_view::View,
    /// The data files of the project, once asked for.
    files: Option<Vec<String>>,
    /// Python reading a file.
    job: Option<Job>,
    /// A pickle to load once the user says so: its path and size then.
    pickle: Option<(String, u64)>,
    /// Pictures drawn so far, for their names.
    pictures: u32,
}

struct Job {
    id: u64,
    path: String,
    pickle: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(State::default))
}

pub(crate) fn span(text: impl Into<String>, color: Option<u32>) -> Span {
    Span { text: text.into(), color, bold: false, monospace: false }
}

pub(crate) fn dim(text: impl Into<String>) -> Block {
    Block::Spans(vec![span(text, Some(DIM))])
}

pub(crate) fn button(label: &str, command: &str, argument: impl Into<String>) -> Button {
    Button { label: label.to_owned(), command: command.to_owned(), argument: argument.into() }
}

pub(crate) fn bar(buttons: Vec<Button>) -> Block {
    Block::Rows(vec![Row { cells: vec![], buttons }])
}

pub(crate) fn field(id: &str, label: &str, value: impl Into<String>, hint: &str) -> FormField {
    FormField {
        id: id.into(),
        label: label.into(),
        kind: FieldKind::Text,
        value: value.into(),
        options: vec![],
        hint: hint.into(),
    }
}

pub(crate) fn choice(id: &str, label: &str, value: impl Into<String>, options: Vec<String>) -> FormField {
    FormField {
        id: id.into(),
        label: label.into(),
        kind: FieldKind::Choice,
        value: value.into(),
        options,
        hint: String::new(),
    }
}

pub(crate) fn line_break() -> FormField {
    FormField {
        id: "break".into(),
        label: String::new(),
        kind: FieldKind::LineBreak,
        value: String::new(),
        options: vec![],
        hint: String::new(),
    }
}

pub(crate) fn get<'a>(f: &'a FormValues, id: &str) -> &'a str {
    f.values.iter().find(|(k, _)| k == id).map_or("", |(_, v)| v.as_str())
}

pub(crate) fn bytes(n: u64) -> String {
    match n {
        0..=1023 => format!("{n} bytes"),
        1024..=1_048_575 => format!("{:.1} KB", n as f64 / 1024.0),
        1_048_576..=1_073_741_823 => format!("{:.1} MB", n as f64 / 1_048_576.0),
        _ => format!("{:.1} GB", n as f64 / 1_073_741_824.0),
    }
}

/// `1234567` as `1,234,567`.
pub(crate) fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Text cut to fit a cell, on one line.
pub(crate) fn cell(s: &str) -> String {
    let mut out: String = s.chars().take(160).map(|c| if c.is_control() { ' ' } else { c }).collect();
    if s.chars().nth(160).is_some() {
        out.push('…');
    }
    out
}

pub(crate) fn extension(path: &str) -> String {
    path.rsplit(['/', '\\']).next().and_then(|n| n.rsplit_once('.')).map_or(String::new(), |e| e.1.to_lowercase())
}

pub(crate) fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub(crate) fn root() -> String {
    let path = host::workspace_path().unwrap_or_default().replace('\\', "/");
    path.strip_prefix("//?/").unwrap_or(&path).trim_end_matches('/').to_owned()
}

/// A path as typed, or as an opener gives it (absolute), relative to the open folder.
fn relative(path: &str) -> Result<String, String> {
    let path = path.trim().replace('\\', "/");
    let path = path.strip_prefix("//?/").unwrap_or(&path);
    let root = root();
    if root.is_empty() {
        return Err("Open a folder first: data files are read from the open folder".into());
    }
    let n = root.len();
    let same =
        path.get(..n).is_some_and(|p| if root.contains(':') { p.eq_ignore_ascii_case(&root) } else { p == root });
    if same && path[n..].starts_with('/') {
        return Ok(path[n + 1..].to_owned());
    }
    if path.starts_with('/') || path.as_bytes().get(1) == Some(&b':') {
        return Err(format!("{path} isn't in the open folder: open the folder it's in to see it here"));
    }
    Ok(path.trim_start_matches("./").to_owned())
}

/// Starts work done in steps: what was going on is given up.
fn begin(note: &str) {
    let n = with(|s| {
        s.work += 1;
        s.error = None;
        s.note = Some(note.to_owned());
        s.work
    });
    render();
    host::continue_later(&format!("work:{n}"));
}

fn fail(e: String) {
    with(|s| {
        s.error = Some(e);
        s.note = None;
    });
    render();
}

/// Shows a tab: work belongs to the one in front, so it waits in the one left, and goes on in the
/// one come back to.
fn go(tab: Tab) {
    let waits = with(|s| {
        if s.tab == tab {
            return false;
        }
        s.tab = tab;
        s.error = None;
        s.note = s.job.as_ref().map(|j| format!("Python is reading {}…", j.path));
        match tab {
            Tab::Table => s.table.working(),
            Tab::Matrix => s.array.working(),
            Tab::Plots => s.plots.working(),
        }
    });
    if waits {
        begin("Reading…");
    }
}

/// Goes on with the work at hand, a step at a time.
fn step() {
    let tab = with(|s| s.tab);
    let more = match tab {
        Tab::Table => table_view::step(),
        Tab::Matrix => array_view::step(),
        Tab::Plots => plots_view::step(),
    };
    match more {
        Ok(Some(note)) => {
            let changed = with(|s| {
                let changed = s.note.as_deref() != Some(&note);
                s.note = Some(note);
                changed
            });
            if changed {
                render();
            }
            host::continue_later(&format!("work:{}", with(|s| s.work)));
        }
        Ok(None) => {
            with(|s| s.note = None);
            render();
        }
        Err(e) => fail(e),
    }
}

/// Opens a data file in the viewer its name asks for.
fn open(path: &str) -> Result<(), String> {
    let path = relative(path)?;
    with(|s| {
        s.pickle = None;
        s.error = None;
        s.files = None;
    });
    if path.is_empty() {
        return Err("Type the file's path, or choose one under Find data files".into());
    }
    let size = host::file_size(&path)?;
    if let Some(job) = with(|s| s.job.take()) {
        host::cancel_job(job.id);
    }
    match extension(&path).as_str() {
        "npy" | "npz" => {
            with(|s| {
                s.tab = Tab::Matrix;
                // One of them is held at a time.
                s.table = table_view::View::default();
            });
            array_view::open(&path)?;
        }
        "parquet" | "pq" => {
            show_table_tab();
            start_python(&path, false)?;
        }
        "pkl" | "pickle" => {
            show_table_tab();
            with(|s| {
                s.pickle = Some((path, size));
                // Nothing of another file under the warning.
                s.table = table_view::View::default();
            });
            render();
        }
        "png" | "svg" => plots_view::open_picture(&path)?,
        "xlsx" | "xls" | "feather" | "arrow" | "h5" | "hdf5" | "joblib" | "pt" | "pth" => {
            return Err(format!("{} files aren't read here: save the table as CSV or Parquet", extension(&path)));
        }
        _ => {
            show_table_tab();
            table_view::open(&path, size)?;
        }
    }
    Ok(())
}

fn show_table_tab() {
    with(|s| {
        s.tab = Tab::Table;
        s.array = array_view::View::default();
    });
}

fn start_python(path: &str, pickle: bool) -> Result<(), String> {
    if let Some(job) = with(|s| s.job.take()) {
        host::cancel_job(job.id);
    }
    let full = format!("{}/{path}", root());
    let driver = if pickle { python::pickle() } else { python::parquet() };
    let id = host::start_job("python", &["-c".to_owned(), driver, full], "").map_err(|e| {
        if e.contains("isn't on PATH") {
            "Python isn't installed (or isn't on PATH): Parquet files and pickles are read by your own Python"
                .to_owned()
        } else {
            e
        }
    })?;
    with(|s| {
        s.work += 1;
        s.job = Some(Job { id, path: path.to_owned(), pickle });
        s.note = Some(format!("Python is reading {path}…"));
        s.error = None;
        s.table = table_view::View::default();
    });
    render();
    Ok(())
}

fn job_finished(job: JobResult) {
    let Some(mine) = with(|s| s.job.take_if(|j| j.id == job.id)) else { return };
    let path = mine.path;
    let Some(answer) = python::answer(&job.stdout) else {
        let why = job.stderr.trim().lines().last().unwrap_or("").to_owned();
        let code = job.exit_code.map_or("it was stopped".to_owned(), |c| format!("exit code {c}"));
        return fail(format!("Python didn't read {path} ({code}) {why}"));
    };
    match answer {
        python::Answer::Missing(what) => fail(format!(
            "Your Python doesn't have {what}, so it can't read {path}. Install it yourself if you want it (with pip \
             or conda, in the project's environment); this extension installs nothing"
        )),
        python::Answer::Error(e) => fail(format!("Python couldn't read {path}: {e}")),
        python::Answer::Value { kind, text } => {
            show_table_tab();
            with(|s| {
                s.note = None;
                s.table.value = Some((path, kind.to_owned(), text.to_owned()));
            });
            render();
        }
        python::Answer::Table { kind, total, types, text } => {
            let from = if mine.pickle { format!("pickle of {kind}") } else { format!("Parquet, read by {kind}") };
            let types = types.into_iter().map(str::to_owned).collect();
            show_table_tab();
            match table_view::loaded(&path, text.as_bytes().to_vec(), &from, total, types) {
                Ok(()) => begin("Reading…"),
                Err(e) => fail(e),
            }
        }
    }
}

/// Draws an SVG on a page of its own. The editor's panels have no pictures, so it is kept in this
/// extension's folder, and the page shows it after a click (it is outside the open folder).
pub(crate) fn show_picture(title: &str, svg: &str) -> Result<(), String> {
    let n = with(|s| {
        s.pictures += 1;
        s.pictures
    });
    // A name of its own each time: the preview keeps a picture it has read.
    let name = format!("pictures/{}-{n}.svg", host::now().unix_millis);
    host::data_write(&name, svg)?;
    let full = format!("{}/{name}", host::data_folder("")?);
    let title = title.replace(['[', ']', '\\', '\n', '*', '_', '`', '<', '#'], " ");
    let page = format!(
        "# {title}\n\n![{title}]({})\n\n*Show picture* draws it: it is kept in the extension's own folder until \
         Coiman starts again. *Save SVG* in the panel puts it in the project.\n",
        history::outside_address(&root(), &full)
    );
    host::show_markdown(&title, &page);
    Ok(())
}

/// Saves an SVG in the project, never over a file there.
pub(crate) fn save_svg(path: &str, svg: &str) -> Result<(), String> {
    let path = relative(path)?;
    if extension(&path) != "svg" {
        return Err("Give it a name that ends in .svg".into());
    }
    if host::file_size(&path).is_ok() {
        return Err(format!("{path} is there already: choose another name"));
    }
    host::write_file(&path, svg)?;
    host::show_message(&format!("Saved {path}"));
    Ok(())
}

pub(crate) fn save_form(id: &str, name: &str) -> Block {
    let stem: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '-' })
        .take(40)
        .collect();
    Block::Form(Form {
        id: id.into(),
        fields: vec![field("path", "As", format!("plots/{stem}.svg"), "plots/chart.svg")],
        buttons: vec!["Save SVG".into(), "Show as a picture".into()],
    })
}

fn find_files() -> Result<(), String> {
    let mut all = Vec::new();
    for e in [".csv", ".tsv", ".parquet", ".npy", ".npz", ".pkl", ".pickle"] {
        all.extend(host::list_files(e, MAX_FILES as u32 + 1)?);
    }
    with(|s| s.files = Some(all));
    Ok(())
}

pub(crate) fn render() {
    let mut b = Vec::new();
    let (tab, note, error, files, pickle) =
        with(|s| (s.tab, s.note.clone(), s.error.clone(), s.files.clone(), s.pickle.clone()));
    let label = |t: Tab, name: &str| if t == tab { format!("▸ {name}") } else { name.to_owned() };
    b.push(bar(vec![
        button(&label(Tab::Table, "Table"), "tab", "table"),
        button(&label(Tab::Matrix, "Matrix"), "tab", "matrix"),
        button(&label(Tab::Plots, "Plot history"), "tab", "plots"),
    ]));
    if tab != Tab::Plots {
        b.push(Block::Form(Form {
            id: "open".into(),
            fields: vec![field("path", "File", "", "data/table.csv (in the open folder)")],
            buttons: vec!["Open".into(), "Find data files".into()],
        }));
    }
    if let Some(n) = note {
        b.push(dim(n));
    }
    if let Some(e) = error {
        b.push(Block::Spans(vec![span(e, Some(RED))]));
    }
    if let Some(files) = files {
        if files.is_empty() {
            b.push(Block::Text("No .csv, .tsv, .parquet, .npy, .npz or .pkl files (Git-ignored ones aside).".into()));
        }
        let rows = files
            .iter()
            .take(MAX_FILES)
            .map(|f| Row { cells: vec![span(f.clone(), None)], buttons: vec![button("Open", "open-data", f.clone())] })
            .collect();
        b.push(Block::Rows(rows));
        if files.len() > MAX_FILES {
            b.push(dim("There are more: type a path to open one of them"));
        }
    }
    if let Some((path, size)) = pickle {
        b.push(Block::Heading(format!("{path} is a pickle ({})", bytes(size))));
        b.push(Block::Spans(vec![span(
            "Loading a pickle runs whatever code is inside it, with your rights: it can read, change, delete or send \
             your files. Load it only if you, or someone you trust, made it.",
            Some(AMBER),
        )]));
        b.push(Block::Text(
            "It hasn't been read. Nothing is loaded in a folder that isn't trusted. If you can, ask for the data as \
             CSV, Parquet or .npy: those hold data only."
                .into(),
        ));
        b.push(Block::Form(Form {
            id: "pickle".into(),
            fields: vec![FormField {
                id: "sure".into(),
                label: "I know where this file comes from, and that loading it runs the code in it".into(),
                kind: FieldKind::Check,
                value: "false".into(),
                options: vec![],
                hint: String::new(),
            }],
            buttons: vec!["Don't load".into(), "Run its code and load it".into()],
        }));
    }
    match tab {
        Tab::Table => with(|s| s.table.render(&mut b)),
        Tab::Matrix => with(|s| s.array.render(&mut b)),
        Tab::Plots => with(|s| s.plots.render(&mut b)),
    }
    host::set_panel("data", &b);
}

/// The file in front, if it is one of these.
fn front(extensions: &[&str]) -> Option<String> {
    let doc = host::active_document().ok().flatten()?;
    (!doc.path.is_empty() && extensions.contains(&extension(&doc.path).as_str())).then_some(doc.path)
}

fn command(id: &str, arg: &str) -> Result<(), String> {
    match id {
        "table" => match front(&["csv", "tsv", "parquet"]) {
            Some(p) => open(&p)?,
            None => {
                go(Tab::Table);
                find_files()?;
                render();
            }
        },
        "matrix" => {
            go(Tab::Matrix);
            if with(|s| s.array.is_empty()) {
                find_files()?;
            }
            render();
        }
        "open-data" if arg.is_empty() => {
            go(Tab::Table);
            find_files()?;
            render();
        }
        "open-data" => open(arg)?,
        "tab" => {
            let tab = match arg {
                "matrix" => Tab::Matrix,
                "plots" => Tab::Plots,
                _ => Tab::Table,
            };
            go(tab);
            if tab == Tab::Plots && !with(|s| s.plots.scanned()) {
                plots_view::scan()?;
            }
            render();
        }
        "plots" => {
            go(Tab::Plots);
            plots_view::scan()?;
        }
        _ if id.starts_with("table-") => table_view::command(id, arg)?,
        _ if id.starts_with("array-") => array_view::command(id, arg)?,
        _ if id.starts_with("plots-") => plots_view::command(id, arg)?,
        _ => return Err(format!("unknown command {id}")),
    }
    Ok(())
}

fn submitted(f: FormValues) -> Result<(), String> {
    with(|s| s.error = None);
    match f.form.as_str() {
        "open" if f.button == "Open" => open(get(&f, "path")),
        "open" => {
            find_files()?;
            render();
            Ok(())
        }
        "pickle" => {
            let Some((path, size)) = with(|s| s.pickle.take()) else { return Ok(()) };
            if f.button != "Run its code and load it" {
                render();
                return Ok(());
            }
            if get(&f, "sure") != "true" {
                with(|s| s.pickle = Some((path, size)));
                return Err("Not loaded: tick the box first, if you are sure".into());
            }
            // What was agreed to is the file as it was then.
            if host::file_size(&path)? != size {
                return Err(format!("Not loaded: {path} has changed since. Open it again to decide"));
            }
            start_python(&path, true)
        }
        id if id.starts_with("table-") => table_view::submitted(&f),
        id if id.starts_with("array-") => array_view::submitted(&f),
        id if id.starts_with("plots-") => plots_view::submitted(&f),
        _ => Ok(()),
    }
}

struct Plugin;

impl Guest for Plugin {
    fn activate() -> Result<(), String> {
        // Pictures of the last time.
        let _ = host::data_remove("pictures");
        Ok(())
    }

    fn run_command(id: String, argument: String) -> Result<(), String> {
        let r = command(&id, &argument);
        if let Err(e) = &r {
            fail(e.clone());
        }
        r
    }

    fn on_event(event: Event) {
        match event {
            Event::Resumed(t) => {
                if t.strip_prefix("work:").and_then(|n| n.parse().ok()) == Some(with(|s| s.work)) {
                    step();
                }
            }
            Event::JobFinished(job) => job_finished(job),
            Event::FormSubmitted(f) => {
                if let Err(e) = submitted(f) {
                    fail(e);
                }
            }
            Event::Saved(path) => table_view::saved(&path),
            _ => {}
        }
    }
}

export!(Plugin);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words() {
        assert_eq!([0, 999, 1000, 1_234_567].map(thousands), ["0", "999", "1,000", "1,234,567"]);
        assert_eq!(extension("a.b/C.CSV"), "csv");
        assert_eq!(extension("a.b/c"), "");
        assert_eq!(cell("a\nb"), "a b");
        assert_eq!(cell(&"x".repeat(300)).chars().count(), 161);
        assert_eq!(bytes(1536), "1.5 KB");
    }
}
