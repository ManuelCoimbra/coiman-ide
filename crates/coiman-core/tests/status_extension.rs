//! The Project Status extension (`plugins/extensions/status`, rebuilt with
//! `scripts/build-plugins.ps1`) in the real plugin host, with the real `git`: a repository with
//! old conventions in every language the extension knows, a messy structure and build output
//! committed, then a dismissal kept in the plugin's storage, and a save that reads it again.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use coiman_core::extensions::plugin::{Block, Event, EventKind, Permission, PluginHost, Update, registry};

const ID: &str = "coiman.status";

fn wait_panel(host: &PluginHost, what: &str, done: impl Fn(&str) -> bool) -> String {
    let start = Instant::now();
    let mut last = String::new();
    while start.elapsed() < Duration::from_secs(120) {
        for u in host.poll() {
            match u {
                Update::Stopped { error, .. } => panic!("the extension stopped: {error}"),
                Update::Panel { blocks, .. } => last = text(&blocks),
                _ => {}
            }
        }
        if done(&last) {
            return last;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the panel never showed {what}; last:\n{last}");
}

fn text(blocks: &[Block]) -> String {
    let mut out = String::new();
    for b in blocks {
        match b {
            Block::Heading(t) | Block::Text(t) => out.push_str(&format!("{t}\n")),
            Block::Bullets(items) => out.push_str(&format!("{}\n", items.join("\n"))),
            Block::Spans(s) => {
                out.push_str(&s.iter().map(|s| s.text.as_str()).collect::<String>());
                out.push('\n');
            }
            Block::Table(t) => {
                for row in &t.rows {
                    out.push_str(&format!("{}\n", row.join(" | ")));
                }
            }
            Block::Rows(rows) => {
                for r in rows {
                    let cells: Vec<&str> = r.cells.iter().map(|c| c.text.as_str()).collect();
                    let buttons: Vec<String> =
                        r.buttons.iter().map(|b| format!("[{} {} {}]", b.label, b.command, b.argument)).collect();
                    out.push_str(&format!("{} {}\n", cells.join(" | "), buttons.join(" ")));
                }
            }
            _ => {}
        }
    }
    out
}

/// git in `dir`, its name given for this repository only.
fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"])
        .args(["-c", "init.defaultBranch=main", "-c", "core.autocrlf=false"])
        .args(args)
        .env("GIT_AUTHOR_DATE", "2024-03-01T10:00:00Z")
        .env("GIT_COMMITTER_DATE", "2024-03-01T10:00:00Z")
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(ok.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ok.stderr));
}

#[test]
fn status_extension() {
    alone!();
    let tmp = std::env::temp_dir().join(format!("coiman-status-ext-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let ws = tmp.join("project");
    // SAFETY: this test binary has this one test, so nothing reads the environment meanwhile.
    unsafe {
        std::env::set_var("APPDATA", tmp.join("config"));
        std::env::set_var("XDG_CONFIG_HOME", tmp.join("config"));
    }
    let w = |p: &str, t: &str| {
        let path = ws.join(p);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, t).unwrap();
    };
    // Rust: an old edition, a default written out, `extern crate` and `try!`, code at the top,
    // a very large file.
    w(
        "Cargo.toml",
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2018\"\n\n[profile.release]\nopt-level = 3\n",
    );
    w("src/lib.rs", "extern crate serde;\n\npub fn f() -> Result<(), ()> {\n    try!(g());\n    Ok(())\n}\n");
    w("main.rs", "fn main() {}\n");
    w("src/big.rs", &"pub fn x() {}\n".repeat(1100));
    // Python, JavaScript, Java and CI.
    w("tools/setup.py", "from setuptools import setup\nsetup(name='t', python_requires='>=3.6')\n");
    w("package.json", "{\n  \"name\": \"demo\",\n  \"engines\": {\n    \"node\": \">=14\"\n  }\n}\n");
    w("package-lock.json", "{\n  \"name\": \"demo\",\n  \"lockfileVersion\": 1\n}\n");
    w("web/app.js", "import fs from 'fs';\nexport default fs;\n");
    w(".eslintrc.json", "{}\n");
    w(
        "java/pom.xml",
        "<project>\n  <properties>\n    <maven.compiler.source>1.8</maven.compiler.source>\n  </properties>\n</project>\n",
    );
    w("java/build.gradle", "dependencies {\n    compile 'a:b:1'\n    testCompile 'junit:junit:4.12'\n}\n");
    w(".travis.yml", "language: rust\n");
    // Build output, committed (there is no .gitignore).
    w("target/debug/demo.d", "built\n");
    w("target/debug/demo.rlib", "built\n");

    git(&ws, &["init", "-q"]);
    git(&ws, &["add", "-A"]);
    git(&ws, &["commit", "-q", "-m", "First commit"]);
    // One change not committed, one new file.
    w("main.rs", "fn main() { println!(\"hi\"); }\n");
    w("notes.txt", "todo\n");

    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/extensions/status");
    let pkg = registry::read_folder(&dir).expect("the extension is built");
    let host = PluginHost::start(|| {}).unwrap();
    host.set_workspace(Some(ws.clone()));
    let granted: BTreeSet<Permission> = [Permission::WorkspaceRead].into();
    host.load_with_programs(pkg.manifest, pkg.wasm, granted, ["git".to_owned()].into());

    // The dashboard.
    host.run_command(ID, "show", "");
    let status = wait_panel(&host, "the dashboard", |t| {
        t.contains("Last commit") && t.contains("outdated conventions") && !t.contains("Reading")
    });
    assert!(status.contains("Branch main  no upstream branch"), "{status}");
    assert!(status.contains("1 file uncommitted, 1 untracked"), "{status}");
    assert!(status.contains("  First commit  Test, 2024-03-0"), "{status}");
    assert!(status.contains("Rust | 3") && status.contains("JavaScript | 1"), "{status}");
    assert!(status.contains("13 files"), "{status}");
    assert!(status.contains("14 outdated conventions [Show tab conventions]"), "{status}");
    assert!(status.contains("Problems panel"), "{status}");
    assert!(status.contains("Code Health: Check Project"), "{status}");

    // Outdated conventions, each with a place, why and what to use now.
    host.run_command(ID, "tab", "conventions");
    let conv = wait_panel(&host, "the conventions", |t| t.contains("Versions (last checked"));
    for (what, place) in [
        ("`edition = \"2018\"`", "Cargo.toml:4"),
        ("`opt-level = 3` in [profile.release]", "Cargo.toml:7"),
        ("`extern crate` (serde)", "src/lib.rs:1"),
        ("`try!`", "src/lib.rs:4"),
        ("`setup.py` with no `pyproject.toml`", "tools/setup.py:1"),
        ("Python 3.6 allowed (`>=3.6`)", "tools/setup.py:2"),
        ("Node.js 14 allowed (`>=14`)", "package.json:4"),
        ("No `\"type\"`, but `web/app.js` uses `import`/`export`", "package.json:1"),
        ("`lockfileVersion: 1`", "package-lock.json:3"),
        ("`.eslintrc.json`", ".eslintrc.json:1"),
        ("`<maven.compiler.source>1.8</maven.compiler.source>`", "java/pom.xml:3"),
        ("`compile` dependencies", "java/build.gradle:2"),
        ("`testCompile` dependencies", "java/build.gradle:3"),
        ("`.travis.yml` (Travis CI)", ".travis.yml:1"),
    ] {
        assert!(conv.contains(&format!("{what} | {place} [Open open {place}]")), "{what}:\n{conv}");
    }
    assert!(conv.contains("Now: Write `expr?` instead of `try!(expr)`."), "{conv}");
    assert!(conv.contains("Python | 3.11 |"), "{conv}");

    // Structure suggestions, with the build output git tracks.
    host.run_command(ID, "tab", "suggestions");
    let sugg = wait_panel(&host, "the suggestions", |t| t.contains("is in git"));
    for what in [
        "No README",
        "No LICENSE file",
        "No `.gitignore`",
        "No `.editorconfig`",
        "No tests found",
        "Rust code at the top: main.rs | main.rs:1",
        "1100 lines | src/big.rs:1",
        "`target/` is in git (2 files) | target",
    ] {
        assert!(sugg.contains(what), "{what}:\n{sugg}");
    }
    assert!(sugg.contains("Do: Run `git rm -r --cached target`"), "{sugg}");

    // A dismissal is kept in the plugin's storage, per project.
    let key = "missing-editorconfig||No `.editorconfig`";
    assert!(sugg.contains(&format!("[Dismiss dismiss {key}]")), "{sugg}");
    host.run_command(ID, "dismiss", key);
    let after = wait_panel(&host, "the dismissal", |t| t.contains("1 dismissed"));
    assert!(!after.contains("No `.editorconfig` |"), "{after}");
    let stored = std::fs::read_to_string(
        tmp.join("config").join("coiman").join("plugins").join("data").join("coiman.status.txt"),
    )
    .or_else(|_| {
        // The config folder's name differs by system; find the file.
        let mut found = None;
        for e in walk(&tmp.join("config")) {
            if e.ends_with("coiman.status.txt") {
                found = Some(std::fs::read_to_string(&e).unwrap());
            }
        }
        found.ok_or(())
    })
    .expect("the dismissal is stored");
    assert!(stored.contains(&format!("\t{key}")), "{stored}");
    host.run_command(ID, "dismissed", "");
    let shown = wait_panel(&host, "the dismissed list", |t| t.contains("[Restore restore"));
    assert!(shown.contains(&format!("No `.editorconfig` |  [Restore restore {key}]")), "{shown}");

    // A save reads the project again: the README is there now.
    w("README.md", "# Demo\n");
    host.event(EventKind::Saved, Event::Saved("README.md".into()));
    let again = wait_panel(&host, "the README found", |t| {
        t.contains("is in git") && !t.contains("No README") && !t.contains("Reading")
    });
    assert!(again.contains("No LICENSE file"), "{again}");

    // Restored, the suggestion is back.
    host.run_command(ID, "restore", key);
    let back = wait_panel(&host, "the restored suggestion", |t| t.contains(&format!("[Dismiss dismiss {key}]")));
    assert!(!back.contains("1 dismissed"), "{back}");

    let _ = std::fs::remove_dir_all(&tmp);
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else {
                out.push(p);
            }
        }
    }
    out
}
