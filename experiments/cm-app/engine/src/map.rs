//! The map at the side: the whole text drawn small. What a bar is comes from `coiman_core::editor::minimap`, as in Coiman's editor.

use coiman_core::appearance::theme;
use coiman_core::editor::document::Document;
use coiman_core::editor::minimap;

use crate::number;
use crate::rows::{Row, Rows};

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
    /// What the bars were made of: the text, its tree, the theme, the rows, and which and how many are shown.
    of: Option<Of>,
}

type Of = (u64, Option<u64>, u64, u64, usize, usize, usize);

impl Map {
    /// Makes the bars of `count` rows from `first` on, each at most `columns` wide.
    pub fn show(&mut self, doc: &mut Document, rows: &mut Rows, first: usize, count: usize, columns: usize) {
        let b = &doc.buffer;
        let tree = doc.ts.as_ref().and_then(|ts| ts.tree_version());
        let of = (b.version(), tree, theme::generation(), rows.changes, first, count, columns);
        if self.of == Some(of) && !self.more {
            return;
        }
        self.of = Some(of);
        let end = first.saturating_add(count).min(rows.count());
        let places: Vec<Row> = (first..end).map(|row| rows.row(b, row)).collect();
        let lines: Vec<usize> = places.iter().map(|r| r.line).collect();
        self.more = doc.ts.as_mut().is_some_and(|ts| ts.prepare_minimap(b, &lines));
        let plain = theme::current().palette.text;
        self.bars.clear();
        for (i, r) in places.iter().enumerate() {
            let colors = doc.ts.as_ref().and_then(|ts| ts.minimap.of(r.line)).unwrap_or_default();
            let skip = r.start - b.line_start(r.line);
            minimap::bars(b.rope().slice(r.start..r.end).chars(), colors, skip, plain, columns, |start, end, color| {
                self.bars.push(Bar { row: i as i32, start: start as i32, end: end as i32, color: number(color) });
            });
        }
    }
}
