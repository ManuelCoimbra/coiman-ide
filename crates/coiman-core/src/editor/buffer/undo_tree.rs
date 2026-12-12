//! Undo as a tree: what was undone isn't lost when something else is typed.
//!
//! Undo and redo stay two stacks. When an edit would empty the redo stack, what it held is
//! set aside as a [`Branch`], from the text it grew out of. Going to a text on a branch undoes
//! to there, swaps the branch with what redo holds now, and redoes: nothing is ever dropped
//! but the oldest, past a limit.

use std::time::SystemTime;

use ropey::Rope;

use super::{Buffer, Snapshot};

/// Texts kept on branches, all together. Each shares with the others what is the same.
const MAX_BRANCHED: usize = 1000;

#[derive(Clone)]
pub(super) struct Branch {
    /// The text it grew out of, by version.
    from: u64,
    /// In the order redo has them: the first one after `from` is the last.
    redo: Vec<Snapshot>,
}

impl Branch {
    pub(super) fn new(from: u64, redo: Vec<Snapshot>) -> Self {
        Self { from, redo }
    }
}

/// One text in the tree.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct State {
    /// Which text: greater is later.
    pub version: u64,
    /// The text it was made from. None for the first one kept.
    pub parent: Option<u64>,
    /// When it was made. None for the text as it was opened.
    pub at: Option<SystemTime>,
    /// On the line undo and redo follow now.
    pub in_line: bool,
}

/// How to draw one row of the tree, latest text first: which lane its dot is in, and the lines
/// around it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Row {
    pub lane: usize,
    /// Lanes that pass by.
    pub through: Vec<usize>,
    /// Lanes from above that end in this dot: the texts made from this one.
    pub from_above: Vec<usize>,
    /// A line goes down to what it was made from.
    pub down: bool,
}

/// Lays out [`Buffer::undo_states`]. What undo and redo follow is always lane 0.
pub fn rows(states: &[State]) -> Vec<Row> {
    // Which text each lane goes down to.
    let mut lanes: Vec<Option<u64>> = vec![None];
    let mut rows = Vec::with_capacity(states.len());
    for state in states {
        let from_above: Vec<usize> = (0..lanes.len()).filter(|l| lanes[*l] == Some(state.version)).collect();
        for lane in &from_above {
            lanes[*lane] = None;
        }
        let lane = match from_above.first() {
            _ if state.in_line => 0,
            Some(lane) => *lane,
            None => (1..lanes.len()).find(|l| lanes[*l].is_none()).unwrap_or_else(|| {
                lanes.push(None);
                lanes.len() - 1
            }),
        };
        let through = (0..lanes.len()).filter(|l| lanes[*l].is_some()).collect();
        lanes[lane] = state.parent;
        rows.push(Row { lane, through, from_above, down: state.parent.is_some() });
    }
    rows
}

/// What changed from one text to another: the first place and the last, and all between.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Change {
    /// Counted from 0.
    pub line: usize,
    /// The start of what went and what came, at most [`SHOWN`] characters.
    pub removed: String,
    pub added: String,
}

const SHOWN: usize = 80;

impl Buffer {
    /// An edit follows: what could be redone is set aside as a branch.
    pub(super) fn set_redo_aside(&mut self) {
        if self.redo.is_empty() {
            return;
        }
        let redo = std::mem::take(&mut self.redo);
        self.branches.push(Branch { from: self.version, redo });
        self.prune_branches();
    }

    /// Keeps to the limit, and drops branches from texts that are gone.
    pub(super) fn prune_branches(&mut self) {
        while self.branches.iter().map(|b| b.redo.len()).sum::<usize>() > MAX_BRANCHED {
            self.branches.remove(0);
        }
        loop {
            let known: Vec<bool> = self.branches.iter().map(|b| self.snapshot_of(b.from).is_some()).collect();
            if known.iter().all(|k| *k) {
                return;
            }
            let mut known = known.into_iter();
            self.branches.retain(|_| known.next().unwrap_or(false));
        }
    }

    /// The text of a version, and whether it's the one shown.
    fn snapshot_of(&self, version: u64) -> Option<&Rope> {
        if version == self.version {
            return Some(&self.rope);
        }
        let branched = self.branches.iter().flat_map(|b| &b.redo);
        self.undo.iter().chain(&self.redo).chain(branched).find(|s| s.version == version).map(|s| &s.rope)
    }

    /// Whether there is anything undo and redo alone don't reach.
    pub fn has_branches(&self) -> bool {
        !self.branches.is_empty()
    }

    /// How often the text went to another branch, for those who count undo steps.
    pub fn branch_jumps(&self) -> u64 {
        self.branch_jumps
    }

    /// Every text there is, the latest first.
    pub fn undo_states(&self) -> Vec<State> {
        let mut states = Vec::new();
        let mut parent = None;
        let here = (self.version, self.edited_at);
        let line = self.undo.iter().map(|s| (s.version, s.at));
        for (version, at) in line.chain([here]).chain(self.redo.iter().rev().map(|s| (s.version, s.at))) {
            states.push(State { version, parent, at, in_line: true });
            parent = Some(version);
        }
        for branch in &self.branches {
            let mut parent = Some(branch.from);
            for s in branch.redo.iter().rev() {
                states.push(State { version: s.version, parent, at: s.at, in_line: false });
                parent = Some(s.version);
            }
        }
        states.sort_by_key(|s| std::cmp::Reverse(s.version));
        states
    }

    /// Goes to a text of the tree. Undo and redo follow its branch from then on. Says whether
    /// there is such a text.
    pub fn go_to_state(&mut self, version: u64) -> bool {
        if self.snapshot_of(version).is_none() {
            return false;
        }
        if version == self.version {
            return true;
        }
        self.branch_jumps += 1;
        // The branches to take, the last first: a branch may grow out of another.
        let mut path = Vec::new();
        let mut wanted = version;
        while !self.in_line(wanted) {
            let Some(branch) = self.branches.iter().find(|b| b.redo.iter().any(|s| s.version == wanted)) else {
                return false;
            };
            path.push(wanted);
            wanted = branch.from;
        }
        self.follow_line_to(wanted);
        while let Some(wanted) = path.pop() {
            let holds = |b: &Branch| b.redo.iter().any(|s| s.version == wanted);
            let Some(at) = self.branches.iter().position(holds) else { return false };
            let branch = self.branches.remove(at);
            let left = std::mem::replace(&mut self.redo, branch.redo);
            if !left.is_empty() {
                self.branches.push(Branch { from: self.version, redo: left });
            }
            self.follow_line_to(wanted);
        }
        true
    }

    fn in_line(&self, version: u64) -> bool {
        version == self.version || self.undo.iter().chain(&self.redo).any(|s| s.version == version)
    }

    fn follow_line_to(&mut self, version: u64) {
        if self.undo.iter().any(|s| s.version == version) {
            while self.version != version && self.undo() {}
        } else {
            while self.version != version && self.redo() {}
        }
    }

    /// Goes to the text made before this one, or after it, whatever its branch. Says whether
    /// there was one.
    pub fn go_in_time(&mut self, later: bool) -> bool {
        let states = self.undo_states();
        let next = if later {
            states.iter().rev().find(|s| s.version > self.version)
        } else {
            states.iter().find(|s| s.version < self.version)
        };
        next.is_some_and(|s| self.go_to_state(s.version))
    }

    /// What a text changed in the one it was made from.
    pub fn change_between(&self, parent: u64, version: u64) -> Option<Change> {
        Some(change(self.snapshot_of(parent)?, self.snapshot_of(version)?))
    }
}

/// The bytes two ropes start with alike. Pieces they share aren't read.
fn same_start(old: &Rope, new: &Rope) -> usize {
    same(
        old.chunks().map(str::as_bytes),
        new.chunks().map(str::as_bytes),
        |a, b| a.iter().zip(b).take_while(|(x, y)| x == y).count(),
        |piece, n| &piece[n..],
    )
}

fn same_end(old: &Rope, new: &Rope) -> usize {
    fn back(rope: &Rope) -> ropey::iter::Chunks<'_> {
        rope.chunks_at_byte(rope.len_bytes()).0.reversed()
    }
    let (old, new) = (back(old), back(new));
    same(
        old.map(str::as_bytes),
        new.map(str::as_bytes),
        |a, b| a.iter().rev().zip(b.iter().rev()).take_while(|(x, y)| x == y).count(),
        |piece, n| &piece[..piece.len() - n],
    )
}

fn same<'a>(
    mut old: impl Iterator<Item = &'a [u8]>,
    mut new: impl Iterator<Item = &'a [u8]>,
    alike: impl Fn(&[u8], &[u8]) -> usize,
    rest: impl Fn(&'a [u8], usize) -> &'a [u8],
) -> usize {
    let (mut a, mut b): (&[u8], &[u8]) = (&[], &[]);
    let mut total = 0;
    loop {
        if a.is_empty() {
            let Some(piece) = old.next() else { return total };
            a = piece;
        }
        if b.is_empty() {
            let Some(piece) = new.next() else { return total };
            b = piece;
        }
        let length = a.len().min(b.len());
        let n = if std::ptr::eq(a, b) { length } else { alike(a, b) };
        total += n;
        if n < length {
            return total;
        }
        (a, b) = (rest(a, n), rest(b, n));
    }
}

fn change(old: &Rope, new: &Rope) -> Change {
    let start = old.byte_to_char(same_start(old, new));
    // Up to a whole character, and not over what the start has already.
    let most = old.len_chars().min(new.len_chars()) - start;
    let end_byte = old.len_bytes() - same_end(old, new);
    let mut end = old.byte_to_char(end_byte);
    if old.char_to_byte(end) < end_byte {
        end += 1;
    }
    let tail = (old.len_chars() - end).min(most);
    let part = |rope: &Rope| rope.slice(start..rope.len_chars() - tail).chars().take(SHOWN).collect();
    Change { line: new.char_to_line(start), removed: part(old), added: part(new) }
}

#[cfg(test)]
mod tests {
    use super::super::{Buffer, Selection};
    use super::*;

    /// Types `words` as one undo step each.
    fn step(b: &mut Buffer, text: &str) -> u64 {
        b.end_undo_run();
        b.insert(text);
        b.version()
    }

    #[test]
    fn what_was_undone_is_kept_when_something_else_is_typed() {
        let mut b = Buffer::new("");
        let one = step(&mut b, "one ");
        let two = step(&mut b, "two ");
        let three = step(&mut b, "three ");
        b.undo();
        b.undo();
        assert!(!b.has_branches());
        let other = step(&mut b, "other ");
        assert_eq!(b.text(), "one other ");
        assert!(b.has_branches() && b.redo_depth() == 0);

        assert!(b.go_to_state(three));
        assert_eq!(b.text(), "one two three ");
        // Undo and redo follow this branch now.
        b.undo();
        assert_eq!((b.text().as_str(), b.version()), ("one two ", two));
        b.undo();
        assert_eq!(b.version(), one);
        b.redo();
        assert_eq!(b.version(), two);
        assert!(b.go_to_state(other));
        assert_eq!(b.text(), "one other ");
        assert!(b.go_to_state(0));
        assert_eq!(b.text(), "");
        assert!(!b.go_to_state(999) && b.version() == 0);
    }

    #[test]
    fn a_branch_of_a_branch_is_reached_and_nothing_is_lost() {
        let mut b = Buffer::new("");
        let a = step(&mut b, "a");
        step(&mut b, "b");
        b.undo();
        let c = step(&mut b, "c");
        let d = step(&mut b, "d");
        b.undo();
        let e = step(&mut b, "e");
        b.go_to_state(0);
        let f = step(&mut b, "f");
        let all = b.undo_states();
        assert_eq!(all.len(), 7);
        let parent = |v: u64| all.iter().find(|s| s.version == v).unwrap().parent;
        assert_eq!((parent(c), parent(d), parent(e), parent(f), parent(0)), (Some(a), Some(c), Some(c), Some(0), None));
        let texts = [(a, "a"), (c, "ac"), (d, "acd"), (e, "ace"), (f, "f"), (0, "")];
        for (from, _) in texts {
            for (to, text) in texts {
                assert!(b.go_to_state(from) && b.go_to_state(to));
                assert_eq!(b.text(), text, "{from} to {to}");
                let mut now = b.undo_states();
                now.iter_mut().zip(&all).for_each(|(n, a)| n.in_line = a.in_line);
                assert_eq!(now, all, "the same tree, wherever one is in it");
            }
        }
    }

    #[test]
    fn going_in_time_passes_every_text_once() {
        let mut b = Buffer::new("");
        for text in ["a", "b"] {
            step(&mut b, text);
        }
        b.undo();
        step(&mut b, "c");
        let mut seen = vec![b.text()];
        while b.go_in_time(false) {
            seen.push(b.text());
        }
        assert_eq!(seen, ["ac", "ab", "a", ""]);
        while b.go_in_time(true) {}
        assert_eq!(b.text(), "ac");
    }

    #[test]
    fn a_macro_leaves_one_step_and_the_branch_before_it() {
        let mut b = Buffer::new("");
        step(&mut b, "a");
        let gone = step(&mut b, "b");
        b.undo();
        let group = b.begin_group();
        step(&mut b, "x");
        b.undo();
        step(&mut b, "y");
        b.end_group(group);
        assert_eq!(b.undo_states().len(), 4, "what went on inside isn't in it");
        assert!(b.go_to_state(gone));
        assert_eq!(b.text(), "ab");
    }

    #[test]
    fn old_branches_go_past_the_limit_with_those_from_them() {
        let mut b = Buffer::new("");
        for _ in 0..1200 {
            step(&mut b, "x");
            b.undo();
        }
        step(&mut b, "y");
        let kept: usize = b.branches.iter().map(|b| b.redo.len()).sum();
        assert_eq!(kept, MAX_BRANCHED);
        // The text they grew out of leaves the undo stack: they go too.
        for _ in 0..1100 {
            step(&mut b, "z");
        }
        assert!(!b.has_branches());
        assert!(b.undo_states().iter().skip(1).all(|s| s.in_line));
    }

    #[test]
    fn rows_put_the_line_followed_first_and_branches_beside_it() {
        let mut b = Buffer::new("");
        step(&mut b, "a");
        let gone = step(&mut b, "b");
        b.undo();
        step(&mut b, "c");
        // c, b, a, and the text as opened.
        let got = rows(&b.undo_states());
        let row = |lane, through: &[usize], from_above: &[usize], down| Row {
            lane,
            through: through.to_vec(),
            from_above: from_above.to_vec(),
            down,
        };
        assert_eq!(
            got,
            [row(0, &[], &[], true), row(1, &[0], &[], true), row(0, &[], &[0, 1], true), row(0, &[], &[0], false)]
        );
        // On the other branch, that one is lane 0.
        b.go_to_state(gone);
        let got = rows(&b.undo_states());
        assert_eq!(got.iter().map(|r| r.lane).collect::<Vec<_>>(), [1, 0, 0, 0]);
    }

    #[test]
    fn says_what_changed() {
        let long = "línea uno\n".repeat(2000);
        let mut b = Buffer::new(&long);
        let at = b.line_start(1500) + 6;
        b.set_single(Selection::new(at, at + 3));
        b.insert("dós");
        let change = b.change_between(0, b.version()).unwrap();
        assert_eq!((change.line, change.removed.as_str(), change.added.as_str()), (1500, "uno", "dós"));
        assert_eq!(
            b.change_between(b.version(), b.version()).unwrap(),
            Change { line: change_line(&b), ..Change::default() }
        );

        // Letters that share bytes, and repeats, which could match at both ends.
        for (old, new, removed, added) in [
            ("é", "è", "é", "è"),
            ("aaa", "aa", "a", ""),
            ("", "abc", "", "abc"),
            ("xéy", "xÃ©y", "é", "Ã©"),
            ("a—b", "a–b", "—", "–"),
        ] {
            let change = super::change(&Rope::from_str(old), &Rope::from_str(new));
            assert_eq!((change.removed.as_str(), change.added.as_str()), (removed, added), "{old} {new}");
        }
    }

    fn change_line(b: &Buffer) -> usize {
        b.len_lines() - 1
    }
}
