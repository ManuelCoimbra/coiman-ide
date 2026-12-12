//! Where each character of an editor row with right-to-left letters was drawn. Columns go from
//! the left; Hebrew or Arabic letters don't, so cursors, selections and clicks on such a row go
//! by the letters as drawn instead.

use egui::Galley;

/// One character as drawn: its sides, and whether it is read from the right.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Letter {
    left: f32,
    right: f32,
    rtl: bool,
}

/// A row's characters, in reading order.
#[derive(Clone, Debug, Default)]
pub struct BidiRow {
    letters: Vec<Letter>,
    /// The same, from left to right.
    from_left: Vec<usize>,
    /// Whether the row as a whole is read from the right: nothing in it reads from the left.
    rtl: bool,
}

/// Whether a row with this text needs one of these at all.
pub fn has_rtl(text: impl IntoIterator<Item = char>) -> bool {
    text.into_iter().any(|c| matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x1_0800..=0x1_0FFF | 0x1_E800..=0x1_EFFF))
}

/// Whether text reads from the right, by its first letter that has a direction (the rule every
/// editor and browser follows). `None` when none has: digits, signs.
pub fn first_direction(text: &str) -> Option<bool> {
    use unicode_bidi::BidiClass::{AL, L, R};
    text.chars().find_map(|c| match unicode_bidi::bidi_class(c) {
        L => Some(false),
        R | AL => Some(true),
        _ => None,
    })
}

impl BidiRow {
    /// `chars` are the row's characters with how many glyphs each was drawn as (a tab is drawn
    /// as spaces). `None` when the drawn row has something else in it, as inlay hints.
    pub fn new(chars: &[(char, usize)], galley: &Galley) -> Option<Self> {
        let [row] = galley.rows.as_slice() else { return None };
        if chars.iter().map(|c| c.1).sum::<usize>() != row.glyphs.len() {
            return None;
        }
        let mut glyphs = row.glyphs.iter();
        let sides = chars.iter().map(|&(_, count)| {
            let (mut left, mut right) = (f32::INFINITY, f32::NEG_INFINITY);
            for g in glyphs.by_ref().take(count) {
                left = left.min(row.pos.x + g.pos.x);
                right = right.max(row.pos.x + g.pos.x + g.advance_width);
            }
            (left, right)
        });
        let sides: Vec<_> = sides.collect();
        let text: String = chars.iter().map(|c| c.0).collect();
        Some(Self::from_sides(&text, &sides))
    }

    fn from_sides(text: &str, sides: &[(f32, f32)]) -> Self {
        // Code reads from the left, as its rows are laid out (`left_to_right`).
        let info = unicode_bidi::BidiInfo::new(text, Some(unicode_bidi::Level::ltr()));
        let letters: Vec<Letter> = text
            .char_indices()
            .zip(sides)
            .map(|((byte, _), &(left, right))| Letter { left, right, rtl: info.levels[byte].is_rtl() })
            .collect();
        let mut from_left: Vec<usize> = (0..letters.len()).collect();
        from_left.sort_by(|&a, &b| letters[a].left.total_cmp(&letters[b].left));
        // Nothing but right-to-left letters: the line starts at the right.
        let rtl = !letters.is_empty() && letters.iter().all(|l| l.rtl);
        Self { letters, from_left, rtl }
    }

    /// Where a cursor before character `i` goes; at the end of the row, after the last one.
    pub fn cursor(&self, i: usize) -> f32 {
        match (self.letters.get(i), self.letters.last()) {
            (Some(at), _) => {
                if at.rtl {
                    at.right
                } else {
                    at.left
                }
            }
            (None, Some(last)) => {
                if last.rtl {
                    last.left
                } else {
                    last.right
                }
            }
            (None, None) => 0.0,
        }
    }

    /// The stretches characters `a..b` cover, from the left: more than one where the directions
    /// meet.
    pub fn spans(&self, a: usize, b: usize) -> Vec<(f32, f32)> {
        let mut out: Vec<(f32, f32)> = Vec::new();
        let mut going_on = false;
        for &i in &self.from_left {
            let inside = (a..b).contains(&i);
            if inside {
                let letter = self.letters[i];
                match out.last_mut().filter(|_| going_on) {
                    Some(last) => last.1 = last.1.max(letter.right),
                    None => out.push((letter.left, letter.right)),
                }
            }
            going_on = inside;
        }
        out
    }

    /// The right side of what is drawn.
    pub fn right(&self) -> f32 {
        self.letters.iter().fold(0.0, |right, l| right.max(l.right))
    }

    /// The cursor position nearest `x`.
    pub fn at(&self, x: f32) -> usize {
        let (Some(&first), Some(&last)) = (self.from_left.first(), self.from_left.last()) else { return 0 };
        let end = self.letters.len();
        // Past either side: the start or the end of the line, by which way it is read.
        if x <= self.letters[first].left {
            return if self.rtl { end } else { 0 };
        }
        if x >= self.letters[last].right {
            return if self.rtl { 0 } else { end };
        }
        let i = self.from_left.iter().copied().take_while(|&i| self.letters[i].left <= x).last().unwrap_or(first);
        let letter = self.letters[i];
        let left_half = x < (letter.left + letter.right) / 2.0;
        if left_half == letter.rtl { i + 1 } else { i }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "ab " then three Hebrew letters, drawn 10 wide: a b _ ג ב א
    fn mixed() -> BidiRow {
        let sides = [(0.0, 10.0), (10.0, 20.0), (20.0, 30.0), (50.0, 60.0), (40.0, 50.0), (30.0, 40.0)];
        BidiRow::from_sides("ab אבג", &sides)
    }

    #[test]
    fn cursors_sit_where_the_next_letter_starts() {
        let row = mixed();
        assert_eq!([0, 1, 2].map(|i| row.cursor(i)), [0.0, 10.0, 20.0]);
        // Before the first Hebrew letter: its right side. After the last: its left side.
        assert_eq!([3, 4, 5, 6].map(|i| row.cursor(i)), [60.0, 50.0, 40.0, 30.0]);
        assert_eq!(BidiRow::default().cursor(0), 0.0);
    }

    #[test]
    fn a_selection_over_both_directions_is_in_pieces() {
        let row = mixed();
        assert_eq!(row.spans(0, 6), [(0.0, 60.0)]);
        // "b" and the space, and the first Hebrew letter, which is at the far right.
        assert_eq!(row.spans(1, 4), [(10.0, 30.0), (50.0, 60.0)]);
        assert_eq!(row.spans(4, 6), [(30.0, 50.0)]);
        assert!(row.spans(2, 2).is_empty());
    }

    #[test]
    fn a_click_finds_the_letter_under_it() {
        let row = mixed();
        assert_eq!([2.0, 8.0].map(|x| row.at(x)), [0, 1]);
        // The right half of a Hebrew letter is before it, the left half after it.
        assert_eq!([57.0, 52.0, 37.0, 32.0].map(|x| row.at(x)), [3, 4, 5, 6]);
        assert_eq!([-5.0, 99.0].map(|x| row.at(x)), [0, 6]);
        // A line that starts in Hebrew starts at the right.
        let hebrew = BidiRow::from_sides("אב", &[(10.0, 20.0), (0.0, 10.0)]);
        assert_eq!([-5.0, 99.0].map(|x| hebrew.at(x)), [2, 0]);
        // A comment in Hebrew starts with its `//`, at the left.
        let comment = BidiRow::from_sides("//אב", &[(0.0, 10.0), (10.0, 20.0), (30.0, 40.0), (20.0, 30.0)]);
        assert_eq!([-5.0, 2.0, 99.0].map(|x| comment.at(x)), [0, 0, 4]);
        assert_eq!([0, 1, 2].map(|i| comment.cursor(i)), [0.0, 10.0, 40.0]);
    }

    #[test]
    fn a_drawn_row_gives_its_letters() {
        let ctx = egui::Context::default();
        let mut galley = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            galley = Some(ui.painter().layout_no_wrap(
                "  ab".to_owned(),
                egui::FontId::monospace(14.0),
                egui::Color32::WHITE,
            ));
        });
        out.textures_delta.clear();
        let galley = galley.unwrap();
        // A tab drawn as two spaces, then two letters.
        let row = BidiRow::new(&[('\t', 2), ('a', 1), ('b', 1)], &galley).unwrap();
        assert_eq!(row.cursor(0), 0.0);
        // Glyphs sit on whole pixels, so a cell can be a pixel wider than the next.
        let at = [1, 2, 3].map(|i| row.cursor(i));
        assert!((at[0] - 2.0 * (at[1] - at[0])).abs() <= 2.0, "{at:?}");
        assert!(BidiRow::new(&[('a', 1)], &galley).is_none(), "something else is drawn in the row");
        assert_eq!(["1. שלום", "ab א", "12 - 3"].map(first_direction), [Some(true), Some(false), None]);
        assert!(has_rtl("ab א".chars()) && has_rtl("سلام".chars()) && !has_rtl("ação 世界".chars()));
    }
}
