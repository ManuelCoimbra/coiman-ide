//! A chart of chosen columns, gathered from a table's rows in steps. No host calls: tested on
//! its own.

use std::collections::HashMap;

use crate::chart::{Chart, Marks, Scale, range};
use crate::table::{Table, date, is_missing, number};

/// Points drawn at most: evenly spaced rows of more.
pub const MAX_POINTS: usize = 3000;
/// Bars drawn at most, and groups counted to choose them from.
pub const MAX_BARS: usize = 40;
const MAX_GROUPS: usize = 10_000;
const MAX_NAME: usize = 60;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Shape {
    #[default]
    Line,
    Bar,
    Scatter,
    Histogram,
}

pub const SHAPES: [(Shape, &str); 4] =
    [(Shape::Line, "Line"), (Shape::Bar, "Bar"), (Shape::Scatter, "Scatter"), (Shape::Histogram, "Histogram")];

/// What a bar shows of its rows.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Of {
    #[default]
    Count,
    Sum,
    Mean,
    Least,
    Most,
}

pub const OFS: [(Of, &str); 5] =
    [(Of::Count, "count"), (Of::Sum, "sum"), (Of::Mean, "mean"), (Of::Least, "smallest"), (Of::Most, "largest")];

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Spec {
    pub shape: Shape,
    /// None for the row's number.
    pub x: Option<usize>,
    /// Up to three columns (one for a bar or histogram).
    pub y: Vec<usize>,
    pub of: Of,
    pub bins: usize,
    /// Only where X (a histogram's value) is from and up to these.
    pub from: Option<f64>,
    pub to: Option<f64>,
}

#[derive(Default)]
struct Group {
    rows: u64,
    sum: f64,
    n: u64,
    least: f64,
    most: f64,
    first: usize,
}

/// Gathers what a chart draws.
pub struct Gather {
    spec: Spec,
    at: usize,
    step: usize,
    dates: bool,
    x: Vec<f64>,
    y: Vec<Vec<f64>>,
    groups: HashMap<String, Group>,
    /// Rows left out: X or Y isn't a number.
    skipped: u64,
    more_groups: bool,
}

/// A chart, its values as a table, and what to say about it.
pub struct Ready {
    pub chart: Chart,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub notes: Vec<String>,
}

fn value(cell: &str, comma: bool) -> f64 {
    number(cell, comma).or_else(|| date(cell)).unwrap_or(f64::NAN)
}

impl Gather {
    pub fn new(t: &Table, spec: Spec, rows: usize) -> Result<Gather, String> {
        let known = |c: &usize| *c < t.columns.len();
        if !spec.x.iter().chain(&spec.y).all(known) {
            return Err("That column isn't there any more".into());
        }
        if spec.y.is_empty() && !(spec.shape == Shape::Bar && spec.of == Of::Count) {
            return Err("Choose a Y column".into());
        }
        if spec.x.is_none() && matches!(spec.shape, Shape::Bar) {
            return Err("Choose an X column: each of its values is a bar".into());
        }
        for c in &spec.y {
            let column = &t.columns[*c];
            if !column.kind().is_number() && !(spec.shape == Shape::Bar && spec.of == Of::Count) {
                return Err(format!(
                    "{} isn't a column of numbers ({}); a Bar of its counts shows it",
                    column.name,
                    column.kind().name()
                ));
            }
        }
        let kind = spec.x.map(|c| t.columns[c].kind());
        let dates = kind == Some(crate::table::Kind::Date);
        if spec.shape != Shape::Bar && spec.shape != Shape::Histogram && !dates && kind.is_some_and(|k| !k.is_number())
        {
            return Err(format!(
                "X must be numbers or dates: {} holds {}",
                spec.x.map(|c| t.columns[c].name.as_str()).unwrap_or_default(),
                kind.map(|k| k.name()).unwrap_or_default()
            ));
        }
        let thin = matches!(spec.shape, Shape::Line | Shape::Scatter);
        // A range is chosen first, so there every row counts.
        let step = if thin && spec.from.is_none() && spec.to.is_none() { rows.div_ceil(MAX_POINTS).max(1) } else { 1 };
        let y = vec![Vec::new(); spec.y.len()];
        Ok(Gather { spec, at: 0, step, dates, x: vec![], y, groups: HashMap::new(), skipped: 0, more_groups: false })
    }

    fn inside(&self, x: f64) -> bool {
        self.spec.from.is_none_or(|f| x >= f) && self.spec.to.is_none_or(|t| x <= t)
    }

    /// Goes on over about `n` of `rows`. True when done.
    pub fn step(&mut self, t: &Table, rows: &[u32], n: usize) -> bool {
        let comma = t.comma();
        for _ in 0..n {
            let Some(row) = rows.get(self.at).copied() else { return true };
            match self.spec.shape {
                Shape::Histogram => {
                    let v = value(&t.cell(row, self.spec.y[0]), comma);
                    if v.is_finite() && self.inside(v) {
                        self.y[0].push(v);
                    } else if !v.is_finite() {
                        self.skipped += 1;
                    }
                }
                Shape::Bar => {
                    let cells = t.row(row);
                    let name = self.spec.x.and_then(|c| cells.get(c)).map_or("", |c| c.trim());
                    let name: String =
                        if is_missing(name) { "(missing)".into() } else { name.chars().take(MAX_NAME).collect() };
                    let v = self.spec.y.first().map_or(f64::NAN, |c| value(&cells[*c], comma));
                    let first = self.groups.len();
                    if first >= MAX_GROUPS && !self.groups.contains_key(&name) {
                        self.more_groups = true;
                    } else {
                        let g = self.groups.entry(name).or_insert_with(|| Group { first, ..Group::default() });
                        g.rows += 1;
                        if v.is_finite() {
                            (g.least, g.most) = if g.n == 0 { (v, v) } else { (g.least.min(v), g.most.max(v)) };
                            g.sum += v;
                            g.n += 1;
                        }
                    }
                }
                Shape::Line | Shape::Scatter => {
                    let cells = t.row(row);
                    let x = self.spec.x.map_or((self.at + 1) as f64, |c| value(&cells[c], comma));
                    if !x.is_finite() {
                        self.skipped += 1;
                    } else if self.inside(x) {
                        self.x.push(x);
                        let mut any = false;
                        for (i, c) in self.spec.y.iter().enumerate() {
                            let v = value(&cells[*c], comma);
                            any |= v.is_finite();
                            self.y[i].push(v);
                        }
                        self.skipped += u64::from(!any);
                    }
                }
            }
            self.at += self.step;
        }
        self.at >= rows.len()
    }

    pub fn finish(mut self, t: &Table, title: &str) -> Ready {
        let name = |c: usize| t.columns[c].name.clone();
        let x_name = self.spec.x.map_or("Row".to_owned(), name);
        let mut notes = Vec::new();
        if self.step > 1 {
            notes.push(format!("Every {}th row is drawn: there are more than {MAX_POINTS}", self.step));
        }
        if self.skipped > 0 {
            let what = if self.spec.shape == Shape::Histogram { "a number" } else { "a number (or a date)" };
            notes.push(format!("{} rows aren't drawn: no value that is {what}", self.skipped));
        }
        match self.spec.shape {
            Shape::Line | Shape::Scatter => {
                // A range kept every row: thinned only now.
                let thin = self.x.len().div_ceil(MAX_POINTS).max(1);
                if thin > 1 {
                    notes.push(format!("Every {thin}th point is drawn: there are more than {MAX_POINTS}"));
                }
                let scale = if self.dates { Scale::Date } else { Scale::Number };
                let series: Vec<(String, Vec<(f64, f64)>)> = self
                    .spec
                    .y
                    .iter()
                    .zip(&self.y)
                    .map(|(c, ys)| (name(*c), self.x.iter().copied().zip(ys.iter().copied()).step_by(thin).collect()))
                    .collect();
                let rows = (0..self.x.len().div_ceil(thin).min(500))
                    .map(|i| {
                        let at = |s: &(String, Vec<(f64, f64)>)| s.1.get(i).map_or(f64::NAN, |p| p.1);
                        let x = self.x.get(i * thin).copied().unwrap_or(f64::NAN);
                        let mut row = vec![scale.show(x)];
                        row.extend(series.iter().map(|s| full(at(s))));
                        row
                    })
                    .collect();
                let mut headers = vec![x_name.clone()];
                headers.extend(series.iter().map(|s| s.0.clone()));
                let y_name = if series.len() == 1 { series[0].0.clone() } else { String::new() };
                let marks = if self.spec.shape == Shape::Line { Marks::Lines } else { Marks::Points };
                let chart = Chart { title: title.into(), x_name, y_name, scale, marks, series };
                Ready { chart, headers, rows, notes }
            }
            Shape::Bar => {
                let of = self.spec.of;
                let measure = |g: &Group| match of {
                    Of::Count => g.rows as f64,
                    _ if g.n == 0 => f64::NAN,
                    Of::Sum => g.sum,
                    Of::Mean => g.sum / g.n as f64,
                    Of::Least => g.least,
                    Of::Most => g.most,
                };
                let mut all: Vec<(String, Group)> = std::mem::take(&mut self.groups).into_iter().collect();
                let total = all.len();
                if total > MAX_BARS {
                    let rank = |g: &Group| {
                        let m = measure(g);
                        if m.is_finite() { m } else { f64::NEG_INFINITY }
                    };
                    all.sort_by(|a, b| rank(&b.1).total_cmp(&rank(&a.1)).then(a.1.first.cmp(&b.1.first)));
                    all.truncate(MAX_BARS);
                    let at_least = if self.more_groups { "more than " } else { "" };
                    notes.push(format!("The {MAX_BARS} largest of {at_least}{total} groups"));
                } else {
                    all.sort_by_key(|g| g.1.first);
                }
                let what = match self.spec.y.first() {
                    Some(c) if of != Of::Count => {
                        let of = OFS.iter().find(|o| o.0 == of).map_or("", |o| o.1);
                        format!("{} ({of})", name(*c))
                    }
                    _ => "Rows".to_owned(),
                };
                let points = all.iter().enumerate().map(|(i, g)| (i as f64, measure(&g.1))).collect();
                let rows = all.iter().map(|(n, g)| vec![n.clone(), full(measure(g)), g.rows.to_string()]).collect();
                let names = all.into_iter().map(|g| g.0).collect();
                let headers = vec![x_name.clone(), what.clone(), "Rows".into()];
                let series = vec![(what.clone(), points)];
                let marks = Marks::Bars(names);
                let chart = Chart { title: title.into(), x_name, y_name: what, scale: Scale::Number, marks, series };
                Ready { chart, headers, rows, notes }
            }
            Shape::Histogram => {
                let c = self.spec.y[0];
                let values = std::mem::take(&mut self.y[0]);
                let (lo, hi) = range(values.iter().copied()).unwrap_or((0.0, 0.0));
                let bins = if hi > lo { self.spec.bins.clamp(1, 200) } else { 1 };
                // Halved first: the ends may be as far apart as numbers go.
                let width = if hi > lo { ((hi / 2.0 - lo / 2.0) / bins as f64) * 2.0 } else { 1.0 };
                let mut counts = vec![0u64; bins];
                for v in &values {
                    let i = ((v / 2.0 - lo / 2.0) / (width / 2.0)) as usize;
                    counts[i.min(bins - 1)] += 1;
                }
                let edge = |i: usize| lo + width * i as f64;
                let points: Vec<(f64, f64)> = if values.is_empty() {
                    vec![]
                } else {
                    counts.iter().enumerate().map(|(i, n)| (edge(i), *n as f64)).collect()
                };
                let rows = points
                    .iter()
                    .enumerate()
                    .map(|(i, p)| vec![full(p.0), full(edge(i + 1)), counts[i].to_string()])
                    .collect();
                let series = vec![(name(c), points)];
                let headers = vec!["From".into(), "To".into(), "Rows".into()];
                let chart = Chart {
                    title: title.into(),
                    x_name: name(c),
                    y_name: "Rows".into(),
                    scale: Scale::Number,
                    marks: Marks::Histogram(width),
                    series,
                };
                Ready { chart, headers, rows, notes }
            }
        }
    }
}

/// A number with all its digits; nothing for what isn't one.
fn full(x: f64) -> String {
    if x.is_finite() { format!("{x}") } else { String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::Header;

    fn table(text: &str) -> Table {
        let mut t = Table::new(text.as_bytes().to_vec(), Header::Guess, None, true).unwrap();
        while !t.step(1 << 20) {}
        t
    }

    fn make(t: &Table, spec: Spec) -> Result<Ready, String> {
        let rows: Vec<u32> = (0..t.count() as u32).collect();
        let mut g = Gather::new(t, spec, rows.len())?;
        while !g.step(t, &rows, 3) {}
        Ok(g.finish(t, "t"))
    }

    const TEXT: &str = "day,kind,n,m\n2026-01-01,a,1,10\n2026-01-02,b,2,\n2026-01-03,a,4,30\n2026-01-04,,8,40\n";

    #[test]
    fn lines_and_points() {
        let t = table(TEXT);
        let r = make(&t, Spec { x: Some(0), y: vec![2, 3], ..Spec::default() }).unwrap();
        assert_eq!(
            (r.chart.scale, r.chart.series.len(), r.rows[1].as_slice()),
            (Scale::Date, 2, &["2026-01-02".to_owned(), "2".into(), String::new()][..])
        );
        assert!(r.chart.svg().contains("2026-01-0"));
        let r = make(&t, Spec { y: vec![2], from: Some(2.0), to: Some(3.0), ..Spec::default() }).unwrap();
        assert_eq!(r.chart.series[0].1, [(2.0, 2.0), (3.0, 4.0)]);
        let s = Spec { shape: Shape::Scatter, x: Some(2), y: vec![3], ..Spec::default() };
        let r = make(&t, s).unwrap();
        assert!(r.notes[0].starts_with("1 rows aren't drawn"), "{:?}", r.notes);
        assert!(make(&t, Spec { x: Some(1), y: vec![2], ..Spec::default() }).err().unwrap().contains("X must be"));
        assert!(make(&t, Spec { x: Some(0), y: vec![1], ..Spec::default() }).err().unwrap().contains("numbers"));
        assert!(make(&t, Spec::default()).is_err());
        assert!(make(&t, Spec { y: vec![9], ..Spec::default() }).is_err());
    }

    #[test]
    fn bars() {
        let t = table(TEXT);
        let s = Spec { shape: Shape::Bar, x: Some(1), ..Spec::default() };
        let r = make(&t, s.clone()).unwrap();
        assert_eq!(r.rows, [["a", "2", "2"], ["b", "1", "1"], ["(missing)", "1", "1"]]);
        let r = make(&t, Spec { y: vec![2], of: Of::Mean, ..s.clone() }).unwrap();
        assert_eq!(r.rows[0], ["a", "2.5", "2"]);
        let r = make(&t, Spec { y: vec![3], of: Of::Most, ..s }).unwrap();
        assert_eq!(r.rows[1], ["b", "", "1"], "nothing but missing values");
        let many: String = (0..12_000).map(|i| format!("g{i},{i}\n")).collect();
        let t = table(&format!("g,v\n{many}"));
        let s = Spec { shape: Shape::Bar, x: Some(0), y: vec![1], of: Of::Sum, ..Spec::default() };
        let r = make(&t, s).unwrap();
        assert_eq!((r.rows.len(), r.notes[0].as_str()), (MAX_BARS, "The 40 largest of more than 10000 groups"));
    }

    #[test]
    fn histograms() {
        let t = table("v,w\n1,x\n2,x\n2.5,x\n9,x\n,x\n");
        let s = Spec { shape: Shape::Histogram, y: vec![0], bins: 4, ..Spec::default() };
        let r = make(&t, s.clone()).unwrap();
        assert_eq!(r.rows, [["1", "3", "3"], ["3", "5", "0"], ["5", "7", "0"], ["7", "9", "1"]]);
        let r = make(&t, Spec { to: Some(2.0), ..s.clone() }).unwrap();
        assert_eq!(r.rows.iter().map(|r| r[2].as_str()).collect::<Vec<_>>(), ["1", "0", "0", "1"]);
        assert!(make(&t, Spec { from: Some(100.0), ..s }).unwrap().rows.is_empty());
        let same = table("v,w\n3,x\n3,x\n");
        let r = make(&same, Spec { shape: Shape::Histogram, y: vec![0], bins: 9, ..Spec::default() }).unwrap();
        assert_eq!(r.rows, [["3", "4", "2"]]);
        let far = table("v,w\n-1.7e308,x\n1.7e308,x\n0,x\n");
        let r = make(&far, Spec { shape: Shape::Histogram, y: vec![0], bins: 2, ..Spec::default() }).unwrap();
        assert_eq!(r.rows.iter().map(|r| r[2].as_str()).collect::<Vec<_>>(), ["1", "2"]);
    }

    #[test]
    fn many_rows_are_thinned() {
        let many: String = (0..10_000).map(|i| format!("{i},{i}\n")).collect();
        let t = table(&format!("a,b\n{many}"));
        let r = make(&t, Spec { x: Some(0), y: vec![1], ..Spec::default() }).unwrap();
        assert!(r.chart.series[0].1.len() <= MAX_POINTS && r.notes[0].contains("Every 4th row"));
        let r = make(&t, Spec { x: Some(0), y: vec![1], from: Some(0.0), ..Spec::default() }).unwrap();
        assert!(r.chart.series[0].1.len() <= MAX_POINTS && r.notes[0].contains("Every 4th point"));
    }
}
