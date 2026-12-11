//! Coiman's own language service: what a file gets when no language server fits it. It reads
//! the text alone, so it works for any language and on every platform (Android included), with
//! nothing installed:
//!
//! - **Definitions**: lines that declare a name (`fn x`, `def x`, `class x`, `function x`,
//!   `x = function`, a C-like `int x(...) {`), in the file and the project's files of the same
//!   kind.
//! - **Completion**: the names the file and those definitions use, the most used first.
//!
//! It is a guess, not an understanding of the language: a server, when there is one, is used
//! instead. Languages that no server knows (HolyC, CURSED) start here.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Words that come before a declared name, in the languages most people write.
const DECLARES: &[&str] = &[
    // CURSED's: func, var, const, type, struct, interface.
    "slay",
    "sus",
    "facts",
    "be_like",
    "squad",
    "collab",
    "fn",
    "def",
    "class",
    "struct",
    "enum",
    "trait",
    "interface",
    "type",
    "function",
    "func",
    "fun",
    "sub",
    "proc",
    "procedure",
    "module",
    "namespace",
    "union",
    "record",
    "object",
    "let",
    "const",
    "var",
    "val",
    "macro",
    "impl",
    "mod",
    "package",
    "defn",
    "defun",
    "local",
];

/// How many files of the project are read for definitions, at most.
const MAX_FILES: usize = 4000;
/// Files larger than this are passed over (generated code, data).
const MAX_FILE_BYTES: u64 = 512 * 1024;

/// A place where a name is declared: 0-based line and column, in characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
    /// The line, trimmed, to show beside it.
    pub text: String,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The identifiers of a line, with where each starts (in characters).
fn words(line: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut out = Vec::new();
    let mut start = None;
    for (chars, (byte, c)) in line.char_indices().enumerate() {
        match (is_word(c), start) {
            (true, None) => start = Some((byte, chars)),
            (false, Some((b, col))) => {
                out.push((col, &line[b..byte]));
                start = None;
            }
            _ => {}
        }
    }
    if let Some((b, col)) = start {
        out.push((col, &line[b..]));
    }
    out.into_iter().filter(|(_, w)| !w.starts_with(|c: char| c.is_ascii_digit()))
}

/// The names a line declares, with their columns.
pub fn declared(line: &str) -> Vec<(usize, &str)> {
    let code = line.split("//").next().unwrap_or(line);
    let trimmed = code.trim_start();
    if trimmed.starts_with('#') && !trimmed.starts_with("#define") {
        return Vec::new();
    }
    let all: Vec<(usize, &str)> = words(code).collect();
    let mut found = Vec::new();
    for pair in all.windows(2) {
        let ((_, keyword), (col, name)) = (pair[0], pair[1]);
        // Only spaces between them: `function (e)` names nothing.
        let after = keyword.as_ptr() as usize + keyword.len() - code.as_ptr() as usize;
        let gap = &code[after..name.as_ptr() as usize - code.as_ptr() as usize];
        if (DECLARES.contains(&keyword) || keyword == "define") && !gap.is_empty() && gap.trim().is_empty() {
            found.push((col, name));
        }
    }
    // `name = function`, `name = (…) =>`, `name := …` at the start of a line.
    if found.is_empty()
        && let Some(&(col, name)) = all.first()
        && let Some(rest) = code.trim_start().strip_prefix(name)
        && let rest = rest.trim_start()
        && (rest.starts_with(":=")
            || rest.starts_with("= function")
            || rest.starts_with("= async")
            || (rest.starts_with("= (") && rest.contains("=>")))
    {
        found.push((col, name));
    }
    // C-like: `type name(args) {` at the start of a line, or `type name(args)` with its `{`
    // on the next one; never a call ending in `;`.
    if found.is_empty()
        && !line.starts_with(char::is_whitespace)
        && !code.trim_end().ends_with(';')
        && let Some(open) = code.find('(')
    {
        let before: Vec<(usize, &str)> = words(&code[..open]).collect();
        let control = ["if", "for", "while", "switch", "return", "else", "do", "sizeof", "catch"];
        if before.len() >= 2
            && let Some(&(col, name)) = before.last()
            && !control.contains(&name)
            && code[..open].trim_end().ends_with(name)
        {
            found.push((col, name));
        }
    }
    found
}

/// Where `word` is declared in `text`.
pub fn definitions_in(path: &Path, text: &str, word: &str) -> Vec<Definition> {
    let mut out = Vec::new();
    for (line, content) in text.lines().enumerate() {
        if !content.contains(word) {
            continue;
        }
        for (column, name) in declared(content) {
            if name == word {
                out.push(Definition { path: path.to_path_buf(), line, column, text: content.trim().to_owned() });
            }
        }
    }
    out
}

/// Where `word` is declared: in `current` (its unsaved text) first, then in the project's files
/// with the same extension.
pub fn definitions(root: Option<&Path>, current: &Path, text: &str, word: &str) -> Vec<Definition> {
    let mut out = definitions_in(current, text, word);
    let Some(root) = root else { return out };
    let ext = current.extension().map(|e| e.to_ascii_lowercase());
    let mut read = 0;
    for entry in crate::analysis::project_files(root, false) {
        let path = entry.path();
        if path == current || path.extension().map(|e| e.to_ascii_lowercase()) != ext {
            continue;
        }
        if entry.metadata().is_ok_and(|m| m.len() > MAX_FILE_BYTES) {
            continue;
        }
        read += 1;
        if read > MAX_FILES {
            break;
        }
        if let Ok(other) = std::fs::read_to_string(path) {
            out.extend(definitions_in(path, &other, word));
        }
    }
    out
}

/// Names to complete `prefix` with: the file's words, the most used first, then shorter first;
/// the word being typed itself isn't offered back.
pub fn completions(text: &str, prefix: &str, limit: usize) -> Vec<String> {
    if prefix.is_empty() {
        return Vec::new();
    }
    let lower = prefix.to_lowercase();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for line in text.lines() {
        for (_, w) in words(line) {
            if w.len() > prefix.len() && w.to_lowercase().starts_with(&lower) {
                *counts.entry(w).or_default() += 1;
            }
        }
    }
    let mut found: Vec<(&str, usize)> = counts.into_iter().collect();
    found.sort_by(|a, b| {
        let exact = |w: &str| !w.starts_with(prefix);
        (exact(a.0), std::cmp::Reverse(a.1), a.0.len(), a.0).cmp(&(exact(b.0), std::cmp::Reverse(b.1), b.0.len(), b.0))
    });
    found.into_iter().take(limit).map(|(w, _)| w.to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(line: &str) -> Vec<&str> {
        declared(line).into_iter().map(|(_, n)| n).collect()
    }

    #[test]
    fn declarations_in_many_languages() {
        assert_eq!(names("pub fn parse(text: &str) -> Value {"), ["parse"]);
        assert_eq!(names("def area(r):"), ["area"]);
        assert_eq!(names("class Shape(Base):"), ["Shape"]);
        assert_eq!(names("export function render(props) {"), ["render"]);
        assert_eq!(names("const total = items.length;"), ["total"]);
        assert_eq!(names("handler = function (e) {"), ["handler"]);
        assert_eq!(names("onClick = (e) => go(e)"), ["onClick"]);
        assert_eq!(names("count := 0"), ["count"]);
        assert_eq!(names("func (s *Server) Start() error {"), [] as [&str; 0], "Go methods: the receiver is first");
        assert_eq!(names("U0 Main()"), ["Main"], "HolyC");
        assert_eq!(names("static int add(int a, int b) {"), ["add"]);
        assert_eq!(names("#define MAX 10"), ["MAX"]);
        assert_eq!(names("slay vibe_main() {"), ["vibe_main"], "CURSED");
        assert_eq!(names("be_like Point squad {"), ["Point"]);
        assert_eq!(names("    add(1, 2);"), [] as [&str; 0], "a call isn't a definition");
        assert_eq!(names("if (x) {"), [] as [&str; 0]);
        assert_eq!(names("result = add(1, 2);"), [] as [&str; 0]);
        assert_eq!(names("// fn not_this()"), [] as [&str; 0], "a comment");
    }

    #[test]
    fn finds_definitions_in_the_file_and_the_project() {
        let root = std::env::temp_dir().join(format!("coiman-own-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("lib")).unwrap();
        std::fs::write(root.join("lib/shapes.hc"), "U0 Draw()\n{\n}\nF64 Area(F64 r)\n{\n}\n").unwrap();
        std::fs::write(root.join("lib/other.txt"), "U0 Area()\n").unwrap();
        let current = root.join("main.hc");
        let text = "U0 Main()\n{\n  Area(2.0);\n}\n";
        let found = definitions(Some(&root), &current, text, "Area");
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            (found[0].path.file_name().unwrap().to_str().unwrap(), found[0].line, found[0].column),
            ("shapes.hc", 3, 4)
        );
        assert_eq!(found[0].text, "F64 Area(F64 r)");
        assert_eq!(definitions(Some(&root), &current, text, "Main")[0].path, current, "the file itself first");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn completes_from_the_words_used_most() {
        let text = "let parser = Parser::new();\nparser.parse(); parser.reset();\nlet parsed = 1;\n";
        assert_eq!(completions(text, "pars", 5), ["parser", "parse", "parsed", "Parser"]);
        assert!(completions(text, "", 5).is_empty());
        assert!(completions(text, "parser", 5).is_empty(), "nothing longer");
    }
}
