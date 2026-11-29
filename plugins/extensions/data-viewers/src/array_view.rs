//! The Matrix tab: a slice of a NumPy array as values, and as a heat map.

use crate::chart::{Heat, short};
use crate::coiman::plugin::host;
use crate::coiman::plugin::types::{Block, Form, FormValues, PlotSeries, Span, Table as Grid};
use crate::matrix::{MAX_HELD, PANEL_GRID, PICTURE_GRID, Range, Slice, Unpacker, heat};
use crate::npy::{self, Entry, Header};
use crate::{
    AMBER, DIM, PIECE, bar, begin, button, bytes, choice, dim, extension, field, file_name, get, render, span,
    thousands, with,
};

/// Values shown at once.
const ROWS: u64 = 60;
const COLUMNS: u64 = 24;
/// Values gone over in one step.
const STEP: u64 = 400_000;
/// Axes that get a field of their own.
const FIELDS: usize = 8;
/// Arrays of an `.npz` listed.
const LISTED: usize = 60;
const NO_AXIS: &str = "none";

enum Work {
    /// Reading the array into memory, from here on in the file.
    Read,
    Unpack(Unpacker, u64, u64),
    /// Going over the slice.
    Range,
}

#[derive(Default)]
pub(crate) struct View {
    path: String,
    entries: Vec<Entry>,
    entry: Option<usize>,
    header: Option<Header>,
    /// Where the values start in the file.
    start: u64,
    /// The values, when they're held.
    data: Vec<u8>,
    held: bool,
    work: Option<Work>,
    slice: Option<Slice>,
    range: Range,
    grid: Option<Heat>,
    first_row: u64,
    first_column: u64,
    /// The values shown.
    window: Vec<Vec<String>>,
}

impl View {
    pub(crate) fn working(&self) -> bool {
        self.work.is_some()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.path.is_empty()
    }

    /// A held value as a number.
    fn number(&self, h: &Header, index: u64) -> f64 {
        let at = index as usize * h.item;
        self.data.get(at..at + h.item).map_or(f64::NAN, |b| h.number(b))
    }
}

pub(crate) fn open(path: &str) -> Result<(), String> {
    let size = host::file_size(path)?;
    with(|s| {
        s.array = View::default();
        s.array.path = path.to_owned();
    });
    if extension(path) == "npz" {
        let from = size.saturating_sub(npy::TAIL);
        let tail = host::read_bytes(path, from, npy::TAIL as u32)?;
        let (start, len) = npy::listing(&tail, size)?;
        let list = host::read_bytes(path, start, len as u32)?;
        let entries = npy::entries(&list);
        if entries.is_empty() {
            return Err(format!("{path} holds no arrays that can be read here"));
        }
        with(|s| s.array.entries = entries);
        return open_entry(0);
    }
    let head = host::read_bytes(path, 0, 12)?;
    let head = host::read_bytes(path, 0, npy::header_len(&head)? as u32)?;
    show(npy::header(&head)?, 0, size)
}

fn open_entry(n: usize) -> Result<(), String> {
    let (path, entry) = with(|s| (s.array.path.clone(), s.array.entries.get(n).cloned()));
    let Some(entry) = entry else { return Ok(()) };
    with(|s| {
        let (path, entries) = (std::mem::take(&mut s.array.path), std::mem::take(&mut s.array.entries));
        s.array = View { path, entries, entry: Some(n), ..View::default() };
    });
    let size = host::file_size(&path)?;
    let start = entry.data_start(&host::read_bytes(&path, entry.offset(), 30)?, size)?;
    if !entry.packed {
        let end = start + entry.size_packed;
        let head = host::read_bytes(&path, start, 12)?;
        let head = host::read_bytes(&path, start, npy::header_len(&head)? as u32)?;
        return show(npy::header(&head)?, start, end);
    }
    if entry.size > MAX_HELD {
        return Err(format!(
            "{} is compressed and {} unpacked, more than the {} that is unpacked here",
            entry.name,
            bytes(entry.size),
            bytes(MAX_HELD)
        ));
    }
    with(|s| {
        let u = Unpacker::new(entry.size, entry.size_packed, MAX_HELD);
        s.array.work = Some(Work::Unpack(u, start, start + entry.size_packed));
    });
    begin("Unpacking…");
    Ok(())
}

/// Shows an array whose file starts at `from` and ends by `end`.
fn show(h: Header, from: u64, end: u64) -> Result<(), String> {
    let start = from + h.start as u64;
    let need = h.bytes().unwrap_or(u64::MAX);
    if need > end.saturating_sub(start) {
        return Err(format!(
            "The header says {} of type {}, which is {}, but the file holds {}: it is cut short, or not what it says",
            h.shape_text(),
            h.dtype,
            bytes(need),
            bytes(end.saturating_sub(start))
        ));
    }
    let hold = need <= MAX_HELD;
    with(|s| {
        let v = &mut s.array;
        v.start = start;
        v.slice = Some(Slice::new(&h));
        v.header = Some(h);
        v.held = false;
        v.work = if hold { Some(Work::Read) } else { None };
        if hold {
            v.data = Vec::with_capacity(need as usize);
        }
    });
    if hold {
        begin("Reading…");
    } else {
        fill()?;
        render();
    }
    Ok(())
}

pub(crate) fn step() -> Result<Option<String>, String> {
    let r = step_inside();
    if r.is_err() {
        with(|s| s.array.work = None);
    }
    r
}

fn step_inside() -> Result<Option<String>, String> {
    enum Next {
        Read(String, u64, u64),
        Unpack(String, u64, u64),
        Other,
    }
    let next = with(|s| {
        let v = &s.array;
        match (&v.work, &v.header) {
            (Some(Work::Read), Some(h)) => {
                let left = h.bytes().unwrap_or(0) - v.data.len() as u64;
                Next::Read(v.path.clone(), v.start + v.data.len() as u64, left)
            }
            (Some(Work::Unpack(_, at, end)), _) => Next::Unpack(v.path.clone(), *at, end - at),
            _ => Next::Other,
        }
    });
    match next {
        Next::Read(path, at, left) => {
            let piece = host::read_bytes(&path, at, PIECE.min(left) as u32)?;
            if piece.is_empty() && left > 0 {
                return Err(format!("{path} ended early: it changed while it was read"));
            }
            let done = with(|s| {
                s.array.data.extend_from_slice(&piece);
                piece.len() as u64 >= left
            });
            if done {
                return start_range();
            }
            Ok(Some(format!("Reading… {}", bytes(with(|s| s.array.data.len() as u64)))))
        }
        Next::Unpack(path, at, left) => {
            let piece = host::read_bytes(&path, at, (256u64 << 10).min(left) as u32)?;
            let ended = with(|s| {
                let Some(Work::Unpack(u, at, _)) = &mut s.array.work else { return Ok(None) };
                let mut used = 0;
                // What was read is unpacked, up to a piece's worth of room in this step.
                for _ in 0..3 {
                    let (n, end) = u.feed(&piece[used..])?;
                    used += n;
                    if end {
                        return Ok(Some(std::mem::take(&mut u.out)));
                    }
                    if used >= piece.len() {
                        break;
                    }
                }
                *at += used as u64;
                Ok::<_, String>(None)
            })?;
            let Some(all) = ended else {
                return Ok(Some("Unpacking…".into()));
            };
            let h = npy::header(all.get(..npy::header_len(&all)?).ok_or("The array ends inside its header")?)?;
            let need = h.bytes().unwrap_or(u64::MAX);
            if need > (all.len() - h.start) as u64 {
                return Err("The array is cut short".into());
            }
            with(|s| {
                let v = &mut s.array;
                let mut all = all;
                all.drain(..h.start);
                v.data = all;
                v.slice = Some(Slice::new(&h));
                v.header = Some(h);
            });
            start_range()
        }
        Next::Other => {
            let done = with(|s| {
                let v = &mut s.array;
                let (Some(h), Some(sl)) = (&v.header, &v.slice) else { return true };
                let mut range = std::mem::take(&mut v.range);
                let done = range.step(sl, STEP, |i| v.number(h, i));
                v.range = range;
                done
            });
            if !done {
                return Ok(Some("Going over the values…".into()));
            }
            with(|s| s.array.work = None);
            Ok(None)
        }
    }
}

/// The values are held: the window and the heat map, then the range.
fn start_range() -> Result<Option<String>, String> {
    with(|s| s.array.held = true);
    fill()?;
    with(|s| {
        s.array.work = Some(Work::Range);
        s.array.range = Range::default();
    });
    let numeric = with(|s| s.array.header.as_ref().is_some_and(Header::is_numeric));
    if !numeric {
        with(|s| s.array.work = None);
        return Ok(None);
    }
    Ok(Some("Going over the values…".into()))
}

/// Fills in the values shown, and the heat map (of the whole slice when it's held, else of them).
fn fill() -> Result<(), String> {
    let (path, start, held) = with(|s| (s.array.path.clone(), s.array.start, s.array.held));
    let Some((h, sl, r0, c0)) = with(|s| {
        let v = &mut s.array;
        let (h, sl) = (v.header.clone()?, v.slice.clone()?);
        v.first_row = v.first_row.min(sl.rows.saturating_sub(1) / ROWS * ROWS);
        v.first_column = v.first_column.min(sl.columns.saturating_sub(1) / COLUMNS * COLUMNS);
        Some((h, sl, v.first_row, v.first_column))
    }) else {
        return Ok(());
    };
    let (rows, columns) = (ROWS.min(sl.rows - r0.min(sl.rows)), COLUMNS.min(sl.columns - c0.min(sl.columns)));
    let item = h.item as u64;
    let mut window = Vec::new();
    let mut numbers = Vec::new();
    // Values that aren't next to each other in a file that isn't held are read one by one: fewer.
    let rows = if held || sl.is_flat() { rows } else { rows.min(20) };
    for r in r0..r0 + rows {
        let mut line = Vec::new();
        let run = if held || !sl.is_flat() || h.item == 0 {
            None
        } else {
            Some(host::read_bytes(&path, start + sl.index(r, c0) * item, (columns * item) as u32)?)
        };
        for c in c0..c0 + columns {
            let i = sl.index(r, c);
            let own: Vec<u8>;
            let b: &[u8] = if let Some(run) = &run {
                let at = (c - c0) as usize * h.item;
                run.get(at..at + h.item).unwrap_or(&[])
            } else if held {
                own = with(|s| {
                    let at = i as usize * h.item;
                    s.array.data.get(at..at + h.item).unwrap_or(&[]).to_vec()
                });
                &own
            } else {
                own = host::read_bytes(&path, start + i * item, h.item as u32)?;
                &own
            };
            numbers.push(h.number(b));
            line.push(h.show(b));
        }
        window.push(line);
    }
    with(|s| {
        let v = &mut s.array;
        v.window = window;
        v.grid = if !h.is_numeric() || numbers.is_empty() {
            None
        } else if v.held {
            Some(heat(&sl, PANEL_GRID, |i| v.number(&h, i)))
        } else {
            Some(Heat { columns: columns as usize, cells: numbers })
        };
    });
    Ok(())
}

pub(crate) fn command(id: &str, arg: &str) -> Result<(), String> {
    if with(|s| s.array.work.is_some()) {
        return Ok(());
    }
    match id {
        "array-entry" => return open_entry(arg.parse().unwrap_or(0)),
        "array-move" => {
            with(|s| {
                let v = &mut s.array;
                match arg {
                    "up" => v.first_row = v.first_row.saturating_sub(ROWS),
                    "down" => v.first_row = v.first_row.saturating_add(ROWS),
                    "left" => v.first_column = v.first_column.saturating_sub(COLUMNS),
                    _ => v.first_column = v.first_column.saturating_add(COLUMNS),
                }
            });
            fill()?;
        }
        _ => {}
    }
    render();
    Ok(())
}

pub(crate) fn submitted(f: &FormValues) -> Result<(), String> {
    if with(|s| s.array.work.is_some()) {
        return Ok(());
    }
    match f.form.as_str() {
        "array-slice" => {
            let place = |id: &str| get(f, id).trim().replace(',', "").parse::<u64>().ok();
            let again = with(|s| {
                let v = &mut s.array;
                let Some(h) = v.header.clone() else { return false };
                let was = v.slice.as_ref().map_or((None, None), |s| (s.down, s.across));
                // A field that wasn't sent leaves its axis as it was.
                let axis = |id: &str, was: Option<usize>| match get(f, id) {
                    "" => was,
                    text => text.split_whitespace().nth(1).and_then(|n| n.parse().ok()),
                };
                let at = (0..h.shape.len())
                    .map(|i| {
                        place(&format!("at{i}"))
                            .unwrap_or_else(|| v.slice.as_ref().and_then(|s| s.at.get(i).copied()).unwrap_or(0))
                    })
                    .collect();
                let new = if h.shape.len() > 1 {
                    Slice::of(&h, axis("down", was.0), axis("across", was.1), at)
                } else {
                    Slice::new(&h)
                };
                let changed = v.slice.as_ref() != Some(&new);
                v.slice = Some(new);
                v.first_row = place("row").unwrap_or(v.first_row);
                v.first_column = place("column").unwrap_or(v.first_column);
                changed && v.held
            });
            if again {
                let note = start_range()?;
                if note.is_some() {
                    begin("Going over the values…");
                    return Ok(());
                }
            } else {
                // A place typed is where the window starts, not only a page's start.
                fill()?;
            }
            render();
            Ok(())
        }
        "array-save" => {
            let made = with(|s| {
                let v = &s.array;
                let (h, sl) = (v.header.as_ref()?, v.slice.as_ref()?);
                let grid = if v.held { heat(sl, PICTURE_GRID, |i| v.number(h, i)) } else { v.grid.clone()? };
                let axis = |a: Option<usize>| a.map_or("values".to_owned(), |a| format!("axis {a}"));
                let title = format!("{} {}", v.title(), sl.text());
                Some((grid.svg(&title, &axis(sl.down), &axis(sl.across)), title))
            });
            let Some((svg, title)) = made else { return Ok(()) };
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
    fn title(&self) -> String {
        let name = file_name(&self.path);
        match self.entry.and_then(|e| self.entries.get(e)) {
            Some(e) => format!("{name}: {}", e.name),
            None => name.to_owned(),
        }
    }

    pub(crate) fn render(&self, b: &mut Vec<Block>) {
        if self.path.is_empty() {
            b.push(Block::Text(
                "Open a NumPy file (.npy or .npz) to see its values, slice by slice, and a heat map of them.".into(),
            ));
            return;
        }
        if !self.entries.is_empty() {
            let buttons = self
                .entries
                .iter()
                .enumerate()
                .take(LISTED)
                .map(|(i, e)| {
                    let label = if Some(i) == self.entry { format!("▸ {}", e.name) } else { e.name.clone() };
                    button(&label, "array-entry", i.to_string())
                })
                .collect();
            b.push(bar(buttons));
            if self.entries.len() > LISTED {
                b.push(dim(format!("The first {LISTED} of {} arrays", self.entries.len())));
            }
        }
        let (Some(h), Some(sl)) = (&self.header, &self.slice) else { return };
        b.push(Block::Heading(format!("{}: {}", self.title(), h.shape_text())));
        let count = h.count().unwrap_or(0);
        b.push(dim(format!(
            "{} ({}), {} values, {}, {} order",
            h.kind_text(),
            h.dtype,
            thousands(count),
            bytes(h.bytes().unwrap_or(0)),
            if h.fortran { "Fortran" } else { "C" }
        )));
        if matches!(self.work, Some(Work::Read | Work::Unpack(..))) {
            return;
        }
        if !self.held {
            b.push(Block::Spans(vec![span(
                format!(
                    "Larger than the {} held here: only the values shown are read, and the colours are theirs",
                    bytes(MAX_HELD)
                ),
                Some(AMBER),
            )]));
        }
        if count == 0 {
            b.push(Block::Text("It holds no values.".into()));
            return;
        }
        self.slice_form(h, sl, b);
        self.summary(h, sl, b);
        self.values(h, sl, b);
        self.heat_map(h, sl, b);
    }

    fn slice_form(&self, h: &Header, sl: &Slice, b: &mut Vec<Block>) {
        let n = h.shape.len();
        let axis = |a: usize| format!("axis {a} ({})", thousands(h.shape[a]));
        let mut fields = Vec::new();
        if n > 1 {
            let mut options: Vec<String> = (0..n).map(axis).collect();
            options.push(NO_AXIS.into());
            let name = |a: Option<usize>| a.map_or(NO_AXIS.into(), axis);
            fields.push(choice("down", "Rows", name(sl.down), options.clone()));
            fields.push(choice("across", "Columns", name(sl.across), options));
            for i in (0..n).filter(|i| Some(*i) != sl.down && Some(*i) != sl.across).take(FIELDS) {
                fields.push(field(&format!("at{i}"), &axis(i), sl.at[i].to_string(), "0"));
            }
        }
        if sl.rows > ROWS {
            fields.push(field("row", "From row", self.first_row.to_string(), "0"));
        }
        if sl.columns > COLUMNS {
            fields.push(field("column", "From column", self.first_column.to_string(), "0"));
        }
        if !fields.is_empty() {
            b.push(Block::Form(Form { id: "array-slice".into(), fields, buttons: vec!["Show".into()] }));
        }
    }

    fn summary(&self, h: &Header, sl: &Slice, b: &mut Vec<Block>) {
        if !self.held || !h.is_numeric() || !self.range.done {
            return;
        }
        let r = &self.range;
        let complex = if matches!(h.values, npy::Values::Complex) { " (of their sizes)" } else { "" };
        let mut said = if r.finite == 0 {
            format!("{}: no finite values", sl.text())
        } else {
            format!(
                "{}: smallest {}, largest {}, mean {}{complex}",
                sl.text(),
                short(r.min),
                short(r.max),
                short(r.mean())
            )
        };
        if r.other > 0 {
            said.push_str(&format!(", {} not finite (NaN, infinity or NaT)", thousands(r.other)));
        }
        b.push(Block::Text(said));
    }

    fn values(&self, h: &Header, sl: &Slice, b: &mut Vec<Block>) {
        let (r0, c0) = (self.first_row, self.first_column);
        let rows = self.window.len() as u64;
        let columns = self.window.first().map_or(0, |r| r.len() as u64);
        b.push(dim(format!(
            "{}: rows {} to {} of {}, columns {} to {} of {} (counted from 0)",
            sl.text(),
            r0,
            (r0 + rows).saturating_sub(1),
            thousands(sl.rows),
            c0,
            (c0 + columns).saturating_sub(1),
            thousands(sl.columns)
        )));
        let mut buttons = Vec::new();
        if sl.rows > ROWS {
            buttons.push(button("▲ Up", "array-move", "up"));
            buttons.push(button("▼ Down", "array-move", "down"));
        }
        if sl.columns > COLUMNS {
            buttons.push(button("◀ Left", "array-move", "left"));
            buttons.push(button("▶ Right", "array-move", "right"));
        }
        if !buttons.is_empty() {
            b.push(bar(buttons));
        }
        let mut headers = vec![String::new()];
        headers.extend((c0..c0 + columns).map(|c| c.to_string()));
        let out = self
            .window
            .iter()
            .zip(r0..)
            .map(|(line, r)| std::iter::once(r.to_string()).chain(line.iter().map(|c| crate::cell(c))).collect())
            .collect();
        b.push(Block::Table(Grid { headers, rows: out }));
        // One axis: its values over it.
        if self.held && h.is_numeric() && sl.columns == 1 && sl.rows > 1 {
            let step = sl.rows.div_ceil(2000).max(1);
            let values = (0..sl.rows).step_by(step as usize).map(|r| self.number(h, sl.index(r, 0))).collect();
            b.push(Block::Plot(vec![PlotSeries { name: sl.text(), values }]));
            if step > 1 {
                b.push(dim(format!("Every {step}th value is drawn")));
            }
        }
    }

    fn heat_map(&self, h: &Header, sl: &Slice, b: &mut Vec<Block>) {
        let Some(grid) = self.grid.as_ref().filter(|_| h.is_numeric() && sl.columns > 1) else { return };
        b.push(Block::Heading("Heat map".into()));
        let rows = grid.cells.len() / grid.columns.max(1);
        if self.held && (sl.rows > rows as u64 || sl.columns > grid.columns as u64) {
            b.push(dim(format!(
                "The whole slice in {rows} by {} cells, each the average of up to 64 of the values it covers",
                grid.columns
            )));
        }
        for runs in grid.runs() {
            let spans = runs
                .into_iter()
                .map(|(n, color)| Span { text: "██".repeat(n), color: Some(color), bold: false, monospace: true })
                .collect();
            b.push(Block::Spans(spans));
        }
        let (lo, hi) = grid.range().unwrap_or((0.0, 0.0));
        let mut key = vec![span(format!("{} ", short(lo)), Some(DIM))];
        key.extend((0..12).map(|i| Span {
            text: "█".into(),
            color: Some(crate::chart::shade(f64::from(i) / 11.0)),
            bold: false,
            monospace: true,
        }));
        key.push(span(format!(" {}; grey: not a finite number", short(hi)), Some(DIM)));
        b.push(Block::Spans(key));
        b.push(crate::save_form("array-save", &format!("{}-heat", self.title())));
    }
}
