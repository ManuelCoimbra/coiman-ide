//! What `cargo build -v` says about each crate (`Fresh`, `Compiling`, and since cargo 1.73
//! `Dirty <crate>: <why>`), and what cargo's fingerprint log adds
//! (`CARGO_LOG=cargo::compiler::fingerprint=info`): why each crate was built again.

/// Why a crate was built again.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Why {
    /// A source file changed (or went missing).
    File,
    /// A crate it depends on was built again.
    Dependency,
    /// Flags, features, the profile, the toolchain or an environment variable changed.
    Settings,
    /// Not built before with these settings: a first build, a cleaned target, or flags that
    /// change every crate's hash.
    New,
    Other,
}

impl Why {
    pub fn label(self) -> &'static str {
        match self {
            Why::File => "a source file changed",
            Why::Dependency => "a dependency was rebuilt",
            Why::Settings => "flags or settings changed",
            Why::New => "new build",
            Why::Other => "other",
        }
    }
}

/// A crate built again, and why.
#[derive(Clone, PartialEq, Debug)]
pub struct Dirty {
    pub name: String,
    pub version: String,
    pub why: Why,
    /// What cargo said, in its words.
    pub detail: String,
    /// The file or dependency named ("" for none), relative to the open folder when inside it.
    pub what: String,
}

/// What a `cargo build -v` run said.
#[derive(Default, Debug, PartialEq)]
pub struct Report {
    /// Crates cargo left as they were (`Fresh`).
    pub fresh: Vec<String>,
    /// Crates it compiled (`Compiling`), in order.
    pub compiled: Vec<String>,
    /// Why each compiled crate was built again, one row per crate and reason.
    pub dirty: Vec<Dirty>,
    /// Errors cargo printed (`error: ...`, `error[E...]`).
    pub errors: usize,
}

/// "name vX.Y.Z" after a status word like `Compiling`, without the source in parentheses.
fn after_status<'a>(line: &'a str, word: &str) -> Option<(&'a str, &'a str)> {
    let rest = line.trim_start().strip_prefix(word)?.strip_prefix(' ')?;
    let mut it = rest.split_whitespace();
    let name = it.next()?;
    let version = it.next()?.strip_prefix('v')?;
    let version = version.trim_end_matches(':');
    Some((name, version))
}

/// A `Dirty <name> v<version> (<source>): <reason>` line of `cargo build -v`.
pub fn dirty_line(line: &str, root: &str) -> Option<Dirty> {
    let rest = line.trim_start().strip_prefix("Dirty ")?;
    let (name, after) = rest.split_once(' ')?;
    let after = after.strip_prefix('v')?;
    let (version, after) = after.split_at(after.find([' ', ':']).unwrap_or(after.len()));
    // A path dependency names its folder in parentheses; one from a registry doesn't.
    let reason =
        if let Some(src) = after.strip_prefix(" (") { src.split_once("): ")?.1 } else { after.strip_prefix(": ")? };
    let reason = reason.trim();
    let (why, what) = classify_reason(reason);
    Some(Dirty {
        name: name.to_owned(),
        version: version.to_owned(),
        why,
        detail: reason.to_owned(),
        what: relative(&what, root),
    })
}

/// The text between the first pair of backticks.
fn ticked(s: &str) -> Option<&str> {
    let start = s.find('`')? + 1;
    let len = s[start..].find('`')?;
    Some(&s[start..start + len])
}

/// The kind of reason a `Dirty` line gives, and the file or dependency it names.
pub fn classify_reason(reason: &str) -> (Why, String) {
    let lower = reason.to_ascii_lowercase();
    let named = ticked(reason).unwrap_or("").to_owned();
    if lower.starts_with("the file") {
        return (Why::File, named);
    }
    if lower.contains("dependency") {
        return (Why::Dependency, named);
    }
    const SETTINGS: [&str; 12] = [
        "rustflags",
        "profile",
        "features",
        "target configuration",
        "config",
        "toolchain",
        "rustc",
        "environment variable",
        "env variable",
        "precalculated",
        "compiler",
        "edition",
    ];
    if SETTINGS.iter().any(|s| lower.contains(s)) {
        return (Why::Settings, named);
    }
    if lower.contains("fresh build") || lower.contains("never built") {
        return (Why::New, named);
    }
    (Why::Other, named)
}

/// A path relative to `root` when it is inside, with `\\` (as in Rust's debug strings) undone.
pub fn relative(path: &str, root: &str) -> String {
    let path = path.replace("\\\\", "\\");
    let root = root.trim_end_matches(['/', '\\']);
    if !root.is_empty() && path.len() > root.len() && path[..root.len()].eq_ignore_ascii_case(root) {
        let rest = &path[root.len()..];
        if let Some(rest) = rest.strip_prefix(['/', '\\']) {
            return rest.to_owned();
        }
    }
    path
}

/// The name and version in a fingerprint log's `... for <name> v<version> (...)/...`.
fn fingerprint_unit(text: &str) -> Option<(String, String)> {
    let rest = text.split_once(" for ")?.1;
    let mut it = rest.split_whitespace();
    let name = it.next()?.to_owned();
    let version = it.next()?.strip_prefix('v')?.to_owned();
    Some((name, version.trim_end_matches(['/', ':']).to_owned()))
}

/// The `stale: "<path>"` (or the first quoted path) in a fingerprint log's `dirty:` line.
fn quoted_after<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let start = text.find(key)? + key.len();
    let rest = &text[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

/// Why, from the `dirty:` line of cargo's fingerprint log (its `DirtyReason`, debug-printed).
pub fn classify_log(text: &str) -> (Why, String) {
    let named = quoted_after(text, "stale: \"").or_else(|| quoted_after(text, "name: \"")).unwrap_or("").to_owned();
    if text.contains("StaleItem") || text.contains("ChangedFile") || text.contains("MissingFile") {
        return (Why::File, named);
    }
    if text.contains("StaleDep") || text.contains("UnitDependency") || text.contains("DependencyChanged") {
        return (Why::Dependency, named);
    }
    if text.contains("Changed") {
        // RustflagsChanged, FeaturesChanged, ProfileConfigurationChanged, EnvVarChanged...
        let what = text.split("dirty:").nth(1).unwrap_or(text).trim();
        let what: String = what.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        return (Why::Settings, if named.is_empty() { what } else { named });
    }
    if text.contains("FreshBuild") || text.contains("NothingObvious") {
        return (Why::New, named);
    }
    (Why::Other, named)
}

/// Reads the output of `cargo build -v` with the fingerprint log on. `root` is the open folder,
/// so paths can be shown relative to it.
pub fn parse(output: &str, root: &str) -> Report {
    let mut r = Report::default();
    // From the fingerprint log: the unit it's on, and its reason.
    let mut from_log: Vec<Dirty> = Vec::new();
    let mut current: Option<(String, String, bool)> = None;
    for line in output.lines() {
        if let Some(text) = line.split_once("fingerprint: ").map(|(_, t)| t) {
            let text = text.trim();
            if text.starts_with("fingerprint dirty for ") {
                current = fingerprint_unit(text).map(|(n, v)| (n, v, false));
            } else if text.starts_with("fingerprint error for ") {
                current = fingerprint_unit(text).map(|(n, v)| (n, v, true));
            } else if let Some((name, version, error)) = current.take() {
                let (why, what) = if error {
                    (Why::New, String::new())
                } else if text.starts_with("dirty:") {
                    classify_log(text)
                } else {
                    current = Some((name, version, error));
                    continue;
                };
                let detail = if error { "not built before with these settings".to_owned() } else { text.to_owned() };
                from_log.push(Dirty { name, version, why, detail, what: relative(&what, root) });
            }
            continue;
        }
        if let Some(d) = dirty_line(line, root) {
            if !r.dirty.iter().any(|x| x.name == d.name && x.version == d.version && x.why == d.why) {
                r.dirty.push(d);
            }
        } else if let Some((name, _)) = after_status(line, "Fresh") {
            r.fresh.push(name.to_owned());
        } else if let Some((name, _)) = after_status(line, "Compiling") {
            r.compiled.push(name.to_owned());
        } else {
            let t = line.trim_start();
            if t.starts_with("error:") || t.starts_with("error[") {
                r.errors += 1;
            }
        }
    }
    // The log fills in crates `-v` gave no reason for (cargo before 1.73, or a new build).
    for d in from_log {
        if !r.dirty.iter().any(|x| x.name == d.name && x.version == d.version) {
            r.dirty.push(d);
        }
    }
    // Compiled with no reason at all: never built with these settings.
    for name in &r.compiled {
        if !r.dirty.iter().any(|d| &d.name == name) {
            r.dirty.push(Dirty {
                name: name.clone(),
                version: String::new(),
                why: Why::New,
                detail: "not built before with these settings".into(),
                what: String::new(),
            });
        }
    }
    r
}

/// The crate a `Compiling` or `Fresh` line names: progress while a build runs.
pub fn progress(line: &str) -> Option<bool> {
    if after_status(line, "Compiling").is_some() {
        Some(true)
    } else if after_status(line, "Fresh").is_some() {
        Some(false)
    } else {
        None
    }
}

/// The packages in a `Cargo.lock`: about how many crates a full build compiles.
pub fn lock_packages(lock: &str) -> usize {
    lock.lines().filter(|l| l.trim() == "[[package]]").count()
}

/// Lines of the fingerprint log and the long `Running` lines, not worth showing in the output.
pub fn noisy(line: &str) -> bool {
    line.contains("fingerprint: ") || line.trim_start().starts_with("Running `")
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = r"C:\work\demo";

    /// Captured from cargo 1.99 after changing `a/src/lib.rs` (paths shortened).
    const AFTER_EDIT: &str = r#"   0.059s  INFO main:exec:compile_ws:compile:compile{unit=Unit { pkg: Package { id: PackageId { name: "a" } } }}: cargo::compiler::fingerprint: stale: changed "C:\\work\\demo\\a\\src\\lib.rs"
   0.059s  INFO main:exec:compile_ws:compile:compile{unit=Unit {}}: cargo::compiler::fingerprint:           (vs) "C:\\work\\demo\\target\\debug\\.fingerprint\\a-c26300b5369ef4b6\\dep-lib-a"
   0.059s  INFO main:exec:compile_ws:compile:compile{unit=Unit {}}: cargo::compiler::fingerprint:                FileTime { seconds: 13440356875, nanos: 235772000 } < FileTime { seconds: 13440356881, nanos: 409734400 }
   0.059s  INFO main:exec:compile_ws:compile:compile{unit=Unit {}}: cargo::compiler::fingerprint: fingerprint dirty for a v0.1.0 (C:\work\demo\a)/Build/TargetInner { name_inferred: true }
   0.059s  INFO main:exec:compile_ws:compile:compile{unit=Unit {}}: cargo::compiler::fingerprint:     dirty: FsStatusOutdated(StaleItem(ChangedFile { reference: "C:\\work\\demo\\target\\debug\\.fingerprint\\a-c26300b5369ef4b6\\dep-lib-a", reference_mtime: FileTime { seconds: 1, nanos: 2 }, stale: "C:\\work\\demo\\a\\src\\lib.rs", stale_mtime: FileTime { seconds: 3, nanos: 4 } }))
       Dirty a v0.1.0 (C:\work\demo\a): the file `a\src\lib.rs` has changed (13440356851.680518200s, 2s after last build at 13440356849.452497600s)
   Compiling a v0.1.0 (C:\work\demo\a)
     Running `rustc --crate-name a --edition=2021 a\src\lib.rs`
   0.071s  INFO main:exec:compile_ws:compile:compile{unit=Unit {}}: cargo::compiler::fingerprint: fingerprint dirty for b v0.1.0 (C:\work\demo\b)/Build/TargetInner { name: "b", doc: true }
   0.071s  INFO main:exec:compile_ws:compile:compile{unit=Unit {}}: cargo::compiler::fingerprint:     dirty: FsStatusOutdated(StaleDepFingerprint { unit: UnitIndex(0) })
       Fresh serde v1.0.210
       Dirty b v0.1.0 (C:\work\demo\b): the dependency `a` was rebuilt
   Compiling b v0.1.0 (C:\work\demo\b)
     Running `rustc --crate-name b --edition=2021 b\src\main.rs`
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.26s
"#;

    #[test]
    fn edit_then_dependent() {
        let r = parse(AFTER_EDIT, ROOT);
        assert_eq!(r.fresh, ["serde"]);
        assert_eq!(r.compiled, ["a", "b"]);
        assert_eq!(r.dirty.len(), 2, "{:#?}", r.dirty);
        assert_eq!(r.dirty[0].name, "a");
        assert_eq!(r.dirty[0].why, Why::File);
        assert_eq!(r.dirty[0].what, r"a\src\lib.rs");
        assert!(r.dirty[0].detail.starts_with("the file `a\\src\\lib.rs` has changed"));
        assert_eq!(r.dirty[1].name, "b");
        assert_eq!(r.dirty[1].why, Why::Dependency);
        assert_eq!(r.dirty[1].what, "a");
        assert_eq!(r.errors, 0);
    }

    /// Cargo before 1.73 has no `Dirty` lines: the fingerprint log alone says why.
    #[test]
    fn log_alone() {
        let text: String = AFTER_EDIT.lines().filter(|l| !l.contains("Dirty ")).map(|l| format!("{l}\n")).collect();
        let r = parse(&text, ROOT);
        assert_eq!(r.dirty.len(), 2, "{:#?}", r.dirty);
        assert_eq!((r.dirty[0].why, r.dirty[0].what.as_str()), (Why::File, r"a\src\lib.rs"));
        assert_eq!(r.dirty[1].why, Why::Dependency);
    }

    /// The older log name (`cargo::core::compiler::fingerprint`) reads the same.
    #[test]
    fn older_log_target() {
        let text = AFTER_EDIT.replace("cargo::compiler::fingerprint", "cargo::core::compiler::fingerprint");
        let text: String = text.lines().filter(|l| !l.contains("Dirty ")).map(|l| format!("{l}\n")).collect();
        assert_eq!(parse(&text, ROOT).dirty.len(), 2);
    }

    #[test]
    fn new_build_from_fingerprint_error() {
        let text = r#"   0.1s  INFO compile{}: cargo::compiler::fingerprint: stale: missing "C:\\work\\demo\\target\\debug\\.fingerprint\\b-33\\dep-bin-b"
   0.1s  INFO compile{}: cargo::compiler::fingerprint: fingerprint error for b v0.1.0 (C:\work\demo\b)/Build/TargetInner { name: "b" }
   0.1s  INFO compile{}: cargo::compiler::fingerprint:     err: failed to read `C:\work\demo\target\debug\.fingerprint\b-33\bin-b`
       Fresh a v0.1.0 (C:\work\demo\a)
   Compiling b v0.1.0 (C:\work\demo\b)
"#;
        let r = parse(text, ROOT);
        assert_eq!(r.fresh, ["a"]);
        assert_eq!(r.dirty.len(), 1);
        assert_eq!(r.dirty[0].why, Why::New);
        assert_eq!(r.dirty[0].detail, "not built before with these settings");
    }

    #[test]
    fn compiled_without_any_reason_is_new() {
        let r = parse("   Compiling serde v1.0.0\n   Compiling demo v0.1.0 (C:\\work\\demo)\n", ROOT);
        assert_eq!(r.compiled, ["serde", "demo"]);
        assert!(r.dirty.iter().all(|d| d.why == Why::New));
        assert_eq!(r.dirty.len(), 2);
    }

    #[test]
    fn dirty_line_forms() {
        let d = dirty_line("       Dirty serde v1.0.210: the rustflags changed", ROOT).unwrap();
        assert_eq!((d.name.as_str(), d.version.as_str(), d.why), ("serde", "1.0.210", Why::Settings));
        let d = dirty_line("       Dirty a v0.1.0 (C:\\work\\demo\\a): the precalculated components changed", ROOT)
            .unwrap();
        assert_eq!(d.why, Why::Settings);
        let d = dirty_line("       Dirty b v0.1.0 (C:\\work\\demo\\b): info of dependency `a` changed", ROOT).unwrap();
        assert_eq!((d.why, d.what.as_str()), (Why::Dependency, "a"));
        let d = dirty_line("       Dirty c v0.1.0 (C:\\work\\demo\\c): the environment variable `FOO` changed", ROOT)
            .unwrap();
        assert_eq!((d.why, d.what.as_str()), (Why::Settings, "FOO"));
        let d =
            dirty_line("       Dirty c v0.1.0 (C:\\work\\demo\\c): the file `c\\build.rs` is missing", ROOT).unwrap();
        assert_eq!((d.why, d.what.as_str()), (Why::File, "c\\build.rs"));
        let d = dirty_line("       Dirty c v0.1.0 (C:\\work\\demo\\c): the list of features changed", ROOT).unwrap();
        assert_eq!(d.why, Why::Settings);
        let d = dirty_line("       Dirty c v0.1.0 (C:\\work\\demo\\c): something new", ROOT).unwrap();
        assert_eq!(d.why, Why::Other);
        assert!(dirty_line("   Compiling a v0.1.0", ROOT).is_none());
        assert!(dirty_line("warning: Dirty work", ROOT).is_none());
    }

    #[test]
    fn log_reasons() {
        assert_eq!(classify_log("dirty: RustflagsChanged { old: [], new: [\"-Copt-level=1\"] }").0, Why::Settings);
        assert_eq!(classify_log("dirty: RustflagsChanged { old: [] }").1, "RustflagsChanged");
        assert_eq!(
            classify_log("dirty: EnvVarChanged { name: \"FOO\", old_value: None }"),
            (Why::Settings, "FOO".into())
        );
        assert_eq!(classify_log("dirty: FsStatusOutdated(StaleItem(MissingFile(\"x\")))").0, Why::File);
        assert_eq!(classify_log("dirty: UnitDependencyNameChanged { old: \"a\" }").0, Why::Dependency);
        assert_eq!(classify_log("dirty: FreshBuild").0, Why::New);
        assert_eq!(classify_log("dirty: Forced").0, Why::Other);
    }

    #[test]
    fn errors_counted() {
        let r = parse(
            "   Compiling a v0.1.0 (C:\\work\\demo\\a)\nerror[E0308]: mismatched types\nerror: could not compile `a`\n",
            ROOT,
        );
        assert_eq!(r.errors, 2);
    }

    #[test]
    fn paths_made_relative() {
        assert_eq!(relative(r"C:\\work\\demo\\src\\main.rs", ROOT), r"src\main.rs");
        assert_eq!(relative(r"c:\work\demo\src\main.rs", ROOT), r"src\main.rs");
        assert_eq!(relative("/home/me/demo/src/lib.rs", "/home/me/demo/"), "src/lib.rs");
        assert_eq!(relative(r"C:\other\x.rs", ROOT), r"C:\other\x.rs");
        assert_eq!(relative(r"C:\work\demox\y.rs", ROOT), r"C:\work\demox\y.rs");
    }

    #[test]
    fn progress_lines() {
        assert_eq!(progress("   Compiling a v0.1.0 (C:\\x)"), Some(true));
        assert_eq!(progress("       Fresh serde v1.0.0"), Some(false));
        assert_eq!(progress("     Running `rustc`"), None);
        assert_eq!(progress("Compiling"), None);
    }

    #[test]
    fn lock_count() {
        let lock = "version = 4\n\n[[package]]\nname = \"a\"\n\n[[package]]\nname = \"b\"\n";
        assert_eq!(lock_packages(lock), 2);
    }

    #[test]
    fn noise() {
        assert!(noisy("  0.1s INFO x: cargo::compiler::fingerprint: stale"));
        assert!(noisy("     Running `rustc --crate-name a`"));
        assert!(!noisy("   Compiling a v0.1.0"));
    }
}
