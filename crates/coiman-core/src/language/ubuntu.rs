//! What is in the Ubuntu inside Coiman for Android (`android/linux/linux`): the languages set up
//! there, what each takes and what removing it gives back. It is read from the package list that
//! Ubuntu itself keeps, without running anything.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// A language's tools, as `linux install <id>` gets them.
pub struct Set {
    pub id: &'static str,
    /// A name, the same in every language.
    pub name: &'static str,
    /// What comes with it.
    pub what: &'static str,
    /// The packages asked of Ubuntu: the same as in the script.
    packages: &'static [&'static str],
    /// Programs of npm's it adds.
    npm: &'static [&'static str],
    /// Other folders it fills.
    folders: &'static [&'static str],
    /// About what is downloaded, in megabytes, and from where.
    pub download: u32,
    pub from: &'static str,
}

const UBUNTU: &str = "ports.ubuntu.com";
const NPM: &str = "ports.ubuntu.com, registry.npmjs.org";
const SCREEN: [&str; 5] = ["tigervnc-standalone-server", "openbox", "x11-xkb-utils", "xkb-data", "fonts-dejavu-core"];

pub const SETS: &[Set] = &[
    Set {
        id: "java",
        name: "Java",
        what: "OpenJDK 25, Maven",
        packages: &["openjdk-25-jdk-headless", "maven"],
        npm: &[],
        folders: &[],
        download: 140,
        from: UBUNTU,
    },
    Set {
        id: "javafx",
        name: "JavaFX",
        what: "OpenJDK 25, GTK, TigerVNC",
        packages: &[
            "openjdk-25-jdk",
            "maven",
            "libgtk-3-0t64",
            "libgl1",
            "libxtst6",
            "libxxf86vm1",
            SCREEN[0],
            SCREEN[1],
            SCREEN[2],
            SCREEN[3],
            SCREEN[4],
        ],
        npm: &[],
        folders: &[],
        download: 260,
        from: UBUNTU,
    },
    Set {
        id: "cpp",
        name: "C, C++",
        what: "Clang, clangd, make, CMake, GDB",
        packages: &["clang", "clangd", "make", "cmake", "gdb"],
        npm: &[],
        folders: &[],
        download: 200,
        from: UBUNTU,
    },
    Set {
        id: "node",
        name: "JavaScript, TypeScript",
        what: "Node.js, npm, TypeScript",
        packages: &["nodejs", "npm"],
        npm: &["typescript", "typescript-language-server"],
        folders: &[],
        download: 130,
        from: NPM,
    },
    Set {
        id: "python",
        name: "Python",
        what: "Python 3, pip, Tkinter, Pyright",
        packages: &["python3", "python3-pip", "python3-venv", "python3-tk", "nodejs", "npm"],
        npm: &["pyright"],
        folders: &[],
        download: 170,
        from: NPM,
    },
    Set {
        id: "go",
        name: "Go",
        what: "Go, gopls",
        packages: &["golang-go", "gopls"],
        npm: &[],
        folders: &[],
        download: 120,
        from: UBUNTU,
    },
    Set {
        id: "rust",
        name: "Rust",
        what: "rustup, Cargo, rust-analyzer, Clippy",
        packages: &["rustup", "gcc", "libc6-dev", "pkg-config"],
        npm: &[],
        folders: &["usr/local/rustup", "usr/local/cargo"],
        download: 250,
        from: "ports.ubuntu.com, static.rust-lang.org",
    },
    Set {
        id: "csharp",
        name: "C#",
        what: ".NET 10, csharp-ls",
        packages: &["dotnet-sdk-10.0"],
        npm: &[],
        folders: &["usr/local/bin/.store"],
        download: 200,
        from: "ports.ubuntu.com, nuget.org",
    },
];

/// What was found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    /// There is an Ubuntu.
    pub ready: bool,
    /// All of it, in bytes.
    pub size: u64,
    /// Room left on the device, in bytes.
    pub free: Option<u64>,
    /// For each of [`SETS`]: `None` when it isn't there.
    pub sets: Vec<Option<Installed>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Installed {
    /// What removing it gives back, in bytes.
    pub frees: u64,
    /// The set that can't do without it.
    pub needed_by: Option<&'static str>,
}

/// Where the Ubuntu is.
pub fn root() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join("linux/ubuntu"))
}

/// Whether every package of a set is installed: quick enough to ask before a run.
pub fn has(root: &Path, id: &str) -> bool {
    let info = root.join("var/lib/dpkg/info");
    let there = |p: &&str| ["", ":arm64"].iter().any(|arch| info.join(format!("{p}{arch}.list")).exists());
    SETS.iter().find(|s| s.id == id).is_some_and(|set| set.packages.iter().all(there))
}

/// The Java the Ubuntu has: the newest, as its `java` is.
pub fn java_level(root: &Path) -> Option<u32> {
    let homes = std::fs::read_dir(root.join("usr/lib/jvm")).ok()?;
    homes.filter_map(Result::ok).filter_map(|e| crate::build::maven::java_level_of(&e.path())).max()
}

/// Looks at what is there. It reads every folder: not on the window's thread.
pub fn look(root: &Path) -> Look {
    let free = room(root);
    let Ok(status) = std::fs::read_to_string(root.join("var/lib/dpkg/status")) else {
        return Look { ready: false, size: 0, free, sets: SETS.iter().map(|_| None).collect() };
    };
    let auto = std::fs::read_to_string(root.join("var/lib/apt/extended_states")).unwrap_or_default();
    let list = Packages::read(&status, &auto);
    let module = |name: &str| root.join("usr/local/lib/node_modules").join(name);
    let there = |set: &Set| {
        set.packages.iter().all(|p| list.all.contains_key(*p))
            && set.npm.iter().all(|m| module(m).is_dir())
            && set.folders.iter().all(|f| root.join(f).is_dir())
    };
    let installed: Vec<bool> = SETS.iter().map(there).collect();
    let sets = SETS.iter().enumerate().map(|(i, set)| {
        if !installed[i] {
            return None;
        }
        let others = || SETS.iter().enumerate().filter(|(n, _)| *n != i && installed[*n]).map(|(_, s)| s);
        let mut found = list.without(set, others());
        let own = set.npm.iter().map(|m| module(m)).chain(set.folders.iter().map(|f| root.join(f)));
        found.frees += own.map(|dir| size(&dir)).sum::<u64>();
        Some(found)
    });
    Look { ready: true, size: size(root), free, sets: sets.collect() }
}

/// The bytes in a folder. Links aren't followed.
fn size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    let one = |entry: std::fs::DirEntry| match entry.file_type() {
        Ok(kind) if kind.is_dir() => size(&entry.path()),
        Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |m| m.len()),
        _ => 0,
    };
    entries.filter_map(Result::ok).map(one).sum()
}

/// The bytes left where `path` is, or would be.
#[cfg(unix)]
fn room(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let there = path.ancestors().find(|p| p.is_dir())?;
    let name = std::ffi::CString::new(there.as_os_str().as_bytes()).ok()?;
    let mut answer = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: a name that ends in a zero, and room for the answer, which is read only when given.
    let answer = unsafe {
        if libc::statvfs(name.as_ptr(), answer.as_mut_ptr()) != 0 {
            return None;
        }
        answer.assume_init()
    };
    #[allow(clippy::unnecessary_cast)] // their size isn't the same everywhere
    Some(answer.f_bavail as u64 * answer.f_frsize as u64)
}

#[cfg(not(unix))]
fn room(_path: &Path) -> Option<u64> {
    None
}

#[derive(Debug)]
struct Package<'a> {
    bytes: u64,
    /// What it needs, each with what would do in its place.
    needs: Vec<Vec<&'a str>>,
}

#[derive(Debug)]
struct Packages<'a> {
    all: HashMap<&'a str, Package<'a>>,
    /// Which packages stand in for a name.
    provides: HashMap<&'a str, Vec<&'a str>>,
    /// Asked for by someone, not brought along by another package.
    manual: BTreeSet<&'a str>,
}

impl<'a> Packages<'a> {
    /// Reads dpkg's list of what is installed, and apt's of what only came along.
    fn read(status: &'a str, auto: &'a str) -> Self {
        let mut all = HashMap::new();
        let mut provides: HashMap<&str, Vec<&str>> = HashMap::new();
        for part in paragraphs(status) {
            let Some(name) = part.get("Package").copied() else { continue };
            if part.get("Status").is_none_or(|s| !s.ends_with(" installed")) {
                continue;
            }
            let needs = ["Pre-Depends", "Depends", "Recommends"];
            let needs = needs.iter().filter_map(|field| part.get(field)).flat_map(|list| list.split(','));
            let needs = needs.map(|one| one.split('|').map(plain).collect()).collect();
            let bytes = part.get("Installed-Size").and_then(|s| s.parse::<u64>().ok()).unwrap_or(0) * 1024;
            for other in part.get("Provides").into_iter().flat_map(|p| p.split(',')) {
                provides.entry(plain(other)).or_default().push(name);
            }
            all.insert(name, Package { bytes, needs });
        }
        let came_along: BTreeSet<&str> = paragraphs(auto)
            .filter(|p| p.get("Auto-Installed").is_some_and(|a| *a == "1"))
            .filter_map(|p| p.get("Package").copied())
            .collect();
        let manual = all.keys().copied().filter(|p| !came_along.contains(p)).collect();
        Self { all, provides, manual }
    }

    /// These packages and everything they need.
    fn with_needs(&self, from: impl Iterator<Item = &'a str>) -> BTreeSet<&'a str> {
        let mut seen = BTreeSet::new();
        let mut left: Vec<&str> = from.collect();
        while let Some(name) = left.pop() {
            let Some((name, package)) = self.all.get_key_value(name) else {
                left.extend(self.provides.get(name).into_iter().flatten().filter(|p| !seen.contains(*p)));
                continue;
            };
            if seen.insert(*name) {
                left.extend(package.needs.iter().flatten().filter(|n| !seen.contains(*n)));
            }
        }
        seen
    }

    /// What removing a set does, as apt does it: what nobody asked for and nothing needs goes.
    fn without(&self, set: &Set, others: impl Iterator<Item = &'a Set>) -> Installed {
        let others: Vec<&Set> = others.collect();
        let own: BTreeSet<&str> = set.packages.iter().copied().collect();
        let asked = self.manual.iter().copied().filter(|p| !own.contains(p));
        let stay = self.with_needs(asked.chain(others.iter().flat_map(|o| o.packages.iter().copied())));
        let now = self.with_needs(self.manual.iter().copied().chain(own.iter().copied()));
        let frees = now.difference(&stay).filter_map(|p| self.all.get(p)).map(|p| p.bytes).sum();
        let main = set.packages[0];
        let needs_it = |other: &&&Set| self.with_needs(other.packages.iter().copied()).contains(main);
        Installed { frees, needed_by: others.iter().find(needs_it).map(|o| o.name) }
    }
}

/// A package's name without its version and architecture: `libc6:arm64 (>= 2.39)`.
fn plain(name: &str) -> &str {
    name.trim().split([' ', ':', '(']).next().unwrap_or_default()
}

/// The fields of each paragraph. A field that goes on in further lines has only its first.
fn paragraphs(text: &str) -> impl Iterator<Item = BTreeMap<&str, &str>> {
    text.split("\n\n").map(|part| {
        let fields = part.lines().filter(|line| !line.starts_with([' ', '\t']));
        fields.filter_map(|line| line.split_once(':')).map(|(name, value)| (name, value.trim())).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The script installs what is listed here: the sizes and "installed" would be wrong otherwise.
    #[test]
    fn the_script_has_the_same_sets() {
        let script = include_str!("../../../../android/linux/linux");
        for set in SETS {
            let line = script.lines().map(str::trim).find(|l| l.starts_with(&format!("{}) echo", set.id)));
            let line = line.unwrap_or_else(|| panic!("no {} in the script", set.id));
            let line = line.replace("$screen", &SCREEN.join(" "));
            let words: Vec<&str> = line.split([' ', '"', ';']).collect();
            for package in set.packages {
                assert!(words.contains(package), "{package} of {}", set.id);
            }
            let listed = line.split('"').nth(1).unwrap_or_default().split_whitespace().count();
            assert_eq!(listed, set.packages.len(), "{}", set.id);
        }
        let screen = script.lines().find_map(|l| l.strip_prefix("screen=\"")).expect("the screen's packages");
        assert_eq!(screen.trim_end_matches('"').split(' ').collect::<Vec<_>>(), SCREEN);
    }

    #[test]
    fn a_set_is_there_with_all_its_packages() {
        let root = std::env::temp_dir().join(format!("coiman-ubuntu-has-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let info = root.join("var/lib/dpkg/info");
        std::fs::create_dir_all(&info).unwrap();
        std::fs::write(info.join("openjdk-25-jdk-headless:arm64.list"), "").unwrap();
        assert!(!has(&root, "java"), "Maven is missing");
        std::fs::write(info.join("maven.list"), "").unwrap();
        assert!(has(&root, "java"));
        assert!(!has(&root, "javafx"));
        assert_eq!(java_level(&root), None);
        for (name, version) in [("java-21-openjdk-arm64", "21.0.9"), ("java-25-openjdk-arm64", "25")] {
            let home = root.join("usr/lib/jvm").join(name);
            std::fs::create_dir_all(&home).unwrap();
            std::fs::write(home.join("release"), format!("IMPLEMENTOR=\"U\"\nJAVA_VERSION=\"{version}\"\n")).unwrap();
        }
        assert_eq!(java_level(&root), Some(25));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn removing_a_set_leaves_what_others_need() {
        let one = |name: &str, kb: u32, more: &str| {
            format!(
                "Package: {name}\nStatus: install ok installed\nInstalled-Size: {kb}\n{more}Description: x\n more\n\n"
            )
        };
        let status = [
            one("bash", 10, ""),
            one("openjdk-25-jdk-headless", 100, "Depends: openjdk-25-jre-headless (= 25), libc6 (>= 2.39)\n"),
            one("openjdk-25-jre-headless", 50, "Provides: java-runtime (= 25), java-runtime-headless\n"),
            one("openjdk-25-jdk", 5, "Depends: openjdk-25-jdk-headless:arm64 (= 25)\n"),
            one("maven", 7, "Depends: nothing-here | java-runtime, libmaven3-core-java\n"),
            one("libmaven3-core-java", 3, ""),
            one("libc6", 1, ""),
            "Package: gone\nStatus: deinstall ok config-files\nInstalled-Size: 999\n\n".to_owned(),
        ]
        .concat();
        let auto = ["openjdk-25-jre-headless", "libmaven3-core-java", "libc6"]
            .map(|p| format!("Package: {p}\nArchitecture: arm64\nAuto-Installed: 1\n\n"))
            .concat();
        let list = Packages::read(&status, &auto);
        assert!(!list.all.contains_key("gone"));
        let (java, javafx) = (&SETS[0], &SETS[1]);
        // Alone: all of it but bash.
        let mut alone = Packages::read(&status, &auto);
        alone.manual.remove("openjdk-25-jdk");
        assert_eq!(alone.without(java, [].into_iter()), Installed { frees: 161 * 1024, needed_by: None });
        // JavaFX can't do without it.
        assert_eq!(list.without(java, [javafx].into_iter()).needed_by, Some("JavaFX"));
        // JavaFX goes, and Java keeps what it has.
        assert_eq!(list.without(javafx, [java].into_iter()), Installed { frees: 5 * 1024, needed_by: None });
    }

    #[test]
    fn an_empty_folder_has_nothing() {
        let dir = std::env::temp_dir().join(format!("coiman-ubuntu-{}", std::process::id()));
        let found = look(&dir);
        assert!(!found.ready && found.sets.iter().all(Option::is_none) && found.sets.len() == SETS.len());
        std::fs::create_dir_all(dir.join("var/lib/dpkg")).unwrap();
        std::fs::create_dir_all(dir.join("usr/local/lib/node_modules/typescript")).unwrap();
        let package = |n: &str| format!("Package: {n}\nStatus: install ok installed\nInstalled-Size: 2\n\n");
        std::fs::write(dir.join("var/lib/dpkg/status"), [package("nodejs"), package("npm")].concat()).unwrap();
        assert_eq!(look(&dir).sets[3], None, "its language server isn't there");
        std::fs::create_dir_all(dir.join("usr/local/lib/node_modules/typescript-language-server")).unwrap();
        std::fs::write(dir.join("usr/local/lib/node_modules/typescript/lib.js"), [0; 100]).unwrap();
        let found = look(&dir);
        assert_eq!(found.sets[3], Some(Installed { frees: 4 * 1024 + 100, needed_by: None }));
        assert!(found.ready && found.size > 100);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
