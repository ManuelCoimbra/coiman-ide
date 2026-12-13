//! Convert Code: the file in front turned into another language by the compilers on this
//! computer, with each source line above what it became; and for C and C++, both versions built
//! and run, to check that they behave the same. Installs nothing.

// The bindings wit-bindgen writes.
#![allow(clippy::too_many_arguments)]

wit_bindgen::generate!({
    path: "../../../crates/coiman-core/wit/plugin.wit",
    world: "plugin",
});

pub mod listing;
pub mod plan;

use std::sync::Mutex;

use coiman::plugin::host;
use coiman::plugin::types::{
    Block, Button, FieldKind, Form, FormField, FormValues, JobResult, LogLine, LogView, Row, Span,
};
use listing::Line;
use plan::{Language, Options, Outcome, To};

const RED: u32 = 0xE5484D;
const GREEN: u32 = 0x57C06A;
const BLUE: u32 = 0x3794FF;
const DIM: u32 = 0x8B949E;
/// Lines of a result shown; the rest is in the file it's opened or saved as.
const SHOWN: usize = 40_000;
/// Ways of starting the program that one check tries.
const MOST_RUNS: usize = 50;

/// Where the programs being compared are built, in this extension's own folder. Named `.exe`
/// on every system, which is harmless where it means nothing.
const SOURCE_EXE: &str = "check/source.exe";
const RESULT_EXE: &str = "check/result.exe";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Convert {
        intel: bool,
    },
    /// Java's classes, which `javap` then reads.
    Classes,
    BuildSource,
    BuildResult,
    RunSource,
    RunResult,
}

#[derive(Clone, Copy, PartialEq, Default)]
enum View {
    #[default]
    All,
    Function,
    Line,
}

/// The same program started both ways.
#[derive(Default)]
struct Check {
    /// The arguments of each run.
    runs: Vec<Vec<String>>,
    input: String,
    source: Option<Outcome>,
    /// What differs in each run done, `None` for nothing.
    done: Vec<Option<String>>,
    error: Option<String>,
}

/// What was converted.
struct Done {
    file: String,
    language: Language,
    to: To,
    options: Options,
    /// The flags the project builds the file with.
    project: Vec<String>,
    /// Who converted it.
    with: String,
    raw: String,
    lines: Vec<Line>,
    source: Vec<String>,
}

#[derive(Default)]
struct State {
    options: Options,
    /// The file being converted, and what with.
    file: String,
    with: String,
    project: Vec<String>,
    job: Option<(u64, Step)>,
    stopping: bool,
    done: Option<Done>,
    view: View,
    /// The lines `view` shows, first and last.
    part: Option<(u32, u32)>,
    note: Option<String>,
    error: Option<String>,
    check: Option<Check>,
    arguments: String,
    input: String,
    /// A file this extension wrote, which it may write again.
    saved: Option<String>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(State::default))
}

fn span(text: impl Into<String>, color: Option<u32>) -> Span {
    Span { text: text.into(), color, bold: false, monospace: false }
}

fn button(label: &str, command: &str, argument: &str) -> Button {
    Button { label: label.to_owned(), command: command.to_owned(), argument: argument.to_owned() }
}

/// Why a program didn't start, in words.
fn not_started(program: &str, error: String) -> String {
    if !error.contains("isn't on PATH") {
        return error;
    }
    let what = match program {
        "gcc" | "g++" => "GCC isn't installed (or isn't on PATH). With Clang, choose it above",
        "clang" | "clang++" => "Clang isn't installed (or isn't on PATH); LLVM IR and other processors need it",
        "rustc" => "Rust isn't installed (or isn't on PATH)",
        "javac" | "javap" => "A Java Development Kit isn't installed (or isn't on PATH)",
        "python" => "Python isn't installed (or isn't on PATH)",
        "node" => "Node.js isn't installed (or isn't on PATH)",
        _ => return error,
    };
    what.to_owned()
}

fn start(step: Step, program: &str, args: &[String], stdin: &str) -> Result<(), String> {
    let id = host::start_job(program, args, stdin).map_err(|e| not_started(program, e))?;
    with(|s| s.job = Some((id, step)));
    Ok(())
}

/// A folder of this extension's own, with slashes every program here takes.
fn folder(sub: &str) -> Result<String, String> {
    Ok(host::data_folder(sub)?.replace('\\', "/"))
}

fn front() -> Result<(String, Language, bool), String> {
    let doc = host::active_document()?.ok_or("Open a C, C++, Rust, Java, Python or TypeScript file first")?;
    if doc.path.is_empty() {
        return Err("Save the file in the open folder first".into());
    }
    let language = plan::language(&doc.path)
        .ok_or_else(|| format!("{} can't be converted: only C, C++, Rust, Java, Python and TypeScript", doc.path))?;
    Ok((doc.path.replace('\\', "/"), language, doc.dirty))
}

/// Converts `file`, as the form says.
fn convert(file: &str, language: Language, intel: bool) -> Result<(), String> {
    if with(|s| s.job.is_some()) {
        return Err("Something is still running: stop it first".into());
    }
    let options = with(|s| s.options.clone());
    let to = options.target(language);
    let mut project = Vec::new();
    let step = Step::Convert { intel };
    let (program, args, step) = match language {
        Language::C | Language::Cpp => {
            let database = ["compile_commands.json", "build/compile_commands.json"];
            project = database
                .iter()
                .find_map(|f| host::read_file(f).ok())
                .map(|d| plan::project_flags(&d, file))
                .unwrap_or_default();
            (options.c_compiler(language, to), plan::c_command(to, &options, &project, file, intel), step)
        }
        Language::Rust => {
            let cargo = host::read_file("Cargo.toml").unwrap_or_default();
            let has_main =
                host::read_file(file)?.lines().any(|l| l.starts_with("fn main(") || l.starts_with("pub fn main("));
            ("rustc", plan::rust_command(to, &options, plan::edition(&cargo), has_main, file), step)
        }
        Language::Java => {
            host::data_remove("classes")?;
            let root = plan::java_root(file, &host::read_file(file)?);
            let mut args: Vec<String> =
                ["-g", "-proc:none", "-implicit:none", "-encoding", "UTF-8", "-verbose", "-sourcepath", &root, "-d"]
                    .map(str::to_owned)
                    .into();
            args.push(folder("classes")?);
            args.extend(plan::split(&options.flags));
            args.push(file.to_owned());
            ("javac", args, Step::Classes)
        }
        Language::Python => ("python", vec!["-c".into(), listing::PYTHON.into(), file.to_owned()], step),
        Language::TypeScript => ("node", vec!["-e".into(), listing::NODE.into(), "--".into(), file.to_owned()], step),
    };
    start(step, program, &args, "")?;
    with(|s| {
        s.file = file.to_owned();
        s.with = program.to_owned();
        s.project = project;
        s.error = None;
        s.note = Some(format!("Converting {file} to {}…", to.name()));
    });
    render();
    Ok(())
}

fn convert_front() -> Result<(), String> {
    let (file, language, dirty) = front()?;
    convert(&file, language, with(|s| s.options.syntax == "Intel"))?;
    if dirty {
        with(|s| s.note = Some(format!("Converting {file} as it was last saved…")));
        render();
    }
    Ok(())
}

/// The last lines of what went wrong, short enough to read in the panel.
fn why(job: &JobResult, what: &str) -> String {
    let said: Vec<&str> = job.stderr.lines().filter(|l| !l.trim().is_empty()).collect();
    if said.is_empty() {
        return job.exit_code.map_or(format!("{what} crashed"), |c| format!("{what} ended with exit code {c}"));
    }
    said[..said.len().min(25)].join("\n")
}

fn finished(job: JobResult) {
    let Some((id, step)) = with(|s| s.job) else { return };
    if id != job.id {
        return;
    }
    let stopped = with(|s| {
        s.job = None;
        s.note = None;
        std::mem::take(&mut s.stopping)
    });
    let result = if stopped {
        with(|s| {
            if let Some(c) = s.check.as_mut() {
                c.error = Some("Stopped".into());
            }
        });
        Ok(())
    } else {
        match step {
            Step::Convert { .. } | Step::Classes => converted(step, &job).inspect_err(|_| with(|s| s.done = None)),
            _ => checked(step, &job).or_else(|e| {
                with(|s| s.check.get_or_insert_default().error = Some(e));
                Ok(())
            }),
        }
    };
    if let Err(e) = result {
        with(|s| s.error = Some(e));
    }
    render();
}

fn converted(step: Step, job: &JobResult) -> Result<(), String> {
    let file = with(|s| s.file.clone());
    let language = plan::language(&file).ok_or("no language")?;
    if job.exit_code != Some(0) {
        // A processor that isn't x86 has no Intel way of writing.
        if step == (Step::Convert { intel: true }) && job.stderr.contains("masm") {
            return convert(&file, language, false);
        }
        let mut why = why(job, &with(|s| s.with.clone()));
        if language == Language::Rust && (why.contains("unresolved import") || why.contains("can't find crate")) {
            why.push_str("\n\nOnly a file that needs no other crate or module can be converted on its own.");
        }
        if language == Language::Rust && why.contains("target may not be installed") {
            why.push_str("\n\nThis processor needs its Rust library: rustup target add, with the name above.");
        }
        return Err(why);
    }
    if step == Step::Classes {
        // Each class is in its own file, which `-verbose` names: `[wrote …/A$B.class]`.
        let classes = folder("classes")?;
        let mut found: Vec<String> = job
            .stderr
            .lines()
            .filter(|l| l.starts_with('['))
            .filter_map(|l| {
                let l = l.replace('\\', "/");
                let from = l.find(&classes)?;
                Some(l[from..].split(".class").next()?.to_owned() + ".class")
            })
            .collect();
        found.sort();
        found.dedup();
        if found.is_empty() {
            return Err("The file has no class".into());
        }
        let mut args: Vec<String> = ["-c", "-p", "-l"].map(str::to_owned).into();
        args.extend(found);
        start(Step::Convert { intel: false }, "javap", &args, "")?;
        with(|s| s.note = Some("Reading the classes…".into()));
        return Ok(());
    }
    let options = with(|s| s.options.clone());
    let to = options.target(language);
    let mut raw = job.stdout.clone();
    let mut by = with(|s| s.with.clone());
    let lines = match to {
        To::Assembly => listing::assembly(&raw, &file),
        To::LlvmIr => listing::llvm_ir(&raw),
        To::Preprocessed => listing::preprocessed(&raw, &file),
        To::Mir => listing::plain(&raw),
        To::Bytecode if language == Language::Java => listing::javap(&raw),
        To::Bytecode => {
            let lines = listing::numbered(&raw);
            raw = lines.iter().map(|l| format!("{}\n", l.text)).collect();
            lines
        }
        To::JavaScript => {
            let (who, text) = raw.split_once('\n').unwrap_or_default();
            by = if who == "node" { "Node.js" } else { "the project's TypeScript" }.to_owned();
            let lines = if who == "node" { listing::in_place(text) } else { listing::plain(text) };
            raw = text.to_owned();
            lines
        }
    };
    let lines = lines.into_iter().map(|l| Line { text: listing::readable(&l.text), from: l.from }).collect();
    let lines = if language == Language::Rust && to == To::Assembly { listing::without_library(lines) } else { lines };
    let source = host::read_file(&file)?.lines().map(str::to_owned).collect();
    with(|s| {
        // The answer to a check is for the result it was made with.
        s.check = None;
        s.done = Some(Done { file, language, to, options, project: s.project.clone(), with: by, raw, lines, source });
    });
    Ok(())
}

/// Builds the file and its conversion, to run both.
fn check() -> Result<(), String> {
    if with(|s| s.job.is_some()) {
        return Err("Something is still running: stop it first".into());
    }
    let (arguments, input) = with(|s| (s.arguments.clone(), s.input.clone()));
    let mut runs: Vec<Vec<String>> =
        arguments.lines().filter(|l| !l.trim().is_empty()).take(MOST_RUNS).map(plan::split).collect();
    if runs.is_empty() {
        runs.push(Vec::new());
    }
    let check = Check { runs, input, ..Check::default() };
    build(Step::BuildSource)?;
    with(|s| s.check = Some(check));
    render();
    Ok(())
}

fn build(step: Step) -> Result<(), String> {
    let own = folder("")?;
    let own = own.trim_end_matches('/');
    let what = with(|s| {
        s.done.as_ref().map(|d| {
            let program = d.options.c_compiler(d.language, d.to);
            (d.file.clone(), d.options.clone(), d.project.clone(), d.raw.clone(), d.to.extension(d.language), program)
        })
    });
    let (file, options, project, raw, extension, program) = what.ok_or("Convert the file first")?;
    folder("check")?;
    let args = if step == Step::BuildSource {
        // Gone first, so an old one can't be run in its place.
        host::data_remove(SOURCE_EXE)?;
        plan::c_build(&options, &project, &file, &format!("{own}/{SOURCE_EXE}"))
    } else {
        host::data_remove(RESULT_EXE)?;
        let result = format!("check/result.{extension}");
        host::data_write(&result, &raw)?;
        // Only what the linker needs: the rest is in the result already.
        let flags = plan::split(&options.flags).into_iter().filter(|f| f.starts_with("-l") || f.starts_with("-L"));
        let mut args = vec![format!("{own}/{result}"), "-o".into(), format!("{own}/{RESULT_EXE}")];
        args.extend(flags);
        args
    };
    start(step, program, &args, "")?;
    let which = if step == Step::BuildSource { "source" } else { "result" };
    with(|s| s.note = Some(format!("Building the {which}…")));
    Ok(())
}

/// Starts the next run of the check, if one is left.
fn run(step: Step) -> Result<(), String> {
    let next = with(|s| {
        let check = s.check.as_ref()?;
        let n = check.done.len();
        Some((n + 1, check.runs.len(), check.runs.get(n)?.clone(), check.input.clone()))
    });
    let Some((n, all, args, input)) = next else { return Ok(()) };
    let (exe, which) = if step == Step::RunSource { (SOURCE_EXE, "source") } else { (RESULT_EXE, "result") };
    start(step, &format!("./{exe}"), &args, &input)?;
    with(|s| s.note = Some(format!("Run {n} of {all}: the {which}…")));
    Ok(())
}

fn checked(step: Step, job: &JobResult) -> Result<(), String> {
    let outcome = || Outcome { exit_code: job.exit_code, stdout: job.stdout.clone(), stderr: job.stderr.clone() };
    match step {
        Step::BuildSource | Step::BuildResult if job.exit_code != Some(0) => {
            let mut why = why(job, "The compiler");
            if ["undefined reference", "undefined symbol", "Undefined symbols", "WinMain"]
                .iter()
                .any(|w| why.contains(w))
            {
                why.push_str(
                    "\n\nTo be run, the file has to be a whole program: with a main, and nothing from other files.",
                );
            }
            Err(why)
        }
        Step::BuildSource => build(Step::BuildResult),
        Step::BuildResult => run(Step::RunSource),
        Step::RunSource => {
            with(|s| s.check.get_or_insert_default().source = Some(outcome()));
            run(Step::RunResult)
        }
        Step::RunResult => {
            with(|s| {
                let check = s.check.get_or_insert_default();
                let source = check.source.take();
                check.done.push(source.and_then(|source| plan::difference(&source, &outcome())));
            });
            run(Step::RunSource)
        }
        _ => Ok(()),
    }
}

fn field(id: &str, label: &str, kind: FieldKind, value: &str, options: Vec<String>, hint: &str) -> FormField {
    FormField { id: id.into(), label: label.into(), kind, value: value.into(), options, hint: hint.into() }
}

fn choice(id: &str, label: &str, value: &str, options: &[&str]) -> FormField {
    field(id, label, FieldKind::Choice, value, options.iter().map(|o| (*o).to_owned()).collect(), "")
}

fn options_form(language: Language, o: &Options) -> Form {
    let to = o.target(language);
    let names: Vec<&str> = plan::conversions(language).iter().map(|t| t.name()).collect();
    let mut fields = vec![choice("to", "To", to.name(), &names)];
    let c = matches!(language, Language::C | Language::Cpp);
    if c {
        fields.push(choice("compiler", "With", &o.compiler, &["GCC", "Clang"]));
    }
    if c || language == Language::Rust {
        let levels: Vec<&str> = plan::OPTIMIZE.iter().map(|l| l.0).collect();
        let processors: Vec<&str> = plan::PROCESSORS.iter().map(|p| p.0).collect();
        fields.push(choice("optimize", "Optimized", &o.optimize, &levels));
        fields.push(choice("processor", "For", &o.processor, &processors));
        fields.push(choice("syntax", "Written as", &o.syntax, &["Intel", "AT&T"]));
        fields.push(field("", "", FieldKind::LineBreak, "", vec![], ""));
    }
    if c || matches!(language, Language::Rust | Language::Java) {
        fields.push(field("flags", "Flags", FieldKind::Text, &o.flags, vec![], "more for the compiler"));
    }
    fields.push(field("on_save", "Again on each save", FieldKind::Check, &o.on_save.to_string(), vec![], ""));
    Form { id: "options".into(), fields, buttons: vec!["Convert".into()] }
}

fn render() {
    let front = front().ok();
    let blocks = with(|s| {
        let mut b = Vec::new();
        let language = front.as_ref().map(|f| f.1).or(s.done.as_ref().map(|d| d.language));
        match language {
            Some(language) => b.push(Block::Form(options_form(language, &s.options))),
            None => b.push(Block::Text(
                "Open a C, C++, Rust, Java, Python or TypeScript file, then Convert Code: Convert This File.".into(),
            )),
        }
        if s.note.is_some() || s.job.is_some() {
            b.push(Block::Rows(vec![Row {
                cells: vec![span(s.note.clone().unwrap_or_default(), Some(DIM))],
                buttons: if s.job.is_some() { vec![button("Stop", "stop", "")] } else { vec![] },
            }]));
        }
        if let Some(e) = &s.error {
            b.push(Block::Spans(vec![span(format!("{} wasn't converted", s.file), Some(RED))]));
            b.push(Block::Code(e.clone()));
        }
        if let Some(d) = &s.done {
            result(s, d, &mut b);
        }
        b
    });
    host::set_panel("convert", &blocks);
}

fn result(s: &State, d: &Done, b: &mut Vec<Block>) {
    b.push(Block::Heading(format!("{} as {}", d.file, d.to.name())));
    b.push(Block::Spans(vec![span("Exact: ", Some(GREEN)), span(format!("{}'s own output", d.with), Some(DIM))]));
    let named = |name: &str, view: View| if s.view == view { format!("▸ {name}") } else { name.to_owned() };
    let mut buttons = Vec::new();
    if d.lines.iter().any(|l| l.from.is_some()) {
        buttons.push(button(&named("Everything", View::All), "view", "all"));
        buttons.push(button(&named("This function", View::Function), "view", "function"));
        buttons.push(button(&named("This line", View::Line), "view", "line"));
    }
    buttons.push(button("Open as Text", "open", ""));
    buttons.push(button("Save Beside the File", "save", ""));
    b.push(Block::Rows(vec![Row { cells: vec![], buttons }]));

    let part = if s.view == View::All { None } else { s.part };
    let mut lines = Vec::new();
    let mut above = None;
    for l in &d.lines {
        if let Some((first, last)) = part
            && l.from.is_none_or(|n| n < first || n > last)
        {
            continue;
        }
        if lines.len() >= SHOWN {
            lines.push(LogLine {
                text: "… the rest is in Open as Text".into(),
                color: Some(DIM),
                path: String::new(),
                line: 1,
            });
            break;
        }
        // The source line, above what it became.
        if let Some(n) = l.from
            && above != Some(n)
        {
            let source = d.source.get(n as usize - 1).map_or("", |t| t.trim());
            lines.push(LogLine { text: format!("{n}  {source}"), color: Some(BLUE), path: d.file.clone(), line: n });
            above = Some(n);
        }
        // Only the source line is a link: one under every line is hard to read.
        lines.push(LogLine { text: format!("    {}", l.text), color: None, path: String::new(), line: 1 });
    }
    if lines.is_empty() {
        let what = if s.view == View::Line { "This line" } else { "This function" };
        b.push(Block::Text(match part {
            Some((n, _)) => format!(
                "{what} (line {n}) became nothing of its own: the compiler folded it into others, or left it out."
            ),
            None => "There is nothing in it: no function or data that another file could use.".into(),
        }));
    } else {
        b.push(Block::Log(LogView { lines, follow: false }));
    }
    if d.options.runs_here(d.language, d.to) {
        check_blocks(s, b);
    }
}

fn check_blocks(s: &State, b: &mut Vec<Block>) {
    b.push(Block::Heading("Do both behave the same?".into()));
    b.push(Block::Text(
        "Builds the file without optimizing and builds the result, runs both, and compares what they print and \
         their exit codes. They run in the open folder, with your rights, one after the other."
            .into(),
    ));
    b.push(Block::Form(Form {
        id: "check".into(),
        fields: vec![
            field("arguments", "Arguments", FieldKind::Multiline, &s.arguments, vec![], "one run on each line"),
            field("input", "Input", FieldKind::Multiline, &s.input, vec![], "what is typed to it"),
        ],
        buttons: vec!["Check".into()],
    }));
    let Some(check) = &s.check else { return };
    if let Some(e) = &check.error {
        b.push(Block::Spans(vec![span("The check didn't finish", Some(RED))]));
        b.push(Block::Code(e.clone()));
    }
    let rows: Vec<Row> = check
        .done
        .iter()
        .zip(&check.runs)
        .map(|(difference, args)| {
            let args = if args.is_empty() { "no arguments".to_owned() } else { args.join(" ") };
            let (mark, color, said) = match difference {
                None => ("✓", GREEN, "the same"),
                Some(d) => ("✗", RED, d.as_str()),
            };
            Row {
                cells: vec![span(mark, Some(color)), span(plan::cut(&args, 60), None), span(said, Some(color))],
                buttons: vec![],
            }
        })
        .collect();
    if check.done.len() == check.runs.len() {
        let differ = check.done.iter().filter(|d| d.is_some()).count();
        let all = check.runs.len();
        let runs = if all == 1 { "run" } else { "runs" };
        b.push(Block::Spans(vec![if differ == 0 {
            span(format!("They behaved the same in {all} {runs}. Other input may still tell them apart."), Some(GREEN))
        } else {
            span(
                format!(
                    "They differ in {differ} of {all} {runs}. If it isn't the time, an address or a random number, \
                     the source relies on something its language doesn't promise."
                ),
                Some(RED),
            )
        }]));
    }
    if !rows.is_empty() {
        b.push(Block::Rows(rows));
    }
}

fn view(argument: &str) -> Result<(), String> {
    let view = match argument {
        "function" => View::Function,
        "line" => View::Line,
        _ => View::All,
    };
    let mut part = None;
    if view != View::All {
        let file = with(|s| s.done.as_ref().map(|d| d.file.clone())).unwrap_or_default();
        let doc = host::active_document()?.filter(|d| d.path.replace('\\', "/") == file);
        let line = doc.ok_or_else(|| format!("Put the cursor in {file} first"))?.line;
        part = Some((line, line));
        if view == View::Function {
            let functions = host::syntax_functions(&file)?;
            // The innermost one around the cursor.
            let found = functions
                .iter()
                .map(|f| (f.line, f.line + f.lines.saturating_sub(1)))
                .filter(|(first, last)| (*first..=*last).contains(&line))
                .min_by_key(|(first, last)| last - first);
            part = Some(found.ok_or("The cursor isn't in a function")?);
        }
    }
    with(|s| {
        s.view = view;
        s.part = part;
    });
    render();
    Ok(())
}

/// Writes the result next to the file, never over one that was there.
fn save() -> Result<(), String> {
    let (path, raw) = with(|s| {
        s.done.as_ref().map(|d| {
            let stem = d.file.rsplit_once('.').map_or(d.file.as_str(), |(stem, _)| stem);
            (format!("{stem}.{}", d.to.extension(d.language)), d.raw.clone())
        })
    })
    .ok_or("Convert a file first")?;
    let ours = with(|s| s.saved.as_deref() == Some(&path));
    if !ours && host::file_size(&path).is_ok() {
        return Err(format!("{path} is there already: rename or delete it first"));
    }
    host::write_file(&path, &raw)?;
    with(|s| s.saved = Some(path.clone()));
    host::open_location(&path, 1)
}

fn command(id: &str, argument: &str) -> Result<(), String> {
    match id {
        "convert" => convert_front(),
        "view" => view(argument),
        "open" => {
            let raw = with(|s| s.done.as_ref().map(|d| d.raw.clone())).ok_or("Convert a file first")?;
            host::open_text(&raw);
            Ok(())
        }
        "save" => save(),
        "stop" => {
            if let Some((id, _)) = with(|s| {
                s.stopping = s.job.is_some();
                s.job
            }) {
                host::cancel_job(id);
            }
            Ok(())
        }
        _ => Err(format!("unknown command {id}")),
    }
}

fn submitted(f: FormValues) -> Result<(), String> {
    let value = |id: &str| f.values.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone());
    if f.form == "check" {
        with(|s| {
            s.arguments = value("arguments").unwrap_or_default();
            s.input = value("input").unwrap_or_default();
        });
        return check();
    }
    with(|s| {
        let o = &mut s.options;
        // A field this language doesn't have keeps what another one set.
        for (id, to) in [
            ("to", &mut o.to),
            ("compiler", &mut o.compiler),
            ("optimize", &mut o.optimize),
            ("processor", &mut o.processor),
            ("syntax", &mut o.syntax),
            ("flags", &mut o.flags),
        ] {
            if let Some(v) = value(id) {
                *to = v;
            }
        }
        o.on_save = value("on_save").is_some_and(|v| v == "true");
    });
    convert_front()
}

/// What went wrong is said in the panel, and in the editor's message when it's a command.
fn told(r: Result<(), String>) -> Result<(), String> {
    if let Err(e) = &r {
        host::show_message(e);
    }
    r
}

struct Plugin;

impl Guest for Plugin {
    fn activate() -> Result<(), String> {
        Ok(())
    }

    fn run_command(id: String, argument: String) -> Result<(), String> {
        let r = command(&id, &argument);
        if r.is_err() {
            render();
        }
        r
    }

    fn on_event(event: Event) {
        match event {
            Event::JobFinished(job) => finished(job),
            Event::FormSubmitted(f) => {
                let _ = told(submitted(f));
            }
            Event::Saved(path) => {
                let path = path.replace('\\', "/");
                let again = with(|s| {
                    s.options.on_save && s.job.is_none() && s.done.as_ref().map_or(s.file == path, |d| d.file == path)
                });
                if again && let Some(language) = plan::language(&path) {
                    let _ = convert(&path, language, with(|s| s.options.syntax == "Intel"));
                }
            }
            _ => {}
        }
    }
}

export!(Plugin);
