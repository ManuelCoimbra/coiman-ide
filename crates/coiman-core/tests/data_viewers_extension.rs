//! The Data Viewers extension (`plugins/extensions/data-viewers`) in the real plugin host: a CSV's
//! columns, filter, order, pages and charts; NumPy arrays by slice, `.npz` packed and not; hostile
//! headers; Parquet through a stand-in `pyarrow`, and without one; a pickle loaded only once
//! agreed to, and never in an untrusted folder; pictures listed, replaced, compared and forgotten.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use coiman_core::extensions::plugin::{Block, Document, Event, FormValues, Permission, PluginHost, Update, registry};
use coiman_core::project::trust;

const ID: &str = "coiman.data-viewers";

/// What the extension sent: the panel as text, and pages, files and messages.
struct Seen {
    host: PluginHost,
    panel: String,
    pages: Vec<String>,
    opened: Vec<(PathBuf, u32)>,
    started: usize,
}

impl Seen {
    fn poll(&mut self) {
        for u in self.host.poll() {
            match u {
                Update::Stopped { error, .. } => panic!("the extension stopped: {error}"),
                Update::Panel { blocks, .. } => self.panel = text(&blocks),
                Update::Markdown { text, .. } => self.pages.push(text),
                Update::Open { path, line } => self.opened.push((path, line)),
                Update::Log { line, .. } if line.starts_with("started:") => self.started += 1,
                _ => {}
            }
        }
    }

    fn until(&mut self, what: &str, done: impl Fn(&Seen) -> bool) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(120) {
            self.poll();
            if done(self) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("never: {what}; the panel:\n{}", self.panel);
    }

    fn panel(&mut self, until: &str) -> String {
        self.until(until, |s| s.panel.contains(until));
        self.panel.clone()
    }

    /// Runs a command, and waits for the panel to say something after it.
    fn run(&mut self, command: &str, argument: &str, until: &str) -> String {
        self.poll();
        self.panel.clear();
        self.host.run_command(ID, command, argument);
        self.panel(until)
    }

    fn submit(&mut self, form: &str, button: &str, values: &[(&str, &str)], until: &str) -> String {
        self.poll();
        self.panel.clear();
        let values = values.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
        self.host.deliver(ID, Event::FormSubmitted(FormValues { form: form.into(), button: button.into(), values }));
        self.panel(until)
    }

    /// The page that comes next.
    fn page(&mut self, go: impl Fn(&PluginHost)) -> String {
        let n = self.pages.len();
        go(&self.host);
        self.until("a page", |s| s.pages.len() > n);
        self.pages[n].clone()
    }
}

fn text(blocks: &[Block]) -> String {
    let mut out = String::new();
    for b in blocks {
        match b {
            Block::Heading(t) | Block::Text(t) | Block::Code(t) => out.push_str(&format!("{t}\n")),
            Block::Spans(s) => {
                out.push_str(&s.iter().map(|s| s.text.as_str()).collect::<String>());
                out.push('\n');
            }
            Block::Rows(rows) => {
                for r in rows {
                    let cells: Vec<&str> = r.cells.iter().map(|c| c.text.as_str()).collect();
                    let buttons: Vec<String> =
                        r.buttons.iter().map(|b| format!("[{} {}]", b.label, b.argument)).collect();
                    out.push_str(&format!("{} {}\n", cells.join(" | "), buttons.join(" ")));
                }
            }
            Block::Form(f) => {
                for x in &f.fields {
                    out.push_str(&format!("<{}: {} of {:?}>\n", x.id, x.value, x.options));
                }
            }
            Block::Table(t) => {
                out.push_str(&format!("{}\n", t.headers.join(" | ")));
                for r in &t.rows {
                    out.push_str(&format!("{}\n", r.join(" | ")));
                }
            }
            Block::Plot(p) => {
                for s in p {
                    out.push_str(&format!("plot {}: {:?}\n", s.name, s.values));
                }
            }
            _ => {}
        }
    }
    out
}

fn document(path: &str) -> Document {
    Document {
        path: path.into(),
        language: String::new(),
        text: String::new(),
        line: 1,
        column: 1,
        dirty: false,
        selection: String::new(),
    }
}

/// A `.npy` file as NumPy writes it.
fn npy(dtype: &str, fortran: bool, shape: &str, data: &[u8]) -> Vec<u8> {
    let order = if fortran { "True" } else { "False" };
    let mut dict = format!("{{'descr': '{dtype}', 'fortran_order': {order}, 'shape': {shape}, }}");
    while (10 + dict.len() + 1) % 64 != 0 {
        dict.push(' ');
    }
    dict.push('\n');
    let mut out = b"\x93NUMPY\x01\x00".to_vec();
    out.extend_from_slice(&(dict.len() as u16).to_le_bytes());
    out.extend_from_slice(dict.as_bytes());
    out.extend_from_slice(data);
    out
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&height.to_be_bytes());
    out
}

fn set_time(path: &Path, seconds: u64) {
    let t = std::time::UNIX_EPOCH + Duration::from_secs(seconds);
    std::fs::File::options().write(true).open(path).unwrap().set_modified(t).unwrap();
}

/// Enough of pyarrow for the driver: the "file" is lines of `a,b`.
const PYARROW: &str = r#"
class _Schema:
    names = ["id", "city"]
    types = ["int64", "string"]
class _Meta:
    num_rows = 500000
class _Column:
    def __init__(self, v): self.v = v
    def to_pylist(self): return self.v
class _Batch:
    def __init__(self, rows): self.columns = [_Column([r[0] for r in rows]), _Column([r[1] for r in rows])]
class ParquetFile:
    schema_arrow = _Schema
    metadata = _Meta
    def __init__(self, path):
        with open(path) as f:
            head = f.read(4)
        if head != "PAR1":
            raise ValueError("not a Parquet file")
    def iter_batches(self, batch_size, columns):
        for k in range(0, 10000, batch_size):
            yield _Batch([(i, None if i % 10 == 0 else 'x, "%d"' % i) for i in range(k, k + batch_size)])
"#;

fn have_python() -> bool {
    Command::new("python").arg("--version").output().is_ok_and(|o| o.status.success())
}

#[test]
fn data_viewers_extension() {
    alone!();
    let tmp = std::env::temp_dir().join(format!("coiman-data-viewers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let ws = tmp.join("project");
    for d in ["", "data", "plots"] {
        std::fs::create_dir_all(ws.join(d)).unwrap();
    }
    // SAFETY: the only test in this process, before any thread reads the environment.
    unsafe {
        std::env::set_var("APPDATA", tmp.join("config"));
        std::env::set_var("XDG_CONFIG_HOME", tmp.join("config"));
    }
    let write = |name: &str, bytes: &[u8]| std::fs::write(ws.join(name), bytes).unwrap();

    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/extensions/data-viewers");
    let pkg = registry::read_folder(&dir).expect("the extension is built");
    let openers = pkg.manifest.openers.clone();
    assert!(openers[0].extensions.iter().any(|e| e == "npy") && openers[0].command == "open-data");
    let host = PluginHost::start(|| {}).unwrap();
    host.set_workspace(Some(ws.clone()));
    let granted: BTreeSet<Permission> =
        [Permission::WorkspaceRead, Permission::WorkspaceWrite, Permission::EditorRead].into();
    host.load_with_programs(pkg.manifest, pkg.wasm, granted, ["python".to_owned()].into());
    let mut s = Seen { host, panel: String::new(), pages: vec![], opened: vec![], started: 0 };

    tables(&mut s, &ws, &write);
    large_table(&mut s, &write);
    arrays(&mut s, &ws, &write);
    plots(&mut s, &ws, &write);
    if have_python() {
        python(&mut s, &tmp, &ws, &write);
    } else {
        eprintln!("python isn't on PATH: Parquet and pickles skipped");
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

fn tables(s: &mut Seen, ws: &Path, write: &dyn Fn(&str, &[u8])) {
    write(
        "data/sales.csv",
        b"day,city,units,price\n2026-01-01,Porto,3,2.5\n2026-01-02,Lisboa,10,\n2026-01-03,Porto,7,4\n\
          2026-01-04,\"Faro, Algarve\",1,NA\n",
    );
    let all = s.run("table", "", "data/sales.csv [Open data/sales.csv]");
    assert!(all.contains("<path"), "{all}");
    s.host.set_document(Some(document("data/sales.csv")));
    let rows = s.run("table", "", "Rows 1 to 4 of 4");
    assert!(rows.contains("data/sales.csv: 4 rows, 4 columns"), "{rows}");
    assert!(rows.contains("4 | 2026-01-04 | Faro, Algarve | 1 | NA"), "{rows}");

    let columns = s.run("table-show", "columns", "Deviation");
    assert!(columns.contains("day | date | 0 | 4 | 2026-01-01 | 2026-01-04"), "{columns}");
    assert!(columns.contains("units | whole number | 0 | 4 | 1 | 10 | 5.25"), "{columns}");
    assert!(columns.contains("price | number | 2 (50.0%) | 2 | 2.5 | 4 | 3.25"), "{columns}");
    let values = s.run("table-values", "1", "city: 3 distinct values");
    assert!(values.contains("Porto | 2 | 50.0% [Only these rows 1:0]"), "{values}");
    let only = s.run("table-only", "1:0", "that match");
    assert!(only.contains("Rows 1 to 2 of 2 that match (4 in all)"), "{only}");

    let form = [("column", "any column"), ("op", "contains"), ("value", ""), ("sort", "3: units")];
    let sorted =
        s.submit("table-view", "Apply", &[&form[..], &[("order", "largest first")]].concat(), "Rows 1 to 4 of 4");
    let at = |t: &str| sorted.find(t).unwrap_or(usize::MAX);
    assert!(at("| 10 |") < at("| 7 |") && at("| 7 |") < at("| 3 |") && at("| 3 |") < at("| 1 |"), "{sorted}");
    let form = [("column", "4: price"), ("op", "at least"), ("value", "3"), ("sort", "file order")];
    let picked = s.submit("table-view", "Apply", &form, "that match");
    assert!(picked.contains("Rows 1 to 1 of 1") && picked.contains("3 | 2026-01-03 | Porto | 7 | 4"), "{picked}");
    s.host.run_command(ID, "table-editor", "");
    s.until("the editor", |s| s.opened.iter().any(|o| o.0.ends_with("sales.csv") && o.1 == 4));

    // Saved in the editor: read again, the filter kept.
    write(
        "data/sales.csv",
        b"day,city,units,price\n2026-02-01,Braga,3,9\n2026-02-02,Braga,4,1\n2026-02-03,Evora,5,8\n",
    );
    s.host.event(coiman_core::extensions::plugin::EventKind::Saved, Event::Saved("data/sales.csv".into()));
    s.panel("Rows 1 to 2 of 2 that match (3 in all)");
    s.submit("table-view", "Show all", &[], "Rows 1 to 3 of 3");

    // Charts.
    s.run("table-show", "chart", "<bins:");
    let line = [("shape", "Line"), ("x", "1: day"), ("y", "3: units"), ("y2", "4: price"), ("y3", "none")];
    let chart = s.submit("table-chart", "Draw", &line, "Values");
    assert!(chart.contains("plot units: [3.0, 4.0, 5.0]") && chart.contains("plot price: [9.0, 1.0, 8.0]"), "{chart}");
    assert!(chart.contains("2026-02-02 | 4 | 1"), "{chart}");
    let page = s.page(|h| {
        h.deliver(
            ID,
            Event::FormSubmitted(FormValues {
                form: "table-save".into(),
                button: "Show as a picture".into(),
                values: vec![],
            }),
        )
    });
    assert!(page.contains("![sales.csv](") && page.contains(".svg)"), "{page}");
    let data = coiman_core::settings::config_dir().unwrap().join("plugins/data").join(ID);
    let drawn: Vec<_> = std::fs::read_dir(data.join("pictures")).unwrap().flatten().collect();
    let svg = std::fs::read_to_string(drawn[0].path()).unwrap();
    assert!(svg.contains("<path") && svg.contains(">units</text>") && svg.contains("2026-02-0"), "{svg}");

    let bar = [("shape", "Bar"), ("x", "2: city"), ("y", "3: units"), ("of", "sum")];
    let chart = s.submit("table-chart", "Draw", &bar, "Values");
    assert!(chart.contains("units (sum) by city") && chart.contains("Braga | 7 | 2"), "{chart}");
    s.submit("table-save", "Save SVG", &[("path", "plots/bar.svg")], "Values");
    assert!(std::fs::read_to_string(ws.join("plots/bar.svg")).unwrap().contains(">Braga</text>"));
    s.submit("table-save", "Save SVG", &[("path", "plots/bar.svg")], "is there already");
    s.submit("table-save", "Save SVG", &[("path", "plots/bar.py")], "ends in .svg");
    s.submit("table-save", "Save SVG", &[("path", "../out.svg")], "inside the open folder");
    assert!(!ws.join("../out.svg").exists());
    let histogram = [("shape", "Histogram"), ("y", "4: price"), ("bins", "2")];
    let chart = s.submit("table-chart", "Draw", &histogram, "Values");
    assert!(chart.contains("1 | 5 | 1") && chart.contains("5 | 9 | 2"), "{chart}");
    let scatter = [("shape", "Scatter"), ("x", "3: units"), ("y", "4: price"), ("from", "4")];
    let chart = s.submit("table-chart", "Draw", &scatter, "Values");
    assert!(chart.contains("price: 8 at the top, 1 at the bottom"), "{chart}");
    s.submit("table-chart", "Draw", &[("shape", "Line"), ("y", "2: city")], "isn't a column of numbers");
    s.submit("table-chart", "Draw", &[("shape", "Line"), ("y", "3: units"), ("from", "soon")], "isn't a number");

    // A tab-separated file, and what can't be read.
    write("data/t.tsv", b"a\tb\n1,5\t2\n");
    let t = s.run("open-data", "data/t.tsv", "Rows 1 to 1 of 1");
    assert!(t.contains("1 | 1,5 | 2"), "{t}");
    write("data/utf16.csv", &[0xFF, 0xFE, b'a', 0]);
    s.run("open-data", "data/utf16.csv", "UTF-16");
    write("data/empty.csv", b"");
    s.run("open-data", "data/empty.csv", "is empty");
    write("data/book.xlsx", b"PK");
    s.run("open-data", "data/book.xlsx", "aren't read here");
    s.run("open-data", "data/none.csv", "not found");
    s.run("open-data", "../x.csv", "inside the open folder");
    let outside = if cfg!(windows) { "C:/Windows/x.csv" } else { "/etc/x.csv" };
    s.run("open-data", outside, "isn't in the open folder");
    // An opener gives the whole path.
    s.run("open-data", &ws.join("data").join("t.tsv").to_string_lossy(), "Rows 1 to 1 of 1");
}

fn large_table(s: &mut Seen, write: &dyn Fn(&str, &[u8])) {
    // Past the limit on text: 40 MB, 1.6 million rows of it.
    let mut text = String::with_capacity(42 << 20);
    text.push_str("id,group,value\n");
    let mut i = 0u64;
    while text.len() < 40 << 20 {
        let value = (i * 7919 % 1_000_003) as f64 / 8.0;
        text.push_str(&format!("{i},group {},{value}\n", i % 13));
        i += 1;
    }
    write("data/large.csv", text.as_bytes());
    drop(text);
    let start = Instant::now();
    let t = s.run("open-data", "data/large.csv", "Rows 1 to 100 of");
    eprintln!("40 MB read in {:?}", start.elapsed());
    assert!(t.contains("Only the start of the file was read (32.0 MB of 40.0 MB)") || t.contains("1,000,000 rows"));
    let form = [("column", "2: group"), ("op", "is"), ("value", "group 4"), ("sort", "3: value")];
    let start = Instant::now();
    let t = s.submit("table-view", "Apply", &[&form[..], &[("order", "largest first")]].concat(), "that match");
    eprintln!("filtered and sorted in {:?}", start.elapsed());
    assert!(t.contains(" | group 4 | ") && !t.contains(" | group 5 | "), "{t}");
    let form = [("column", "any column"), ("op", "contains"), ("value", ""), ("sort", "3: value")];
    let start = Instant::now();
    s.submit("table-view", "Apply", &form, "Rows 1 to 100 of");
    eprintln!("all sorted in {:?}", start.elapsed());
    s.run("table-page", "last", "⏮ First");
    s.submit("table-go", "Go", &[("row", "500,001")], "Rows 500001 to 500100");
    let bar = [("shape", "Bar"), ("x", "2: group"), ("y", "3: value"), ("of", "mean")];
    s.run("table-show", "chart", "<bins:");
    let t = s.submit("table-chart", "Draw", &bar, "Values");
    assert!(t.contains("group 12 | "), "{t}");
    let line = [("shape", "Line"), ("x", "1: id"), ("y", "3: value")];
    let t = s.submit("table-chart", "Draw", &line, "Values");
    assert!(t.contains("th row is drawn"), "{t}");
    // Another file while it's busy: the work is given up.
    s.host.run_command(ID, "open-data", "data/large.csv");
    s.run("open-data", "data/t.tsv", "Rows 1 to 1 of 1");
    s.host.run_command(ID, "open-data", "data/large.csv");
    s.run("tab", "matrix", "Open a NumPy file");
    s.run("tab", "table", "Rows 1 to 100 of");
}

fn arrays(s: &mut Seen, ws: &Path, write: &dyn Fn(&str, &[u8])) {
    let floats: Vec<u8> = (0..24).flat_map(|i| f64::from(i).to_le_bytes()).collect();
    write("data/a.npy", &npy("<f8", false, "(2, 3, 4)", &floats));
    let a = s.run("open-data", "data/a.npy", "smallest 0, largest 11, mean 5.5");
    assert!(a.contains("a.npy: (2, 3, 4)") && a.contains("C order") && a.contains("[0, :, :]"), "{a}");
    assert!(a.contains("2 | 8 | 9 | 10 | 11") && a.contains("Heat map") && a.contains("██"), "{a}");
    let form = [("down", "axis 2 (4)"), ("across", "axis 0 (2)"), ("at1", "2")];
    let a = s.submit("array-slice", "Show", &form, "smallest 8, largest 23");
    assert!(a.contains("[:, 2, :]") && a.contains("3 | 11 | 23"), "{a}");
    let page = s.page(|h| {
        h.deliver(
            ID,
            Event::FormSubmitted(FormValues {
                form: "array-save".into(),
                button: "Show as a picture".into(),
                values: vec![],
            }),
        )
    });
    assert!(page.contains("a.npy"), "{page}");
    s.submit("array-save", "Save SVG", &[("path", "plots/heat.svg")], "Heat map");
    assert!(std::fs::read_to_string(ws.join("plots/heat.svg")).unwrap().contains("axis 0 across"));

    write("data/f.npy", &npy(">i2", true, "(2, 3)", &[0, 1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6]));
    let f = s.run("open-data", "data/f.npy", "largest 6");
    assert!(f.contains("0 | 1 | 3 | 5") && f.contains("1 | 2 | 4 | 6") && f.contains("Fortran order"), "{f}");
    write("data/one.npy", &npy("<f4", false, "(3,)", &[1.5f32, f32::NAN, 2.0].map(f32::to_le_bytes).concat()));
    let one = s.run("open-data", "data/one.npy", "1 not finite");
    assert!(one.contains("plot [:]: [1.5, NaN, 2.0]"), "{one}");
    write(
        "data/text.npy",
        &npy("<U2", false, "(2,)", &['o' as u32, 'k' as u32, 'é' as u32, 0].map(u32::to_le_bytes).concat()),
    );
    let t = s.run("open-data", "data/text.npy", "counted from 0");
    assert!(t.contains("0 | ok") && t.contains("1 | é") && !t.contains("Heat map"), "{t}");
    write("data/zero.npy", &npy("<f8", false, "()", &3.5f64.to_le_bytes()));
    assert!(s.run("open-data", "data/zero.npy", "counted from 0").contains("0 | 3.5"));
    write("data/none.npy", &npy("<f8", false, "(0, 4)", &[]));
    s.run("open-data", "data/none.npy", "holds no values");
    // Paging: rows by 60, columns by 24.
    let many: Vec<u8> = (0..200u32 * 50).flat_map(|i| i.to_le_bytes()).collect();
    write("data/m.npy", &npy("<u4", false, "(200, 50)", &many));
    s.run("open-data", "data/m.npy", "largest 9999");
    s.run("array-move", "down", "rows 60 to 119 of 200, columns 0 to 23");
    let m = s.run("array-move", "right", "rows 60 to 119 of 200, columns 24 to 47");
    assert!(m.contains("60 | 3024 |"), "{m}");
    s.submit("array-slice", "Show", &[("row", "199"), ("column", "49")], "rows 180 to 199 of 200, columns 48 to 49");

    // Hostile: sizes no file holds, pickled objects, code in the header, files cut short.
    write("data/h1.npy", &npy("<f8", false, "(1000000, 1000000)", &[0; 16]));
    s.run("open-data", "data/h1.npy", "cut short, or not what it says");
    write("data/h2.npy", &npy("<f8", false, "(9999999999, 9999999999, 99)", &[]));
    s.run("open-data", "data/h2.npy", "more values than any file could");
    write("data/h3.npy", &npy("|O", false, "(1,)", b"\x80\x04N."));
    s.run("open-data", "data/h3.npy", "run code when loaded: not loaded");
    write("data/h4.npy", b"\x93NUMPY\x02\x00\xff\xff\xff\xff");
    s.run("open-data", "data/h4.npy", "more than any real one");
    write("data/h5.npy", b"nope");
    s.run("open-data", "data/h5.npy", "isn't a NumPy file");

    // A large array is read a window at a time: 80 MB, all zeros but one value.
    let name = ws.join("data/big.npy");
    let head = npy("|u1", false, "(8000, 10000)", &[]);
    std::fs::write(&name, &head).unwrap();
    std::fs::File::options().write(true).open(&name).unwrap().set_len(head.len() as u64 + 80_000_000).unwrap();
    let big = s.run("open-data", "data/big.npy", "only the values shown are read");
    assert!(big.contains("rows 0 to 59 of 8,000, columns 0 to 23 of 10,000"), "{big}");
    std::fs::remove_file(&name).unwrap();
    // One that is held: 40 MB, gone over in steps.
    let name = ws.join("data/held.npy");
    let head = npy("|u1", false, "(4000, 10000)", &[]);
    std::fs::write(&name, &head).unwrap();
    std::fs::File::options().write(true).open(&name).unwrap().set_len(head.len() as u64 + 40_000_000).unwrap();
    let start = Instant::now();
    s.run("open-data", "data/held.npy", "smallest 0, largest 0, mean 0");
    eprintln!("40 MB array gone over in {:?}", start.elapsed());
    std::fs::remove_file(&name).unwrap();

    npz(s, ws);
}

/// An `.npz` made by Python's own zipfile, as NumPy makes it (NumPy itself isn't needed).
fn npz(s: &mut Seen, ws: &Path) {
    if !have_python() {
        eprintln!("python isn't on PATH: .npz skipped");
        return;
    }
    let script = "import sys, zipfile, struct\n\
        def npy(t, shape, data):\n\
        \x20 d = (\"{'descr': '%s', 'fortran_order': False, 'shape': %s, }\" % (t, shape)).encode()\n\
        \x20 d += b' ' * (63 - (10 + len(d)) % 64) + b'\\n'\n\
        \x20 return b'\\x93NUMPY\\x01\\x00' + struct.pack('<H', len(d)) + d + data\n\
        for name, how in (('plain.npz', zipfile.ZIP_STORED), ('packed.npz', zipfile.ZIP_DEFLATED)):\n\
        \x20 with zipfile.ZipFile(name, 'w', how) as z:\n\
        \x20  for n, data in (('x', struct.pack('<4i', 1, 2, 3, 4)), ('big', bytes(3000000 * 4))):\n\
        \x20   with z.open(n + '.npy', 'w', force_zip64=True) as f:\n\
        \x20    f.write(npy('<i4', '(2, 2)' if n == 'x' else '(1000, 3000)', data))\n\
        with zipfile.ZipFile('bomb.npz', 'w', zipfile.ZIP_DEFLATED) as z:\n\
        \x20 z.writestr('b.npy', npy('<i4', '(2, 2)', bytes(70 << 20)))\n";
    let made = Command::new("python").args(["-c", script]).current_dir(ws.join("data")).output().unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    for name in ["data/plain.npz", "data/packed.npz"] {
        let x = s.run("open-data", name, "smallest 1, largest 4, mean 2.5");
        assert!(x.contains("[▸ x 0] [big 1]") && x.contains("1 | 3 | 4"), "{x}");
        s.run("array-entry", "1", "smallest 0, largest 0, mean 0");
    }
    s.run("open-data", "data/bomb.npz", "more than the 64.0 MB that is unpacked here");
    std::fs::write(ws.join("data/bad.npz"), b"PK\x03\x04nothing").unwrap();
    s.run("open-data", "data/bad.npz", "isn't an .npz file");
}

fn plots(s: &mut Seen, ws: &Path, write: &dyn Fn(&str, &[u8])) {
    write("plots/a b.png", &png(640, 480));
    set_time(&ws.join("plots/a b.png"), 1_700_000_000);
    let first = "<svg width=\"460pt\" height=\"345pt\"><text>first</text></svg>";
    write("plots/fig.svg", first.as_bytes());
    set_time(&ws.join("plots/fig.svg"), 1_700_000_100);
    set_time(&ws.join("plots/bar.svg"), 1_600_000_000);
    set_time(&ws.join("plots/heat.svg"), 1_600_000_000);
    let list = s.run("plots", "", "4 pictures in the project, newest first");
    let at = |t: &str| list.find(t).unwrap_or(usize::MAX);
    assert!(at("plots/fig.svg") < at("plots/a b.png") && at("plots/a b.png") < at("plots/bar.svg"), "{list}");
    assert!(list.contains("640 × 480") && list.contains("460 × 345"), "{list}");
    let id = |list: &str, name: &str| -> String {
        let line = list.lines().find(|l| l.contains(name)).unwrap_or_else(|| panic!("{name} in\n{list}"));
        line.split("[Forget ").nth(1).unwrap().split(']').next().unwrap().to_owned()
    };
    let (fig, ab) = (id(&list, "plots/fig.svg"), id(&list, "plots/a b.png"));
    let page = s.page(|h| h.run_command(ID, "plots-open", &fig));
    assert!(page.contains("(/plots/fig.svg)"), "{page}");
    s.host.run_command(ID, "plots-file", &ab);
    s.until("the file", |s| s.opened.iter().any(|o| o.0.ends_with("a b.png")));

    // Saved again: both are listed, and the first is still shown, from what was kept.
    write("plots/fig.svg", b"<svg width=\"10\" height=\"10\"/>");
    set_time(&ws.join("plots/fig.svg"), 1_700_000_200);
    let list = s.run("plots-refresh", "", "5 pictures");
    assert!(list.contains("replaced or gone; kept here") && list.contains("10 × 10"), "{list}");
    let new = id(&list, "10 × 10");
    s.run("plots-compare", &fig, "Comparing plots/fig.svg");
    let page = s.page(|h| h.run_command(ID, "plots-compare", &new));
    let (old_at, new_at) = (page.find("## Older"), page.find("## Newer"));
    assert!(old_at.is_some() && old_at < new_at, "{page}");
    assert!(page.contains("460 × 345 | 10 × 10") && page.contains("plots\\/fig\\.svg (same)"), "{page}");
    assert!(page.contains("kept/") && page.contains("(/plots/fig.svg)"), "{page}");
    let data = coiman_core::settings::config_dir().unwrap().join("plugins/data").join(ID).join("kept");
    let project = std::fs::read_dir(&data).unwrap().flatten().next().unwrap().path();
    assert_eq!(std::fs::read_to_string(project.join(format!("{fig}.svg"))).unwrap(), first);

    // Gone from the disk, and forgotten.
    std::fs::remove_file(ws.join("plots/a b.png")).unwrap();
    let list = s.run("plots-refresh", "", "5 pictures");
    assert!(list.lines().any(|l| l.contains("a b.png") && l.contains("replaced or gone") && !l.contains("[Show")));
    s.run("plots-forget", &ab, "4 pictures");
    s.run("plots-forget", &fig, "3 pictures");
    assert!(!project.join(format!("{fig}.svg")).exists());
    assert!(ws.join("plots/fig.svg").is_file(), "only the list forgets");
    s.run("plots-forget", &new, "2 pictures");
    s.run("plots-refresh", "", "2 pictures");

    // A chosen folder, even one Git ignores.
    std::fs::create_dir_all(ws.join("ignored/deep")).unwrap();
    write(".gitignore", b"ignored/\n");
    write("ignored/deep/z.png", &png(1, 2));
    s.run("plots-refresh", "", "2 pictures");
    s.submit("plots-folder", "Only this folder", &[("folder", "ignored")], "1 pictures in ignored");
    s.submit("plots-folder", "Only this folder", &[("folder", "nowhere")], "not found");
    s.submit("plots-folder", "Only this folder", &[("folder", "../")], "inside the open folder");
    s.submit("plots-folder", "Whole project", &[], "3 pictures in the project");
    let list = s.run("plots-refresh", "", "3 pictures");
    assert!(!list.contains("replaced or gone"), "found before, in a folder Git ignores: {list}");
}

fn python(s: &mut Seen, tmp: &Path, ws: &Path, write: &dyn Fn(&str, &[u8])) {
    write("data/p.parquet", b"PAR1 stand-in");
    // A module of the project's own can't stand in for one of Python's: these would leave a mark.
    for name in ["pyarrow.py", "pandas.py", "csv.py", "pickle.py"] {
        write(name, b"open('imported.txt', 'w').write('x')\n");
    }
    // Without pyarrow or pandas: said plainly.
    let there = |m: &str| {
        Command::new("python")
            .args(["-c", &format!("import {m}")])
            .current_dir(tmp)
            .output()
            .is_ok_and(|o| o.status.success())
    };
    if !there("pyarrow") && !there("pandas") {
        let no = s.run("open-data", "data/p.parquet", "Your Python doesn't have pyarrow or pandas");
        assert!(no.contains("installs nothing"), "{no}");
    }
    assert!(!ws.join("imported.txt").exists(), "the project's modules aren't imported");
    // With a stand-in pyarrow on Python's own path.
    let lib = tmp.join("lib/pyarrow");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(lib.join("__init__.py"), "").unwrap();
    std::fs::write(lib.join("parquet.py"), PYARROW).unwrap();
    // SAFETY: programs are started by this test only, one at a time.
    unsafe { std::env::set_var("PYTHONPATH", tmp.join("lib")) };
    let p = s.run("open-data", "data/p.parquet", "Rows 1 to 100 of");
    assert!(p.contains("10,000 rows, 2 columns") && p.contains("Parquet, read by pyarrow"), "{p}");
    assert!(p.contains("Only the first 10,000 of its 500,000 rows"), "{p}");
    assert!(p.contains("2 | 1 | x, \"1\""), "{p}");
    let c = s.run("table-show", "columns", "Deviation");
    assert!(c.contains("id | whole number (int64) | 0") && c.contains("city | text (string) | 1,000 (10.0%)"), "{c}");
    write("data/bad.parquet", b"nope");
    s.run("open-data", "data/bad.parquet", "ValueError: not a Parquet file");

    // A pickle: nothing runs until it's agreed to, each time.
    let marker = ws.join("ran.txt");
    let make = "import pickle\n\
        class E:\n\
        \x20def __reduce__(self): return (exec, (\"open('ran.txt','w').write('x')\",))\n\
        pickle.dump([{'a': 1, 'b': 'x'}, {'a': 2, 'b': None, 'c': E()}], open('data/p.pkl', 'wb'))\n\
        pickle.dump(42, open('data/v.pickle', 'wb'))\n\
        pickle.dump({'x': [1, 2, 3], 'y': ['a', 'b']}, open('data/d.pkl', 'wb'))\n";
    // Made away from the project's own modules.
    let made = Command::new("python")
        .args(["-c", &format!("import sys; sys.path.pop(0)\n{make}")])
        .current_dir(ws)
        .output()
        .unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let before = s.started;
    let ask = s.run("open-data", "data/p.pkl", "Loading a pickle runs whatever code is inside it");
    assert!(ask.contains("It hasn't been read") && ask.contains("<sure: false"), "{ask}");
    s.submit("pickle", "Run its code and load it", &[("sure", "false")], "Not loaded: tick the box first");
    s.submit("pickle", "Don't load", &[("sure", "true")], "Open a CSV");
    // Answered no: a late yes does nothing.
    s.host.deliver(
        ID,
        Event::FormSubmitted(FormValues {
            form: "pickle".into(),
            button: "Run its code and load it".into(),
            values: vec![("sure".into(), "true".into())],
        }),
    );
    // Changed between the question and the answer.
    s.run("open-data", "data/p.pkl", "Loading a pickle");
    let good = std::fs::read(ws.join("data/p.pkl")).unwrap();
    write("data/p.pkl", &[&good[..], b"more"].concat());
    s.submit("pickle", "Run its code and load it", &[("sure", "true")], "has changed since");
    write("data/p.pkl", &good);
    // Only named by the list, and refused in a folder that isn't trusted.
    s.run("open-data", "data/p.pkl", "Loading a pickle");
    trust::enforce();
    s.submit("pickle", "Run its code and load it", &[("sure", "true")], "isn't trusted");
    s.run("open-data", "data/p.parquet", "isn't trusted");
    assert_eq!(s.started, before);
    assert!(!marker.exists(), "nothing has run");
    trust::trust(ws).unwrap();
    s.run("open-data", "data/p.pkl", "Loading a pickle");
    let p = s.submit("pickle", "Run its code and load it", &[("sure", "true")], "Rows 1 to 2 of 2");
    assert!(p.contains("pickle of builtins.list") && p.contains("1 | 1 | x"), "{p}");
    assert!(marker.exists(), "its code ran, as was said");
    s.run("open-data", "data/v.pickle", "Loading a pickle");
    s.submit("pickle", "Run its code and load it", &[("sure", "true")], "data/v.pickle: builtins.int");
    s.run("open-data", "data/d.pkl", "Loading a pickle");
    let d = s.submit("pickle", "Run its code and load it", &[("sure", "true")], "Rows 1 to 3 of 3");
    assert!(d.contains("2 | 2 | b") && d.contains("3 | 3 | "), "{d}");
    assert!(!ws.join("imported.txt").exists(), "the project's modules aren't imported");
}
