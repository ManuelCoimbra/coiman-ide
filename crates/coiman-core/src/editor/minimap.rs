//! The map beside the text: the whole file drawn small, each run of characters a bar in its color.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use ropey::Rope;

use crate::appearance::theme::Color;
use crate::editor::changed::LineChange;
use crate::language::highlight::Span;

/// How high a row of the text is in it, and how wide a column, in points.
pub const ROW: f32 = 2.0;
pub const COL: f32 = 1.0;

/// The first row that is shown (fractional): 0 while all rows fit, else moving through the file as the view scrolls, as VS
/// Code's does. `shown` rows fit, and the view is `scrolled` of at most `most` rows down.
pub fn first_row(rows: usize, shown: f32, scrolled: f32, most: f32) -> f32 {
    let rows = rows as f32;
    if rows <= shown { 0.0 } else { (scrolled / most.max(0.05)).clamp(0.0, 1.0) * (rows - shown) }
}

/// Gives each run of one color in a row, from its first column to the one after its last, as far as it is within `columns`.
/// The row starts at the character `skip` of its line, whose colors are `spans`; what has none is `plain`.
pub fn bars(
    row: impl IntoIterator<Item = char>,
    spans: &[Span],
    skip: usize,
    plain: Color,
    columns: usize,
    mut add: impl FnMut(usize, usize, Color),
) {
    if columns == 0 {
        return;
    }
    let mut spans = spans.iter();
    let (mut left, mut color) = (0, plain);
    let mut next = |count: usize| {
        let mut count = count;
        while count > left {
            count -= left;
            (left, color) = spans.next().map_or((usize::MAX, plain), |s| (s.len, s.color));
        }
        left -= count;
        color
    };
    if skip > 0 {
        next(skip);
    }
    let mut run: Option<(usize, Color)> = None;
    let mut col = 0;
    for c in row {
        let color = next(1);
        let now = (!c.is_whitespace()).then_some(color);
        if run.map(|r| r.1) != now {
            if let Some((from, color)) = run {
                add(from, col, color);
            }
            run = now.map(|color| (col, color));
        }
        col += if c == '\t' { 4 - col % 4 } else { 1 };
        if col >= columns {
            break;
        }
    }
    if let Some((from, color)) = run {
        add(from, col.min(columns), color);
    }
}

/// How long a picture waits for colors, and how many lines are done before the clock is looked at.
const WAITS: Duration = Duration::from_micros(400);
const LINES: usize = 20;
/// Colors of more lines than this aren't kept.
const KEPT: usize = 10_000;

/// The colors of the lines in the map. To find those of all lines takes a few milliseconds, so a line keeps its colors through
/// a change until it gets new ones, and a picture only waits for some of them.
#[derive(Default)]
pub struct LineColors {
    /// Each with the number of the text, tree and theme it is from.
    lines: HashMap<usize, (u64, Vec<Span>)>,
    now: u64,
    of: Option<(u64, u64, u64)>,
    rope: Option<Rope>,
}

impl LineColors {
    pub fn of(&self, line: usize) -> Option<&[Span]> {
        self.lines.get(&line).map(|l| l.1.as_slice())
    }

    /// Finds colors for `lines`, which go up, as many as there is time for: first those that have none, then those with old
    /// ones. `of` is the version of the text, that of the text its tree is from, and the theme. Says whether another picture
    /// should follow for the rest. While the tree is behind the text, old colors are left to the picture that comes with it.
    pub fn update(
        &mut self,
        of: (u64, u64, u64),
        rope: &Rope,
        lines: &[usize],
        mut find: impl FnMut(usize, usize) -> HashMap<usize, Vec<Span>>,
    ) -> bool {
        if self.of != Some(of) {
            self.of = Some(of);
            self.now += 1;
            self.follow(rope);
        }
        if self.lines.len() > KEPT {
            self.lines.retain(|line, _| lines.binary_search(line).is_ok());
        }
        let from = |known: &HashMap<usize, (u64, Vec<Span>)>, line| known.get(&line).map_or(0, |l| l.0);
        let behind = of.0 != of.1;
        let mut wanted = lines.to_vec();
        wanted.dedup();
        wanted.retain(|&line| {
            let from = from(&self.lines, line);
            from == 0 || !behind && from != self.now
        });
        let mut runs: Vec<&[usize]> = wanted.chunk_by(|a, b| b - a == 1).flat_map(|run| run.chunks(LINES)).collect();
        runs.sort_by_key(|run| run.iter().map(|&line| from(&self.lines, line)).min());
        let start = Instant::now();
        for run in runs {
            if start.elapsed() > WAITS {
                return true;
            }
            let mut found = find(run[0], run[run.len() - 1]);
            for &line in run {
                self.lines.insert(line, (self.now, found.remove(&line).unwrap_or_default()));
            }
        }
        false
    }

    /// After a change the lines keep their colors, but for those that changed.
    fn follow(&mut self, rope: &Rope) {
        let old = self.rope.replace(rope.clone());
        let Some(change) = old.map(|old| LineChange::between(&old, rope)).filter(|c| !c.same()) else { return };
        let lines = std::mem::take(&mut self.lines).into_iter();
        let kept = lines.filter_map(|(line, colors)| Some((change.line(line)?, colors)));
        self.lines = kept.filter(|(line, _)| !(change.first..=change.new_last).contains(line)).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn color(r: u8) -> Color {
        Color { r, g: 0, b: 0, a: 255 }
    }

    fn all(row: &str, spans: &[(usize, u8)], skip: usize, columns: usize) -> Vec<(usize, usize, u8)> {
        let spans: Vec<Span> = spans.iter().map(|&(len, c)| Span { len, color: color(c), italic: false }).collect();
        let mut out = Vec::new();
        bars(row.chars(), &spans, skip, color(0), columns, |a, b, c| out.push((a, b, c.r)));
        out
    }

    #[test]
    fn each_run_of_one_color_is_a_bar() {
        assert_eq!(all("fn main()", &[(2, 1), (1, 2), (4, 3), (2, 2)], 0, 80), [(0, 2, 1), (3, 7, 3), (7, 9, 2)]);
        // Two spans of one color are one bar, and what has no color is plain.
        assert_eq!(all("abcd ef", &[(1, 5), (0, 9), (1, 5)], 0, 80), [(0, 2, 5), (2, 4, 0), (5, 7, 0)]);
        assert!(all(" \t ", &[], 0, 80).is_empty() && all("", &[(3, 1)], 0, 80).is_empty());
    }

    #[test]
    fn tabs_are_wide_and_long_rows_are_cut() {
        assert_eq!(all("\ta\tb", &[], 0, 80), [(4, 5, 0), (8, 9, 0)]);
        assert_eq!(all(&"x".repeat(500), &[], 0, 80), [(0, 80, 0)]);
        assert_eq!(all("x\t\tyyyy", &[], 0, 6), [(0, 1, 0)]);
    }

    #[test]
    fn a_wrapped_row_has_the_colors_of_its_part() {
        assert_eq!(all("cd", &[(3, 1), (1, 2)], 2, 80), [(0, 1, 1), (1, 2, 2)]);
        assert_eq!(all("cd", &[(2, 1), (2, 2)], 2, 80), [(0, 2, 2)]);
    }

    #[test]
    fn lines_keep_their_colors_through_a_change() {
        let mut colors = LineColors::default();
        let text = |n: usize| Rope::from_str(&"line\n".repeat(n));
        let all: Vec<usize> = (0..100).collect();
        // Each time the colors are others, so they tell when they were found.
        let update = |colors: &mut LineColors, of, rope: &Rope, lines: &[usize], c: u8| {
            let mut asked = Vec::new();
            loop {
                let more = colors.update(of, rope, lines, |a, b| {
                    asked.extend(a..=b);
                    (a..=b).map(|l| (l, vec![Span { len: 4, color: color(c), italic: false }])).collect()
                });
                if !more {
                    break asked;
                }
            }
        };
        let found = |colors: &LineColors, line| colors.of(line).map(|s| s[0].color.r);
        assert_eq!(update(&mut colors, (1, 1, 0), &text(100), &all, 1).len(), 100);
        assert!(update(&mut colors, (1, 1, 0), &text(100), &all, 9).is_empty(), "nothing is asked twice");
        // A line more, and the tree isn't there yet: only what has no colors gets some.
        let mut rope = text(100);
        rope.insert(rope.line_to_char(10), "new\n");
        let asked = update(&mut colors, (2, 1, 0), &rope, &all, 2);
        assert!(asked.contains(&10) && asked.len() <= 2, "{asked:?}");
        assert_eq!((found(&colors, 9), found(&colors, 10), found(&colors, 50)), (Some(1), Some(2), Some(1)));
        // It is there, and then the theme is another one.
        assert_eq!(update(&mut colors, (2, 2, 0), &rope, &all, 3).len(), 100);
        assert_eq!(found(&colors, 50), Some(3));
        assert_eq!(update(&mut colors, (2, 2, 1), &rope, &all, 4).len(), 100);
        // Lines with folded ones in between are asked without those.
        let mut colors = LineColors::default();
        assert_eq!(update(&mut colors, (1, 1, 0), &text(100), &[3, 4, 4, 90], 1), [3, 4, 90]);
        assert_eq!(found(&colors, 50), None);
    }

    #[test]
    fn it_follows_the_view_once_the_file_is_too_long() {
        assert_eq!(first_row(300, 300.0, 200.0, 299.0), 0.0);
        assert_eq!(first_row(1000, 300.0, 0.0, 999.0), 0.0);
        assert_eq!(first_row(1000, 300.0, 999.0, 999.0), 700.0);
        assert!((first_row(1000, 300.0, 499.5, 999.0) - 350.0).abs() < 0.01);
        assert_eq!(first_row(1000, 300.0, 5000.0, 999.0), 700.0);
    }
}
