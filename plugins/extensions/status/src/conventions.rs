//! Outdated project conventions, file by file: each rule reads one file's text and says what
//! it found, why it is outdated and what to use now. Version floors come from `versions`.

use crate::finding::{Finding, line_of, name};
use crate::versions::{self, JAVA, NODE, PYTHON, RUST_EDITION};

// ----- TOML, line by line ------------------------------------------------------------------------

/// A `key = value` line of a TOML file, with the table it sits under.
#[derive(Debug, PartialEq, Eq)]
pub struct TomlLine {
    /// 1-based.
    pub line: usize,
    pub table: String,
    pub key: String,
    /// As written, with a comment at its end left out.
    pub value: String,
}

/// The `key = value` lines of a TOML file and the line of each table header. Enough for the
/// flat keys the rules look at; arrays and inline tables spanning lines are skipped.
pub fn toml_lines(text: &str) -> (Vec<TomlLine>, Vec<(String, usize)>) {
    let mut out = Vec::new();
    let mut headers = Vec::new();
    let mut table = String::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            let inner = line.trim_start_matches('[');
            let inner = inner.split(']').next().unwrap_or("");
            table = inner.trim().replace([' ', '"'], "");
            headers.push((table.clone(), i + 1));
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = strip_comment(value.trim());
        out.push(TomlLine { line: i + 1, table: table.clone(), key: key.trim().replace(['"', ' '], ""), value });
    }
    (out, headers)
}

/// A TOML value without the comment after it (a `#` outside quotes).
fn strip_comment(v: &str) -> String {
    let mut quote = None;
    for (i, c) in v.char_indices() {
        match (c, quote) {
            ('"' | '\'', None) => quote = Some(c),
            (q, Some(open)) if q == open => quote = None,
            ('#', None) => return v[..i].trim().to_owned(),
            _ => {}
        }
    }
    v.to_owned()
}

/// A value without its quotes.
pub fn unquote(v: &str) -> &str {
    v.trim().trim_matches(|c| c == '"' || c == '\'')
}

// ----- Rust ---------------------------------------------------------------------------------------

/// What a `Cargo.toml` says about its edition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cargo {
    /// It has a `[package]`.
    pub package: bool,
    pub edition: Option<u32>,
    /// `edition.workspace = true`.
    pub inherits: bool,
    /// `[workspace.package] edition`.
    pub workspace_edition: Option<u32>,
}

impl Cargo {
    /// The edition its code is built with, given the workspace's (2015 when none is set).
    pub fn effective(&self, workspace: Option<u32>) -> u32 {
        if self.inherits { workspace.unwrap_or(2015) } else { self.edition.unwrap_or(2015) }
    }
}

/// Settings that are Cargo's defaults already: (profile, key, values that equal the default).
const PROFILE_DEFAULTS: &[(&str, &str, &[&str])] = &[
    ("release", "opt-level", &["3"]),
    ("release", "debug", &["false", "0", "none"]),
    ("release", "debug-assertions", &["false"]),
    ("release", "overflow-checks", &["false"]),
    ("release", "lto", &["false"]),
    ("release", "panic", &["unwind"]),
    ("release", "incremental", &["false"]),
    ("release", "codegen-units", &["16"]),
    ("release", "rpath", &["false"]),
    ("dev", "opt-level", &["0"]),
    ("dev", "debug", &["true", "2", "full"]),
    ("dev", "debug-assertions", &["true"]),
    ("dev", "overflow-checks", &["true"]),
    ("dev", "lto", &["false"]),
    ("dev", "panic", &["unwind"]),
    ("dev", "incremental", &["true"]),
    ("dev", "codegen-units", &["256"]),
    ("dev", "rpath", &["false"]),
];

pub fn cargo(path: &str, text: &str, out: &mut Vec<Finding>) -> Cargo {
    let (lines, headers) = toml_lines(text);
    let mut c = Cargo { package: headers.iter().any(|(t, _)| t == "package"), ..Cargo::default() };
    let mut edition_line = 0;
    let mut workspace_line = 0;
    for l in &lines {
        match (l.table.as_str(), l.key.as_str()) {
            ("package", "edition") if l.value.starts_with('{') => c.inherits = l.value.contains("workspace"),
            ("package", "edition") => {
                c.edition = unquote(&l.value).parse().ok();
                edition_line = l.line;
            }
            ("package", "edition.workspace") => c.inherits = unquote(&l.value) == "true",
            ("workspace.package", "edition") => {
                c.workspace_edition = unquote(&l.value).parse().ok();
                workspace_line = l.line;
            }
            (table, key) => {
                let Some(profile) = table.strip_prefix("profile.") else { continue };
                let value = unquote(&l.value);
                if PROFILE_DEFAULTS.iter().any(|(p, k, vs)| *p == profile && *k == key && vs.contains(&value)) {
                    out.push(
                        Finding::new("cargo-profile-default", path, l.line, format!("`{key} = {}` in [{table}]", l.value))
                            .why("Cargo already uses this value for this profile, so the line changes nothing and hides the settings that do.")
                            .fix("Remove the line."),
                    );
                }
            }
        }
    }
    let why = "Older editions miss the newer language rules (disjoint closure captures, the newer prelude, \
               `IntoIterator` for arrays) and new crates and examples assume 2021 or later.";
    if c.package && !c.inherits {
        match c.edition {
            None => {
                let at = headers.iter().find(|(t, _)| t == "package").map_or(1, |(_, l)| *l);
                out.push(
                    Finding::new("cargo-edition", path, at, "No `edition` in [package]: Cargo builds it as 2015")
                        .why(why)
                        .fix("Add `edition = \"2024\"` (or 2021) to [package], then run `cargo fix --edition`."),
                );
            }
            Some(e) if e < RUST_EDITION => out.push(
                Finding::new("cargo-edition", path, edition_line, format!("`edition = \"{e}\"`"))
                    .why(why)
                    .fix("Run `cargo fix --edition`, then set `edition = \"2024\"` (or 2021)."),
            ),
            _ => {}
        }
    }
    if let Some(e) = c.workspace_edition.filter(|e| *e < RUST_EDITION) {
        out.push(
            Finding::new("cargo-edition", path, workspace_line, format!("`edition = \"{e}\"` in [workspace.package]"))
                .why(why)
                .fix("Run `cargo fix --edition` in the members, then set `edition = \"2024\"` (or 2021)."),
        );
    }
    c
}

/// Crates `extern crate` is still needed or harmless for.
const EXTERN_KEPT: [&str; 5] = ["alloc", "core", "std", "test", "self"];

/// `extern crate` in 2018+ code and `try!` anywhere, in a Rust file built with `edition`.
pub fn rust_source(path: &str, text: &str, edition: Option<u32>, out: &mut Vec<Finding>) {
    let mut externs: Vec<(usize, String)> = Vec::new();
    let mut tries: Vec<usize> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.starts_with("//") {
            continue;
        }
        let code = line.split("//").next().unwrap_or(line);
        if let Some(at) = code.find("extern crate ") {
            let before = code[..at].trim();
            if before.is_empty() || before == "pub" || (before.starts_with("#[") && before.ends_with(']')) {
                let crate_name: String =
                    code[at + 13..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                if !crate_name.is_empty() && !EXTERN_KEPT.contains(&crate_name.as_str()) {
                    externs.push((i + 1, crate_name));
                }
            }
        }
        let mut from = 0;
        while let Some(at) = code[from..].find("try!(") {
            let at = from + at;
            let before = code[..at].chars().next_back();
            let ok = before.is_none_or(|c| !(c.is_alphanumeric() || c == '_')) || code[..at].ends_with("r#");
            if ok {
                tries.push(i + 1);
            }
            from = at + 5;
        }
    }
    if edition.is_some_and(|e| e >= 2018) && !externs.is_empty() {
        let names: Vec<&str> = externs.iter().map(|(_, n)| n.as_str()).collect();
        out.push(
            Finding::new("rust-extern-crate", path, externs[0].0, format!("`extern crate` ({})", names.join(", ")))
                .why("Since the 2018 edition, crates in Cargo.toml are in scope by themselves; `extern crate` is only needed for `alloc` and the like.")
                .fix("Remove the lines; import macros with `use the_crate::the_macro;` instead of `#[macro_use]`."),
        );
    }
    if let Some(first) = tries.first() {
        let times = if tries.len() == 1 { String::new() } else { format!(" ({} times)", tries.len()) };
        out.push(
            Finding::new("rust-try-macro", path, *first, format!("`try!`{times}"))
                .why("`try!` was replaced by the `?` operator in 2016, and `try` is a reserved word since the 2018 edition.")
                .fix("Write `expr?` instead of `try!(expr)`."),
        );
    }
}

// ----- Python -------------------------------------------------------------------------------------

fn python_floor(path: &str, line: usize, spec: &str, out: &mut Vec<Finding>) {
    let Some(v) = versions::lowest_allowed(spec) else { return };
    if v.0 == 3 && v < PYTHON || v.0 < 3 {
        out.push(
            Finding::new("python-version", path, line, format!("Python {}.{} allowed (`{spec}`)", v.0, v.1))
                .why(format!(
                    "Python {}.{} and older get no more security fixes; tools and libraries are dropping them.",
                    PYTHON.0,
                    PYTHON.1 - 1
                ))
                .fix(format!("Require `>={}.{}` and test on it.", PYTHON.0, PYTHON.1)),
        );
    }
}

/// `pyproject.toml`: its Python floor. True when it holds project metadata ([project] or Poetry's).
pub fn pyproject(path: &str, text: &str, out: &mut Vec<Finding>) -> bool {
    let (lines, headers) = toml_lines(text);
    for l in &lines {
        let python = (l.table == "project" && l.key == "requires-python")
            || (l.table == "tool.poetry.dependencies" && l.key == "python");
        if python {
            python_floor(path, l.line, unquote(&l.value), out);
        }
    }
    headers.iter().any(|(t, _)| t == "project" || t == "tool.poetry")
}

/// `setup.py`: its `python_requires`.
pub fn setup_py(path: &str, text: &str, out: &mut Vec<Finding>) {
    if let Some(at) = text.find("python_requires") {
        let rest = &text[at..];
        let line = line_of(text, at);
        if let Some(q) = rest.find(['"', '\'']) {
            let quote = &rest[q..q + 1];
            if let Some(end) = rest[q + 1..].find(quote) {
                python_floor(path, line, &rest[q + 1..q + 1 + end], out);
            }
        }
    }
}

/// `setup.cfg`: true when it holds the package's metadata; its `python_requires` too.
pub fn setup_cfg(path: &str, text: &str, out: &mut Vec<Finding>) -> bool {
    for (i, l) in text.lines().enumerate() {
        if let Some((k, v)) = l.split_once('=')
            && k.trim() == "python_requires"
        {
            python_floor(path, i + 1, v.trim(), out);
        }
    }
    text.lines().any(|l| l.trim() == "[metadata]")
}

pub fn setup_py_alone(path: &str) -> Finding {
    Finding::new("python-setup-py", path, 1, "`setup.py` with no `pyproject.toml`")
        .why("Running `setup.py` directly is deprecated; pip and build look for `pyproject.toml` to know how to build the package.")
        .fix("Move the metadata to a [project] table in `pyproject.toml` with a [build-system]; keep `setup.py` only for build code, if any.")
}

pub fn setup_cfg_alone(path: &str) -> Finding {
    Finding::new("python-setup-cfg", path, 1, "Package metadata only in `setup.cfg`")
        .why("The standard place for metadata is the [project] table of `pyproject.toml` (PEP 621), which every build tool reads.")
        .fix("Move [metadata] and [options] to `pyproject.toml` ([project], [build-system]).")
}

// ----- JavaScript and TypeScript ------------------------------------------------------------------

/// The keys of a JSON object (its top level), with the byte offset of each value.
pub fn json_keys(text: &str) -> Vec<(String, usize)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            b'"' => {
                let start = i + 1;
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                let s = &text[start..i.min(text.len())];
                if depth == 1 {
                    let mut j = i + 1;
                    while j < b.len() && b[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if j < b.len() && b[j] == b':' {
                        j += 1;
                        while j < b.len() && b[j].is_ascii_whitespace() {
                            j += 1;
                        }
                        out.push((s.to_owned(), j));
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// The JSON value at `at`: a string's text, or the whole object or array.
fn json_value(text: &str, at: usize) -> &str {
    let rest = &text[at..];
    if let Some(s) = rest.strip_prefix('"') {
        return s.split('"').next().unwrap_or("");
    }
    if rest.starts_with('{') || rest.starts_with('[') {
        let mut depth = 0;
        for (i, c) in rest.char_indices() {
            match c {
                '{' | '[' => depth += 1,
                '}' | ']' => {
                    depth -= 1;
                    if depth == 0 {
                        return &rest[..=i];
                    }
                }
                _ => {}
            }
        }
        return rest;
    }
    rest.split([',', '}', '\n']).next().unwrap_or("").trim()
}

/// What a `package.json` says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Package {
    /// Its `"type"` ("module", "commonjs"), if set.
    pub module_type: Option<String>,
}

pub fn package_json(path: &str, text: &str, out: &mut Vec<Finding>) -> Package {
    let keys = json_keys(text);
    let mut p = Package::default();
    for (key, at) in &keys {
        match key.as_str() {
            "type" => p.module_type = Some(json_value(text, *at).to_owned()),
            "engines" => {
                let obj = json_value(text, *at);
                for (k, vat) in json_keys(obj) {
                    if k != "node" {
                        continue;
                    }
                    let spec = json_value(obj, vat);
                    if let Some(v) = versions::lowest_allowed(spec)
                        && v.0 < NODE
                    {
                        out.push(
                            Finding::new(
                                "node-engine",
                                path,
                                line_of(text, at + vat),
                                format!("Node.js {} allowed (`{spec}`)", v.0),
                            )
                            .why(format!("Node.js {} and older get no more fixes, security ones included.", NODE - 2))
                            .fix(format!("Require `>={NODE}` in `engines.node` and test on it.")),
                        );
                    }
                }
            }
            "eslintConfig" => out.push(
                Finding::new("eslint-legacy", path, line_of(text, *at), "ESLint settings in `eslintConfig`")
                    .why("ESLint 9 reads only the flat config file by default, and ESLint 10 drops the old format.")
                    .fix("Move the settings to `eslint.config.js` (`npx @eslint/migrate-config` converts them)."),
            ),
            _ => {}
        }
    }
    p
}

/// `package-lock.json` in the format npm 6 wrote.
pub fn package_lock(path: &str, text: &str, out: &mut Vec<Finding>) {
    for (key, at) in json_keys(text) {
        if key == "lockfileVersion" && json_value(text, at) == "1" {
            out.push(
                Finding::new("npm-lockfile-v1", path, line_of(text, at), "`lockfileVersion: 1`")
                    .why("Version 1 is what npm 6 wrote; newer npm rewrites it on every install and it lacks what they record.")
                    .fix("Run `npm install` with npm 9 or later and commit the lockfile it writes (version 3)."),
            );
        }
    }
}

/// Uses `import`/`export` statements (not `import()`, which CommonJS has too).
pub fn is_esm(text: &str) -> bool {
    text.lines().map(str::trim_start).any(|l| {
        (l.starts_with("import ") && (l.contains(" from ") || l.contains("import '") || l.contains("import \"")))
            || l.starts_with("import {")
            || l.starts_with("export default ")
            || l.starts_with("export const ")
            || l.starts_with("export function ")
            || l.starts_with("export class ")
            || l.starts_with("export {")
            || l.starts_with("export async ")
    })
}

pub fn type_missing(package: &str, example: &str) -> Finding {
    Finding::new("node-type-missing", package, 1, format!("No `\"type\"`, but `{example}` uses `import`/`export`"))
        .why("Node.js reads `.js` files as CommonJS unless `package.json` says `\"type\": \"module\"`; it guesses, slower and with a warning.")
        .fix("Add `\"type\": \"module\"` (or rename the files to `.mjs`).")
}

/// The old ESLint config files.
pub const ESLINTRC: [&str; 7] = [
    ".eslintrc",
    ".eslintrc.js",
    ".eslintrc.cjs",
    ".eslintrc.json",
    ".eslintrc.yml",
    ".eslintrc.yaml",
    ".eslintrc.mjs",
];

pub fn is_flat_eslint(file: &str) -> bool {
    file.starts_with("eslint.config.")
}

pub fn eslintrc(path: &str) -> Finding {
    Finding::new("eslint-legacy", path, 1, format!("`{}`", name(path)))
        .why("ESLint 9 reads only the flat config file by default, and ESLint 10 drops the old format.")
        .fix("Move it to `eslint.config.js` (`npx @eslint/migrate-config` converts it).")
}

// ----- Java and Kotlin ----------------------------------------------------------------------------

fn java_floor(path: &str, line: usize, what: String, v: u32, out: &mut Vec<Finding>) {
    if v < JAVA {
        out.push(
            Finding::new("java-version", path, line, what)
                .why(format!(
                    "Java {v} is from {}; many libraries now need 11 or 17, and it misses the newer language and APIs.",
                    if v >= 8 { "2014" } else { "before 2014" }
                ))
                .fix("Target 17 or 21 (a long-term release), with `release` rather than `source` and `target`."),
        );
    }
}

/// Maven properties and compiler settings that hold a Java version.
const MAVEN_TAGS: [&str; 7] = [
    "maven.compiler.source",
    "maven.compiler.target",
    "maven.compiler.release",
    "java.version",
    "source",
    "target",
    "release",
];

pub fn maven(path: &str, text: &str, out: &mut Vec<Finding>) {
    for (i, line) in text.lines().enumerate() {
        for tag in MAVEN_TAGS {
            let open = format!("<{tag}>");
            let Some(at) = line.find(&open) else { continue };
            let rest = &line[at + open.len()..];
            let Some(end) = rest.find("</") else { continue };
            let value = rest[..end].trim();
            if let Some(v) = versions::java(value) {
                java_floor(path, i + 1, format!("`<{tag}>{value}</{tag}>`"), v, out);
            }
        }
    }
}

/// Gradle settings that hold a Java version.
const GRADLE_KEYS: [&str; 6] = [
    "sourceCompatibility",
    "targetCompatibility",
    "jvmTarget",
    "JavaLanguageVersion.of(",
    "JvmTarget.JVM_",
    "languageVersion",
];

/// Old Gradle configurations and what replaced them.
const GRADLE_CONFIGS: [(&str, &str); 6] = [
    ("compile", "implementation (or api)"),
    ("testCompile", "testImplementation"),
    ("runtime", "runtimeOnly"),
    ("testRuntime", "testRuntimeOnly"),
    ("androidTestCompile", "androidTestImplementation"),
    ("provided", "compileOnly"),
];

pub fn gradle(path: &str, text: &str, out: &mut Vec<Finding>) {
    let mut configs: Vec<(usize, &str, &str)> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.starts_with("//") {
            continue;
        }
        for key in GRADLE_KEYS {
            let Some(at) = line.find(key) else { continue };
            let rest = &line[at + key.len()..];
            if let Some(v) = versions::java(rest) {
                java_floor(path, i + 1, format!("`{line}`"), v, out);
                break;
            }
        }
        for (old, new) in GRADLE_CONFIGS {
            if let Some(rest) = line.strip_prefix(old)
                && rest.starts_with([' ', '(', '\'', '"'])
                && !rest.trim_start().starts_with('=')
                && !rest.trim_start().starts_with('{')
            {
                configs.push((i + 1, old, new));
            }
        }
    }
    let mut seen: Vec<&str> = Vec::new();
    for (line, old, new) in &configs {
        if seen.contains(old) {
            continue;
        }
        seen.push(old);
        let n = configs.iter().filter(|(_, o, _)| o == old).count();
        let times = if n == 1 { String::new() } else { format!(" ({n} times)") };
        out.push(
            Finding::new("gradle-configuration", path, *line, format!("`{old}` dependencies{times}"))
                .why("Gradle 7 removed these configurations: the build fails on current Gradle.")
                .fix(format!("Use `{new}`.")),
        );
    }
}

// ----- CI -----------------------------------------------------------------------------------------

/// CI files of services that are gone or no longer run them: (path, service, what happened).
pub const GONE_CI: [(&str, &str, &str); 5] = [
    (
        ".travis.yml",
        "Travis CI",
        "travis-ci.org closed in 2021 and Travis CI is no longer free for open source; nothing may run this file",
    ),
    ("circle.yml", "CircleCI 1.0", "CircleCI 1.0 was turned off in 2018; CircleCI reads `.circleci/config.yml`"),
    ("wercker.yml", "Wercker", "Wercker was shut down in 2022"),
    ("shippable.yml", "Shippable", "Shippable was shut down after JFrog bought it in 2019"),
    (
        ".github/main.workflow",
        "GitHub Actions (HCL)",
        "the HCL workflow format was turned off in 2019; GitHub Actions reads YAML in `.github/workflows/`",
    ),
];

pub fn gone_ci(path: &str) -> Option<Finding> {
    let (_, service, what) = GONE_CI.iter().find(|(p, ..)| *p == path)?;
    Some(
        Finding::new("ci-gone", path, 1, format!("`{path}` ({service})"))
            .why(format!("{}.", capitalise(what)))
            .fix("Delete it, and move the build to a CI that runs (GitHub Actions in `.github/workflows/`, GitLab CI, or another)."),
    )
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(v: &[Finding]) -> Vec<(&str, usize, &str)> {
        v.iter().map(|f| (f.rule, f.line, f.what.as_str())).collect()
    }

    #[test]
    fn toml_lines_and_comments() {
        let (l, h) = toml_lines("# top\n[package]\nname = \"a\" # the name\n[profile.release]\nlto = \"a#b\"\n");
        assert_eq!(h, vec![("package".into(), 2), ("profile.release".into(), 4)]);
        assert_eq!(l[0], TomlLine { line: 3, table: "package".into(), key: "name".into(), value: "\"a\"".into() });
        assert_eq!(l[1].value, "\"a#b\"");
    }

    #[test]
    fn cargo_edition_missing_old_and_fine() {
        let mut out = Vec::new();
        let c = cargo("Cargo.toml", "[package]\nname = \"a\"\nversion = \"0.1.0\"\n", &mut out);
        assert_eq!(c.effective(None), 2015);
        assert_eq!(rules(&out), vec![("cargo-edition", 1, "No `edition` in [package]: Cargo builds it as 2015")]);

        out.clear();
        let c = cargo("a/Cargo.toml", "[package]\nname = \"a\"\nedition = \"2018\"\n", &mut out);
        assert_eq!(c.edition, Some(2018));
        assert_eq!(rules(&out), vec![("cargo-edition", 3, "`edition = \"2018\"`")]);

        out.clear();
        cargo("Cargo.toml", "[package]\nedition = \"2024\"\n", &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn cargo_workspace_editions() {
        let mut out = Vec::new();
        let member = cargo("m/Cargo.toml", "[package]\nname = \"m\"\nedition.workspace = true\n", &mut out);
        assert!(member.inherits && out.is_empty());
        assert_eq!(member.effective(Some(2021)), 2021);
        let member = cargo("n/Cargo.toml", "[package]\nedition = { workspace = true }\n", &mut out);
        assert!(member.inherits && out.is_empty());
        let root = cargo(
            "Cargo.toml",
            "[workspace]\nmembers = [\"m\"]\n\n[workspace.package]\nedition = \"2018\"\n",
            &mut out,
        );
        assert!(!root.package);
        assert_eq!(root.workspace_edition, Some(2018));
        assert_eq!(rules(&out), vec![("cargo-edition", 5, "`edition = \"2018\"` in [workspace.package]")]);
    }

    #[test]
    fn cargo_profile_defaults() {
        let mut out = Vec::new();
        cargo(
            "Cargo.toml",
            "[package]\nedition = \"2021\"\n[profile.release]\nopt-level = 3\nlto = true\ndebug = false\n[profile.dev]\nopt-level = 1\nincremental = true\n",
            &mut out,
        );
        assert_eq!(
            rules(&out),
            vec![
                ("cargo-profile-default", 4, "`opt-level = 3` in [profile.release]"),
                ("cargo-profile-default", 6, "`debug = false` in [profile.release]"),
                ("cargo-profile-default", 9, "`incremental = true` in [profile.dev]"),
            ]
        );
    }

    #[test]
    fn extern_crate_and_try() {
        let src = "#[macro_use]\nextern crate serde;\nextern crate alloc;\n#[macro_use] extern crate log;\n// extern crate old;\nfn f() -> R { let x = try!(g()); r#try!(h()); my_try!(i()); Ok(x) }\n";
        let mut out = Vec::new();
        rust_source("src/lib.rs", src, Some(2021), &mut out);
        assert_eq!(
            rules(&out),
            vec![("rust-extern-crate", 2, "`extern crate` (serde, log)"), ("rust-try-macro", 6, "`try!` (2 times)")]
        );
        out.clear();
        // 2015 code needs `extern crate`; `try!` is outdated in any edition.
        rust_source("src/lib.rs", src, Some(2015), &mut out);
        assert_eq!(rules(&out), vec![("rust-try-macro", 6, "`try!` (2 times)")]);
        out.clear();
        rust_source("src/lib.rs", "fn main() {}\n", Some(2021), &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn python_versions_and_files() {
        let mut out = Vec::new();
        assert!(pyproject("pyproject.toml", "[project]\nname = \"a\"\nrequires-python = \">=3.8\"\n", &mut out));
        assert_eq!(rules(&out), vec![("python-version", 3, "Python 3.8 allowed (`>=3.8`)")]);
        out.clear();
        assert!(pyproject(
            "pyproject.toml",
            "[tool.poetry]\nname = \"a\"\n[tool.poetry.dependencies]\npython = \"^3.12\"\n",
            &mut out
        ));
        assert!(out.is_empty());
        assert!(!pyproject("pyproject.toml", "[tool.black]\nline-length = 100\n", &mut out));

        setup_py(
            "setup.py",
            "from setuptools import setup\nsetup(\n  name='a',\n  python_requires='>=3.6',\n)\n",
            &mut out,
        );
        assert_eq!(rules(&out), vec![("python-version", 4, "Python 3.6 allowed (`>=3.6`)")]);
        out.clear();
        assert!(setup_cfg("setup.cfg", "[metadata]\nname = a\n[options]\npython_requires = >=3.11\n", &mut out));
        assert!(out.is_empty());
        assert!(!setup_cfg("setup.cfg", "[flake8]\nmax-line-length = 100\n", &mut out));
        assert_eq!(setup_py_alone("setup.py").rule, "python-setup-py");
        assert_eq!(setup_cfg_alone("setup.cfg").rule, "python-setup-cfg");
    }

    #[test]
    fn json_top_level_keys() {
        let text = "{\n  \"name\": \"a\",\n  \"repository\": { \"type\": \"git\" },\n  \"engines\": { \"node\": \">=14\" }\n}\n";
        let keys: Vec<String> = json_keys(text).into_iter().map(|(k, _)| k).collect();
        assert_eq!(keys, vec!["name", "repository", "engines"]);
    }

    #[test]
    fn package_json_engines_type_and_eslint() {
        let mut out = Vec::new();
        let text = "{\n  \"name\": \"a\",\n  \"repository\": { \"type\": \"git\" },\n  \"engines\": {\n    \"node\": \">=14\"\n  },\n  \"eslintConfig\": {}\n}\n";
        let p = package_json("package.json", text, &mut out);
        assert_eq!(p.module_type, None);
        assert_eq!(
            rules(&out),
            vec![
                ("node-engine", 5, "Node.js 14 allowed (`>=14`)"),
                ("eslint-legacy", 7, "ESLint settings in `eslintConfig`")
            ]
        );
        out.clear();
        let p =
            package_json("package.json", "{\"type\": \"module\", \"engines\": {\"node\": \"^22 || ^24\"}}", &mut out);
        assert_eq!(p.module_type.as_deref(), Some("module"));
        assert!(out.is_empty());
    }

    #[test]
    fn lockfile_versions() {
        let mut out = Vec::new();
        package_lock(
            "package-lock.json",
            "{\n  \"name\": \"a\",\n  \"lockfileVersion\": 1,\n  \"requires\": true\n}\n",
            &mut out,
        );
        assert_eq!(rules(&out), vec![("npm-lockfile-v1", 3, "`lockfileVersion: 1`")]);
        out.clear();
        package_lock("package-lock.json", "{\"lockfileVersion\": 3}", &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn esm_detection() {
        assert!(is_esm("import fs from 'fs';\n"));
        assert!(is_esm("import './side.js';\n"));
        assert!(is_esm("export default function () {}\n"));
        assert!(!is_esm("const fs = require('fs');\nmodule.exports = {};\nconst m = await import('x');\n"));
        assert!(type_missing("package.json", "src/a.js").what.contains("src/a.js"));
    }

    #[test]
    fn eslint_files() {
        assert!(ESLINTRC.contains(&".eslintrc.json"));
        assert!(is_flat_eslint("eslint.config.mjs"));
        assert!(!is_flat_eslint(".eslintrc.js"));
        assert_eq!(eslintrc("web/.eslintrc.json").what, "`.eslintrc.json`");
    }

    #[test]
    fn maven_versions() {
        let pom = "<properties>\n  <maven.compiler.source>1.8</maven.compiler.source>\n  <maven.compiler.target>17</maven.compiler.target>\n  <source>${x}</source>\n</properties>\n";
        let mut out = Vec::new();
        maven("pom.xml", pom, &mut out);
        assert_eq!(rules(&out), vec![("java-version", 2, "`<maven.compiler.source>1.8</maven.compiler.source>`")]);
    }

    #[test]
    fn gradle_versions_and_configurations() {
        let g = "sourceCompatibility = 1.8\ntargetCompatibility = JavaVersion.VERSION_1_8\njava { toolchain { languageVersion = JavaLanguageVersion.of(17) } }\ndependencies {\n  compile 'a:b:1'\n  compile(\"c:d:2\")\n  compileOnly 'e:f:3'\n  testCompile 'junit:junit:4.12'\n  implementation 'g:h:4'\n}\n// compile 'x'\n";
        let mut out = Vec::new();
        gradle("build.gradle", g, &mut out);
        assert_eq!(
            rules(&out),
            vec![
                ("java-version", 1, "`sourceCompatibility = 1.8`"),
                ("java-version", 2, "`targetCompatibility = JavaVersion.VERSION_1_8`"),
                ("gradle-configuration", 5, "`compile` dependencies (2 times)"),
                ("gradle-configuration", 8, "`testCompile` dependencies"),
            ]
        );
        assert_eq!(out[2].fix, "Use `implementation (or api)`.");
        out.clear();
        gradle("build.gradle.kts", "kotlin { jvmToolchain(21) }\ncompileOnly(\"a:b:1\")\nval compile = 3\n", &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn ci_files() {
        assert_eq!(gone_ci(".travis.yml").unwrap().what, "`.travis.yml` (Travis CI)");
        assert!(gone_ci(".github/main.workflow").is_some());
        assert!(gone_ci(".github/workflows/ci.yml").is_none());
        assert!(gone_ci("sub/.travis.yml").is_none());
    }
}
