//! The Table tab: a table's rows, its columns, and charts of them.

use crate::chart::{Marks, range, shade, short};
use crate::coiman::plugin::host;
use crate::coiman::plugin::types::{Block, Form, FormValues, PlotSeries, Row, Span, Table as Grid};
use crate::plot::{Gather, OFS, Of, Ready, SHAPES, Shape, Spec};
use crate::table::{self, Filter, Header, Kind, MAX_BYTES, OPS, Op, Table};
use crate::{
    AMBER, DIM, PIECE, bar, begin, button, bytes, cell, choice, dim, extension, field, file_name, get, line_break,
    render, span, thousands, with,
};

/// Rows on a page, columns side by side, and columns listed at once.
const PAGE: usize = 100;
const ACROSS: usize = 40;
const LISTED: usize = 200;
/// Text read through, and cells gone over, in one step.
const STEP_BYTES: usize = 1 << 20;
const STEP_CELLS: usize = 100_000;
const ANY: &str = "any column";
const ROW_NUMBER: &str = "row number";
const NONE: &str = "none";
const COUNT: &str = "(none: count rows)";

#[derive(Clone, Copy, PartialEq, Default)]
enum Page {
    #[default]
    Rows,
    Columns,
    Chart,
}

/// What the steps are at.
enum Work {
    Read { size: u64 },
    Index,
    Pick(table::View),
    Chart(Gather),
}

#[derive(Default)]
pub(crate) struct View {
    path: String,
    /// Where it was read from, when not the file itself ("Parquet, read by pyarrow"), with the
    /// rows there are and the types Python gives.
    from: Option<(String, u64, Vec<String>)>,
    header: Header,
    size: u64,
    text: Vec<u8>,
    work: Option<Work>,
    table: Option<Table>,
    page: Page,
    filter: Option<Filter>,
    sort: Option<(usize, bool)>,
    /// The rows picked, in order.
    rows: Vec<u32>,
    first: usize,
    left: usize,
    /// The column whose common values show.
    values_of: Option<usize>,
    spec: Spec,
    ready: Option<Ready>,
    /// Something Python loaded that isn't a table: the file, what it is, and its text.
    pub value: Option<(String, String, String)>,
}

pub(crate) fn open(path: &str, size: u64) -> Result<(), String> {
    if size == 0 {
        return Err(format!("{path} is empty"));
    }
    with(|s| {
        // The old one goes first: both at once may be more than there is room for.
        s.table = View::default();
        s.table.path = path.to_owned();
        s.table.size = size;
        s.table.work = Some(Work::Read { size });
    });
    begin("Reading…");
    Ok(())
}

/// Takes in what Python read.
pub(crate) fn loaded(path: &str, text: Vec<u8>, from: &str, total: u64, types: Vec<String>) -> Result<(), String> {
    let mut t = Table::new(text, Header::Yes, Some(b','), true)?;
    t.has_header = true;
    with(|s| {
        s.table = View::default();
        s.table.path = path.to_owned();
        s.table.from = Some((from.to_owned(), total, types));
        s.table.table = Some(t);
        s.table.work = Some(Work::Index);
    });
    Ok(())
}

/// The file shown was saved in the editor: it is read again, the filter and order kept.
pub(crate) fn saved(path: &str) {
    let again = with(|s| (s.table.path == path && s.table.from.is_none() && s.table.table.is_some()).then_some(s.tab));
    if again == Some(crate::Tab::Table)
        && let Ok(size) = host::file_size(path)
    {
        reread(size);
    }
}

fn reread(size: u64) {
    with(|s| {
        let v = &mut s.table;
        v.table = None;
        v.text = Vec::new();
        v.rows = Vec::new();
        v.ready = None;
        v.values_of = None;
        v.size = size;
        v.work = Some(Work::Read { size });
    });
    begin("Reading…");
}

/// Rows gone over in a step, fewer for a wide table.
fn rows_per_step(t: &Table) -> u32 {
    (STEP_CELLS / t.columns.len().max(1)).clamp(20, 10_000) as u32
}

pub(crate) fn step() -> Result<Option<String>, String> {
    let r = step_inside();
    if r.is_err() {
        with(|s| s.table.work = None);
    }
    r
}

fn step_inside() -> Result<Option<String>, String> {
    // Read outside the state: the file comes from the editor.
    let reading = with(|s| match &s.table.work {
        Some(Work::Read { size }) => Some((s.table.path.clone(), *size, s.table.text.len() as u64)),
        _ => None,
    });
    if let Some((path, size, at)) = reading {
        let want = size.min(MAX_BYTES);
        let piece = host::read_bytes(&path, at, PIECE.min(want - at) as u32)?;
        return with(|s| {
            let v = &mut s.table;
            if at == 0 {
                v.text = Vec::with_capacity(want as usize);
            }
            let ended = piece.is_empty();
            v.text.extend_from_slice(&piece);
            if !ended && (v.text.len() as u64) < want {
                return Ok(Some(format!("Reading… {}", bytes(v.text.len() as u64))));
            }
            let delim = (extension(&v.path) == "tsv").then_some(b'\t');
            let text = std::mem::take(&mut v.text);
            v.work = None;
            v.table = Some(Table::new(text, v.header, delim, size <= MAX_BYTES)?);
            v.work = Some(Work::Index);
            Ok(Some("Reading…".into()))
        });
    }
    with(|s| {
        let v = &mut s.table;
        let Some(t) = &mut v.table else { return Ok(None) };
        match v.work.take() {
            Some(Work::Index) => {
                if !t.step(STEP_BYTES) {
                    let note = format!("Reading… {:.0}%", t.progress() * 100.0);
                    v.work = Some(Work::Index);
                    return Ok(Some(note));
                }
                // Columns may have changed since the filter was made.
                let n = t.columns.len();
                v.filter = v.filter.take().filter(|f| f.column.is_none_or(|c| c < n));
                v.sort = v.sort.filter(|s| s.0 < n);
                v.left = v.left.min(n.saturating_sub(1));
                v.work = Some(Work::Pick(table::View::new(v.filter.clone(), v.sort)));
                Ok(Some("Picking rows…".into()))
            }
            Some(Work::Pick(mut pick)) => match pick.step(t, rows_per_step(t)) {
                Some(rows) => {
                    v.rows = rows;
                    v.first = 0;
                    v.ready = None;
                    Ok(None)
                }
                None => {
                    v.work = Some(Work::Pick(pick));
                    Ok(Some("Picking rows…".into()))
                }
            },
            Some(Work::Chart(mut g)) => {
                if !g.step(t, &v.rows, rows_per_step(t) as usize) {
                    v.work = Some(Work::Chart(g));
                    return Ok(Some("Drawing…".into()));
                }
                let title = file_name(&v.path).to_owned();
                v.ready = Some(g.finish(t, &title));
                Ok(None)
            }
            _ => Ok(None),
        }
    })
}

fn pick(v: &mut View) {
    v.work = Some(Work::Pick(table::View::new(v.filter.clone(), v.sort)));
}

/// A column as a choice names it: its number keeps names that are alike apart.
fn choice_name(t: &Table, c: usize) -> String {
    let name: String = t.columns[c].name.chars().take(60).map(|c| if c.is_control() { ' ' } else { c }).collect();
    format!("{}: {name}", c + 1)
}

fn choices(t: &Table, first: &str) -> Vec<String> {
    std::iter::once(first.to_owned()).chain((0..t.columns.len()).map(|c| choice_name(t, c))).collect()
}

/// Back from a choice to its column.
fn chosen(text: &str) -> Option<usize> {
    text.split_once(':')?.0.parse::<usize>().ok()?.checked_sub(1)
}

pub(crate) fn command(id: &str, arg: &str) -> Result<(), String> {
    let mut work = None;
    let mut place = None;
    with(|s| {
        let v = &mut s.table;
        let busy = v.work.is_some();
        let Some(t) = &v.table else { return };
        let last = v.rows.len().saturating_sub(1) / PAGE * PAGE;
        match (id, arg) {
            ("table-page", "first") => v.first = 0,
            ("table-page", "back") => v.first = v.first.saturating_sub(PAGE),
            ("table-page", "next") => v.first = (v.first + PAGE).min(last),
            ("table-page", "last") => v.first = last,
            ("table-columns", "left") => v.left = v.left.saturating_sub(ACROSS),
            ("table-columns", "right") if v.left + ACROSS < t.columns.len() => v.left += ACROSS,
            ("table-show", "columns") => v.page = Page::Columns,
            ("table-show", "chart") => v.page = Page::Chart,
            ("table-show", _) => v.page = Page::Rows,
            ("table-values", n) => v.values_of = n.parse().ok().filter(|c| *c < t.columns.len()),
            ("table-editor", _) => place = Some((v.path.clone(), v.rows.get(v.first).map_or(1, |r| t.line(*r)))),
            ("table-only", what) if !busy => {
                // "column:row": only the rows with the value that row has there.
                if let Some((c, row)) = what.split_once(':')
                    && let (Ok(c), Ok(row)) = (c.parse::<usize>(), row.parse::<u32>())
                    && c < t.columns.len()
                {
                    let value = t.cell(row, c).trim().to_owned();
                    v.filter = Some(Filter { column: Some(c), op: Op::Equals, value });
                    v.page = Page::Rows;
                    pick(v);
                    work = Some("Picking rows…");
                }
            }
            _ => {}
        }
    });
    if let Some((path, line)) = place {
        return host::open_location(&path, line);
    }
    match work {
        Some(note) => begin(note),
        None => render(),
    }
    Ok(())
}

fn bound(text: &str) -> Result<Option<f64>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match table::number(text, false).or_else(|| table::date(text)) {
        Some(x) => Ok(Some(x)),
        None => Err(format!("{text} isn't a number or a date (2026-11-29)")),
    }
}

pub(crate) fn submitted(f: &FormValues) -> Result<(), String> {
    if with(|s| s.table.work.is_some()) {
        return Ok(());
    }
    match f.form.as_str() {
        "table-view" => {
            let header = match get(f, "header") {
                "yes" => Header::Yes,
                "no" => Header::No,
                _ => Header::Guess,
            };
            let reread_size = with(|s| {
                let v = &mut s.table;
                if f.button == "Show all" {
                    (v.filter, v.sort) = (None, None);
                } else {
                    let op = OPS.iter().find(|o| o.1 == get(f, "op")).map_or(Op::Contains, |o| o.0);
                    let value = get(f, "value").to_owned();
                    let column = chosen(get(f, "column"));
                    let wanted = matches!(op, Op::Missing | Op::Present) || !value.is_empty();
                    v.filter = wanted.then_some(Filter { column, op, value });
                    v.sort = chosen(get(f, "sort")).map(|c| (c, get(f, "order") == "largest first"));
                }
                let changed = v.header != header && v.from.is_none();
                v.header = header;
                if v.table.is_some() && !changed {
                    pick(v);
                }
                changed.then_some(v.size)
            });
            match reread_size {
                Some(size) => reread(size),
                None => begin("Picking rows…"),
            }
            Ok(())
        }
        "table-go" => {
            with(|s| {
                let v = &mut s.table;
                if let Ok(n) = get(f, "row").trim().replace(',', "").parse::<usize>() {
                    v.first = n.saturating_sub(1).min(v.rows.len().saturating_sub(1)) / PAGE * PAGE;
                }
            });
            render();
            Ok(())
        }
        "table-chart" => {
            let spec = Spec {
                shape: SHAPES.iter().find(|s| s.1 == get(f, "shape")).map_or(Shape::Line, |s| s.0),
                x: chosen(get(f, "x")),
                y: ["y", "y2", "y3"].iter().filter_map(|y| chosen(get(f, y))).collect(),
                of: OFS.iter().find(|o| o.1 == get(f, "of")).map_or(Of::Count, |o| o.0),
                bins: get(f, "bins").trim().parse().unwrap_or(20),
                from: bound(get(f, "from"))?,
                to: bound(get(f, "to"))?,
            };
            with(|s| {
                let v = &mut s.table;
                let Some(t) = &v.table else { return Err("Open a table first".to_owned()) };
                v.spec = spec.clone();
                v.ready = None;
                v.work = Some(Work::Chart(Gather::new(t, spec, v.rows.len())?));
                Ok(())
            })?;
            begin("Drawing…");
            Ok(())
        }
        "table-save" => {
            let made = with(|s| s.table.ready.as_ref().map(|r| (r.chart.title.clone(), r.chart.svg())));
            let Some((title, svg)) = made else { return Ok(()) };
            if f.button == "Save SVG" {
                crate::save_svg(get(f, "path"), &svg)?;
            } else {
                crate::show_picture(&title, &svg)?;
            }
            render();
            Ok(())
        }
        _ => Ok(()),
    }
}

impl View {
    pub(crate) fn working(&self) -> bool {
        self.work.is_some()
    }

    pub(crate) fn render(&self, b: &mut Vec<Block>) {
        if let Some((path, kind, text)) = &self.value {
            b.push(Block::Heading(format!("{path}: {kind}")));
            b.push(dim("Not a table: its text (repr), up to 8,000 characters"));
            b.push(Block::Code(text.clone()));
            return;
        }
        let Some(t) = &self.table else {
            if self.work.is_none() && self.path.is_empty() {
                b.push(Block::Text(
                    "Open a CSV, TSV or Parquet file to see its columns and rows, sort and filter them, and draw \
                     charts of them."
                        .into(),
                ));
            }
            return;
        };
        if matches!(self.work, Some(Work::Index)) {
            return;
        }
        self.head(t, b);
        let label = |p: Page, name: &str| if p == self.page { format!("▸ {name}") } else { name.to_owned() };
        b.push(bar(vec![
            button(&label(Page::Rows, "Rows"), "table-show", "rows"),
            button(&label(Page::Columns, "Columns"), "table-show", "columns"),
            button(&label(Page::Chart, "Chart"), "table-show", "chart"),
        ]));
        self.filter_form(t, b);
        if matches!(self.work, Some(Work::Pick(_))) {
            return;
        }
        match self.page {
            Page::Rows => self.rows_page(t, b),
            Page::Columns => self.columns_page(t, b),
            Page::Chart => self.chart_page(t, b),
        }
    }

    fn head(&self, t: &Table, b: &mut Vec<Block>) {
        b.push(Block::Heading(format!(
            "{}: {}, {}",
            self.path,
            counted(t.count(), "row"),
            counted(t.columns.len(), "column")
        )));
        if let Some((from, total, _)) = &self.from {
            b.push(dim(from.clone()));
            if *total > t.count() as u64 {
                b.push(Block::Spans(vec![span(
                    format!(
                        "Only the first {} of its {} rows were read: counts and ranges are of those",
                        thousands(t.count() as u64),
                        thousands(*total)
                    ),
                    Some(AMBER),
                )]));
            }
        }
        if t.cut {
            b.push(Block::Spans(vec![span(
                format!(
                    "Only the start of the file was read ({} of {}): counts and ranges are of that",
                    bytes(MAX_BYTES.min(self.size)),
                    bytes(self.size)
                ),
                Some(AMBER),
            )]));
        }
        if t.uneven > 0 {
            b.push(Block::Spans(vec![span(
                format!("{} rows have more or fewer fields than there are columns", thousands(t.uneven)),
                Some(AMBER),
            )]));
        }
        if t.unclosed {
            b.push(Block::Spans(vec![span("A quote never closes: the rows after it may be wrong", Some(AMBER))]));
        }
        if t.columns.len() == table::MAX_COLS {
            b.push(Block::Spans(vec![span(
                format!("Columns past the {}th aren't read", thousands(table::MAX_COLS as u64)),
                Some(AMBER),
            )]));
        }
    }

    fn filter_form(&self, t: &Table, b: &mut Vec<Block>) {
        let f = self.filter.as_ref();
        let op = f.map_or(Op::Contains, |f| f.op);
        let op = OPS.iter().find(|o| o.0 == op).map_or("", |o| o.1);
        let column = f.and_then(|f| f.column).map_or(ANY.to_owned(), |c| choice_name(t, c));
        let sort = self.sort.map_or("file order".to_owned(), |s| choice_name(t, s.0));
        let order = if self.sort.is_some_and(|s| s.1) { "largest first" } else { "smallest first" };
        let mut fields = vec![
            choice("column", "Where", column, choices(t, ANY)),
            choice("op", "", op, OPS.iter().map(|o| o.1.to_owned()).collect()),
            field("value", "", f.map_or(String::new(), |f| f.value.clone()), "value"),
            line_break(),
            choice("sort", "Sort by", sort, choices(t, "file order")),
            choice("order", "", order, vec!["smallest first".into(), "largest first".into()]),
        ];
        if self.from.is_none() {
            let header = match self.header {
                Header::Guess => "guess",
                Header::Yes => "yes",
                Header::No => "no",
            };
            let options = vec!["guess".into(), "yes".into(), "no".into()];
            fields.push(choice("header", "First row has the names", header, options));
        }
        b.push(Block::Form(Form { id: "table-view".into(), fields, buttons: vec!["Apply".into(), "Show all".into()] }));
    }

    fn rows_page(&self, t: &Table, b: &mut Vec<Block>) {
        let total = self.rows.len();
        let to = (self.first + PAGE).min(total);
        let mut said = if total == 0 {
            "No rows".to_owned()
        } else {
            format!("Rows {} to {} of {}", self.first + 1, to, thousands(total as u64))
        };
        if total < t.count() {
            said.push_str(&format!(" that match ({} in all)", thousands(t.count() as u64)));
        }
        let right = (self.left + ACROSS).min(t.columns.len());
        if t.columns.len() > ACROSS {
            said.push_str(&format!("; columns {} to {right} of {}", self.left + 1, t.columns.len()));
        }
        b.push(dim(said));
        let mut buttons = vec![];
        if total > PAGE {
            for (label, arg) in [("⏮ First", "first"), ("◀ Back", "back"), ("Next ▶", "next"), ("Last ⏭", "last")]
            {
                buttons.push(button(label, "table-page", arg));
            }
        }
        if t.columns.len() > ACROSS {
            buttons.push(button("◀ Columns", "table-columns", "left"));
            buttons.push(button("Columns ▶", "table-columns", "right"));
        }
        if self.from.is_none() && total > 0 {
            buttons.push(button("Show the first of these in the text", "table-editor", ""));
        }
        if !buttons.is_empty() {
            b.push(bar(buttons));
        }
        if total > PAGE {
            b.push(Block::Form(Form {
                id: "table-go".into(),
                fields: vec![field("row", "Go to row", "", "1")],
                buttons: vec!["Go".into()],
            }));
        }
        let mut headers = vec!["#".to_owned()];
        headers.extend(t.columns[self.left..right].iter().map(|c| cell(&c.name)));
        let rows = self
            .rows
            .get(self.first..to)
            .unwrap_or(&[])
            .iter()
            .map(|r| {
                let mut out = vec![(r + 1).to_string()];
                out.extend(t.row(*r)[self.left..right].iter().map(|c| cell(c)));
                out
            })
            .collect();
        b.push(Block::Table(Grid { headers, rows }));
    }

    fn columns_page(&self, t: &Table, b: &mut Vec<Block>) {
        if let Some(c) = self.values_of {
            let column = &t.columns[c];
            let more = if column.distinct_full { "more than " } else { "" };
            b.push(Block::Heading(format!(
                "{}: {more}{} distinct values",
                column.name,
                thousands(column.distinct() as u64)
            )));
            if column.distinct_full {
                b.push(dim("Only the first ones met are counted"));
            }
            let rows = column
                .common(30)
                .into_iter()
                .map(|(n, row)| Row {
                    cells: vec![
                        span(cell(t.cell(row, c).trim()), None),
                        span(thousands(u64::from(n)), None),
                        span(percent(u64::from(n), column.present()), Some(DIM)),
                    ],
                    buttons: vec![button("Only these rows", "table-only", format!("{c}:{row}"))],
                })
                .collect();
            b.push(Block::Rows(rows));
            b.push(Block::Separator);
        }
        b.push(dim(
            "Of every row read, whatever the filter. An empty cell, NA, N/A, NaN, null and None count as missing.",
        ));
        let types = self.from.as_ref().map(|f| &f.2);
        let mut rows = Vec::new();
        let head = |s: &str| Span { text: s.into(), color: None, bold: true, monospace: false };
        rows.push(Row {
            cells: ["Column", "Type", "Missing", "Distinct", "Smallest", "Largest", "Mean", "Deviation"]
                .map(head)
                .to_vec(),
            buttons: vec![],
        });
        for (i, c) in t.columns.iter().enumerate().take(LISTED) {
            let kind = c.kind();
            let (low, high, mean, deviation) = match kind {
                Kind::Empty => Default::default(),
                k if k.is_number() => {
                    (short(c.min), short(c.max), short(c.mean), c.deviation().map(short).unwrap_or_default())
                }
                _ => (
                    c.low.as_deref().map(cell).unwrap_or_default(),
                    c.high.as_deref().map(cell).unwrap_or_default(),
                    String::new(),
                    String::new(),
                ),
            };
            let mut typed = kind.name().to_owned();
            if let Some(python) = types.and_then(|t| t.get(i)) {
                typed.push_str(&format!(" ({})", cell(python)));
            }
            let missing = if c.missing == 0 {
                span("0", Some(DIM))
            } else {
                span(format!("{} ({})", thousands(c.missing), percent(c.missing, c.missing + c.present())), Some(AMBER))
            };
            let more = if c.distinct_full { "> " } else { "" };
            rows.push(Row {
                cells: vec![
                    span(cell(&c.name), None),
                    span(typed, Some(DIM)),
                    missing,
                    span(format!("{more}{}", thousands(c.distinct() as u64)), None),
                    span(low, None),
                    span(high, None),
                    span(mean, None),
                    span(deviation, None),
                ],
                buttons: vec![button("Values", "table-values", i.to_string())],
            });
        }
        b.push(Block::Rows(rows));
        if t.columns.len() > LISTED {
            b.push(dim(format!("The first {LISTED} of {} columns", t.columns.len())));
        }
    }

    fn chart_page(&self, t: &Table, b: &mut Vec<Block>) {
        let s = &self.spec;
        let one = |c: Option<usize>, none: &str| {
            c.filter(|c| *c < t.columns.len()).map_or(none.to_owned(), |c| choice_name(t, c))
        };
        let shape = SHAPES.iter().find(|x| x.0 == s.shape).map_or("", |x| x.1);
        let of = OFS.iter().find(|x| x.0 == s.of).map_or("", |x| x.1);
        let show = |x: Option<f64>| x.map(|x| format!("{x}")).unwrap_or_default();
        let bins = if s.bins == 0 { 20 } else { s.bins };
        let y = |n: usize, none: &str| one(s.y.get(n).copied(), none);
        b.push(Block::Form(Form {
            id: "table-chart".into(),
            fields: vec![
                choice("shape", "", shape, SHAPES.iter().map(|x| x.1.to_owned()).collect()),
                choice("x", "X", one(s.x, ROW_NUMBER), choices(t, ROW_NUMBER)),
                choice("y", "Y", y(0, COUNT), choices(t, COUNT)),
                choice("y2", "and", y(1, NONE), choices(t, NONE)),
                choice("y3", "and", y(2, NONE), choices(t, NONE)),
                line_break(),
                choice("of", "Bars show the", of, OFS.iter().map(|x| x.1.to_owned()).collect()),
                field("bins", "Histogram bars", bins.to_string(), "20"),
                field("from", "From", show(s.from), ""),
                field("to", "to", show(s.to), ""),
            ],
            buttons: vec!["Draw".into()],
        }));
        let Some(r) = &self.ready else {
            b.push(dim(
                "Line and scatter: X and up to three Y columns of one kind of number (they share an axis). Bar: one \
                 bar for each value of X. Histogram: how Y's values are spread. From and to narrow X (a histogram's \
                 Y); dates as 2026-11-29. Only the rows the filter picks are drawn.",
            ));
            return;
        };
        for n in &r.notes {
            b.push(dim(n.clone()));
        }
        if r.rows.is_empty() {
            b.push(Block::Text("Nothing to draw: no rows with values there.".into()));
            return;
        }
        in_panel(r, b);
        b.push(crate::save_form("table-save", &r.chart.title));
        b.push(Block::Heading("Values".into()));
        if r.rows.len() == 500 {
            b.push(dim("The first 500 points"));
        }
        let rows = r.rows.iter().map(|r| r.iter().map(|c| cell(c)).collect()).collect();
        b.push(Block::Table(Grid { headers: r.headers.iter().map(|h| cell(h)).collect(), rows }));
    }
}

fn percent(n: u64, of: u64) -> String {
    format!("{:.1}%", n as f64 * 100.0 / of.max(1) as f64)
}

/// "1 row", "2 rows".
fn counted(n: usize, what: &str) -> String {
    format!("{} {what}{}", thousands(n as u64), if n == 1 { "" } else { "s" })
}

/// A chart as the panel can draw it: lines as the editor's plot, bars as rows, points as a grid
/// that is darker where more of them are.
fn in_panel(r: &Ready, b: &mut Vec<Block>) {
    let c = &r.chart;
    match &c.marks {
        Marks::Lines => {
            let even = c.series.first().is_some_and(|s| {
                let gaps: Vec<f64> = s.1.windows(2).map(|w| w[1].0 - w[0].0).collect();
                range(gaps.into_iter()).is_none_or(|(lo, hi)| lo >= 0.0 && hi - lo <= hi.abs() * 0.01)
            });
            b.push(Block::Plot(
                c.series
                    .iter()
                    .map(|s| PlotSeries { name: s.0.clone(), values: s.1.iter().map(|p| p.1).collect() })
                    .collect(),
            ));
            let ends = c.series.first().and_then(|s| Some((s.1.first()?.0, s.1.last()?.0)));
            if let Some((a, z)) = ends {
                b.push(dim(format!("{}: {} to {}", c.x_name, c.scale.show(a), c.scale.show(z))));
            }
            if !even {
                b.push(dim("Here the points are the same distance apart; the picture has X to scale"));
            }
        }
        Marks::Bars(names) => {
            let points = &c.series[0].1;
            let top = range(points.iter().map(|p| p.1.abs())).map_or(1.0, |r| r.1).max(f64::MIN_POSITIVE);
            b.push(dim(format!("{} by {}", c.y_name, c.x_name)));
            let rows = names.iter().zip(points).map(|(n, p)| bar_row(span(cell(n), None), p.1, top)).collect();
            b.push(Block::Rows(rows));
        }
        Marks::Histogram(width) => {
            let points = &c.series[0].1;
            let top = range(points.iter().map(|p| p.1)).map_or(1.0, |r| r.1).max(1.0);
            b.push(dim(format!("Rows by {}", c.x_name)));
            let rows = points
                .iter()
                .map(|p| bar_row(span(format!("{} to {}", short(p.0), short(p.0 + width)), Some(DIM)), p.1, top))
                .collect();
            b.push(Block::Rows(rows));
        }
        Marks::Points => {
            let points: Vec<(f64, f64)> = c.series.iter().flat_map(|s| s.1.iter().copied()).collect();
            let Some((x0, x1)) = range(points.iter().map(|p| p.0)) else { return };
            let Some((y0, y1)) = range(points.iter().map(|p| p.1)) else { return };
            const ACROSS: usize = 64;
            const DOWN: usize = 20;
            let place = |x: f64, lo: f64, hi: f64, n: usize| {
                let t = if hi > lo { (x / 2.0 - lo / 2.0) / (hi / 2.0 - lo / 2.0) } else { 0.5 };
                ((t * n as f64) as usize).min(n - 1)
            };
            let mut counts = vec![0u32; ACROSS * DOWN];
            for (x, y) in points.iter().filter(|p| p.0.is_finite() && p.1.is_finite()) {
                counts[(DOWN - 1 - place(*y, y0, y1, DOWN)) * ACROSS + place(*x, x0, x1, ACROSS)] += 1;
            }
            let most = counts.iter().copied().max().unwrap_or(1).max(1);
            b.push(dim(format!("{}: {} at the top, {} at the bottom", y_names(r), short(y1), short(y0))));
            for row in counts.chunks(ACROSS) {
                let spans = row
                    .chunk_by(|a, b| a == b)
                    .map(|run| {
                        let n = run[0];
                        let text = if n == 0 { " " } else { "█" }.repeat(run.len());
                        let color = (n > 0).then(|| shade(0.35 + 0.5 * f64::from(n) / f64::from(most)));
                        Span { text, color, bold: false, monospace: true }
                    })
                    .collect();
                b.push(Block::Spans(spans));
            }
            b.push(dim(format!("{}: {} to {}", c.x_name, c.scale.show(x0), c.scale.show(x1))));
            let darker = if c.series.len() > 1 { "; every series together here, apart in the picture" } else { "" };
            b.push(dim(format!("Darker where more points are (up to {most} in one place){darker}")));
        }
    }
}

fn y_names(r: &Ready) -> String {
    r.chart.series.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(", ")
}

fn bar_row(name: Span, value: f64, top: f64) -> Row {
    let n = if value.is_finite() { (value.abs() / top * 40.0).round() as usize } else { 0 };
    let color = if value < 0.0 { crate::chart::SERIES[1] } else { crate::chart::SERIES[0] };
    let text = if value != 0.0 && n == 0 && value.is_finite() { "▏".to_owned() } else { "█".repeat(n.min(40)) };
    Row {
        cells: vec![
            name,
            Span { text, color: Some(color), bold: false, monospace: true },
            span(if value.is_finite() { short(value) } else { "no value".into() }, None),
        ],
        buttons: vec![],
    }
}
