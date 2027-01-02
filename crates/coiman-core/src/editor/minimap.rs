//! The map beside the text: the whole file drawn small, each run of characters a bar in its color.

use crate::appearance::theme::Color;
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
    fn it_follows_the_view_once_the_file_is_too_long() {
        assert_eq!(first_row(300, 300.0, 200.0, 299.0), 0.0);
        assert_eq!(first_row(1000, 300.0, 0.0, 999.0), 0.0);
        assert_eq!(first_row(1000, 300.0, 999.0, 999.0), 700.0);
        assert!((first_row(1000, 300.0, 499.5, 999.0) - 350.0).abs() < 0.01);
        assert_eq!(first_row(1000, 300.0, 5000.0, 999.0), 700.0);
    }
}
