//! The Plot history tab: the PNG and SVG pictures of the project (or a folder in it), newest
//! first. The files are only read; what is known of each is kept in the extension's own storage.

use std::collections::{BTreeSet, VecDeque};

use crate::coiman::plugin::host;
use crate::coiman::plugin::types::{Block, Form, FormValues, Row, Span};
use crate::history::{self, Found, Plot, Project};
use crate::{AMBER, DIM, bar, begin, button, bytes, dim, extension, field, file_name, get, render, root, span, with};

/// Pictures found in one look, folders looked in, and how deep a chosen folder goes.
const MAX_FOUND: usize = 1500;
const MAX_DIRS: usize = 300;
const MAX_DEPTH: usize = 6;
/// Folders read, and pictures measured, in one step.
const STEP: usize = 6;
/// SVG pictures whose text is kept, and how long each may be.
const MAX_KEPT: usize = 40;
const MAX_KEPT_BYTES: u64 = 256 << 10;
const SHOWN: usize = 100;

enum Work {
    List,
    /// Folders still to read (with their depth), and whether theirs are to be read too.
    Dirs {
        left: VecDeque<(String, usize)>,
        deeper: bool,
        seen: usize,
        found: Vec<Found>,
    },
    Measure(Vec<u64>),
}

#[derive(Default)]
pub(crate) struct View {
    project: Project,
    work: Option<Work>,
    scanned: bool,
    /// The first of two to compare.
    first: Option<u64>,
    cut: bool,
}

impl View {
    pub(crate) fn working(&self) -> bool {
        self.work.is_some()
    }

    pub(crate) fn scanned(&self) -> bool {
        self.scanned
    }
}

fn load() -> Project {
    let root = root();
    history::read(&host::storage_read())
        .into_iter()
        .find(|p| p.root == root)
        .unwrap_or_else(|| Project { root, ..Project::default() })
}

fn store(p: &Project) -> Result<(), String> {
    let mut all = history::read(&host::storage_read());
    all.retain(|x| x.root != p.root);
    all.push(p.clone());
    host::storage_write(&history::write(&all))
}

/// Where a kept picture's text is, in the extension's own folder.
fn kept_name(p: &Project, id: u64) -> String {
    // The project's path as a short name of its own.
    let hash = p.root.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("kept/{hash:016x}/{id}.svg")
}

/// Looks for pictures again.
pub(crate) fn scan() -> Result<(), String> {
    if root().is_empty() {
        return Err("Open a folder first: its pictures are listed here".into());
    }
    let project = load();
    with(|s| {
        s.plots.project = project;
        s.plots.scanned = true;
        s.plots.cut = false;
        s.plots.work = Some(Work::List);
    });
    begin("Looking for pictures…");
    Ok(())
}

pub(crate) fn step() -> Result<Option<String>, String> {
    let work = with(|s| s.plots.work.take());
    match work {
        Some(Work::List) => {
            let folder = with(|s| s.plots.project.folder.clone());
            let (left, deeper): (VecDeque<_>, bool) = if folder.is_empty() {
                // The project's own files: what Git ignores is left out.
                let mut dirs = BTreeSet::new();
                for e in [".png", ".svg"] {
                    for f in host::list_files(e, MAX_FOUND as u32)? {
                        dirs.insert(f.rsplit_once('/').map_or(String::new(), |d| d.0.to_owned()));
                    }
                }
                // And where one was found before: a folder chosen then may be one Git ignores.
                with(|s| {
                    for p in s.plots.project.plots.iter().filter(|p| p.current) {
                        dirs.insert(p.path.rsplit_once('/').map_or(String::new(), |d| d.0.to_owned()));
                    }
                });
                (dirs.into_iter().map(|d| (d, 0)).collect(), false)
            } else {
                (VecDeque::from([(folder, 0)]), true)
            };
            with(|s| s.plots.work = Some(Work::Dirs { left, deeper, seen: 0, found: vec![] }));
            Ok(Some("Looking for pictures…".into()))
        }
        Some(Work::Dirs { mut left, deeper, mut seen, mut found }) => {
            for _ in 0..STEP {
                let Some((dir, depth)) = left.pop_front() else { break };
                if seen >= MAX_DIRS || found.len() >= MAX_FOUND {
                    with(|s| s.plots.cut = true);
                    left.clear();
                    break;
                }
                seen += 1;
                let entries = match host::read_dir(&dir) {
                    Ok(e) => e,
                    // A folder that isn't there any more has no pictures; the chosen one is said.
                    Err(e) if deeper && depth == 0 => return Err(e),
                    Err(_) => continue,
                };
                for e in entries {
                    let path = if dir.is_empty() { e.name.clone() } else { format!("{dir}/{}", e.name) };
                    if e.is_dir {
                        if deeper && depth < MAX_DEPTH && !e.name.starts_with('.') {
                            left.push_back((path, depth + 1));
                        }
                    } else if matches!(extension(&e.name).as_str(), "png" | "svg") {
                        found.push(Found { path, size: e.size, modified: e.modified });
                    }
                }
            }
            if !left.is_empty() {
                let note = format!("Looking for pictures… {}", found.len());
                with(|s| s.plots.work = Some(Work::Dirs { left, deeper, seen, found }));
                return Ok(Some(note));
            }
            let (fresh, gone, project) = with(|s| {
                let p = &mut s.plots.project;
                let mut gone: Vec<u64> = p.plots.iter().filter(|p| p.kept).map(|p| p.id).collect();
                let fresh = p.merge(&found, !s.plots.cut);
                gone.retain(|id| p.plot(*id).is_none());
                (fresh, gone, p.clone())
            });
            for id in gone {
                let _ = host::data_remove(&kept_name(&project, id));
            }
            with(|s| s.plots.work = Some(Work::Measure(fresh)));
            Ok(Some("Reading their sizes…".into()))
        }
        Some(Work::Measure(mut left)) => {
            for _ in 0..STEP {
                let Some(id) = left.pop() else { break };
                measure(id);
            }
            if !left.is_empty() {
                with(|s| s.plots.work = Some(Work::Measure(left)));
                return Ok(Some("Reading their sizes…".into()));
            }
            // The newest are kept; older ones make room.
            let (project, over) = with(|s| {
                let p = &mut s.plots.project;
                let mut over = Vec::new();
                for x in p.plots.iter_mut().filter(|x| x.kept).skip(MAX_KEPT) {
                    x.kept = false;
                    over.push(x.id);
                }
                (p.clone(), over)
            });
            for id in over {
                let _ = host::data_remove(&kept_name(&project, id));
            }
            store(&project)?;
            Ok(None)
        }
        None => Ok(None),
    }
}

/// A new picture's size in pixels; an SVG's text is kept, so it can still be shown once the file
/// holds another.
fn measure(id: u64) {
    let Some((plot, name, newer)) = with(|s| {
        let p = &s.plots.project;
        // They are in order, newest first.
        let newer = p.plots.iter().take_while(|x| x.id != id).filter(|x| extension(&x.path) == "svg").count();
        Some((p.plot(id)?.clone(), kept_name(p, id), newer))
    }) else {
        return;
    };
    let mut keep = false;
    let size = if extension(&plot.path) == "png" {
        host::read_bytes(&plot.path, 0, 24).ok().and_then(|b| history::png_size(&b))
    } else if plot.size <= MAX_KEPT_BYTES {
        host::read_file(&plot.path).ok().and_then(|text| {
            keep = newer < MAX_KEPT && host::data_write(&name, &text).is_ok();
            history::svg_size(&text)
        })
    } else {
        None
    };
    with(|s| {
        if let Some(p) = s.plots.project.plots.iter_mut().find(|p| p.id == id) {
            (p.width, p.height) = size.unwrap_or((0, 0));
            p.kept = keep;
        }
    });
}

/// A picture as Markdown: the file, or the text kept of one that was replaced.
fn picture(project: &Project, p: &Plot) -> Option<String> {
    let name = markdown(file_name(&p.path));
    if p.current {
        return Some(format!("![{name}](/{})", history::address(&p.path)));
    }
    let full = p.kept.then(|| host::data_folder("").ok())??;
    let full = format!("{full}/{}", kept_name(project, p.id));
    Some(format!("![{name}]({})", history::outside_address(&project.root, &full)))
}

/// Text that means nothing to Markdown.
fn markdown(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(if c.is_control() { ' ' } else { c });
    }
    out
}

fn when(ms: u64) -> String {
    let local = ms as f64 / 1000.0 + f64::from(host::now().utc_offset_minutes) * 60.0;
    crate::table::date_text(local.floor())
}

fn dimensions(p: &Plot) -> String {
    if p.width == 0 { "size not known".into() } else { format!("{} × {}", p.width, p.height) }
}

fn about(p: &Plot) -> String {
    format!("{}, {}, {}", when(p.modified), dimensions(p), bytes(p.size))
}

/// A picture of the project on a page, whether or not it is in the list.
pub(crate) fn open_picture(path: &str) -> Result<(), String> {
    let name = markdown(file_name(path));
    let page = format!("# {name}\n\n![{name}](/{})\n", history::address(path));
    host::show_markdown(file_name(path), &page);
    Ok(())
}

pub(crate) fn command(id: &str, arg: &str) -> Result<(), String> {
    if with(|s| s.plots.work.is_some()) {
        return Ok(());
    }
    let number: u64 = arg.parse().unwrap_or(0);
    let (project, first) = with(|s| (s.plots.project.clone(), s.plots.first));
    let plot = project.plot(number).cloned();
    match id {
        "plots-refresh" => return scan(),
        "plots-open" => {
            let Some(p) = plot else { return Ok(()) };
            let Some(text) = picture(&project, &p) else {
                return Err("The file holds another picture now, and this one wasn't kept (only SVG text is)".into());
            };
            let name = markdown(file_name(&p.path));
            let page = format!("# {name}\n\n{}\n\n{text}\n", markdown(&format!("{}: {}", p.path, about(&p))));
            host::show_markdown(file_name(&p.path), &page);
        }
        "plots-file" => {
            if let Some(p) = plot {
                host::open_location(&p.path, 1)?;
            }
        }
        "plots-compare" => match first.filter(|f| *f != number) {
            Some(f) => {
                with(|s| s.plots.first = None);
                if let (Some(a), Some(b)) = (project.plot(f), plot) {
                    compare(&project, a, &b)?;
                }
            }
            None => with(|s| s.plots.first = plot.map(|p| p.id)),
        },
        "plots-stop" => with(|s| s.plots.first = None),
        "plots-forget" => {
            let project = with(|s| {
                let v = &mut s.plots;
                if v.first == Some(number) {
                    v.first = None;
                }
                if let Some(p) = v.project.plots.iter_mut().find(|p| p.id == number) {
                    p.forgotten = true;
                    p.kept = false;
                }
                v.project.plots.retain(|p| p.current || !p.forgotten);
                v.project.clone()
            });
            let _ = host::data_remove(&kept_name(&project, number));
            store(&project)?;
        }
        _ => {}
    }
    render();
    Ok(())
}

/// Two pictures on one page, the older first, with what differs about them.
fn compare(project: &Project, a: &Plot, b: &Plot) -> Result<(), String> {
    let (a, b) = if a.modified <= b.modified { (a, b) } else { (b, a) };
    let mut page = String::from("# Two plots compared\n\n| | Older | Newer |\n|---|---|---|\n");
    let mut line = |what: &str, x: String, y: String| {
        let mark = if x == y { " (same)" } else { "" };
        page.push_str(&format!("| {what} | {} | {}{mark} |\n", markdown(&x), markdown(&y)));
    };
    line("File", a.path.clone(), b.path.clone());
    line("Saved", when(a.modified), when(b.modified));
    line("Size", dimensions(a), dimensions(b));
    line("Bytes", bytes(a.size), bytes(b.size));
    for (title, p) in [("Older", a), ("Newer", b)] {
        let text = picture(project, p)
            .unwrap_or_else(|| "*The file holds another picture now, and this one wasn't kept.*".into());
        page.push_str(&format!("\n## {title}: {}\n\n{text}\n", markdown(&p.path)));
    }
    host::show_markdown("Two plots compared", &page);
    Ok(())
}

pub(crate) fn submitted(f: &FormValues) -> Result<(), String> {
    if f.form != "plots-folder" || with(|s| s.plots.work.is_some()) {
        return Ok(());
    }
    let folder = if f.button == "Whole project" { String::new() } else { crate::relative(get(f, "folder"))? };
    let folder = folder.trim_matches('/').to_owned();
    if !folder.is_empty() {
        host::read_dir(&folder)?;
    }
    let mut project = load();
    project.folder = folder;
    store(&project)?;
    scan()
}

impl View {
    pub(crate) fn render(&self, b: &mut Vec<Block>) {
        let p = &self.project;
        b.push(Block::Form(Form {
            id: "plots-folder".into(),
            fields: vec![field("folder", "Folder", p.folder.clone(), "plots (in the open folder)")],
            buttons: vec!["Only this folder".into(), "Whole project".into()],
        }));
        b.push(bar(vec![button("Look again", "plots-refresh", "")]));
        if !self.scanned || self.work.is_some() {
            return;
        }
        let listed = p.listed();
        let place = if p.folder.is_empty() { "the project".to_owned() } else { p.folder.clone() };
        b.push(Block::Heading(format!("{} pictures in {place}, newest first", listed.len())));
        if self.cut {
            b.push(Block::Spans(vec![span(
                format!("Only {MAX_FOUND} pictures in {MAX_DIRS} folders are looked at: choose a folder"),
                Some(AMBER),
            )]));
        }
        if listed.is_empty() {
            b.push(Block::Text(
                "PNG and SVG files your code saves (plt.savefig, ggsave…) are listed here. A folder Git ignores is \
                 looked in only when it's the one chosen above."
                    .into(),
            ));
        }
        if let Some(a) = self.first.and_then(|id| p.plot(id)) {
            b.push(Block::Spans(vec![span(
                format!("Comparing {} ({}): choose the other one's Compare", a.path, when(a.modified)),
                Some(AMBER),
            )]));
            b.push(bar(vec![button("Stop comparing", "plots-stop", "")]));
        }
        let rows = listed
            .iter()
            .take(SHOWN)
            .map(|x| {
                let id = x.id.to_string();
                let mut buttons = Vec::new();
                if x.current || x.kept {
                    buttons.push(button("Show", "plots-open", id.clone()));
                }
                if x.current {
                    buttons.push(button("Open file", "plots-file", id.clone()));
                }
                buttons.push(button("Compare", "plots-compare", id.clone()));
                buttons.push(button("Forget", "plots-forget", id));
                let state = match (x.current, x.kept) {
                    (true, _) => "",
                    (false, true) => "replaced or gone; kept here",
                    (false, false) => "replaced or gone",
                };
                Row {
                    cells: vec![
                        Span { text: x.path.clone(), color: None, bold: x.current, monospace: false },
                        span(when(x.modified), None),
                        span(dimensions(x), Some(DIM)),
                        span(bytes(x.size), Some(DIM)),
                        span(state, Some(DIM)),
                    ],
                    buttons,
                }
            })
            .collect();
        b.push(Block::Rows(rows));
        if listed.len() > SHOWN {
            b.push(dim(format!("The newest {SHOWN} of {}", listed.len())));
        }
    }
}
