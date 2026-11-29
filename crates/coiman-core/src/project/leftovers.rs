//! Lines a commit would add that were likely for debugging only: breakpoints in the code, debug
//! prints, a test run alone, a conflict left half resolved. Read from the staged difference; a
//! print counts only in a file that had none before, so a program that prints isn't nagged.

use std::collections::HashMap;
use std::fmt::Write as _;

use regex::Regex;

use super::git::Repo;

/// A line worth a look before it is committed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leftover {
    /// Relative to the repository, with `/`.
    pub path: String,
    /// 1-based, in the file as it would be committed.
    pub line: usize,
    pub text: String,
    pub why: &'static str,
}

/// Lines listed, at most.
const MAX: usize = 200;
/// Files whose earlier text is read, at most, and the largest new file read.
const MAX_EARLIER: usize = 300;
const MAX_FILE: u64 = 1 << 20;
/// A line marked so is meant to stay.
const KEEP: &str = "leftover:ok";

const DEBUG: &str = "debugging";
const PRINT: &str = "a print, in a file that had none";
const ONLY: &str = "a test run alone";
const CONFLICT: &str = "a merge conflict";

struct Rules {
    /// Never meant to stay.
    debug: Option<Regex>,
    print: Option<Regex>,
    only: Option<Regex>,
    comment: &'static [&'static str],
}

fn rules(path: &str) -> Option<&'static Rules> {
    type Table = HashMap<&'static str, Rules>;
    static RULES: std::sync::OnceLock<Table> = std::sync::OnceLock::new();
    let table = RULES.get_or_init(|| {
        let re = |s: &str| (!s.is_empty()).then(|| Regex::new(s).expect("a valid pattern"));
        let mut t = Table::new();
        let mut add = |exts: &[&'static str], debug, print, only, comment| {
            for &e in exts {
                t.insert(e, Rules { debug: re(debug), print: re(print), only: re(only), comment });
            }
        };
        let c: &[&str] = &["//", "*", "/*"];
        add(&["rs"], r"\bdbg!\s*\(", r"\be?print(ln)?!\s*\(", "", c);
        add(
            &["py", "pyw"],
            r"\bbreakpoint\s*\(\s*\)|\b(i?pdb|pudb)\.set_trace\s*\(|^import i?pdb\b",
            r"(^|[^.\w])p?print\s*\(",
            "",
            &["#"],
        );
        add(
            &["js", "jsx", "mjs", "cjs", "ts", "tsx", "mts", "cts", "vue", "svelte"],
            r"(^|[;{}\s])debugger\s*(;|$)",
            r"\bconsole\.(log|debug|trace|dir|table)\s*\(",
            r"\b(describe|it|test|context)\.only\s*\(|(^|[;{}\s])(fdescribe|fit)\s*\(",
            c,
        );
        add(&["java", "kt", "kts"], "", r"\bSystem\.(out|err)\.print|\.printStackTrace\s*\(|^println\s*\(", "", c);
        add(
            &["cs"],
            r"\bDebugger\.(Break|Launch)\s*\(",
            r"\bConsole\.Write(Line)?\s*\(|\bDebug\.Write(Line)?\s*\(",
            "",
            c,
        );
        add(&["go"], r"\bruntime\.Breakpoint\s*\(", r"\bfmt\.Print(ln|f)?\s*\(|^print(ln)?\s*\(", "", c);
        add(
            &["c", "h", "cpp", "cc", "cxx", "hpp", "hh"],
            r"\b__debugbreak\s*\(|\bDebugBreak\s*\(",
            r"(^|[^.\w])f?printf\s*\(|\bstd::(cout|cerr)\s*<<",
            "",
            c,
        );
        add(&["php"], r"\b(var_dump|xdebug_break|dd|dump)\s*\(", r"\bprint_r\s*\(", "", &["//", "#", "*", "/*"]);
        add(&["rb"], r"\b(binding\.(pry|irb)|byebug)\b", r"^(puts|pp?)\s", "", &["#"]);
        add(&["swift"], "", r"(^|[^.\w])(print|dump|NSLog)\s*\(", "", c);
        add(&["dart"], r"\bdebugger\s*\(\s*\)", r"(^|[^.\w])(print|debugPrint)\s*\(", "", c);
        t
    });
    let ext = path.rsplit('/').next()?.rsplit_once('.')?.1.to_lowercase();
    table.get(ext.as_str())
}

/// The lines a difference adds: (path, line in the new file, text).
fn added(diff: &str) -> Vec<(String, usize, String)> {
    let (mut out, mut path, mut line) = (Vec::new(), None::<String>, 0usize);
    // Lines of the hunk still to come, so a `+++ ` in a file's own text isn't a header.
    let (mut olds, mut news) = (0usize, 0usize);
    for l in diff.lines() {
        if olds > 0 || news > 0 {
            if let Some(text) = l.strip_prefix('+') {
                if let Some(p) = &path {
                    out.push((p.clone(), line, text.to_owned()));
                }
                line += 1;
                news = news.saturating_sub(1);
            } else if l.starts_with('-') {
                olds = olds.saturating_sub(1);
            } else if l.starts_with(' ') {
                line += 1;
                olds = olds.saturating_sub(1);
                news = news.saturating_sub(1);
            }
            continue;
        }
        if let Some(p) = l.strip_prefix("+++ ") {
            path = p.strip_prefix("b/").map(|p| p.trim_end_matches('\t').to_owned());
        } else if let Some(h) = l.strip_prefix("@@ -") {
            let mut parts = h.split(' ');
            let count = |s: &str| s.split_once(',').map_or(1, |(_, n)| n.parse().unwrap_or(0));
            let (old, new) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
            let new = new.trim_start_matches('+');
            olds = count(old);
            news = count(new);
            line = new.split(',').next().and_then(|n| n.parse().ok()).unwrap_or(1);
        }
    }
    out
}

/// The leftovers in a difference. `before` gives a file's text as last committed.
fn find(diff: &str, before: impl Fn(&str) -> String) -> Vec<Leftover> {
    let mut prints: HashMap<String, bool> = HashMap::new();
    let mut out = Vec::new();
    for (path, line, text) in added(diff) {
        if out.len() >= MAX {
            break;
        }
        let code = text.trim();
        if code.contains(KEEP) {
            continue;
        }
        let conflict = text.starts_with("<<<<<<< ") || text.starts_with(">>>>>>> ");
        let why = if conflict {
            Some(CONFLICT)
        } else if let Some(r) = rules(&path).filter(|r| !r.comment.iter().any(|c| code.starts_with(c))) {
            let is = |re: &Option<Regex>| re.as_ref().is_some_and(|re| re.is_match(code));
            if is(&r.debug) {
                Some(DEBUG)
            } else if is(&r.only) {
                Some(ONLY)
            } else if is(&r.print) {
                let many = prints.len() >= MAX_EARLIER;
                let printed = *prints.entry(path.clone()).or_insert_with(|| {
                    many || before(&path).lines().any(|l| r.print.as_ref().is_some_and(|re| re.is_match(l.trim())))
                });
                (!printed).then_some(PRINT)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(why) = why {
            out.push(Leftover { path, line, text: code.chars().take(160).collect(), why });
        }
    }
    out
}

/// The new files, not staged yet, as a difference that adds all of their lines.
fn untracked(repo: &Repo) -> String {
    let listed = repo.run(&["ls-files", "--others", "--exclude-standard", "-z"]).unwrap_or_default();
    let mut out = String::new();
    for path in listed.split('\0').filter(|p| !p.is_empty()) {
        let file = repo.root.join(path);
        // Only what is worth reading: a file of code, not huge, not a link to elsewhere.
        let fit = std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= MAX_FILE);
        if !fit || rules(path).is_none() || out.len() as u64 > MAX_FILE * 16 {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        let _ = writeln!(out, "+++ b/{path}\n@@ -0,0 +1,{} @@", text.lines().count());
        for line in text.lines() {
            let _ = writeln!(out, "+{line}");
        }
    }
    out
}

/// What a commit would leave behind: of the staged changes, or of all of them (`all`).
pub fn in_commit(repo: &Repo, all: bool) -> Result<Vec<Leftover>, String> {
    let diff = |which: &str| {
        repo.run(&[
            "-c",
            "core.quotePath=false",
            "diff",
            which,
            "--unified=0",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--src-prefix=a/",
            "--dst-prefix=b/",
        ])
    };
    let diff = if all {
        // Before the first commit there is no HEAD to compare with: everything is untracked.
        diff("HEAD").unwrap_or_default() + &untracked(repo)
    } else {
        diff("--cached")?
    };
    let mut found = find(&diff, |path| repo.file_at("HEAD", path));
    // A merge brings in what others committed: only its conflicts are this commit's doing.
    if repo.run(&["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_ok() {
        found.retain(|l| l.why == CONFLICT);
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diff(path: &str, lines: &[&str]) -> String {
        let body: String = lines.iter().map(|l| format!("+{l}\n")).collect();
        format!("diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -3,0 +4,{} @@\n{body}", lines.len())
    }

    fn found(path: &str, line: &str, before: &str) -> Option<&'static str> {
        find(&diff(path, &[line]), |_| before.to_owned()).first().map(|l| l.why)
    }

    #[test]
    fn each_language() {
        for (path, line) in [
            ("a.rs", "    let x = dbg!(y);"),
            ("a.py", "import pdb; pdb.set_trace()"),
            ("a.py", "    breakpoint()"),
            ("a.ts", "  debugger;"),
            ("a.cs", "Debugger.Break();"),
            ("a.php", "var_dump($x);"),
            ("a.rb", "binding.pry"),
        ] {
            assert_eq!(found(path, line, "print('x')\nprintln!(1)"), Some(DEBUG), "{path} {line}");
        }
        for (path, line) in [
            ("a.rs", "println!(\"here\");"),
            ("a.py", "print(x)"),
            ("a.js", "console.log(x)"),
            ("A.java", "System.out.println(x);"),
            ("a.go", "fmt.Println(x)"),
            ("a.c", "printf(\"%d\", x);"),
            ("a.cpp", "std::cout << x;"),
        ] {
            assert_eq!(found(path, line, ""), Some(PRINT), "{path} {line}");
        }
        assert_eq!(found("a.test.ts", "it.only('x', () => {})", ""), Some(ONLY));
        assert_eq!(found("notes.txt", "<<<<<<< HEAD", ""), Some(CONFLICT));
    }

    #[test]
    fn what_is_not_a_leftover() {
        // A file that prints already, a comment, a marked line, look-alikes, other files.
        assert_eq!(found("a.rs", "println!(\"x\");", "fn f() { println!(\"y\"); }"), None);
        assert_eq!(found("a.js", "// console.log(x)", ""), None);
        assert_eq!(found("a.rs", "dbg!(x); // leftover:ok", ""), None);
        assert_eq!(found("a.py", "fingerprint(x)", ""), None);
        assert_eq!(found("a.py", "self.print(x)", ""), None);
        assert_eq!(found("a.c", "snprintf(b, 4, \"x\");", ""), None);
        assert_eq!(found("a.js", "const fit = outfit(x)", ""), None);
        assert_eq!(found("README.md", "console.log(x)", ""), None);
        assert_eq!(found("Makefile", "dbg!(x)", ""), None);
    }

    #[test]
    fn lines_and_odd_differences() {
        let d = diff("src/é b.rs", &["a", "dbg!(1);", "++ not a header", "dbg!(2);"]);
        let l = find(&d, |_| String::new());
        assert_eq!(l.iter().map(|l| l.line).collect::<Vec<_>>(), [5, 7]);
        assert_eq!(l[0].path, "src/é b.rs");
        // Text that looks like a header, a deleted file, a file with no name, nothing.
        let d = "--- a/x.rs\n+++ b/x.rs\n@@ -1 +1,2 @@\n-old\n+++ b/evil.rs\n+dbg!(1);\n--- a/y.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-dbg!(1);\n";
        let l = find(d, |_| String::new());
        assert_eq!((l.len(), l[0].path.as_str(), l[0].line), (1, "x.rs", 2));
        assert!(find("", |_| String::new()).is_empty());
        assert!(find("@@ -x +y @@\n+dbg!(1)\n@@", |_| String::new()).is_empty());
    }

    #[test]
    fn a_real_repository() {
        let dir = std::env::temp_dir().join(format!("coiman-leftovers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let id = ["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "core.autocrlf=false"];
            let out = std::process::Command::new("git").current_dir(&dir).args(id).args(args).output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        };
        git(&["init", "-q"]);
        std::fs::write(dir.join("a.rs"), "fn a() {\n}\n").unwrap();
        std::fs::write(dir.join("b.rs"), "fn b() {\n    println!(\"b\");\n}\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "one"]);
        std::fs::write(dir.join("a.rs"), "fn a() {\n    println!(\"here\");\n}\n").unwrap();
        std::fs::write(dir.join("b.rs"), "fn b() {\n    println!(\"b\");\n    println!(\"c\");\n}\n").unwrap();
        std::fs::write(dir.join("c.rs"), "fn c() { dbg!(1); }\n").unwrap();
        git(&["add", "."]);
        // Changed after staging: what is committed is what is looked at.
        std::fs::write(dir.join("a.rs"), "fn a() {\n}\n").unwrap();
        let repo = Repo::discover(&dir).expect("a repository");
        let l = in_commit(&repo, false).unwrap();
        let got: Vec<(&str, usize)> = l.iter().map(|l| (l.path.as_str(), l.line)).collect();
        assert_eq!(got, [("a.rs", 2), ("c.rs", 1)]);
        // All changes, nothing staged: new files are read, and nothing gets staged.
        git(&["reset", "-q"]);
        std::fs::write(dir.join("d.txt"), "dbg!(1)\n").unwrap();
        let l = in_commit(&repo, true).unwrap();
        let got: Vec<(&str, usize)> = l.iter().map(|l| (l.path.as_str(), l.line)).collect();
        assert_eq!(got, [("c.rs", 1)]);
        assert!(repo.status().unwrap().staged.is_empty());
        // A merge asks only about its conflicts.
        std::fs::write(dir.join("b.rs"), "fn b() {\n    dbg!(2);\n<<<<<<< HEAD\n}\n").unwrap();
        git(&["add", "."]);
        assert_eq!(in_commit(&repo, false).unwrap().len(), 3);
        std::fs::write(dir.join(".git/MERGE_HEAD"), repo.run(&["rev-parse", "HEAD"]).unwrap()).unwrap();
        let l = in_commit(&repo, false).unwrap();
        assert_eq!(l.iter().map(|l| (l.line, l.why)).collect::<Vec<_>>(), [(3, CONFLICT)]);
        // Before the first commit.
        let _ = std::fs::remove_dir_all(dir.join(".git"));
        git(&["init", "-q"]);
        assert_eq!(in_commit(&repo, true).unwrap().iter().filter(|l| l.why == DEBUG).count(), 2);
        git(&["add", "."]);
        assert_eq!(in_commit(&repo, false).unwrap().iter().filter(|l| l.why == DEBUG).count(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
