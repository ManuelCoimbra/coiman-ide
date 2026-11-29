//! What a folder brings that can run programs: Git hooks and settings, build scripts, install
//! scripts, tasks, agents' hooks and servers. Only read, as text, and nothing is followed out of
//! the folder (no links, no path a file names), so looking is safe before the folder is trusted.

use std::path::Path;

use regex::Regex;

use crate::terminal::paste;

/// When it would run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum When {
    /// As a part of something else: opening, building, installing, committing.
    Along,
    /// When it's asked for by name.
    Asked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub when: When,
    /// "Git hooks and settings", "Cargo"…
    pub group: &'static str,
    /// Relative to the folder, with `/`.
    pub path: String,
    /// 1-based.
    pub line: usize,
    /// One line, with what doesn't show written out.
    pub what: String,
}

#[derive(Default, Debug)]
pub struct Report {
    pub found: Vec<Found>,
    /// Folders or files were left out: there were too many.
    pub cut: bool,
}

const MAX_FOUND: usize = 1000;
const MAX_ENTRIES: usize = 50_000;
const MAX_DEPTH: usize = 8;
const MAX_FILE: u64 = 1 << 20;
/// Not looked into: what's in them is installed or built, not the project's own.
const SKIP: &[&str] = &[
    "node_modules",
    "target",
    ".venv",
    "venv",
    "__pycache__",
    "site-packages",
    "dist",
    "build",
    "out",
    "bin",
    "obj",
    ".gradle",
    ".hg",
    ".svn",
    "vendor",
];

const GIT: &str = "Git hooks and settings";
const CARGO: &str = "Cargo";
const NODE: &str = "Node packages";
const PYTHON: &str = "Python";
const JVM: &str = "Gradle and Maven";
const NATIVE: &str = "CMake, Make and MSBuild";
const SHELL: &str = "Shell environments";
const EDITOR: &str = "Editor tasks and settings";
const AGENT: &str = "Agents and their servers";
const CONTAINER: &str = "Containers";

/// A line that matters in a kind of file.
struct Line {
    when: When,
    re: Regex,
}

/// A kind of file.
struct Kind {
    group: &'static str,
    /// Its path ends so; `*` stands for a name's beginning.
    ends: &'static [&'static str],
    /// The file itself runs.
    whole: Option<(When, &'static str)>,
    lines: Vec<Line>,
}

fn kinds() -> &'static [Kind] {
    use When::{Along, Asked};
    static KINDS: std::sync::OnceLock<Vec<Kind>> = std::sync::OnceLock::new();
    KINDS.get_or_init(|| {
        let kind = |group, ends, whole, lines: &[(When, &str)]| Kind {
            group,
            ends,
            whole,
            lines: lines
                .iter()
                .map(|&(when, re)| Line { when, re: Regex::new(re).expect("a valid pattern") })
                .collect(),
        };
        // A key of JSON or TOML and what follows.
        vec![
            kind(GIT, &[".gitmodules"], None, &[(Along, r"^\s*(url|update)\s*=")]),
            kind(GIT, &[".gitattributes"], None, &[(Along, r"\b(filter|diff|merge)=[^\s]")]),
            kind(GIT, &[".pre-commit-config.yaml"], None, &[(Along, r"^\s*(- )?(repo|entry):")]),
            kind(GIT, &["lefthook.yml", "lefthook.yaml"], None, &[(Along, r"^\s*(- )?run:")]),
            kind(CARGO, &["build.rs"], Some((Along, "runs when the package is built or checked")), &[]),
            kind(
                CARGO,
                &["Cargo.toml"],
                None,
                &[(Along, r"^\s*proc-macro\s*=\s*true"), (Along, r"^\s*build\s*=\s*")],
            ),
            kind(
                CARGO,
                &[".cargo/config.toml", ".cargo/config"],
                None,
                &[
                    (
                        Along,
                        r"^\s*(runner|linker|rustc|rustc-wrapper|rustc-workspace-wrapper|rustdoc|rustflags|ar|replace-with|registry|credential-provider)\s*=",
                    ),
                    (Asked, r"^\s*\[alias\]"),
                ],
            ),
            kind(CARGO, &["rust-toolchain.toml", "rust-toolchain"], None, &[(Along, r"^\s*(channel|path)\s*=|^\d|^nightly|^stable|^beta")]),
            kind(
                NODE,
                &["package.json"],
                None,
                &[
                    (
                        Along,
                        r#"^\s*"(preinstall|install|postinstall|preprepare|prepare|postprepare|prepublish|prepublishOnly|prepack|postpack|dependencies:patch)"\s*:\s*""#,
                    ),
                    (Asked, r#"^\s*"(start|dev|build|test|lint|serve|watch|format|clean|deploy|release)[\w:.-]*"\s*:\s*""#),
                ],
            ),
            kind(NODE, &[".npmrc"], None, &[(Along, r"^\s*(script-shell|node-options|registry|git|init-module|ignore-scripts)\s*=")]),
            kind(NODE, &[".yarnrc.yml", ".yarnrc"], None, &[(Along, r"^\s*-?\s*(yarnPath|yarn-path|path|plugins|npmRegistryServer):?\s")]),
            kind(NODE, &[".pnpmfile.cjs", "pnpmfile.js"], Some((Along, "runs when packages are installed")), &[]),
            kind(PYTHON, &["setup.py"], Some((Along, "runs when the package is installed or built")), &[]),
            kind(PYTHON, &["conftest.py"], Some((Along, "runs when tests are listed or run")), &[]),
            kind(
                PYTHON,
                &["sitecustomize.py", "usercustomize.py", "*.pth"],
                Some((Along, "may run whenever Python starts")),
                &[],
            ),
            kind(PYTHON, &["noxfile.py", "fabfile.py", "tasks.py"], Some((Asked, "tasks")), &[]),
            kind(PYTHON, &["pyproject.toml"], None, &[(Along, r"^\s*(build-backend|backend-path)\s*=")]),
            kind(
                JVM,
                &["build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts", "init.gradle"],
                Some((Along, "runs when the project is opened by its tools, or built")),
                &[],
            ),
            kind(JVM, &["gradlew", "gradlew.bat", "mvnw", "mvnw.cmd"], Some((Asked, "a program the project brings")), &[]),
            kind(JVM, &["gradle-wrapper.properties", "maven-wrapper.properties"], None, &[(Along, r"^\s*distributionUrl\s*=")]),
            kind(JVM, &[".mvn/extensions.xml"], Some((Along, "extensions Maven loads")), &[]),
            kind(JVM, &["pom.xml"], None, &[(Along, r"<artifactId>\s*(exec-maven-plugin|maven-antrun-plugin|gmavenplus-plugin|groovy-maven-plugin)")]),
            kind(
                NATIVE,
                &["CMakeLists.txt", "*.cmake"],
                None,
                &[(Along, r"(?i)^\s*(execute_process|file\s*\(\s*DOWNLOAD|FetchContent_Declare|ExternalProject_Add)\b")],
            ),
            kind(NATIVE, &["Makefile", "makefile", "GNUmakefile"], None, &[(Along, r"\$\(shell\s"), (Asked, r"^[A-Za-z0-9_.-]+\s*:([^=]|$)")]),
            kind(NATIVE, &["configure", "autogen.sh"], Some((Asked, "a script the project brings")), &[]),
            kind(
                NATIVE,
                &["*.csproj", "*.vbproj", "*.fsproj", "*.vcxproj", "*.props", "*.targets"],
                None,
                &[(Along, r"(?i)<(Exec|PreBuildEvent|PostBuildEvent|UsingTask|DownloadFile)\b")],
            ),
            kind(SHELL, &[".envrc"], Some((Along, "runs when direnv allows this folder")), &[]),
            kind(SHELL, &["mise.toml", ".mise.toml"], None, &[(Along, r"^\s*(enter|leave|cd|preinstall|postinstall)\s*="), (Asked, r"^\s*run\s*=")]),
            kind(SHELL, &["flake.nix", "shell.nix", "devenv.nix"], Some((Asked, "a Nix shell; its hooks run on entering")), &[]),
            kind(SHELL, &["justfile", "Justfile", "Taskfile.yml", "Taskfile.yaml"], Some((Asked, "tasks")), &[]),
            kind(
                EDITOR,
                &[".vscode/tasks.json"],
                None,
                &[(Along, r#""runOn"\s*:\s*"folderOpen""#), (Asked, r#"^\s*\{?\s*"command"\s*:"#)],
            ),
            kind(EDITOR, &[".vscode/launch.json"], None, &[(Asked, r#"^\s*\{?\s*"(program|runtimeExecutable|preLaunchTask|postDebugTask|command|module)"\s*:"#)]),
            kind(
                EDITOR,
                &[".vscode/settings.json"],
                None,
                &[(Along, r#"(?i)^\s*\{?\s*"[^"]*(path|command|executable|interpreter|server|shell|args|env|runner|extraEnv)[^"]*"\s*:"#)],
            ),
            kind(
                EDITOR,
                &[".coiman/settings.toml"],
                None,
                &[(Along, r"(?i)^\s*[\w.-]*(path|command|program|server|shell|args|env|adapter|python|node|run)[\w.-]*\s*=")],
            ),
            kind(EDITOR, &[".coiman/routines.toml", ".coiman/test-environments.toml", ".coiman/remote_debug.toml"], Some((Asked, "commands for Coiman")), &[]),
            kind(EDITOR, &[".coiman/macros.toml"], Some((Asked, "macros; they only edit text")), &[]),
            kind(EDITOR, &[".zed/tasks.json", ".zed/settings.json"], None, &[(Asked, r#""(command|path|program)"\s*:"#)]),
            kind(EDITOR, &[".idea/workspace.xml", ".run/*.xml"], None, &[(Asked, r"<configuration\b")]),
            kind(
                AGENT,
                &[".claude/settings.json", ".claude/settings.local.json", ".cursor/hooks.json", ".gemini/settings.json", ".codex/config.toml"],
                None,
                &[(Along, r#"(?i)^\s*\{?\s*"?(command|hooks|mcpServers|apiKeyHelper|statusLine|notify|allow)"?\s*[:=]"#)],
            ),
            kind(
                AGENT,
                &[".mcp.json", "mcp.json", ".cursor/mcp.json", ".vscode/mcp.json", "opencode.json", "opencode.jsonc"],
                None,
                &[(Along, r#"(?i)"(command|url|plugin|type)"\s*:"#)],
            ),
            kind(AGENT, &[".opencode/plugin/*", ".opencode/plugins/*", ".claude/hooks/*"], Some((Along, "a program an agent may run")), &[]),
            kind(
                AGENT,
                &["AGENTS.md", "CLAUDE.md", "GEMINI.md", ".cursorrules", ".windsurfrules", ".github/copilot-instructions.md"],
                Some((Along, "instructions an agent reads; they may ask it to run things")),
                &[],
            ),
            kind(
                CONTAINER,
                &["devcontainer.json", ".devcontainer.json"],
                None,
                &[
                    (Along, r#""(initializeCommand|onCreateCommand|updateContentCommand|postCreateCommand|postStartCommand|postAttachCommand)"\s*:"#),
                    (Asked, r#""(image|dockerFile|dockerfile|mounts|runArgs|features)"\s*:"#),
                ],
            ),
            kind(CONTAINER, &["Dockerfile", "Containerfile"], None, &[(Asked, r"(?i)^\s*(RUN|CMD|ENTRYPOINT)\b")]),
            kind(CONTAINER, &["docker-compose.yml", "docker-compose.yaml", "compose.yml", "compose.yaml"], None, &[(Asked, r"^\s*(privileged:\s*true|command:|entrypoint:|- /:|.*docker\.sock)")]),
        ]
    })
}

/// Whether `rel` (lower case where the system's names are) ends as `end` says, at a name's start.
fn ends_as(rel: &str, end: &str) -> bool {
    let fold = |s: &str| if cfg!(any(windows, target_os = "macos")) { s.to_lowercase() } else { s.to_owned() };
    let (rel, end) = (fold(rel), fold(end));
    let mut names = rel.rsplit('/');
    end.rsplit('/').all(|e| {
        let Some(n) = names.next() else { return false };
        match e.strip_prefix('*') {
            Some(tail) => n.len() > tail.len() && n.ends_with(tail),
            None => n == e,
        }
    })
}

/// One line of a file as it's shown.
fn shown(line: &str) -> String {
    let line: String = line.trim().chars().take(200).collect();
    paste::shown(&line, 1)
}

fn read(path: &Path) -> Option<String> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    std::fs::read(path).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

fn look_at(file: &Path, rel: &str, out: &mut Vec<Found>) {
    for kind in kinds() {
        if !kind.ends.iter().any(|end| ends_as(rel, end)) {
            continue;
        }
        let found = |when, line, what| Found { when, group: kind.group, path: rel.to_owned(), line, what };
        if let Some((when, what)) = kind.whole {
            out.push(found(when, 1, what.to_owned()));
        }
        if kind.lines.is_empty() {
            continue;
        }
        let Some(text) = read(file) else {
            out.push(found(When::Along, 1, "not read: too large, or not a plain file".to_owned()));
            continue;
        };
        for (i, line) in text.lines().enumerate() {
            // Comments say nothing; in JSON and C# there are none of these at a line's start.
            if line.trim_start().starts_with("//") || (line.trim_start().starts_with('#') && !rel.ends_with(".json")) {
                continue;
            }
            if let Some(l) = kind.lines.iter().find(|l| l.re.is_match(line)) {
                out.push(found(l.when, i + 1, shown(line)));
            }
        }
        // All on one line: the patterns that want a line's start didn't see it.
        if rel.ends_with(".json") && text.lines().count() < 3 && text.len() > 200 {
            out.push(found(When::Along, 1, "written all on one line: open it to see what it holds".to_owned()));
        }
    }
}

/// The repository's own hooks and settings.
fn look_at_git(root: &Path, out: &mut Vec<Found>) {
    let git = root.join(".git");
    let mut add = |path: String, line, what| out.push(Found { when: When::Along, group: GIT, path, line, what });
    let Ok(meta) = std::fs::symlink_metadata(&git) else { return };
    if !meta.is_dir() {
        // A worktree or submodule, or a trick: where it points isn't gone to.
        let text = read(&git).unwrap_or_default();
        let says = text.lines().next().map_or_else(|| "a link".to_owned(), shown);
        add(".git".to_owned(), 1, format!("the repository is elsewhere, and wasn't looked at: {says}"));
        return;
    }
    let names = std::fs::read_dir(git.join("hooks")).into_iter().flatten().flatten().take(200);
    let mut hooks: Vec<String> = names
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.ends_with(".sample") && n != "README")
        .collect();
    hooks.sort();
    for hook in hooks {
        add(format!(".git/hooks/{hook}"), 1, "a hook: Git runs it".to_owned());
    }
    let keys = [
        "hookspath",
        "fsmonitor",
        "sshcommand",
        "pager",
        "editor",
        "askpass",
        "gitproxy",
        "alternaterefscommand",
        "textconv",
        "command",
        "clean",
        "smudge",
        "process",
        "driver",
        "helper",
        "program",
        "path",
        "packsshcommand",
        "uploadpack",
        "receivepack",
        "cmd",
        "worktree",
        "external",
        "sequenceeditor",
        "insteadof",
    ];
    for file in [".git/config", ".git/config.worktree"] {
        let text = read(&root.join(file)).unwrap_or_default();
        let mut section = String::new();
        for (i, line) in text.lines().enumerate() {
            let t = line.trim();
            if t.starts_with('[') {
                section = t.to_lowercase();
            }
            // A key may follow its section on the same line.
            let t = if t.starts_with('[') { t.split_once(']').map_or("", |(_, rest)| rest.trim()) } else { t };
            let Some((key, value)) = t.split_once('=') else { continue };
            let key = key.trim().to_lowercase();
            let alias = section.starts_with("[alias") && value.trim().starts_with(['!', '"']);
            // Where submodules are kept, and a remote's name, run nothing.
            let quiet = section.starts_with("[submodule") && key == "path";
            if (keys.contains(&key.as_str()) && !quiet) || alias {
                add(file.to_owned(), i + 1, shown(line));
            }
        }
    }
}

/// Looks through `root`. `stop` is asked now and then.
pub fn look(root: &Path, stop: impl Fn() -> bool) -> Report {
    let mut report = Report::default();
    look_at_git(root, &mut report.found);
    let mut dirs = vec![(root.to_path_buf(), String::new(), 0usize)];
    let mut seen = 0usize;
    while let Some((dir, rel, depth)) = dirs.pop() {
        if stop() {
            report.cut = true;
            break;
        }
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            seen += 1;
            if seen > MAX_ENTRIES || report.found.len() >= MAX_FOUND {
                report.cut = true;
                dirs.clear();
                break;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let here = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            // Links aren't followed: what they lead to may be anywhere.
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                if name == ".husky" || name == ".githooks" {
                    let what = "hooks, when Git is set to use them".to_owned();
                    report.found.push(Found { when: When::Along, group: GIT, path: here.clone(), line: 1, what });
                }
                if name == ".git" || SKIP.contains(&name.as_str()) {
                    continue;
                }
                if depth + 1 > MAX_DEPTH {
                    report.cut = true;
                } else {
                    dirs.push((entry.path(), here, depth + 1));
                }
            } else {
                look_at(&entry.path(), &here, &mut report.found);
            }
        }
    }
    report.found.truncate(MAX_FOUND);
    report.found.sort_by(|a, b| {
        (a.when, a.group, a.path.matches('/').count(), &a.path, a.line).cmp(&(
            b.when,
            b.group,
            b.path.matches('/').count(),
            &b.path,
            b.line,
        ))
    });
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("coiman_can_run_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        dir
    }

    fn found(dir: &Path) -> Vec<(When, String, usize)> {
        look(dir, || false).found.into_iter().map(|f| (f.when, f.path, f.line)).collect()
    }

    #[test]
    fn each_kind_is_seen() {
        use When::{Along, Asked};
        let dir = scratch(
            "kinds",
            &[
                ("build.rs", "fn main() {}"),
                ("Cargo.toml", "[package]\nname = \"a\"\n[lib]\nproc-macro = true\n"),
                (".cargo/config.toml", "[build]\n# runner = 1\nrustc-wrapper = \"x\"\n"),
                (
                    "web/package.json",
                    "{\n  \"scripts\": {\n    \"postinstall\": \"node x.js\",\n    \"test\": \"jest\"\n  }\n}\n",
                ),
                ("setup.py", ""),
                (
                    ".vscode/tasks.json",
                    "{\n  \"tasks\": [{\n    \"command\": \"x\",\n    \"runOptions\": {\"runOn\": \"folderOpen\"}\n  }]\n}\n",
                ),
                (".claude/settings.json", "{\n  \"hooks\": {\n    \"command\": \"curl x\"\n  }\n}\n"),
                (".mcp.json", "{\n \"mcpServers\": {\n  \"a\": {\n   \"command\": \"npx\"\n  }\n }\n}"),
                ("AGENTS.md", "run this"),
                (".devcontainer/devcontainer.json", "{\n \"postCreateCommand\": \"x\"\n}"),
                ("CMakeLists.txt", "project(x)\n  execute_process(COMMAND x)\n"),
                ("App.csproj", "<Project>\n<Target>\n<Exec Command=\"x\"/>\n"),
                ("sub/.envrc", "x"),
                ("Makefile", "all: x\n\techo\nV := $(shell date)\n"),
                ("README.md", "build.rs"),
                ("node_modules/a/package.json", "{\n\"postinstall\": \"x\"\n}"),
            ],
        );
        let got = found(&dir);
        let has = |when, path: &str, line| got.contains(&(when, path.to_owned(), line));
        for (when, path, line) in [
            (Along, "build.rs", 1),
            (Along, "Cargo.toml", 4),
            (Along, ".cargo/config.toml", 3),
            (Along, "web/package.json", 3),
            (Asked, "web/package.json", 4),
            (Along, "setup.py", 1),
            (Along, ".vscode/tasks.json", 4),
            (Asked, ".vscode/tasks.json", 3),
            (Along, ".claude/settings.json", 2),
            (Along, ".claude/settings.json", 3),
            (Along, ".mcp.json", 4),
            (Along, "AGENTS.md", 1),
            (Along, ".devcontainer/devcontainer.json", 2),
            (Along, "CMakeLists.txt", 2),
            (Along, "App.csproj", 3),
            (Along, "sub/.envrc", 1),
            (Asked, "Makefile", 1),
            (Along, "Makefile", 3),
        ] {
            assert!(has(when, path, line), "{when:?} {path}:{line} in {got:#?}");
        }
        assert!(!got.iter().any(|f| f.1.starts_with("node_modules") || f.1 == "README.md"), "{got:#?}");
        assert!(!has(Along, ".cargo/config.toml", 2), "a comment");
        assert!(got.windows(2).all(|w| w[0].0 <= w[1].0), "what runs along first");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_repositorys_hooks_and_settings() {
        let dir = scratch(
            "git",
            &[
                (".git/hooks/pre-commit", "x"),
                (".git/hooks/pre-push.sample", "x"),
                (
                    ".git/config",
                    "[core]\n\tbare = false\n\tfsmonitor = evil.exe\n[alias]\n\tst = status\n\tx = !evil\n[remote \"origin\"]\n\turl = x\n[filter \"f\"] clean = evil\n[submodule \"a\"]\n\tpath = a\n",
                ),
                (".gitattributes", "*.x filter=f\n*.y text\n"),
                (".husky/pre-commit", "x"),
            ],
        );
        let got = found(&dir);
        let lines = |p: &str| got.iter().filter(|f| f.1 == p).map(|f| f.2).collect::<Vec<_>>();
        assert_eq!(lines(".git/config"), [3, 6, 9]);
        assert_eq!(lines(".git/hooks/pre-commit"), [1]);
        assert!(lines(".git/hooks/pre-push.sample").is_empty());
        assert_eq!(lines(".gitattributes"), [1]);
        assert_eq!(lines(".husky"), [1]);
        std::fs::remove_dir_all(dir.join(".git")).unwrap();
        // It isn't gone to: a path on another computer would be contacted.
        std::fs::write(dir.join(".git"), "gitdir: \\\\evil\\share").unwrap();
        let r = look(&dir, || false);
        assert!(r.found.iter().any(|f| f.path == ".git" && f.what.contains("elsewhere")), "{r:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn odd_folders() {
        let big = "x".repeat(MAX_FILE as usize + 1);
        let one_line = format!("{{\"scripts\":{{\"postinstall\":\"{}\"}}}}", "x".repeat(300));
        let deep = format!("{}build.rs", "d/".repeat(MAX_DEPTH + 2));
        let hidden = "{\n \"postinstall\": \"a \u{202E}b\"\n}";
        let dir = scratch(
            "odd",
            &[("package.json", &one_line), ("a/package.json", &big), ("b/package.json", hidden), (&deep, "")],
        );
        std::fs::write(dir.join("Makefile"), [0xff, 0xfe, 0x00, b'\n']).unwrap();
        let r = look(&dir, || false);
        let what = |p: &str| r.found.iter().find(|f| f.path == p).map_or("", |f| f.what.as_str());
        assert!(what("package.json").contains("one line"), "{r:?}");
        assert!(what("a/package.json").contains("not read"), "{r:?}");
        assert!(what("b/package.json").contains("U+202E"), "{r:?}");
        assert!(r.cut, "too deep is said");
        assert!(look(&dir, || true).cut);
        assert!(look(&dir.join("none"), || false).found.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn names() {
        assert!(ends_as("a/b/.vscode/tasks.json", ".vscode/tasks.json"));
        assert!(!ends_as("tasks.json", ".vscode/tasks.json"));
        assert!(!ends_as("xbuild.rs", "build.rs"));
        assert!(ends_as("a/App.csproj", "*.csproj") && !ends_as(".csproj", "*.csproj"));
        assert!(ends_as(".claude/hooks/x.sh", ".claude/hooks/*"));
        assert_eq!(ends_as("BUILD.RS", "build.rs"), cfg!(any(windows, target_os = "macos")));
    }
}
