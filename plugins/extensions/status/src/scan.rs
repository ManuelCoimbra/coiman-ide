//! A pass over the project: the files are read one at a time (build files first), the facts
//! the rules need across files are kept, and at the end it says the outdated conventions and
//! the structure suggestions.

use std::collections::BTreeMap;

use crate::conventions::{self as conv, Cargo, Package};
use crate::finding::{Finding, dir, name};
use crate::structure;

/// Build files the rules read.
const BUILD_FILES: [&str; 9] = [
    "Cargo.toml",
    "package.json",
    "package-lock.json",
    "pyproject.toml",
    "setup.py",
    "setup.cfg",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
];

/// A folder and the folders above it, nearest first ("a/b", "a", "").
fn ancestors(d: &str) -> impl Iterator<Item = &str> {
    let mut next = Some(d);
    std::iter::from_fn(move || {
        let cur = next?;
        next = if cur.is_empty() { None } else { Some(dir(cur)) };
        Some(cur)
    })
}

#[derive(Default)]
pub struct Scan {
    pub files: Vec<String>,
    cargo: BTreeMap<String, Cargo>,
    /// Folders with a `pyproject.toml`, and whether it holds the project's metadata.
    pyproject: BTreeMap<String, bool>,
    setup_py: Vec<String>,
    /// `setup.cfg` files that hold metadata.
    setup_cfg: Vec<String>,
    packages: BTreeMap<String, Package>,
    /// `.js` files with `import`/`export`.
    esm: Vec<String>,
    rust_tests: bool,
    lines: Vec<(String, usize)>,
    conventions: Vec<Finding>,
}

impl Scan {
    pub fn new(files: Vec<String>) -> Self {
        Scan { files, ..Scan::default() }
    }

    /// The files to read: build files first (a Rust file needs its Cargo.toml's edition),
    /// then the code.
    pub fn to_read(&self) -> Vec<String> {
        let mut build: Vec<String> = self.files.iter().filter(|f| BUILD_FILES.contains(&name(f))).cloned().collect();
        // Outer build files first, so a workspace is known before its members.
        build.sort_by_key(|f| (f.matches('/').count(), f.clone()));
        let code = self.files.iter().filter(|f| structure::is_code(f) && !BUILD_FILES.contains(&name(f))).cloned();
        build.into_iter().chain(code).collect()
    }

    /// The edition a Rust file is built with: its nearest package's, else unknown.
    pub fn edition_for(&self, path: &str) -> Option<u32> {
        let mut ups = ancestors(dir(path));
        let (at, c) = ups.find_map(|d| self.cargo.get(d).filter(|c| c.package).map(|c| (d, c)))?;
        let workspace = ancestors(at).find_map(|d| self.cargo.get(d).and_then(|c| c.workspace_edition));
        Some(c.effective(workspace))
    }

    pub fn read(&mut self, path: &str, text: &str) {
        let d = dir(path).to_owned();
        let out = &mut self.conventions;
        match name(path) {
            "Cargo.toml" => {
                let c = conv::cargo(path, text, out);
                self.cargo.insert(d, c);
            }
            "package.json" => {
                let p = conv::package_json(path, text, out);
                self.packages.insert(d, p);
            }
            "package-lock.json" => conv::package_lock(path, text, out),
            "pyproject.toml" => {
                let meta = conv::pyproject(path, text, out);
                self.pyproject.insert(d, meta);
            }
            "setup.py" => {
                conv::setup_py(path, text, out);
                self.setup_py.push(path.to_owned());
            }
            "setup.cfg" => {
                if conv::setup_cfg(path, text, out) {
                    self.setup_cfg.push(path.to_owned());
                }
            }
            "pom.xml" => conv::maven(path, text, out),
            "build.gradle" | "build.gradle.kts" => conv::gradle(path, text, out),
            _ => {}
        }
        if structure::is_code(path) {
            self.lines.push((path.to_owned(), text.lines().count()));
        }
        if path.ends_with(".rs") {
            let edition = self.edition_for(path);
            conv::rust_source(path, text, edition, &mut self.conventions);
            self.rust_tests |= text.contains("#[test]") || text.contains("#[cfg(test)]");
        }
        if path.ends_with(".js") && conv::is_esm(text) {
            self.esm.push(path.to_owned());
        }
    }

    /// The outdated conventions and the structure suggestions, each sorted by place.
    pub fn finish(&mut self) -> (Vec<Finding>, Vec<Finding>) {
        let mut conventions = std::mem::take(&mut self.conventions);
        for f in &self.files {
            if let Some(x) = conv::gone_ci(f) {
                conventions.push(x);
            }
            if conv::ESLINTRC.contains(&name(f)) {
                let flat = self.files.iter().any(|g| dir(g) == dir(f) && conv::is_flat_eslint(name(g)));
                if !flat {
                    conventions.push(conv::eslintrc(f));
                }
            }
        }
        let mut alone_setup: Vec<&str> = Vec::new();
        for s in &self.setup_py {
            if !self.pyproject.contains_key(dir(s)) {
                conventions.push(conv::setup_py_alone(s));
                alone_setup.push(dir(s));
            }
        }
        for s in &self.setup_cfg {
            let meta = self.pyproject.get(dir(s)).copied().unwrap_or(false);
            if !meta && !alone_setup.contains(&dir(s)) {
                conventions.push(conv::setup_cfg_alone(s));
            }
        }
        for (pkg, p) in &self.packages {
            if p.module_type.is_some() {
                continue;
            }
            let owner = |js: &str| ancestors(dir(js)).find(|d| self.packages.contains_key(*d)).map(str::to_owned);
            if let Some(js) = self.esm.iter().find(|js| owner(js).as_deref() == Some(pkg.as_str())) {
                let path = if pkg.is_empty() { "package.json".to_owned() } else { format!("{pkg}/package.json") };
                conventions.push(conv::type_missing(&path, js));
            }
        }
        conventions.sort_by(|a, b| (&a.path, a.line).cmp(&(&b.path, b.line)));

        let mut suggestions = Vec::new();
        structure::top_files(&self.files, &mut suggestions);
        structure::tests(&self.files, self.rust_tests, &mut suggestions);
        structure::top_sources(&self.files, &mut suggestions);
        structure::large_folders(&self.files, &mut suggestions);
        structure::large_files(&self.lines, &mut suggestions);
        (conventions, suggestions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(files: &[(&str, &str)]) -> (Vec<Finding>, Vec<Finding>) {
        let mut s = Scan::new(files.iter().map(|(p, _)| p.to_string()).collect());
        for p in s.to_read() {
            let text = files.iter().find(|(f, _)| *f == p).unwrap().1;
            s.read(&p, text);
        }
        s.finish()
    }

    fn rules(v: &[Finding]) -> Vec<(&str, &str)> {
        v.iter().map(|f| (f.rule, f.path.as_str())).collect()
    }

    #[test]
    fn ancestors_walk_up() {
        assert_eq!(ancestors("a/b").collect::<Vec<_>>(), vec!["a/b", "a", ""]);
        assert_eq!(ancestors("").collect::<Vec<_>>(), vec![""]);
    }

    #[test]
    fn build_files_read_first() {
        let s = Scan::new(vec!["src/main.rs".into(), "m/Cargo.toml".into(), "Cargo.toml".into(), "README.md".into()]);
        assert_eq!(s.to_read(), vec!["Cargo.toml", "m/Cargo.toml", "src/main.rs"]);
    }

    #[test]
    fn editions_through_the_workspace() {
        let (conv, _) = run(&[
            ("Cargo.toml", "[workspace]\nmembers = [\"m\"]\n[workspace.package]\nedition = \"2021\"\n"),
            ("m/Cargo.toml", "[package]\nname = \"m\"\nedition.workspace = true\n"),
            ("m/src/lib.rs", "extern crate serde;\n"),
            ("old/Cargo.toml", "[package]\nname = \"old\"\nedition = \"2015\"\n"),
            ("old/src/lib.rs", "extern crate serde;\n"),
            ("loose.rs", "extern crate serde;\n"),
        ]);
        // Only the 2021 member's `extern crate` is outdated; the 2015 one needs it, and a file
        // with no Cargo.toml has no known edition.
        assert_eq!(rules(&conv), vec![("rust-extern-crate", "m/src/lib.rs"), ("cargo-edition", "old/Cargo.toml")]);
    }

    #[test]
    fn python_packaging() {
        let (conv, _) = run(&[
            ("setup.py", "from setuptools import setup\nsetup()\n"),
            ("setup.cfg", "[metadata]\nname = a\n"),
            ("b/setup.cfg", "[metadata]\nname = b\n"),
            ("c/setup.py", "setup()\n"),
            ("c/pyproject.toml", "[build-system]\nrequires = [\"setuptools\"]\n"),
        ]);
        assert_eq!(rules(&conv), vec![("python-setup-cfg", "b/setup.cfg"), ("python-setup-py", "setup.py")]);
    }

    #[test]
    fn node_type_and_eslint() {
        let (conv, _) = run(&[
            ("package.json", "{\"name\": \"a\"}"),
            ("src/a.js", "import x from './x.js';\n"),
            ("web/package.json", "{\"name\": \"w\", \"type\": \"module\"}"),
            ("web/b.js", "export default 1;\n"),
            ("cjs/package.json", "{\"name\": \"c\"}"),
            ("cjs/c.js", "module.exports = 1;\n"),
            (".eslintrc.json", "{}"),
            ("web/.eslintrc.js", "module.exports = {}"),
            ("web/eslint.config.js", "export default []"),
        ]);
        assert_eq!(rules(&conv), vec![("eslint-legacy", ".eslintrc.json"), ("node-type-missing", "package.json")]);
        assert!(conv[1].what.contains("src/a.js"));
    }

    #[test]
    fn ci_and_structure() {
        let big = "x\n".repeat(1200);
        let (conv, sugg) = run(&[
            (".travis.yml", "language: rust\n"),
            ("Cargo.toml", "[package]\nname = \"a\"\nedition = \"2024\"\n"),
            ("main.rs", "fn main() {}\n"),
            ("src/big.rs", &big),
        ]);
        assert_eq!(rules(&conv), vec![("ci-gone", ".travis.yml")]);
        let r: Vec<&str> = sugg.iter().map(|f| f.rule).collect();
        assert_eq!(
            r,
            vec![
                "missing-readme",
                "missing-license",
                "missing-gitignore",
                "missing-editorconfig",
                "no-tests",
                "code-at-top",
                "large-file"
            ]
        );
        assert_eq!(sugg.last().unwrap().what, "1200 lines");
    }

    #[test]
    fn rust_tests_count_as_tests() {
        let (_, sugg) =
            run(&[("Cargo.toml", "[package]\nedition = \"2024\"\n"), ("src/lib.rs", "#[cfg(test)]\nmod tests {}\n")]);
        assert!(!sugg.iter().any(|f| f.rule == "no-tests"));
    }
}
