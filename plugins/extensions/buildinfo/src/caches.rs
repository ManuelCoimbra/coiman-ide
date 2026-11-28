//! Which folders of a project are build outputs and caches, told apart by their names and what
//! sits beside or inside them, and the words shown for each: what it is and how to clean it.

/// A kind of build or cache folder.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Kind {
    /// Cargo's `target/`, split by profile.
    RustTarget,
    /// Maven's `target/` (a `pom.xml` beside it).
    MavenTarget,
    NodeModules,
    /// Next.js's `.next/`.
    NextCache,
    /// `dist/`, `build/` or `out/` beside a `package.json`.
    JsOutput,
    /// Gradle's project cache, `.gradle/`.
    GradleCache,
    /// `build/` beside a `build.gradle`.
    GradleBuild,
    /// A CMake build folder (`build*/` with a `CMakeCache.txt`).
    CMakeBuild,
    PyCache,
    PytestCache,
    /// `.venv/` or `venv/` (a `pyvenv.cfg` inside): an environment, not a cache.
    PythonEnv,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::RustTarget => "Rust target",
            Kind::MavenTarget => "Maven target",
            Kind::NodeModules => "node_modules",
            Kind::NextCache => "Next.js cache",
            Kind::JsOutput => "JavaScript output",
            Kind::GradleCache => "Gradle cache",
            Kind::GradleBuild => "Gradle build",
            Kind::CMakeBuild => "CMake build",
            Kind::PyCache => "__pycache__",
            Kind::PytestCache => "pytest cache",
            Kind::PythonEnv => "Python environment",
        }
    }

    /// Not a cache: removing it loses what was installed in it.
    pub fn is_environment(self) -> bool {
        self == Kind::PythonEnv
    }

    /// Folders of this kind are many and small, so they're shown as one row.
    pub fn grouped(self) -> bool {
        matches!(self, Kind::PyCache | Kind::PytestCache)
    }

    /// How to clean it, for the kinds the extension doesn't clean itself.
    pub fn by_hand(self) -> &'static str {
        match self {
            Kind::RustTarget => {
                "cargo clean empties it (buttons above); with no Cargo.toml beside it, delete the folder by hand"
            }
            Kind::MavenTarget => "mvn clean, or delete the folder: the next build makes it again",
            Kind::NodeModules => "delete the folder; npm install (or pnpm, yarn) brings it back",
            Kind::NextCache => "delete the folder; next build makes it again",
            Kind::JsOutput => "delete the folder; the project's build script makes it again",
            Kind::GradleCache => "delete the folder when Gradle isn't running; it is made again",
            Kind::GradleBuild => "gradle clean, or delete the folder",
            Kind::CMakeBuild => {
                "cmake --build <folder> --target clean empties the outputs; deleting the folder also drops the configuration"
            }
            Kind::PyCache => "delete the folders; Python writes them again",
            Kind::PytestCache => "delete the folders; pytest makes them again (last failures are forgotten)",
            Kind::PythonEnv => {
                "an environment, not a cache: deleting it removes the installed packages; make it again with python -m venv and reinstall"
            }
        }
    }
}

/// Whether `classify` needs the folder's own entries to decide.
pub fn needs_children(name: &str) -> bool {
    matches!(name, "target" | ".venv" | "venv") || is_build_name(name)
}

fn is_build_name(name: &str) -> bool {
    name.starts_with("build") || name.starts_with("cmake-build-")
}

/// What a folder named `name` is, from the names of the entries beside it (`siblings`) and,
/// when `needs_children` says so, inside it (`children`). None: not a build or cache folder.
pub fn classify(name: &str, siblings: &[&str], children: &[&str]) -> Option<Kind> {
    let beside = |n: &str| siblings.contains(&n);
    let inside = |n: &str| children.contains(&n);
    match name {
        "node_modules" => return Some(Kind::NodeModules),
        ".next" => return Some(Kind::NextCache),
        "__pycache__" => return Some(Kind::PyCache),
        ".pytest_cache" => return Some(Kind::PytestCache),
        ".gradle" => return Some(Kind::GradleCache),
        ".venv" | "venv" => return inside("pyvenv.cfg").then_some(Kind::PythonEnv),
        "target" => {
            if beside("Cargo.toml") || inside(".rustc_info.json") || inside("CACHEDIR.TAG") {
                return Some(Kind::RustTarget);
            }
            return beside("pom.xml").then_some(Kind::MavenTarget);
        }
        _ => {}
    }
    if is_build_name(name) && inside("CMakeCache.txt") {
        return Some(Kind::CMakeBuild);
    }
    if name == "build"
        && ["build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts"].iter().any(|n| beside(n))
    {
        return Some(Kind::GradleBuild);
    }
    if matches!(name, "dist" | "build" | "out") && beside("package.json") {
        return Some(Kind::JsOutput);
    }
    None
}

/// Folders not looked into when searching for build folders.
pub fn skip_search(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules"
}

/// The part of a Rust `target/` a top-level entry of it counts toward.
pub fn rust_part(name: &str) -> &'static str {
    match name {
        "debug" => "debug",
        "release" => "release",
        "doc" => "doc",
        _ => "other",
    }
}

/// The parts a Rust `target/` is split into, in the order shown.
pub const RUST_PARTS: [&str; 4] = ["debug", "release", "doc", "other"];

/// "1.2 GB": bytes in powers of 1024, as file managers show them.
pub fn human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut unit = 0;
    while v >= 1024.0 && unit < UNITS.len() - 1 {
        v /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else if v >= 100.0 {
        format!("{v:.0} {}", UNITS[unit])
    } else {
        format!("{v:.1} {}", UNITS[unit])
    }
}

/// A crate name as cargo takes it after `-p`, so nothing else slips into the command.
pub fn valid_crate(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('-')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// `dir` joined to `name` with `/` ("" is the open folder).
pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() { name.to_owned() } else { format!("{dir}/{name}") }
}

/// The folder a path is in ("" for the open folder).
pub fn parent(path: &str) -> &str {
    path.rfind('/').map_or("", |i| &path[..i])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_target_by_manifest_or_marker() {
        assert_eq!(classify("target", &["Cargo.toml", "src"], &[]), Some(Kind::RustTarget));
        assert_eq!(classify("target", &["src"], &["CACHEDIR.TAG", "debug"]), Some(Kind::RustTarget));
        assert_eq!(classify("target", &[], &[".rustc_info.json"]), Some(Kind::RustTarget));
        assert_eq!(classify("target", &["pom.xml"], &["classes"]), Some(Kind::MavenTarget));
        assert_eq!(classify("target", &["README.md"], &["notes.txt"]), None);
    }

    #[test]
    fn javascript_folders() {
        assert_eq!(classify("node_modules", &[], &[]), Some(Kind::NodeModules));
        assert_eq!(classify(".next", &["package.json"], &[]), Some(Kind::NextCache));
        for name in ["dist", "build", "out"] {
            assert_eq!(classify(name, &["package.json"], &[]), Some(Kind::JsOutput), "{name}");
            assert_eq!(classify(name, &["README.md"], &[]), None, "{name} without package.json");
        }
    }

    #[test]
    fn python_folders() {
        assert_eq!(classify("__pycache__", &[], &[]), Some(Kind::PyCache));
        assert_eq!(classify(".pytest_cache", &[], &[]), Some(Kind::PytestCache));
        assert_eq!(classify(".venv", &[], &["pyvenv.cfg", "Lib"]), Some(Kind::PythonEnv));
        assert_eq!(classify("venv", &[], &["bin"]), None);
        assert!(Kind::PythonEnv.is_environment());
        assert!(Kind::PythonEnv.by_hand().contains("not a cache"));
        assert!(!Kind::NodeModules.is_environment());
    }

    #[test]
    fn gradle_and_cmake() {
        assert_eq!(classify(".gradle", &[], &[]), Some(Kind::GradleCache));
        assert_eq!(classify("build", &["build.gradle.kts"], &[]), Some(Kind::GradleBuild));
        assert_eq!(classify("build", &["CMakeLists.txt"], &["CMakeCache.txt"]), Some(Kind::CMakeBuild));
        assert_eq!(classify("build-release", &[], &["CMakeCache.txt"]), Some(Kind::CMakeBuild));
        assert_eq!(classify("cmake-build-debug", &[], &["CMakeCache.txt"]), Some(Kind::CMakeBuild));
        assert_eq!(classify("build-release", &[], &["notes"]), None);
        assert_eq!(classify("build", &["CMakeLists.txt"], &[]), None);
        assert!(needs_children("build_debug") && needs_children("target") && !needs_children("dist"));
    }

    #[test]
    fn search_skips_hidden_and_node_modules() {
        assert!(skip_search(".git") && skip_search("node_modules"));
        assert!(!skip_search("crates"));
    }

    #[test]
    fn rust_parts() {
        assert_eq!(rust_part("debug"), "debug");
        assert_eq!(rust_part("release"), "release");
        assert_eq!(rust_part("doc"), "doc");
        assert_eq!(rust_part("x86_64-pc-windows-gnu"), "other");
        assert_eq!(rust_part("cargo-timings"), "other");
    }

    #[test]
    fn sizes() {
        assert_eq!(human(0), "0 B");
        assert_eq!(human(1023), "1023 B");
        assert_eq!(human(1536), "1.5 KB");
        assert_eq!(human(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(human(250 * 1024 * 1024 * 1024), "250 GB");
    }

    #[test]
    fn crate_names() {
        assert!(valid_crate("serde_json") && valid_crate("coiman-core") && valid_crate("a1"));
        assert!(!valid_crate("") && !valid_crate("--release") && !valid_crate("a b") && !valid_crate("a;rm"));
        assert!(!valid_crate(&"a".repeat(65)));
    }

    #[test]
    fn paths() {
        assert_eq!(join("", "target"), "target");
        assert_eq!(join("web", "node_modules"), "web/node_modules");
        assert_eq!(parent("web/node_modules"), "web");
        assert_eq!(parent("target"), "");
    }
}
