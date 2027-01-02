//! The map at the side: the whole text drawn small. What a bar is comes from `coiman_core::editor::minimap`, as in Coiman's editor.
//! That one asks for the colors of all lines in the map after each change, which takes a few milliseconds, and far longer with
//! folded parts in between. Here a line keeps its colors until it gets new ones, and a picture only waits for some of them.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use coiman_core::appearance::theme;
use coiman_core::editor::document::Document;
use coiman_core::editor::minimap;
use coiman_core::language::highlight::Span as Colored;
use ropey::Rope;

use crate::rows::{Change, Row, Rows};
use crate::{COLORED, number};

/// How long a picture waits for colors, and how many lines are done before the clock is looked at.
const WAITS: Duration = Duration::from_micros(400);
const LINES: usize = 20;

/// A run of letters of one color. `row` counts from the first one that is shown.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub row: i32,
    pub start: i32,
    pub end: i32,
    pub color: u32,
}

#[derive(Default)]
pub struct Map {
    pub bars: Vec<Bar>,
    /// Some lines have old colors, or none yet.
    pub more: bool,
    /// What the bars were made of: the text, its tree, the rows, and which and how many are shown.
    of: Option<Of>,
    /// The colors of lines, each with the number of the text and tree that they are from.
    colors: HashMap<usize, (u64, Vec<Colored>)>,
    now: u64,
    rope: Option<Rope>,
}

type Of = (u64, Option<u64>, u64, usize, usize, usize);

impl Map {
    /// Makes the bars of `count` rows from `first` on, each at most `columns` wide.
    pub fn show(&mut self, doc: &mut Document, rows: &mut Rows, first: usize, count: usize, columns: usize) {
        let b = &doc.buffer;
        let tree = doc.ts.as_ref().and_then(|ts| ts.tree_version());
        let of = (b.version(), tree, rows.changes, first, count, columns);
        if self.of == Some(of) && !self.more {
            return;
        }
        if self.of.is_none_or(|old| (old.0, old.1) != (of.0, of.1)) {
            self.follow(b.rope());
        }
        // A letter does not wait for the colors of lines that have some. They come with the pictures after it.
        let typed = self.of.is_some_and(|old| old.0 != of.0);
        self.of = Some(of);
        let end = first.saturating_add(count).min(rows.count());
        let places: Vec<Row> = (first..end).map(|row| rows.row(b, row)).collect();
        self.color(doc, &places, typed);
        let b = &doc.buffer;
        let plain = theme::current().palette.text;
        self.bars.clear();
        for (i, r) in places.iter().enumerate() {
            let colors = self.colors.get(&r.line).map_or(&[][..], |c| &c.1);
            let skip = r.start - b.line_start(r.line);
            minimap::bars(b.rope().slice(r.start..r.end).chars(), colors, skip, plain, columns, |start, end, color| {
                self.bars.push(Bar { row: i as i32, start: start as i32, end: end as i32, color: number(color) });
            });
        }
    }

    /// After a change the lines keep their colors, but for those that changed.
    fn follow(&mut self, rope: &Rope) {
        self.now += 1;
        let old = self.rope.replace(rope.clone());
        let Some(change) = old.map(|old| Change::between(&old, rope)).filter(|c| !c.same()) else { return };
        let colors = std::mem::take(&mut self.colors).into_iter();
        let kept = colors.filter_map(|(line, colors)| Some((change.line(line)?, colors)));
        self.colors = kept.filter(|(line, _)| !(change.first..=change.new_last).contains(line)).collect();
    }

    /// Finds colors that are missing or, unless `only_new`, old, as many as there is time for. Those that wait the longest are first.
    fn color(&mut self, doc: &mut Document, places: &[Row], only_new: bool) {
        self.more = false;
        let (Some(ts), b) = (&mut doc.ts, &doc.buffer) else { return };
        if ts.tree_version().is_none() {
            return;
        }
        if self.colors.len() > COLORED {
            self.colors.clear();
        }
        let of = |colors: &HashMap<usize, (u64, Vec<Colored>)>, line| colors.get(&line).map_or(0, |c| c.0);
        let mut lines: Vec<usize> = places.iter().map(|r| r.line).collect();
        lines.dedup();
        lines.retain(|&line| of(&self.colors, line) != self.now);
        let runs = lines.chunk_by(|a, b| b - a == 1).flat_map(|run| run.chunks(LINES));
        let mut runs: Vec<&[usize]> = runs.collect();
        runs.sort_by_key(|run| run.iter().map(|&line| of(&self.colors, line)).min());
        let start = Instant::now();
        for run in runs {
            if start.elapsed() > WAITS || only_new && run.iter().all(|&line| of(&self.colors, line) > 0) {
                self.more = true;
                break;
            }
            ts.prepare_minimap(b, run[0], run[run.len() - 1]);
            for &line in run {
                self.colors.insert(line, (self.now, ts.minimap_lines.remove(&line).unwrap_or_default()));
            }
        }
    }
}
