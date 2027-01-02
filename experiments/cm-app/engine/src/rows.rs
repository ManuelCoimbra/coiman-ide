//! What a window shows of a text when long lines are wrapped and parts are folded: the rows. The rules are those of Coiman's
//! editor (`editor_view.rs`). That one goes through the whole text again after a change; here only the lines that changed are
//! wrapped again, which is what keeps a key fast in a long text.

use std::collections::{BTreeSet, HashMap};

use coiman_core::editor::buffer::{Buffer, Selection, char_width, tab_width, visual_width};
use coiman_core::editor::changed::{Changed, changed};
use coiman_core::editor::structure::FoldRange;
use ropey::{Rope, RopeSlice};

/// What a command does with the parts that can be folded. The numbers are the same in `src/engine.cm`.
pub mod fold {
    /// The innermost part around the cursor.
    pub const FOLD: i32 = 0;
    pub const UNFOLD: i32 = 1;
    pub const TOGGLE: i32 = 2;
    pub const ALL: i32 = 3;
    pub const NONE: i32 = 4;
    /// The part that starts in the given line.
    pub const LINE: i32 = 5;
}

/// One row: a line, or a piece of one that is wrapped. `start` and `end` are places in the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub line: usize,
    pub start: usize,
    pub end: usize,
    pub first: bool,
    pub last: bool,
    /// The columns that are left empty before it.
    pub hang: usize,
}

pub struct Rows {
    /// The text that all below is about.
    rope: Rope,
    version: u64,
    /// How many columns a row has, if lines are wrapped.
    cols: Option<usize>,
    /// How many rows each line takes. Empty if lines are not wrapped.
    counts: Vec<u32>,
    /// The first row of each line, and how many there are. Empty if each line is a row.
    first: Vec<u32>,
    /// The parts that can be folded, by their first line, and those that are.
    folds: Vec<FoldRange>,
    folded: BTreeSet<usize>,
    /// Whether `folds` comes from the text as it is, and not from one before the last changes.
    pub known: bool,
    /// What is not seen: first and last lines.
    hidden: Vec<(usize, usize)>,
    /// Where the rows of some lines start, as it takes a while to find out for very long ones.
    starts: HashMap<usize, Vec<usize>>,
    /// Is another number once lines have other rows.
    pub changes: u64,
}

impl Rows {
    pub fn new(b: &Buffer) -> Self {
        Self {
            rope: b.rope().clone(),
            version: b.version(),
            cols: None,
            counts: Vec::new(),
            first: Vec::new(),
            folds: Vec::new(),
            folded: BTreeSet::new(),
            known: false,
            hidden: Vec::new(),
            starts: HashMap::new(),
            changes: 0,
        }
    }

    /// Lets lines go on in the next row after `cols` columns, or not at all.
    pub fn wrap(&mut self, cols: Option<usize>) {
        let cols = cols.map(|c| c.max(2));
        if cols == self.cols {
            return;
        }
        self.cols = cols;
        self.starts.clear();
        self.counts = match cols {
            Some(cols) => self.rope.lines().map(|line| count(line, cols)).collect(),
            None => Vec::new(),
        };
        self.number();
    }

    /// Takes the text as it is now. Has to be called after each change, before anything else here.
    pub fn update(&mut self, b: &Buffer) {
        if self.version == b.version() {
            return;
        }
        let new = b.rope();
        let change = Change::between(&self.rope, new);
        self.version = b.version();
        self.known = false;
        if change.first == change.old_last && change.first == change.new_last {
            return self.update_line(change.first, new);
        }
        self.starts.clear();
        if let Some(cols) = self.cols {
            let again = (change.first..=change.new_last).map(|line| count(new.line(line), cols));
            self.counts.splice(change.first..=change.old_last, again);
            if self.counts.len() != new.len_lines() {
                self.counts = new.lines().map(|line| count(line, cols)).collect();
            }
        }
        self.folds = change.folds(&self.folds);
        self.folded = self.folded.iter().filter_map(|&line| change.line(line)).collect();
        self.rope = new.clone();
        self.number();
    }

    /// Most keys change a single line. What is folded stays as it is then, and most often the rows too.
    fn update_line(&mut self, line: usize, new: &Rope) {
        self.rope = new.clone();
        self.starts.remove(&line);
        let Some(cols) = self.cols else { return };
        let count = count(new.line(line), cols);
        if std::mem::replace(&mut self.counts[line], count) != count {
            self.number();
        }
    }

    /// Takes the parts that can be folded, found in `of`, which can be an older text.
    pub fn take_folds(&mut self, folds: &[FoldRange], of: &Rope) {
        let change = Change::between(of, &self.rope);
        self.known = change.same();
        self.folds = change.folds(folds);
        if self.known {
            let there = |line: &usize| self.folds.binary_search_by_key(line, |f| f.start).is_ok();
            self.folded.retain(there);
        }
        self.number();
    }

    /// Finds out again what is not seen, and which rows the lines have.
    fn number(&mut self) {
        self.changes += 1;
        self.hidden.clear();
        for f in self.folded.iter().filter_map(|line| self.fold_at(*line)).collect::<Vec<_>>() {
            let (from, to) = (f.start + 1, f.end.min(self.rope.len_lines() - 1));
            match self.hidden.last_mut() {
                Some(last) if from <= last.1 + 1 => last.1 = last.1.max(to),
                _ if from <= to => self.hidden.push((from, to)),
                _ => {}
            }
        }
        self.first.clear();
        if self.cols.is_none() && self.hidden.is_empty() {
            return;
        }
        let lines = self.rope.len_lines();
        self.first.reserve(lines + 1);
        let (mut row, mut hidden) = (0, self.hidden.iter().peekable());
        let mut line = 0;
        while line < lines {
            if let Some((_, to)) = hidden.next_if(|h| h.0 == line) {
                self.first.extend(std::iter::repeat_n(row, to + 1 - line));
                line = to + 1;
                continue;
            }
            let end = hidden.peek().map_or(lines, |h| h.0);
            for at in line..end {
                self.first.push(row);
                row += self.counts.get(at).copied().unwrap_or(1);
            }
            line = end;
        }
        self.first.push(row);
    }

    #[cfg(test)]
    pub fn columns(&self) -> Option<usize> {
        self.cols
    }

    pub fn count(&self) -> usize {
        self.first.last().map_or(self.rope.len_lines(), |n| *n as usize)
    }

    fn fold_at(&self, line: usize) -> Option<FoldRange> {
        self.folds.binary_search_by_key(&line, |f| f.start).ok().map(|i| self.folds[i])
    }

    pub fn can_fold(&self, line: usize) -> bool {
        self.fold_at(line).is_some()
    }

    pub fn is_folded(&self, line: usize) -> bool {
        self.folded.contains(&line)
    }

    fn hidden_around(&self, line: usize) -> Option<(usize, usize)> {
        let at = self.hidden.partition_point(|h| h.1 < line);
        self.hidden.get(at).copied().filter(|h| h.0 <= line)
    }

    /// Where the rows of a line start, in characters from its start.
    fn starts(&mut self, line: usize) -> &[usize] {
        // Enough for a window and what is around it.
        if self.starts.len() > 400 {
            self.starts.clear();
        }
        let (rope, cols) = (&self.rope, self.cols);
        self.starts.entry(line).or_insert_with(|| match cols {
            Some(cols) => pieces(rope.line(line), cols),
            None => vec![0],
        })
    }

    pub fn row(&mut self, b: &Buffer, row: usize) -> Row {
        let row = row.min(self.count() - 1);
        let line = if self.first.is_empty() {
            row
        } else {
            self.first.partition_point(|&r| r as usize <= row).saturating_sub(1).min(b.len_lines() - 1)
        };
        let (from, to) = (b.line_start(line), b.line_end(line));
        let Some(cols) = self.cols else { return Row { line, start: from, end: to, first: true, last: true, hang: 0 } };
        let piece = row - self.first[line] as usize;
        let starts = self.starts(line);
        let piece = piece.min(starts.len() - 1);
        let (start, next) = (from + starts[piece], starts.get(piece + 1).map(|s| from + s));
        let hang = if piece == 0 { 0 } else { hang(b.rope().slice(from..start), cols) };
        Row { line, start, end: next.unwrap_or(to), first: piece == 0, last: next.is_none(), hang }
    }

    /// The row of a place in the text. What is folded is in the row that stands for it.
    pub fn row_of(&mut self, b: &Buffer, pos: usize) -> usize {
        let mut line = b.char_to_line(pos);
        let mut col = pos - b.line_start(line);
        if let Some((from, _)) = self.hidden_around(line) {
            (line, col) = (from - 1, 0);
        }
        if self.first.is_empty() {
            return line;
        }
        let piece = if self.cols.is_some() { self.starts(line).partition_point(|&s| s <= col) - 1 } else { 0 };
        self.first[line] as usize + piece
    }

    /// Moves the cursors by rows. They stay in the column that they had in their row.
    pub fn move_by(&mut self, b: &mut Buffer, rows: isize, extend: bool) {
        if self.first.is_empty() {
            return b.move_vertical(rows, extend);
        }
        let (primary, all) = (b.primary(), b.selections().to_vec());
        let moved = all.iter().map(|s| {
            let now = self.row_of(b, s.head);
            let row = self.row(b, now);
            let goal = s
                .goal
                .unwrap_or_else(|| row.hang + visual_width(b.rope().slice(row.start..s.head.max(row.start)).chars()));
            let head = match now.checked_add_signed(rows) {
                None => 0,
                Some(to) if to >= self.count() => b.len_chars(),
                Some(to) => {
                    let row = self.row(b, to);
                    // The end of a piece is the start of the next one, so the cursor stops before it.
                    let end = if row.last { row.end } else { (row.end - 1).max(row.start) };
                    let goal = goal.saturating_sub(row.hang);
                    let (mut col, mut at) = (0, end);
                    for (i, c) in b.rope().slice(row.start..end).chars().enumerate() {
                        let w = char_width(c, col);
                        if goal < col + w {
                            at = row.start + i + usize::from(w > 1 && (goal - col) * 2 >= w);
                            break;
                        }
                        col += w;
                    }
                    at
                }
            };
            Selection { anchor: if extend { s.anchor } else { head }, head, goal: Some(goal) }
        });
        let moved: Vec<Selection> = moved.collect();
        let at = all.iter().position(|s| *s == primary).unwrap_or(0);
        b.set_selections(moved, at);
    }

    /// Opens what a cursor is in, so that it is seen.
    pub fn open_at_cursors(&mut self, b: &Buffer) {
        if self.hidden.is_empty() {
            return;
        }
        let mut any = false;
        for s in b.selections() {
            let line = b.char_to_line(s.head);
            if self.hidden_around(line).is_some() {
                let folds = &self.folds;
                let around = |start: &usize| {
                    folds
                        .binary_search_by_key(start, |f| f.start)
                        .is_ok_and(|i| folds[i].start < line && line <= folds[i].end)
                };
                self.folded.retain(|start| !around(start));
                any = true;
            }
        }
        if any {
            self.number();
        }
    }

    /// Folds or opens parts.
    pub fn fold(&mut self, b: &mut Buffer, what: i32, line: usize) {
        let cursor = b.char_to_line(b.primary().head);
        // Those around the cursor, the innermost last. The line that closes one is in it too.
        let around: Vec<usize> = self
            .folds
            .iter()
            .take_while(|f| f.start <= cursor)
            .filter(|f| cursor <= f.end + 1)
            .map(|f| f.start)
            .collect();
        match what {
            fold::FOLD => {
                if let Some(start) = around.iter().rev().find(|s| !self.folded.contains(s)) {
                    self.folded.insert(*start);
                }
            }
            fold::UNFOLD => {
                if let Some(start) = around.iter().rev().find(|s| self.folded.contains(s)) {
                    self.folded.remove(start);
                }
            }
            fold::TOGGLE => {
                if let Some(start) = around.last() {
                    self.flip(*start);
                }
            }
            fold::ALL => self.folded = self.folds.iter().map(|f| f.start).collect(),
            fold::NONE => self.folded.clear(),
            fold::LINE if self.can_fold(line) => self.flip(line),
            _ => {}
        }
        self.number();
        // A cursor in what was folded goes to the end of the line that is still there.
        let primary = b.primary();
        let out = |pos: usize| self.hidden_around(b.char_to_line(pos)).map(|(from, _)| b.line_end(from - 1));
        let all: Vec<Selection> = b.selections().iter().map(|s| out(s.head).map_or(*s, Selection::cursor)).collect();
        if all != b.selections() {
            let at = b.selections().iter().position(|s| *s == primary).unwrap_or(0);
            b.set_selections(all, at);
        }
    }

    fn flip(&mut self, line: usize) {
        if !self.folded.remove(&line) {
            self.folded.insert(line);
        }
    }

    /// How many lines are not seen.
    pub fn unseen(&self) -> usize {
        self.hidden.iter().map(|h| h.1 + 1 - h.0).sum()
    }
}

/// The columns before the further rows of a line, which start below its first letter. At most two fifths of the width.
fn hang(line: RopeSlice, cols: usize) -> usize {
    visual_width(line.chars().take_while(|c| matches!(c, ' ' | '\t')).take(cols)).min(cols * 2 / 5)
}

fn is_end(c: char) -> bool {
    matches!(c, '\n' | '\r')
}

/// Where the rows of a line start: after the last space that fits, or in a word if there is none.
fn pieces(line: RopeSlice, cols: usize) -> Vec<usize> {
    let hang = hang(line, cols);
    let chars: Vec<char> = line.chars().collect();
    let size = chars.len() - chars.iter().rev().take(2).take_while(|c| is_end(**c)).count();
    let (mut starts, mut col, mut space, mut i) = (vec![0], 0, None, 0);
    while i < size {
        let (w, start) = (char_width(chars[i], col), starts[starts.len() - 1]);
        if col + w > cols && i > start {
            let next = space.take().map_or(i, |s: usize| s + 1);
            starts.push(next);
            col = hang + visual_width(chars[next..i].iter().copied());
            continue;
        }
        if chars[i] == ' ' {
            space = Some(i);
        }
        col += w;
        i += 1;
    }
    starts
}

/// How many rows a line takes. Most are short, and that is found out without going through them.
fn count(line: RopeSlice, cols: usize) -> u32 {
    let bytes = line.len_bytes();
    // No character but a tab has more columns than bytes.
    if bytes * tab_width() <= cols || (bytes <= cols && !line.chunks().any(|c| c.contains('\t'))) {
        return 1;
    }
    pieces(line, cols).len() as u32
}

/// What is different between two texts, as one part: the lines from `first` to `old_last` became those to `new_last`.
pub struct Change {
    pub first: usize,
    old_last: usize,
    pub new_last: usize,
    /// Where the lines of the old part start now, if they are still there.
    lines: Vec<Option<usize>>,
    same: bool,
}

impl Change {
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

    pub fn line(&self, line: usize) -> Option<usize> {
        if line < self.first {
            Some(line)
        } else if line > self.old_last {
            Some(line + self.new_last - self.old_last)
        } else {
            self.lines[line - self.first]
        }
    }

    fn folds(&self, folds: &[FoldRange]) -> Vec<FoldRange> {
        if self.same {
            return folds.to_vec();
        }
        let moved = folds.iter().filter_map(|f| {
            let start = self.line(f.start)?;
            let end = if f.end < self.first {
                f.end
            } else if f.end >= self.old_last || self.old_last == self.new_last {
                f.end + self.new_last - self.old_last
            } else {
                f.end.min(self.new_last)
            };
            (end > start).then_some(FoldRange { start, end })
        });
        let mut moved: Vec<FoldRange> = moved.collect();
        moved.dedup_by_key(|f| f.start);
        moved
    }
}
