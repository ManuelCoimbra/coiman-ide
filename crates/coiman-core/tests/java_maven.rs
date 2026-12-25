//! A Java/Maven project (`tests/fixtures/java-maven`: Java 17, JavaFX, JUnit 5, MVP with the
//! Observer pattern, an unfinished exercise that doesn't compile) through each extension that
//! reads a project, in the real plugin host: each finds what is there, or says plainly what it
//! doesn't do for Maven, and never shows nothing.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use coiman_core::extensions::plugin::{Block, Document, Permission, PluginHost, Update, registry};

/// What a command left: its panel as text, its messages, and the graph it drew.
#[derive(Default)]
struct Seen {
    panel: String,
    messages: Vec<String>,
    graph: String,
}

/// Runs `command` and waits until nothing new has come for a while.
fn run(host: &PluginHost, id: &str, command: &str) -> Seen {
    run_with(host, id, command, "")
}

/// [`run`] with an argument.
fn run_with(host: &PluginHost, id: &str, command: &str, argument: &str) -> Seen {
    host.run_command(id, command, argument);
    let mut seen = Seen::default();
    let start = Instant::now();
    let mut changed = Instant::now();
    // Until something came and then nothing more for a while.
    let quiet = |seen: &Seen, changed: Instant| {
        !(seen.panel.is_empty() && seen.graph.is_empty() && seen.messages.is_empty())
            && changed.elapsed() > Duration::from_secs(3)
    };
    while start.elapsed() < Duration::from_secs(120) && !quiet(&seen, changed) {
        for u in host.poll() {
            changed = Instant::now();
            match u {
                Update::Stopped { error, .. } => panic!("{id} stopped: {error}"),
                Update::Panel { blocks, .. } => seen.panel = text(&blocks),
                Update::Message { text, .. } => seen.messages.push(text),
                Update::Graph { graph, .. } => {
                    seen.graph = graph
                        .nodes
                        .iter()
                        .map(|n| format!("{} [{}]", n.label, n.kind))
                        .chain(graph.edges.iter().map(|e| format!("{} -> {}", e.source, e.target)))
                        .collect::<Vec<_>>()
                        .join("\n");
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    seen
}

fn text(blocks: &[Block]) -> String {
    let mut out = String::new();
    for b in blocks {
        match b {
            Block::Heading(t) | Block::Text(t) => out.push_str(&format!("{t}\n")),
            Block::Spans(s) => out.push_str(&format!("{}\n", s.iter().map(|s| s.text.as_str()).collect::<String>())),
            Block::Rows(rows) => {
                for r in rows {
                    let cells: Vec<&str> = r.cells.iter().map(|c| c.text.as_str()).collect();
                    let buttons: Vec<&str> = r.buttons.iter().map(|b| b.label.as_str()).collect();
                    out.push_str(&format!("{} {}\n", cells.join(" | "), buttons.join(" ")));
                }
            }
            Block::Table(t) => {
                for r in &t.rows {
                    out.push_str(&format!("{}\n", r.join(" | ")));
                }
            }
            Block::Form(f) => {
                for x in f.fields.iter().filter(|x| !x.id.is_empty()) {
                    out.push_str(&format!("<{}: {}>\n", x.id, x.value));
                }
            }
            Block::Links(links) => {
                for l in links {
                    out.push_str(&format!("{} {}\n", l.text, l.path));
                }
            }
            _ => {}
        }
    }
    out
}

fn load(ws: &Path, ext: &str, document: Option<Document>) -> (PluginHost, String) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/extensions").join(ext);
    let pkg = registry::read_folder(&dir).expect("the extension is built");
    let id = pkg.manifest.id.clone();
    let host = PluginHost::start(|| {}).unwrap();
    host.set_workspace(Some(ws.to_path_buf()));
    host.set_document(document);
    let granted: BTreeSet<Permission> = pkg.manifest.permissions.clone();
    let programs = pkg.manifest.programs.clone();
    host.load_with_programs(pkg.manifest, pkg.wasm, granted, programs);
    (host, id)
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &to.join(e.file_name()));
        } else {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

#[test]
fn java_maven_project() {
    alone!();
    // A copy outside any Git repository, as a project downloaded on its own.
    let ws = std::env::temp_dir().join(format!("coiman-java-maven-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ws);
    copy(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/java-maven"), &ws);
    let mvp = "src/main/java/pt/estsetubal/shop/mvp";

    // Architecture: the Java imports, and the cycle the exercise has.
    let (host, id) = load(&ws, "architecture", None);
    let files = run(&host, &id, "files");
    assert!(files.panel.contains("9 files, 14 imports"), "{}", files.panel);
    assert!(
        files.panel.contains(&format!("{mvp}/ShoppingCartPresenter.java → {mvp}/ShoppingCartUI.java")),
        "{}",
        files.panel
    );
    drop(host);

    // Code Health: Java read although it doesn't build; Maven's dependencies listed, and
    // what isn't done for Maven said.
    let (host, id) = load(&ws, "code-health", None);
    let check = run(&host, &id, "check");
    assert!(check.panel.contains("Debt  3"), "the TODOs: {}", check.panel);
    assert!(
        check.messages.iter().any(|m| m.starts_with("Checked ") && m.contains("files (9 parsed for complexity)")),
        "the Java files read: {:?}",
        check.messages
    );
    let debt = run_with(&host, &id, "tab", "debt");
    assert!(debt.panel.contains(".java:"), "where each TODO is: {}", debt.panel);
    let updates = run(&host, &id, "updates");
    assert!(updates.panel.contains("Maven: newer versions aren't looked up"), "{}", updates.panel);
    assert!(updates.panel.contains("pom.xml"), "{}", updates.panel);
    assert!(!updates.panel.contains("No Cargo.toml, package.json"), "{}", updates.panel);
    drop(host);

    // Project Docs: the README.
    // A Markdown file in a folder of its own is indexed beside the README.
    std::fs::create_dir_all(ws.join("docs/design")).unwrap();
    std::fs::write(ws.join("docs/design/notes.md"), "# Design notes\n\nSee [the README](../../README.md).\n").unwrap();
    let (host, id) = load(&ws, "docs", None);
    let index = run(&host, &id, "index");
    assert!(index.panel.contains("Shop MVP") && index.panel.contains("README.md"), "{}", index.panel);
    assert!(index.panel.contains("Design notes"), "nested docs: {}", index.panel);
    drop(host);

    // Project Metadata: pom.xml, with what it builds with.
    let (host, id) = load(&ws, "metadata", None);
    let meta = run(&host, &id, "show");
    for want in [
        "pom.xml",
        "<name: Shop MVP>",
        "<version: 1.0-SNAPSHOT>",
        "Coordinates | pt.estsetubal:shop-mvp",
        "Java | 17",
        "Dependencies (2)",
        "org.openjfx:javafx-controls | 17.0.2 | compile",
        "org.junit.jupiter:junit-jupiter | 5.11.4 | test",
        "org.openjfx:javafx-maven-plugin | 0.0.8",
    ] {
        assert!(meta.panel.contains(want), "{want:?} in:\n{}", meta.panel);
    }
    drop(host);

    // Benchmarks: says Maven isn't supported, instead of an empty history.
    let (host, id) = load(&ws, "benchmarks", None);
    let bench = run(&host, &id, "show");
    assert!(bench.panel.contains("this is a Maven project (pom.xml)"), "{}", bench.panel);
    assert!(!bench.panel.contains("Run benchmarks"), "nothing to run: {}", bench.panel);
    drop(host);

    // Project Status: what it found, not an empty panel.
    let (host, id) = load(&ws, "status", None);
    let status = run(&host, &id, "show");
    assert!(status.panel.contains("Java"), "{}", status.panel);
    assert!(status.panel.contains("Not a Git repository"), "why Git checks are skipped: {}", status.panel);
    drop(host);

    // Class Diagram: the whole project, and the file open. An exercise file left half written
    // (it doesn't compile) costs only its own types.
    let broken = format!("{mvp}/Unfinished.java");
    std::fs::write(ws.join(&broken), "package pt.estsetubal.shop.mvp;\npublic class Unfinished {\n  void todo( {\n")
        .unwrap();
    let (host, id) = load(&ws, "class-diagram", None);
    let all = run(&host, &id, "project");
    assert!(all.messages.iter().any(|m| m == "12 types, 8 relations"), "{:?}", all.messages);
    for want in [
        "Unfinished [class]",
        "ShoppingCart [class]",
        "Observer [interface]",
        "Subject [abstract]",
        "ShoppingCartUI [class]",
    ] {
        assert!(all.graph.contains(want), "{want:?} in:\n{}", all.graph);
    }
    // Inheritance (ShoppingCart extends Subject) and an interface implemented (the UI is an Observer).
    for want in ["ShoppingCart.java#ShoppingCart -> ", "ShoppingCartUI.java#ShoppingCartUI -> "] {
        let edge = all.graph.lines().find(|l| l.contains(want) && l.contains("observer/"));
        assert!(edge.is_some(), "{want:?} in:\n{}", all.graph);
    }
    drop(host);
    let path = format!("{mvp}/ShoppingCartPresenter.java");
    let source = std::fs::read_to_string(ws.join(&path)).unwrap();
    let doc = Document {
        path,
        language: "java".into(),
        text: source,
        line: 1,
        column: 1,
        dirty: false,
        selection: String::new(),
    };
    let (host, id) = load(&ws, "class-diagram", Some(doc));
    let one = run(&host, &id, "file");
    assert!(one.graph.contains("ShoppingCartPresenter [class]"), "{}\n{:?}", one.graph, one.messages);
    drop(host);

    let _ = std::fs::remove_dir_all(&ws);
}

/// A folder with nothing any of them reads: each says so, rather than an empty panel.
#[test]
fn nothing_to_read() {
    alone!();
    let ws = std::env::temp_dir().join(format!("coiman-nothing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ws);
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(
        ws.join("notes.txt"),
        "hello
",
    )
    .unwrap();
    for (ext, cmd, want) in [
        ("architecture", "files", "No source files of a language it reads"),
        ("class-diagram", "project", "No source files of a language it reads"),
        ("code-health", "check", "Checked 1 file (0 parsed for complexity)"),
        ("code-health", "updates", "no dependencies to check"),
        ("docs", "index", "No Markdown documents"),
        ("metadata", "show", "No project file here"),
        ("benchmarks", "show", "No supported benchmark setup"),
        ("status", "show", "1 file"),
    ] {
        let (host, id) = load(&ws, ext, None);
        let seen = run(&host, &id, cmd);
        let all = format!(
            "{}
{}",
            seen.panel,
            seen.messages.join(
                "
"
            )
        );
        assert!(
            all.contains(want),
            "{ext} {cmd}: {want:?} in:
{all}"
        );
    }
    let _ = std::fs::remove_dir_all(&ws);
}
