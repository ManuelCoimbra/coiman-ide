//! A table read from delimited text: its records, what each column holds, and rows picked by a
//! filter and put in order. Everything goes in steps, so a large file never takes one long call.
//! No host calls: tested on its own.

use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// Text read from a file at most; the rest of a larger one is left out, and said so.
pub const MAX_BYTES: u64 = 32 << 20;
pub const MAX_ROWS: usize = 1_000_000;
pub const MAX_COLS: usize = 2000;
/// Distinct values counted in one column, and in all of them together.
const MAX_DISTINCT: usize = 10_000;
const MAX_DISTINCT_ALL: usize = 400_000;
/// Characters kept of a value to sort by it, and of the smallest and largest text.
const KEY_CHARS: usize = 48;

/// What a column holds, guessed from its values.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Empty,
    Whole,
    Number,
    YesNo,
    Date,
    Text,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Empty => "empty",
            Kind::Whole => "whole number",
            Kind::Number => "number",
            Kind::YesNo => "true or false",
            Kind::Date => "date",
            Kind::Text => "text",
        }
    }

    pub fn is_number(self) -> bool {
        matches!(self, Kind::Whole | Kind::Number)
    }
}

#[derive(Default)]
pub struct Column {
    pub name: String,
    pub missing: u64,
    present: u64,
    whole: u64,
    numbers: u64,
    bools: u64,
    dates: u64,
    pub min: f64,
    pub max: f64,
    pub mean: f64,
    squares: f64,
    /// The smallest and largest as text (dates are in order that way too).
    pub low: Option<String>,
    pub high: Option<String>,
    /// Hash of a value → how many times, and a row that has it.
    distinct: HashMap<u64, (u32, u32)>,
    pub distinct_full: bool,
}

impl Column {
    pub fn kind(&self) -> Kind {
        if self.present == 0 {
            Kind::Empty
        } else if self.whole == self.present {
            Kind::Whole
        } else if self.numbers == self.present {
            Kind::Number
        } else if self.bools == self.present {
            Kind::YesNo
        } else if self.dates == self.present {
            Kind::Date
        } else {
            Kind::Text
        }
    }

    pub fn present(&self) -> u64 {
        self.present
    }

    pub fn distinct(&self) -> usize {
        self.distinct.len()
    }

    /// The sample standard deviation of its numbers.
    pub fn deviation(&self) -> Option<f64> {
        (self.numbers > 1).then(|| (self.squares / (self.numbers - 1) as f64).sqrt())
    }

    /// Its most common values: how many times, and a row that has it.
    pub fn common(&self, n: usize) -> Vec<(u32, u32)> {
        let mut all: Vec<(u32, u32)> = self.distinct.values().copied().collect();
        all.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        all.truncate(n);
        all
    }

    fn add(&mut self, value: &str, row: u32, cap: usize, comma: bool) {
        if is_missing(value) {
            self.missing += 1;
            return;
        }
        self.present += 1;
        if let Some(x) = number(value, comma) {
            if is_whole(value) {
                self.whole += 1;
            }
            (self.min, self.max) = if self.numbers == 0 { (x, x) } else { (self.min.min(x), self.max.max(x)) };
            self.numbers += 1;
            let delta = x - self.mean;
            self.mean += delta / self.numbers as f64;
            self.squares += delta * (x - self.mean);
        } else if date(value).is_some() {
            self.dates += 1;
        } else if value.eq_ignore_ascii_case("true") || value.eq_ignore_ascii_case("false") {
            self.bools += 1;
        }
        if self.low.as_deref().is_none_or(|l| value < l) {
            self.low = Some(cut(value));
        }
        if self.high.as_deref().is_none_or(|h| value > h) {
            self.high = Some(cut(value));
        }
        let mut h = DefaultHasher::new();
        value.hash(&mut h);
        let key = h.finish();
        if let Some(d) = self.distinct.get_mut(&key) {
            d.0 += 1;
        } else if self.distinct.len() < cap {
            self.distinct.insert(key, (1, row));
        } else {
            self.distinct_full = true;
        }
    }
}

fn cut(s: &str) -> String {
    s.chars().take(KEY_CHARS).collect()
}

pub fn is_missing(s: &str) -> bool {
    let s = s.trim();
    s.is_empty()
        || (s.len() <= 4
            && ["na", "n/a", "#n/a", "nan", "null", "none", "nat", "<na>"].iter().any(|m| s.eq_ignore_ascii_case(m)))
}

/// A number as data files write them. `comma` is for files where a comma is the decimal mark.
pub fn number(s: &str, comma: bool) -> Option<f64> {
    let s = s.trim();
    let b = s.as_bytes();
    if b.is_empty() || b.len() > 40 || !b.iter().any(u8::is_ascii_digit) {
        return None;
    }
    // Not `inf`, hexadecimal, or a code with zeros in front ("007").
    let plain = |c: &u8| c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.' | b'e' | b'E') || (comma && *c == b',');
    if !b.iter().all(plain) {
        return None;
    }
    let digits = s.trim_start_matches(['+', '-']).as_bytes();
    if digits.len() > 1 && digits[0] == b'0' && digits[1].is_ascii_digit() {
        return None;
    }
    let x: f64 = if comma && s.contains(',') { s.replace(',', ".").parse().ok()? } else { s.parse().ok()? };
    x.is_finite().then_some(x)
}

fn is_whole(s: &str) -> bool {
    let s = s.trim().trim_start_matches(['+', '-']);
    s.len() <= 18 && s.bytes().all(|c| c.is_ascii_digit())
}

/// Days from 1970-01-01 to a date of the calendar in use now.
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// The date `days` after 1970-01-01.
pub fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

/// Seconds since 1970 of an ISO date (`2026-11-29`, with a time after `T` or a space).
pub fn date(s: &str) -> Option<f64> {
    let s = s.trim();
    let b = s.as_bytes();
    if !(10..=35).contains(&b.len()) || b[4] != b[7] || !matches!(b[4], b'-' | b'/') {
        return None;
    }
    let part = |at: std::ops::Range<usize>| -> Option<i64> {
        let p = b.get(at)?;
        p.iter().all(u8::is_ascii_digit).then(|| p.iter().fold(0, |n, c| n * 10 + i64::from(c - b'0')))
    };
    let (y, m, d) = (part(0..4)?, part(5..7)?, part(8..10)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let mut out = days(y, m, d) as f64 * 86_400.0;
    if b.len() > 10 {
        if !matches!(b[10], b' ' | b'T') {
            return None;
        }
        let (h, min) = (part(11..13)?, part(14..16)?);
        if b.get(13) != Some(&b':') || h > 23 || min > 59 {
            return None;
        }
        out += (h * 3600 + min * 60) as f64;
        if b.get(16) == Some(&b':') {
            out += part(17..19)? as f64;
        }
    }
    Some(out)
}

/// `seconds` since 1970 as a date, with the time when it isn't midnight.
pub fn date_text(seconds: f64) -> String {
    if !seconds.is_finite() || seconds.abs() > 8e12 {
        return String::new();
    }
    let s = seconds.floor() as i64;
    let (y, m, d) = civil(s.div_euclid(86_400));
    let t = s.rem_euclid(86_400);
    if t == 0 {
        format!("{y:04}-{m:02}-{d:02}")
    } else if t % 60 == 0 {
        format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", t / 3600, t / 60 % 60)
    } else {
        format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    }
}

/// Whether the first record names the columns.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Header {
    #[default]
    Guess,
    Yes,
    No,
}

/// One record from `at`: calls `each` with every field (a column past `MAX_COLS` is dropped), and
/// returns where the next record starts and whether a quote never closed.
fn record<'a>(text: &'a [u8], at: usize, delim: u8, mut each: impl FnMut(usize, Cow<'a, [u8]>)) -> (usize, bool) {
    let mut pos = at;
    let mut col = 0;
    loop {
        let mut unclosed = false;
        let field: Cow<'a, [u8]>;
        if text.get(pos) == Some(&b'"') {
            // Copied only when there is something to undo in it.
            let mut own: Option<Vec<u8>> = None;
            let mut i = pos + 1;
            let mut from = i;
            let mut open = true;
            let mut end = text.len();
            while i < text.len() {
                let c = text[i];
                if open && c == b'"' {
                    if text.get(i + 1) == Some(&b'"') {
                        own.get_or_insert_default().extend_from_slice(&text[from..=i]);
                        i += 2;
                        from = i;
                        continue;
                    }
                    open = false;
                    if text.get(i + 1).is_none_or(|n| *n == delim || *n == b'\n' || *n == b'\r') {
                        end = i;
                    } else {
                        // Text after the closing quote: kept, as spreadsheets do.
                        own.get_or_insert_default().extend_from_slice(&text[from..i]);
                        from = i + 1;
                    }
                } else if !open && (c == delim || c == b'\n' || c == b'\r') {
                    break;
                }
                i += 1;
            }
            unclosed = open;
            let end = end.min(i).max(from);
            field = match own {
                Some(mut v) => {
                    v.extend_from_slice(&text[from..end]);
                    Cow::Owned(v)
                }
                None => Cow::Borrowed(&text[from..end]),
            };
            pos = i;
        } else {
            let len = text[pos..].iter().position(|c| *c == delim || *c == b'\n' || *c == b'\r');
            let end = len.map_or(text.len(), |n| pos + n);
            field = Cow::Borrowed(&text[pos..end]);
            pos = end;
        }
        if col < MAX_COLS {
            each(col, field);
        }
        col += 1;
        match text.get(pos) {
            Some(c) if *c == delim => pos += 1,
            Some(b'\r') => return (pos + 1 + usize::from(text.get(pos + 1) == Some(&b'\n')), unclosed),
            Some(_) => return (pos + 1, unclosed),
            None => return (pos, unclosed),
        }
    }
}

fn utf8(b: Cow<'_, [u8]>) -> Cow<'_, str> {
    match b {
        Cow::Borrowed(b) => String::from_utf8_lossy(b),
        Cow::Owned(v) => Cow::Owned(String::from_utf8_lossy(&v).into_owned()),
    }
}

/// The delimiter that splits the first records into the same number of fields, most often.
pub fn guess_delimiter(text: &[u8]) -> u8 {
    let mut best = (0usize, 0usize, b',');
    let head = &text[..text.len().min(64 << 10)];
    for d in *b",;\t|" {
        let (mut pos, mut first, mut same) = (0, 0, 0);
        for n in 0..20 {
            if pos >= head.len() {
                break;
            }
            let mut fields = 0;
            pos = record(head, pos, d, |_, _| fields += 1).0;
            if n == 0 {
                first = fields;
            }
            same += usize::from(fields == first);
        }
        if first > 1 && (same, first) > (best.0, best.1) {
            best = (same, first, d);
        }
    }
    best.2
}

#[derive(Default)]
pub struct Table {
    text: Vec<u8>,
    pub delim: u8,
    pub has_header: bool,
    pub columns: Vec<Column>,
    /// Where each record starts.
    rows: Vec<u32>,
    pos: usize,
    /// Records with another number of fields than the first.
    pub uneven: u64,
    pub unclosed: bool,
    /// There was more: text past the limit, or rows past it.
    pub cut: bool,
    cap: usize,
    done: bool,
}

impl Table {
    /// Finds the delimiter and the columns. `complete` is false when `text` is only the start of
    /// the file: its last, broken record is left out. `delim` when the delimiter is known.
    pub fn new(mut text: Vec<u8>, header: Header, delim: Option<u8>, complete: bool) -> Result<Table, String> {
        if text.starts_with(&[0xFF, 0xFE]) || text.starts_with(&[0xFE, 0xFF]) {
            return Err("The file is UTF-16 text: save it as UTF-8 to see it here".into());
        }
        if text.starts_with(&[0xEF, 0xBB, 0xBF]) {
            text.drain(..3);
        }
        if text[..text.len().min(4096)].contains(&0) {
            return Err("This isn't a text table".into());
        }
        if !complete && let Some(end) = text.iter().rposition(|c| *c == b'\n') {
            text.truncate(end + 1);
        }
        if text.is_empty() {
            return Err("The file is empty".into());
        }
        let delim = delim.unwrap_or_else(|| guess_delimiter(&text));
        let mut first: Vec<String> = Vec::new();
        let next = record(&text, 0, delim, |_, f| first.push(utf8(f).trim().chars().take(80).collect())).0;
        let comma = delim == b';';
        let has_header = match header {
            Header::Yes => true,
            Header::No => false,
            Header::Guess => {
                let mut names: Vec<&String> = first.iter().collect();
                names.sort();
                names.dedup();
                let named = |f: &String| !is_missing(f) && number(f, comma).is_none() && date(f).is_none();
                // The first may be empty: pandas leaves its index's that way.
                let allowed = usize::from(first.len() > 1 && first[0].is_empty());
                names.len() == first.len() && first.iter().filter(|f| !named(f)).count() <= allowed
            }
        };
        let columns: Vec<Column> = first
            .into_iter()
            .enumerate()
            .map(|(i, f)| Column {
                name: if has_header && !f.is_empty() { f } else { format!("Column {}", i + 1) },
                ..Column::default()
            })
            .collect();
        let cap = MAX_DISTINCT.min(MAX_DISTINCT_ALL / columns.len().max(1));
        let pos = if has_header { next } else { 0 };
        Ok(Table { text, delim, has_header, columns, pos, cut: !complete, cap, ..Table::default() })
    }

    /// A comma is the decimal mark.
    pub fn comma(&self) -> bool {
        self.delim == b';'
    }

    /// Reads on for about `bytes` of text. True when it has all been read.
    pub fn step(&mut self, bytes: usize) -> bool {
        let stop = self.pos.saturating_add(bytes);
        let comma = self.comma();
        while !self.done && self.pos < stop {
            if self.pos >= self.text.len() {
                break;
            }
            if self.rows.len() >= MAX_ROWS {
                (self.done, self.cut) = (true, true);
                break;
            }
            // An empty line isn't a record, unless there is one column.
            let at = self.pos;
            if matches!(self.text[at], b'\n' | b'\r') && self.columns.len() > 1 {
                self.pos += 1;
                continue;
            }
            let row = self.rows.len() as u32;
            let (columns, cap) = (&mut self.columns, self.cap);
            let mut fields = 0;
            let (next, unclosed) = record(&self.text, at, self.delim, |c, f| {
                fields += 1;
                if let Some(column) = columns.get_mut(c) {
                    column.add(utf8(f).trim(), row, cap, comma);
                }
            });
            for column in columns.iter_mut().skip(fields) {
                column.missing += 1;
            }
            self.uneven += u64::from(fields != columns.len());
            self.unclosed |= unclosed;
            self.rows.push(at as u32);
            self.pos = next;
        }
        self.done |= self.pos >= self.text.len();
        self.done
    }

    /// How much has been read, 0 to 1.
    pub fn progress(&self) -> f64 {
        self.pos as f64 / self.text.len().max(1) as f64
    }

    pub fn count(&self) -> usize {
        self.rows.len()
    }

    /// The fields of a row, as many as there are columns.
    pub fn row(&self, i: u32) -> Vec<Cow<'_, str>> {
        let mut out = Vec::new();
        if let Some(at) = self.rows.get(i as usize) {
            record(&self.text, *at as usize, self.delim, |_, f| out.push(utf8(f)));
        }
        out.resize(self.columns.len(), Cow::Borrowed(""));
        out
    }

    pub fn cell(&self, i: u32, col: usize) -> Cow<'_, str> {
        let mut out = Cow::Borrowed("");
        if let Some(at) = self.rows.get(i as usize) {
            record(&self.text, *at as usize, self.delim, |c, f| {
                if c == col {
                    out = utf8(f);
                }
            });
        }
        out
    }

    /// The 1-based line of the file a row starts on.
    pub fn line(&self, i: u32) -> u32 {
        let at = self.rows.get(i as usize).map_or(0, |r| *r as usize);
        self.text[..at].iter().filter(|c| **c == b'\n').count() as u32 + 1
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Op {
    Contains,
    Equals,
    Differs,
    Less,
    AtMost,
    More,
    AtLeast,
    Missing,
    Present,
}

pub const OPS: [(Op, &str); 9] = [
    (Op::Contains, "contains"),
    (Op::Equals, "is"),
    (Op::Differs, "is not"),
    (Op::Less, "less than"),
    (Op::AtMost, "at most"),
    (Op::More, "more than"),
    (Op::AtLeast, "at least"),
    (Op::Missing, "is missing"),
    (Op::Present, "is not missing"),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Filter {
    /// None for any column.
    pub column: Option<usize>,
    pub op: Op,
    pub value: String,
}

impl Filter {
    fn holds(&self, cell: &str, comma: bool) -> bool {
        use std::cmp::Ordering::{Equal, Greater, Less};
        let cell = cell.trim();
        match self.op {
            Op::Missing => return is_missing(cell),
            Op::Present => return !is_missing(cell),
            Op::Contains => return cell.to_lowercase().contains(&self.value.to_lowercase()),
            _ => {}
        }
        let want = self.value.trim();
        let order = match (number(cell, comma), number(want, comma)) {
            (Some(a), Some(b)) => a.partial_cmp(&b),
            _ if matches!(self.op, Op::Equals | Op::Differs) => Some(cell.to_lowercase().cmp(&want.to_lowercase())),
            // A missing value is neither less nor more.
            _ if is_missing(cell) => None,
            (None, None) => Some(cell.to_lowercase().cmp(&want.to_lowercase())),
            _ => None,
        };
        match self.op {
            Op::Equals => order == Some(Equal),
            Op::Differs => order != Some(Equal),
            Op::Less => order == Some(Less),
            Op::AtMost => matches!(order, Some(Less | Equal)),
            Op::More => order == Some(Greater),
            Op::AtLeast => matches!(order, Some(Greater | Equal)),
            _ => false,
        }
    }

    pub fn matches(&self, t: &Table, row: u32) -> bool {
        match self.column {
            Some(c) => self.holds(&t.cell(row, c), t.comma()),
            None => t.row(row).iter().any(|f| self.holds(f, t.comma())),
        }
    }
}

/// What a row is put in order by.
#[derive(Clone, PartialEq, Debug)]
enum Key {
    Number(f64),
    Text(Box<str>),
    Missing,
}

fn compare(a: &Key, b: &Key, down: bool) -> std::cmp::Ordering {
    use std::cmp::Ordering::{Equal, Greater, Less};
    let o = match (a, b) {
        // Missing values last, whichever way.
        (Key::Missing, Key::Missing) => return Equal,
        (Key::Missing, _) => return Greater,
        (_, Key::Missing) => return Less,
        (Key::Number(a), Key::Number(b)) => a.total_cmp(b),
        (Key::Number(_), Key::Text(_)) => Less,
        (Key::Text(_), Key::Number(_)) => Greater,
        (Key::Text(a), Key::Text(b)) => a.cmp(b),
    };
    if down { o.reverse() } else { o }
}

/// Picks rows by a filter and puts them in order, in steps.
pub struct View {
    filter: Option<Filter>,
    /// The column, and whether largest first.
    sort: Option<(usize, bool)>,
    at: u32,
    picked: Vec<u32>,
    /// Sorted runs of rows, and how far each has been merged.
    runs: Vec<Vec<(Key, u32)>>,
    heads: Vec<usize>,
    run: Vec<(Key, u32)>,
    out: Vec<u32>,
}

const RUN: usize = 20_000;

impl View {
    pub fn new(filter: Option<Filter>, sort: Option<(usize, bool)>) -> View {
        View { filter, sort, at: 0, picked: vec![], runs: vec![], heads: vec![], run: vec![], out: vec![] }
    }

    /// Goes on over about `n` rows; the rows in order, when done.
    pub fn step(&mut self, t: &Table, n: u32) -> Option<Vec<u32>> {
        let total = t.count() as u32;
        if self.at < total {
            let to = self.at.saturating_add(n).min(total);
            for row in self.at..to {
                if self.filter.as_ref().is_some_and(|f| !f.matches(t, row)) {
                    continue;
                }
                let Some((col, _)) = self.sort else {
                    self.picked.push(row);
                    continue;
                };
                let cell = t.cell(row, col);
                let key = if is_missing(&cell) {
                    Key::Missing
                } else if let Some(x) = number(&cell, t.comma()) {
                    Key::Number(x)
                } else {
                    Key::Text(cell.trim().chars().take(KEY_CHARS).collect::<String>().to_lowercase().into())
                };
                self.run.push((key, row));
            }
            self.at = to;
            if self.run.len() >= RUN || (to == total && !self.run.is_empty()) {
                let down = self.sort.is_some_and(|s| s.1);
                let mut run = std::mem::take(&mut self.run);
                run.sort_by(|a, b| compare(&a.0, &b.0, down).then(a.1.cmp(&b.1)));
                self.runs.push(run);
                self.heads.push(0);
            }
            return None;
        }
        let Some((_, down)) = self.sort else { return Some(std::mem::take(&mut self.picked)) };
        for _ in 0..n {
            let mut best: Option<usize> = None;
            for (i, run) in self.runs.iter().enumerate() {
                let Some(head) = run.get(self.heads[i]) else { continue };
                let first = best.is_none_or(|b| {
                    let other = &self.runs[b][self.heads[b]];
                    compare(&head.0, &other.0, down).then(head.1.cmp(&other.1)).is_lt()
                });
                if first {
                    best = Some(i);
                }
            }
            let Some(b) = best else { return Some(std::mem::take(&mut self.out)) };
            self.out.push(self.runs[b][self.heads[b]].1);
            self.heads[b] += 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_with(text: &str, h: Header) -> Table {
        let mut t = Table::new(text.as_bytes().to_vec(), h, None, true).unwrap();
        while !t.step(16) {}
        t
    }

    fn read(text: &str) -> Table {
        read_with(text, Header::Guess)
    }

    fn rows(t: &Table, f: Option<Filter>, s: Option<(usize, bool)>) -> Vec<u32> {
        let mut v = View::new(f, s);
        loop {
            if let Some(r) = v.step(t, 2) {
                return r;
            }
        }
    }

    #[test]
    fn types_counts_and_ranges() {
        let t =
            read("id,price,when,ok,note\n1,2.5,2026-01-02,true,a\n2,,2026-01-01,False,b\n3,4.5,2026-03-01,true,NA\n");
        assert!(t.has_header);
        let kinds: Vec<Kind> = t.columns.iter().map(Column::kind).collect();
        assert_eq!(kinds, [Kind::Whole, Kind::Number, Kind::Date, Kind::YesNo, Kind::Text]);
        let p = &t.columns[1];
        assert_eq!((p.missing, p.present(), p.min, p.max, p.mean), (1, 2, 2.5, 4.5, 3.5));
        assert!((p.deviation().unwrap() - std::f64::consts::SQRT_2).abs() < 1e-12);
        assert_eq!(t.columns[2].low.as_deref(), Some("2026-01-01"));
        assert_eq!((t.columns[3].distinct(), t.columns[4].missing), (2, 1));
        assert_eq!(t.columns[3].common(1), [(2, 0)]);
    }

    #[test]
    fn quotes_lines_and_uneven_rows() {
        let t = read("a,b\r\n\"x, \"\"y\"\"\",\"two\nlines\"\r\n\r\n\"q\"z,1,extra\n3");
        assert_eq!(t.count(), 3);
        assert_eq!(t.row(0), ["x, \"y\"", "two\nlines"]);
        assert_eq!(t.row(1), ["qz", "1"]);
        assert_eq!(t.row(2), ["3", ""]);
        assert_eq!(t.uneven, 2);
        assert_eq!(t.line(1), 5);
        assert!(!t.unclosed);
        let t = read("a,b\n\"never,1\n2,3\n");
        assert!(t.unclosed);
        assert_eq!(t.count(), 1);
    }

    #[test]
    fn delimiters_and_headers() {
        assert_eq!(guess_delimiter(b"a;b;c\n1,5;2;3\n"), b';');
        assert_eq!(guess_delimiter(b"a\tb\n1,2\t3\n"), b'\t');
        assert_eq!(guess_delimiter(b"one\ntwo\n"), b',');
        let t = read("a;b\n1,5;2\n2,5;3\n");
        assert_eq!((t.columns[0].kind(), t.columns[0].mean), (Kind::Number, 2.0));
        assert!(!read("1,2\n3,4\n").has_header);
        assert!(read(",x\n0,1\n").has_header, "pandas' index column has no name");
        assert_eq!(read_with("1,2\n3,4\n", Header::Yes).columns[0].name, "1");
        assert_eq!(read_with("a,b\n3,4\n", Header::No).count(), 2);
    }

    #[test]
    fn numbers_and_dates() {
        assert_eq!(number("-1.5e3", false), Some(-1500.0));
        for s in ["007", "inf", "0x10", "1,5", "", "-", "1.2.3", "1e999"] {
            assert_eq!(number(s, false), None, "{s}");
        }
        assert_eq!(number("0.5", false), Some(0.5));
        assert_eq!(date("1970-01-02"), Some(86_400.0));
        assert_eq!(date_text(date("2026-11-29T13:05:09Z").unwrap()), "2026-11-29 13:05:09");
        assert_eq!(date("2026-13-01"), None);
        assert_eq!(date("2026-1é-01"), None);
        for d in [-800_000, -1, 0, 59, 60, 20_000, 1_000_000] {
            let (y, m, day) = civil(d);
            assert_eq!(days(y, m, day), d);
        }
    }

    #[test]
    fn filter_and_sort() {
        let t = read("name,n\nbob,10\nAnn,9\ncid,\nann,100\n");
        let f = |column, op, value: &str| Some(Filter { column, op, value: value.into() });
        assert_eq!(rows(&t, f(Some(0), Op::Equals, "ann"), None), [1, 3]);
        assert_eq!(rows(&t, f(None, Op::Contains, "b"), None), [0]);
        assert_eq!(rows(&t, f(Some(1), Op::AtLeast, "10"), None), [0, 3]);
        assert_eq!(rows(&t, f(Some(1), Op::Missing, ""), None), [2]);
        assert_eq!(rows(&t, None, Some((1, false))), [1, 0, 3, 2]);
        assert_eq!(rows(&t, None, Some((1, true))), [3, 0, 1, 2]);
        assert_eq!(rows(&t, None, Some((0, false))), [1, 3, 0, 2]);
        assert_eq!(rows(&t, f(Some(1), Op::Less, "50"), Some((1, true))), [0, 1]);
    }

    #[test]
    fn sorting_many_rows_in_runs() {
        let mut text = String::from("a,b\n");
        for i in 0..50_000u32 {
            text.push_str(&format!("{},x\n", u64::from(i) * 7919 % 50_000));
        }
        let mut t = Table::new(text.into_bytes(), Header::Guess, None, true).unwrap();
        while !t.step(1 << 20) {}
        let mut v = View::new(None, Some((0, false)));
        let out = loop {
            if let Some(r) = v.step(&t, 10_000) {
                break r;
            }
        };
        assert_eq!(out.len(), 50_000);
        for (n, row) in out.iter().enumerate() {
            assert_eq!(t.cell(*row, 0), n.to_string());
        }
    }

    #[test]
    fn hostile_text_stays_bounded() {
        // A header of nothing but delimiters, distinct values past the limit, and no text at all.
        let t = read(&format!("{}\n1\n", ",".repeat(100_000)));
        assert_eq!(t.columns.len(), MAX_COLS);
        let many: String = (0..30_000).map(|i| format!("v{i},1\n")).collect();
        let mut t = Table::new(format!("a,b\n{many}").into_bytes(), Header::Guess, None, true).unwrap();
        while !t.step(1 << 20) {}
        assert_eq!(t.columns[0].distinct(), MAX_DISTINCT);
        assert!(t.columns[0].distinct_full);
        assert!(Table::new(vec![], Header::Guess, None, true).is_err());
        assert!(Table::new(vec![b'a', 0, b'b'], Header::Guess, None, true).is_err());
        assert!(Table::new(vec![0xFF, 0xFE, b'a', 0], Header::Guess, None, true).is_err());
        // Every short run of these bytes is read to its end.
        let set = [b'"', b',', b'\n', b'\r', b'a', 0xFF];
        for n in 0..6usize.pow(5) {
            let mut k = n;
            let bytes: Vec<u8> = (0..5)
                .map(|_| {
                    let b = set[k % 6];
                    k /= 6;
                    b
                })
                .collect();
            let mut t = Table::new(bytes, Header::Guess, None, true).unwrap();
            let mut steps = 0;
            while !t.step(1) {
                steps += 1;
                assert!(steps < 100);
            }
            for r in 0..t.count() as u32 {
                assert_eq!(t.row(r).len(), t.columns.len());
            }
        }
        // Only the start of a file: the broken last record is dropped.
        let mut t = Table::new(b"a,b\n1,2\n3".to_vec(), Header::Guess, None, false).unwrap();
        while !t.step(16) {}
        assert_eq!((t.count(), t.cut), (1, true));
    }
}
