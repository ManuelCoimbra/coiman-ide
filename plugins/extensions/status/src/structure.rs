//! Suggestions about the project's structure, from its list of files (and, for tests and
//! sizes, what was read of them): missing top-level files, tests, very large files and
//! folders, code at the top that belongs in `src/`, and build output committed to git.

use std::collections::BTreeMap;

use crate::finding::{Finding, dir, name};

/// Lines above which a file is called very large.
pub const LARGE_FILE: usize = 1000;
/// Code files in one folder (not counting its subfolders) above which it is called very large.
pub const LARGE_FOLDER: usize = 40;

/// A language by file extension, and whether it is code (rather than docs or settings).
pub fn language(path: &str) -> Option<(&'static str, bool)> {
    let file = name(path);
    let ext = file.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase())?;
    Some(match ext.as_str() {
        "rs" => ("Rust", true),
        "py" | "pyi" => ("Python", true),
        "js" | "mjs" | "cjs" | "jsx" => ("JavaScript", true),
        "ts" | "tsx" | "mts" | "cts" => ("TypeScript", true),
        "go" => ("Go", true),
        "java" => ("Java", true),
        "kt" | "kts" => ("Kotlin", true),
        "cs" => ("C#", true),
        "c" | "h" => ("C", true),
        "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => ("C++", true),
        "rb" => ("Ruby", true),
        "php" => ("PHP", true),
        "swift" => ("Swift", true),
        "dart" => ("Dart", true),
        "lua" => ("Lua", true),
        "zig" => ("Zig", true),
        "sh" | "bash" => ("Shell", true),
        "ps1" => ("PowerShell", true),
        "html" | "htm" => ("HTML", true),
        "css" | "scss" | "sass" | "less" => ("CSS", true),
        "sql" => ("SQL", true),
        "md" | "markdown" | "rst" | "adoc" => ("Docs", false),
        "toml" | "yaml" | "yml" | "json" | "xml" | "ini" => ("Settings", false),
        _ => return None,
    })
}

pub fn is_code(path: &str) -> bool {
    language(path).is_some_and(|(_, code)| code) && !is_generated(path)
}

/// Files made by tools, not written by hand.
fn is_generated(path: &str) -> bool {
    let n = name(path);
    n.contains(".min.")
        || n.ends_with(".d.ts")
        || n.ends_with(".pb.go")
        || n.ends_with("_pb2.py")
        || n.contains(".generated.")
}

/// The files and folders in each language: (language, files), most first.
pub fn languages(files: &[String]) -> Vec<(&'static str, usize)> {
    let mut by: BTreeMap<&'static str, usize> = BTreeMap::new();
    for f in files {
        if let Some((lang, _)) = language(f) {
            *by.entry(lang).or_default() += 1;
        }
    }
    let mut v: Vec<_> = by.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    v
}

fn at_top(files: &[String], pred: impl Fn(&str) -> bool) -> bool {
    files.iter().any(|f| !f.contains('/') && pred(&f.to_ascii_lowercase()))
}

/// README, LICENSE, `.gitignore` and `.editorconfig` at the top of the folder.
pub fn top_files(files: &[String], out: &mut Vec<Finding>) {
    if !at_top(files, |f| f.starts_with("readme")) {
        out.push(
            Finding::new("missing-readme", "", 0, "No README")
                .why("A README is the first thing people (and package registries) show: what the project is, how to build and run it.")
                .fix("Add `README.md` with what it does, how to build it, and how to run its tests."),
        );
    }
    if !at_top(files, |f| {
        f.starts_with("license") || f.starts_with("licence") || f.starts_with("copying") || f.starts_with("unlicense")
    }) {
        out.push(
            Finding::new("missing-license", "", 0, "No LICENSE file")
                .why("Without a licence, others may not legally use, change or share the code, even when it is public.")
                .fix("Add `LICENSE` with the licence's full text (and name it in the package manifest)."),
        );
    }
    if !at_top(files, |f| f == ".gitignore") {
        out.push(
            Finding::new("missing-gitignore", "", 0, "No `.gitignore`")
                .why("Without one, build output, dependencies and editor files end up committed by accident.")
                .fix("Add `.gitignore` with the build folders of the project's languages (`target/`, `node_modules/`, `__pycache__/`, `dist/`).")
        );
    }
    if !at_top(files, |f| f == ".editorconfig") {
        out.push(
            Finding::new("missing-editorconfig", "", 0, "No `.editorconfig`")
                .why("It keeps indentation, line endings and the final newline the same in every editor people use.")
                .fix("Add `.editorconfig` with `root = true` and the indentation the code already uses."),
        );
    }
}

/// A test by its path, by each language's naming.
pub fn is_test_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let n = name(&lower);
    let in_test_dir = lower
        .split('/')
        .rev()
        .skip(1)
        .any(|d| matches!(d, "test" | "tests" | "__tests__" | "spec" | "specs" | "testing"));
    let stem = n.rsplit_once('.').map_or(n, |(s, _)| s);
    in_test_dir
        || n.starts_with("test_")
        || stem.ends_with("_test")
        || stem.ends_with("_spec")
        || stem.ends_with(".test")
        || stem.ends_with(".spec")
        || (is_code(path)
            && (name(path).ends_with("Test.java")
                || name(path).ends_with("Tests.java")
                || name(path).ends_with("Test.kt")
                || name(path).ends_with("Tests.cs")))
}

/// Tests: none at all (`rust_tests`: a Rust file holds `#[test]`), or tests in the source
/// folders of languages that keep them apart (Maven and Gradle's `src/main`, Python's `src/`).
pub fn tests(files: &[String], rust_tests: bool, out: &mut Vec<Finding>) {
    let code = files.iter().filter(|f| is_code(f)).count();
    if code == 0 {
        return;
    }
    let tests: Vec<&String> = files.iter().filter(|f| is_code(f) && is_test_path(f)).collect();
    if tests.is_empty() && !rust_tests {
        out.push(
            Finding::new("no-tests", "", 0, "No tests found")
                .why("Without tests, every change has to be checked by hand, and what broke is found by users.")
                .fix("Add a first test for the most used function, in the place the language expects (`tests/`, `src/test/`, `*_test.go`, `test_*.py`)."),
        );
        return;
    }
    let java: Vec<&&String> = tests.iter().filter(|f| f.contains("src/main/")).collect();
    if let Some(first) = java.first() {
        out.push(
            Finding::new("tests-in-main", first, 1, format!("{} test files in `src/main`", java.len()))
                .why("Maven and Gradle build `src/main` into the program and run tests from `src/test`; tests here ship and don't run.")
                .fix("Move them to the same package under `src/test/java` (or `src/test/kotlin`)."),
        );
    }
    let python: Vec<&&String> = tests
        .iter()
        .filter(|f| f.starts_with("src/") && f.ends_with(".py") && !f.contains("/tests/") && !f.contains("/test/"))
        .collect();
    if let Some(first) = python.first() {
        out.push(
            Finding::new("tests-in-src", first, 1, format!("{} test files mixed into `src/`", python.len()))
                .why("With the `src/` layout, everything under it is packaged: tests next to the code ship with it, and pytest's convention is a `tests/` folder beside `src/`.")
                .fix("Move them to `tests/` at the top of the project."),
        );
    }
}

/// Files over `LARGE_FILE` lines: (path, lines).
pub fn large_files(lines: &[(String, usize)], out: &mut Vec<Finding>) {
    let mut big: Vec<&(String, usize)> = lines.iter().filter(|(_, n)| *n > LARGE_FILE).collect();
    big.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (path, n) in big {
        out.push(
            Finding::new("large-file", path, 1, format!("{n} lines"))
                .why(format!(
                    "Files over {LARGE_FILE} lines are hard to read and review, and merge conflicts gather in them."
                ))
                .fix("Split it by what its parts do into modules or files of their own."),
        );
    }
}

/// Folders with more than `LARGE_FOLDER` code files right in them.
pub fn large_folders(files: &[String], out: &mut Vec<Finding>) {
    let mut by: BTreeMap<&str, usize> = BTreeMap::new();
    for f in files.iter().filter(|f| is_code(f)) {
        *by.entry(dir(f)).or_default() += 1;
    }
    for (d, n) in by {
        if n > LARGE_FOLDER {
            let shown = if d.is_empty() { "The top folder".to_owned() } else { format!("`{d}/`") };
            out.push(
                Finding::new("large-folder", d, 0, format!("{shown} holds {n} code files"))
                    .why(format!("More than {LARGE_FOLDER} files side by side are hard to find one's way in; folders by feature or layer say how the code is split."))
                    .fix("Group the files into subfolders by what they are for."),
            );
        }
    }
}

/// Files at the top that tools expect at the top, not code that belongs in `src/`.
const TOP_TOOLS: [&str; 11] = [
    "setup.py",
    "conftest.py",
    "noxfile.py",
    "manage.py",
    "fabfile.py",
    "tasks.py",
    "build.rs",
    "dodo.py",
    "wsgi.py",
    "asgi.py",
    "__init__.py",
];

/// Code at the top of the folder when the project's build file expects it in `src/`.
pub fn top_sources(files: &[String], out: &mut Vec<Finding>) {
    let top = |ext: &str| -> Vec<&String> {
        files
            .iter()
            .filter(|f| {
                !f.contains('/') && f.ends_with(ext) && !TOP_TOOLS.contains(&f.as_str()) && !f.contains(".config.")
            })
            .collect()
    };
    let has = |n: &str| files.iter().any(|f| f == n);
    let mut push = |found: Vec<&String>, at_least: usize, lang: &str, wants: &str| {
        if found.len() >= at_least {
            let list: Vec<&str> = found.iter().take(4).map(|s| s.as_str()).collect();
            let more = if found.len() > 4 { format!(" and {} more", found.len() - 4) } else { String::new() };
            out.push(
                Finding::new("code-at-top", found[0], 1, format!("{lang} code at the top: {}{more}", list.join(", ")))
                    .why(format!("{wants}; code at the top mixes with the build and settings files."))
                    .fix("Move it into `src/` and point the build file there."),
            );
        }
    };
    if has("Cargo.toml") {
        push(top(".rs"), 1, "Rust", "Cargo looks for `src/main.rs` and `src/lib.rs`");
    }
    if has("pom.xml") || has("build.gradle") || has("build.gradle.kts") {
        let mut jvm = top(".java");
        jvm.extend(top(".kt"));
        push(jvm, 1, "Java", "Maven and Gradle look for code in `src/main/java`");
    }
    if has("pyproject.toml") || has("setup.py") {
        push(top(".py"), 2, "Python", "Packaging tools and pytest work best with the code in `src/<package>/`");
    }
    if has("package.json") && has("tsconfig.json") {
        push(
            top(".ts").into_iter().filter(|f| !f.ends_with(".d.ts")).collect(),
            2,
            "TypeScript",
            "TypeScript projects keep code in `src/` and build into `dist/`",
        );
    }
}

/// Folders of build output, by their name.
pub const OUTPUT_DIRS: [&str; 4] = ["target", "node_modules", "dist", "__pycache__"];

/// What `git ls-files` lists in build output folders: each folder and how many files.
pub fn committed_output(listing: &str) -> Vec<(String, usize)> {
    let mut by: BTreeMap<String, usize> = BTreeMap::new();
    for path in listing.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let parts: Vec<&str> = path.split('/').collect();
        if let Some(i) = parts[..parts.len().saturating_sub(1)].iter().position(|p| OUTPUT_DIRS.contains(p)) {
            *by.entry(parts[..=i].join("/")).or_default() += 1;
        }
    }
    by.into_iter().collect()
}

pub fn committed(folders: &[(String, usize)], out: &mut Vec<Finding>) {
    for (folder, n) in folders {
        out.push(
            Finding::new("committed-output", folder, 0, format!("`{folder}/` is in git ({n} files)"))
                .why("Build output and installed packages are made again from the code; in git they bloat the history and cause conflicts on every build.")
                .fix(format!("Run `git rm -r --cached {folder}` and add `{}/` to `.gitignore`.", name(folder))),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn rules(v: &[Finding]) -> Vec<(&str, &str, &str)> {
        v.iter().map(|f| (f.rule, f.path.as_str(), f.what.as_str())).collect()
    }

    #[test]
    fn languages_counted() {
        let f = files(&["a.rs", "b.rs", "c.py", "README.md", "x.bin"]);
        assert_eq!(languages(&f), vec![("Rust", 2), ("Docs", 1), ("Python", 1)]);
        assert!(is_code("src/a.ts") && !is_code("a.min.js") && !is_code("types.d.ts") && !is_code("README.md"));
    }

    #[test]
    fn missing_top_files() {
        let mut out = Vec::new();
        top_files(&files(&["src/main.rs", "docs/README.md"]), &mut out);
        let r: Vec<&str> = out.iter().map(|f| f.rule).collect();
        assert_eq!(r, vec!["missing-readme", "missing-license", "missing-gitignore", "missing-editorconfig"]);
        out.clear();
        top_files(&files(&["Readme.rst", "LICENCE-MIT", ".gitignore", ".editorconfig"]), &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn test_paths() {
        for t in [
            "tests/it.rs",
            "src/test/java/a/FooTest.java",
            "pkg/foo_test.go",
            "test_a.py",
            "web/a.test.ts",
            "web/__tests__/b.js",
            "spec/a_spec.rb",
            "src/FooTests.cs",
        ] {
            assert!(is_test_path(t), "{t}");
        }
        for t in ["src/main.rs", "src/contest.py", "src/latest.js", "src/Testing.java"] {
            assert!(!is_test_path(t), "{t}");
        }
    }

    #[test]
    fn no_tests_unless_rust_has_them() {
        let f = files(&["src/main.rs", "README.md"]);
        let mut out = Vec::new();
        tests(&f, false, &mut out);
        assert_eq!(rules(&out), vec![("no-tests", "", "No tests found")]);
        out.clear();
        tests(&f, true, &mut out);
        assert!(out.is_empty());
        tests(&files(&["README.md"]), false, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn tests_mixed_into_source() {
        let f = files(&[
            "src/main/java/a/Foo.java",
            "src/main/java/a/FooTest.java",
            "src/pkg/core.py",
            "src/pkg/test_core.py",
            "src/pkg/tests/test_ok.py",
            "tests/test_fine.py",
        ]);
        let mut out = Vec::new();
        tests(&f, false, &mut out);
        assert_eq!(
            rules(&out),
            vec![
                ("tests-in-main", "src/main/java/a/FooTest.java", "1 test files in `src/main`"),
                ("tests-in-src", "src/pkg/test_core.py", "1 test files mixed into `src/`"),
            ]
        );
    }

    #[test]
    fn large_files_and_folders() {
        let mut out = Vec::new();
        large_files(&[("a.rs".into(), 1000), ("b.rs".into(), 1500), ("c.rs".into(), 3000)], &mut out);
        assert_eq!(rules(&out), vec![("large-file", "c.rs", "3000 lines"), ("large-file", "b.rs", "1500 lines")]);
        out.clear();
        let mut f: Vec<String> = (0..41).map(|i| format!("src/m{i}.rs")).collect();
        f.extend((0..40).map(|i| format!("lib/m{i}.rs")));
        f.extend((0..50).map(|i| format!("icons/i{i}.png")));
        large_folders(&f, &mut out);
        assert_eq!(rules(&out), vec![("large-folder", "src", "`src/` holds 41 code files")]);
    }

    #[test]
    fn code_at_the_top() {
        let mut out = Vec::new();
        top_sources(&files(&["Cargo.toml", "main.rs", "build.rs", "src/lib.rs"]), &mut out);
        assert_eq!(rules(&out), vec![("code-at-top", "main.rs", "Rust code at the top: main.rs")]);
        out.clear();
        top_sources(&files(&["pyproject.toml", "app.py", "conftest.py"]), &mut out);
        assert!(out.is_empty(), "one module at the top is fine");
        top_sources(&files(&["pyproject.toml", "app.py", "util.py", "noxfile.py"]), &mut out);
        assert_eq!(rules(&out), vec![("code-at-top", "app.py", "Python code at the top: app.py, util.py")]);
        out.clear();
        top_sources(&files(&["package.json", "tsconfig.json", "a.ts", "b.ts", "vite.config.ts", "env.d.ts"]), &mut out);
        assert_eq!(rules(&out), vec![("code-at-top", "a.ts", "TypeScript code at the top: a.ts, b.ts")]);
        out.clear();
        top_sources(&files(&["main.rs"]), &mut out);
        assert!(out.is_empty(), "no Cargo.toml, no rule");
    }

    #[test]
    fn committed_build_output() {
        let listing =
            "target/debug/a\ntarget/debug/b\nweb/node_modules/x/index.js\nsrc/target.rs\npkg/__pycache__/a.pyc\n";
        let folders = committed_output(listing);
        assert_eq!(
            folders,
            vec![("pkg/__pycache__".to_owned(), 1), ("target".to_owned(), 2), ("web/node_modules".to_owned(), 1)]
        );
        let mut out = Vec::new();
        committed(&folders, &mut out);
        assert_eq!(out[1].what, "`target/` is in git (2 files)");
        assert_eq!(out[2].fix, "Run `git rm -r --cached web/node_modules` and add `node_modules/` to `.gitignore`.");
    }
}
