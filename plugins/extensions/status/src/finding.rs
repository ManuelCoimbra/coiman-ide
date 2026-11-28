//! A finding: an outdated convention or a structure suggestion, with where it is, why it
//! matters and what to do.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// A short name for the rule ("cargo-edition"); dismissals name it.
    pub rule: &'static str,
    /// Relative to the open folder; "" for the project as a whole.
    pub path: String,
    /// 1-based; 0 when the finding is about a missing file.
    pub line: usize,
    /// What was found, in a few words.
    pub what: String,
    pub why: String,
    /// What to use now (a convention) or what to do (a suggestion).
    pub fix: String,
}

impl Finding {
    pub fn new(rule: &'static str, path: &str, line: usize, what: impl Into<String>) -> Self {
        Finding { rule, path: path.to_owned(), line, what: what.into(), why: String::new(), fix: String::new() }
    }

    pub fn why(mut self, why: impl Into<String>) -> Self {
        self.why = why.into();
        self
    }

    pub fn fix(mut self, fix: impl Into<String>) -> Self {
        self.fix = fix.into();
        self
    }

    /// What a dismissal keeps: the rule, the file and what was found (not the line, which
    /// moves as the file is edited).
    pub fn key(&self) -> String {
        format!("{}|{}|{}", self.rule, self.path, self.what)
    }
}

/// The folder of a relative path ("" at the top).
pub fn dir(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

/// The file name of a relative path.
pub fn name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, n)| n)
}

/// The 1-based line of a byte offset.
pub fn line_of(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].matches('\n').count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_and_keys() {
        assert_eq!(dir("a/b/c.rs"), "a/b");
        assert_eq!(dir("c.rs"), "");
        assert_eq!(name("a/b/c.rs"), "c.rs");
        assert_eq!(line_of("a\nb\nc", 4), 3);
        let f = Finding::new("r", "x.toml", 7, "thing").why("w").fix("f");
        assert_eq!(f.key(), "r|x.toml|thing");
        assert_eq!((f.why.as_str(), f.fix.as_str()), ("w", "f"));
    }
}
