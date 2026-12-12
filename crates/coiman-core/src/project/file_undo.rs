//! Undo of what was done to files: moves, renames, and what went to the Recycle Bin. Nothing is
//! ever written over: what can't be put back stays where it is, with why.

use std::path::{Path, PathBuf};

use super::file_ops;

/// Steps kept.
const MAX: usize = 100;

/// Something done to files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// From, to.
    Moved(Vec<(PathBuf, PathBuf)>),
    /// Sent to the Recycle Bin, between two moments (seconds since 1970).
    Binned { paths: Vec<PathBuf>, since: i64, until: i64 },
}

impl Action {
    /// "rename of a.rs", "move of 3 items", "delete of b.rs".
    pub fn label(&self) -> String {
        let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let count = |n: usize| crate::tn!("{n} item", "{n} items", n);
        match self {
            Action::Moved(pairs) => match pairs.as_slice() {
                [(from, to)] if from.parent() == to.parent() => crate::t!("rename of {name}", name = name(from)),
                [(from, _)] => crate::t!("move of {name}", name = name(from)),
                many => crate::t!("move of {name}", name = count(many.len())),
            },
            Action::Binned { paths, .. } => match paths.as_slice() {
                [one] => crate::t!("delete of {name}", name = name(one)),
                many => crate::t!("delete of {name}", name = count(many.len())),
            },
        }
    }

    fn is_empty(&self) -> bool {
        match self {
            Action::Moved(pairs) => pairs.is_empty(),
            Action::Binned { paths, .. } => paths.is_empty(),
        }
    }
}

/// What can be undone, and what was undone and can be done again.
#[derive(Default)]
pub struct FileUndo {
    done: Vec<Action>,
    undone: Vec<Action>,
}

impl FileUndo {
    /// Something new was done.
    pub fn did(&mut self, action: Action) {
        if action.is_empty() {
            return;
        }
        self.undone.clear();
        self.done.push(action);
        if self.done.len() > MAX {
            self.done.remove(0);
        }
    }

    pub fn take_undo(&mut self) -> Option<Action> {
        self.done.pop()
    }

    pub fn take_redo(&mut self) -> Option<Action> {
        self.undone.pop()
    }

    /// An action was undone, as far as it could be (`None`: not at all).
    pub fn undid(&mut self, action: Action) {
        if !action.is_empty() {
            self.undone.push(action);
        }
    }

    /// An undone action was done again.
    pub fn redid(&mut self, action: Action) {
        if !action.is_empty() {
            self.done.push(action);
        }
    }

    pub fn clear(&mut self) {
        self.done.clear();
        self.undone.clear();
    }
}

/// The same place: on Windows and macOS a name's case may be all that differs.
fn same(a: &Path, b: &Path) -> bool {
    a == b
        || (cfg!(any(windows, target_os = "macos"))
            && a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase())
}

/// Moves each pair's first to its second, in order. Returns the pairs that moved, and what didn't
/// with why.
pub fn move_pairs(pairs: &[(PathBuf, PathBuf)]) -> (Vec<(PathBuf, PathBuf)>, Vec<String>) {
    let (mut moved, mut failed) = (Vec::new(), Vec::new());
    for (from, to) in pairs {
        let name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let there = |p: &Path| p.symlink_metadata().is_ok();
        let why = if !there(from) {
            Some("it isn't there any more".to_owned())
        } else if there(to) && !same(from, to) {
            Some(format!("the name {} is taken there", to.file_name().unwrap_or_default().to_string_lossy()))
        } else if !to.parent().is_some_and(Path::is_dir) {
            Some("the folder it was in is gone".to_owned())
        } else if from.is_dir() && !same(from, to) && file_ops::is_within(to, from) {
            Some("a folder can't go inside itself".to_owned())
        } else {
            file_ops::move_to(from, to).err().map(|e| e.to_string())
        };
        match why {
            None => moved.push((from.clone(), to.clone())),
            Some(why) => failed.push(format!("{name}: {why}")),
        }
    }
    (moved, failed)
}

/// Pairs that undo these, last first.
pub fn reversed(pairs: &[(PathBuf, PathBuf)]) -> Vec<(PathBuf, PathBuf)> {
    pairs.iter().rev().map(|(from, to)| (to.clone(), from.clone())).collect()
}

/// Which of the Recycle Bin's items (its path before, when it went there) is the one deleted
/// between `since` and `until`: its time must fit, give or take the bin's own rounding, and the
/// last one wins.
pub fn binned_item(items: &[(PathBuf, i64)], path: &Path, since: i64, until: i64) -> Option<usize> {
    let plain = |p: &Path| PathBuf::from(p.to_string_lossy().trim_start_matches(r"\\?\"));
    let path = plain(path);
    (0..items.len())
        .filter(|&i| same(&plain(&items[i].0), &path) && (since - 2..=until + 2).contains(&items[i].1))
        .max_by_key(|&i| items[i].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("coiman_file_undo_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn moves_go_back_and_forth() {
        let d = scratch("moves");
        std::fs::create_dir(d.join("sub")).unwrap();
        std::fs::write(d.join("a"), "1").unwrap();
        std::fs::write(d.join("b"), "2").unwrap();
        let pairs = [(d.join("a"), d.join("sub/a")), (d.join("b"), d.join("sub/b"))];
        assert_eq!(move_pairs(&pairs).0.len(), 2);
        // Edited since: what comes back is what it is now.
        std::fs::write(d.join("sub/a"), "edited").unwrap();
        let (back, failed) = move_pairs(&reversed(&pairs));
        assert!(failed.is_empty() && back.len() == 2, "{failed:?}");
        assert_eq!(std::fs::read_to_string(d.join("a")).unwrap(), "edited");
        assert_eq!(move_pairs(&reversed(&back)).0.len(), 2);
        assert!(d.join("sub/b").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn nothing_is_written_over() {
        let d = scratch("over");
        std::fs::create_dir(d.join("sub")).unwrap();
        std::fs::write(d.join("sub/a"), "moved").unwrap();
        std::fs::write(d.join("a"), "new").unwrap();
        let (moved, failed) = move_pairs(&[(d.join("sub/a"), d.join("a"))]);
        assert!(moved.is_empty() && failed[0].contains("the name a is taken"), "{failed:?}");
        assert_eq!(std::fs::read_to_string(d.join("a")).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(d.join("sub/a")).unwrap(), "moved");
        let (_, failed) = move_pairs(&[(d.join("gone"), d.join("x"))]);
        assert!(failed[0].contains("isn't there"), "{failed:?}");
        let (_, failed) = move_pairs(&[(d.join("a"), d.join("no/a"))]);
        assert!(failed[0].contains("folder it was in"), "{failed:?}");
        let (_, failed) = move_pairs(&[(d.join("sub"), d.join("sub/in"))]);
        assert!(failed[0].contains("inside itself"), "{failed:?}");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_names_case_goes_back() {
        let d = scratch("case");
        std::fs::write(d.join("readme"), "x").unwrap();
        let pair = [(d.join("readme"), d.join("README"))];
        assert_eq!(move_pairs(&pair).0.len(), 1);
        assert_eq!(move_pairs(&reversed(&pair)).0.len(), 1);
        let names: Vec<_> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["readme"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn steps_and_names() {
        let p = |s: &str| PathBuf::from("r").join(s);
        let rename = Action::Moved(vec![(p("a"), p("b"))]);
        assert_eq!(rename.label(), "rename of a");
        assert_eq!(Action::Moved(vec![(p("a"), p("s").join("a"))]).label(), "move of a");
        let gone = Action::Binned { paths: vec![p("a"), p("b")], since: 0, until: 1 };
        assert_eq!(gone.label(), "delete of 2 items");
        let mut u = FileUndo::default();
        u.did(Action::Moved(Vec::new()));
        assert_eq!(u.take_undo(), None, "nothing done");
        u.did(rename.clone());
        u.did(gone.clone());
        let last = u.take_undo().unwrap();
        assert_eq!(last, gone);
        u.undid(last);
        assert_eq!(u.take_undo(), Some(rename.clone()));
        u.undid(rename.clone());
        let again = u.take_redo().unwrap();
        assert_eq!(again, rename);
        u.redid(again);
        u.did(gone.clone());
        assert_eq!(u.take_redo(), None, "something new ends redo");
        (0..200).for_each(|_| u.did(rename.clone()));
        assert_eq!(std::iter::from_fn(|| u.take_undo()).count(), MAX);
    }

    #[test]
    fn the_right_item_of_the_bin() {
        let p = |s: &str| PathBuf::from("r").join(s);
        let items = [(p("a"), 10), (p("a"), 50), (p("b"), 50), (p("a"), 90)];
        assert_eq!(binned_item(&items, &p("a"), 49, 51), Some(1), "not a later delete of that name");
        assert_eq!(binned_item(&items, &p("a"), 88, 91), Some(3));
        assert_eq!(binned_item(&items, &p("a"), 60, 70), None);
        assert_eq!(binned_item(&items, &p("c"), 0, 99), None);
        if cfg!(windows) {
            assert_eq!(binned_item(&items, Path::new(r"\\?\R\A"), 49, 51), Some(1));
        }
    }
}
