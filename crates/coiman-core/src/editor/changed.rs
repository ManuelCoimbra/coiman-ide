//! What is different between two texts, as one part. Texts that come from each other share most of their memory, and what is
//! shared is not compared, so this is fast for large ones too.

use ropey::Rope;

/// The bytes from `start` to `old_end` became those to `new_end`. All are at the start of a character, in both texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Changed {
    pub start: usize,
    pub old_end: usize,
    pub new_end: usize,
}

pub fn changed(old: &Rope, new: &Rope) -> Changed {
    let (old_size, new_size) = (old.len_bytes(), new.len_bytes());
    let most = old_size.min(new_size);
    let start = common(old.chunks(), new.chunks(), most, false);
    let (old_back, new_back) = (old.chunks_at_byte(old_size).0.reversed(), new.chunks_at_byte(new_size).0.reversed());
    let end = old_size - common(old_back, new_back, most - start, true);
    let start = old.char_to_byte(old.byte_to_char(start));
    let mut old_end = old.char_to_byte(old.byte_to_char(end));
    if old_end < end {
        old_end = old.char_to_byte(old.byte_to_char(end) + 1);
    }
    Changed { start, old_end, new_end: new_size - (old_size - old_end) }
}

/// How many bytes, at most `most`, are the same from the start, or with `back` from the end. Texts that come from each other
/// have most of their memory in common, and that is not compared.
fn common<'a>(a: impl Iterator<Item = &'a str>, b: impl Iterator<Item = &'a str>, most: usize, back: bool) -> usize {
    let (mut a, mut b) = (a.map(str::as_bytes), b.map(str::as_bytes));
    let (mut x, mut y): (&[u8], &[u8]) = (&[], &[]);
    let mut same = 0;
    while same < most {
        if x.is_empty() {
            let Some(next) = a.next() else { break };
            x = next;
            continue;
        }
        if y.is_empty() {
            let Some(next) = b.next() else { break };
            y = next;
            continue;
        }
        let n = x.len().min(y.len());
        let (p, q) = if back { (&x[x.len() - n..], &y[y.len() - n..]) } else { (&x[..n], &y[..n]) };
        if !std::ptr::eq(p, q) && p != q {
            same += if back {
                p.iter().rev().zip(q.iter().rev()).take_while(|(p, q)| p == q).count()
            } else {
                p.iter().zip(q).take_while(|(p, q)| p == q).count()
            };
            break;
        }
        same += n;
        (x, y) = if back { (&x[..x.len() - n], &y[..y.len() - n]) } else { (&x[n..], &y[n..]) };
    }
    same.min(most)
}

/// What is different between two texts, as one part: the lines from `first` to `old_last` became those to `new_last`.
pub struct LineChange {
    pub first: usize,
    pub old_last: usize,
    pub new_last: usize,
    /// Where the lines of the old part start now, if they are still there.
    lines: Vec<Option<usize>>,
    same: bool,
}

impl LineChange {
    pub fn between(old: &Rope, new: &Rope) -> Self {
        let Changed { start, old_end, new_end } = changed(old, new);
        let (first, old_last, new_last) =
            (old.byte_to_line(start), old.byte_to_line(old_end), new.byte_to_line(new_end));
        let same_count = old_last == new_last;
        let lines = (first..=old_last).map(|line| {
            let at = old.line_to_byte(line);
            // What is put in right before a line moves it, if that ends a line.
            if at >= old_end {
                Some(new.byte_to_line(at - old_end + new_end))
            } else {
                // With as many lines as before, each is most likely still the same one.
                (at <= start || same_count).then_some(line)
            }
        });
        Self { first, old_last, new_last, lines: lines.collect(), same: start == old_end && start == new_end }
    }

    pub fn same(&self) -> bool {
        self.same
    }

    /// Where a line is now, unless it is gone.
    pub fn line(&self, line: usize) -> Option<usize> {
        if line < self.first {
            Some(line)
        } else if line > self.old_last {
            Some(line + self.new_last - self.old_last)
        } else {
            self.lines[line - self.first]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_part_that_is_different() {
        let long = "a line of text\n".repeat(5000);
        for (old, new, wanted) in [
            ("", "", (0, 0, 0)),
            ("same", "same", (4, 4, 4)),
            ("", "new", (0, 0, 3)),
            ("one two three", "one 2 three", (4, 7, 5)),
            ("aaa", "aaaa", (3, 3, 4)),
            // These letters have their first byte, or their last one, in common.
            ("x\u{e9}y", "x\u{e8}y", (1, 3, 3)),
            ("x\u{e9}y", "x\u{129}y", (1, 3, 3)),
        ] {
            for (before, after) in [("", ""), (long.as_str(), "")] {
                let (old, new) = (format!("{before}{old}{after}"), format!("{before}{new}{after}"));
                let n = before.len();
                let found = changed(&Rope::from_str(&old), &Rope::from_str(&new));
                assert_eq!((found.start - n, found.old_end - n, found.new_end - n), wanted, "{old:.20} {new:.20}");
            }
        }
        // Copies that share their memory.
        let old = Rope::from_str(&long);
        let mut new = old.clone();
        new.insert(40_000, "\u{1f600}");
        new.remove(100..103);
        let c = changed(&old, &new);
        assert_eq!((c.start, c.old_end, c.new_end), (101, 40_000, 40_001));
        let mut again = old.clone();
        again.replace(c.start, c.old_end, &new.byte_slice(c.start..c.new_end).to_string());
        assert_eq!(again, new);
    }

    #[test]
    fn says_where_lines_are_now() {
        let change = |old: &str, new: &str| LineChange::between(&Rope::from_str(old), &Rope::from_str(new));
        let lines = |c: &LineChange, n: usize| (0..n).map(|l| c.line(l)).collect::<Vec<_>>();
        let c = change("a\nb\nc\nd\n", "a\nb\nx\ny\nc\nd\n");
        assert_eq!(lines(&c, 4), [Some(0), Some(1), Some(4), Some(5)]);
        let c = change("a\nb\nc\nd\n", "a\nd\n");
        assert_eq!((c.line(0), c.line(2), c.line(3)), (Some(0), None, Some(1)));
        let c = change("a\nb\nc", "a\nbb\nc");
        assert_eq!((lines(&c, 3), c.first, c.new_last), (vec![Some(0), Some(1), Some(2)], 1, 1));
        assert!(change("a\nb", "a\nb").same());
    }

    trait Replace {
        fn replace(&mut self, start: usize, end: usize, text: &str);
    }

    impl Replace for Rope {
        fn replace(&mut self, start: usize, end: usize, text: &str) {
            let (start, end) = (self.byte_to_char(start), self.byte_to_char(end));
            self.remove(start..end);
            self.insert(start, text);
        }
    }
}
