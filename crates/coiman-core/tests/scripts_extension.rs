//! The Scripts and Settings extension (`plugins/extensions/scripts`, rebuilt with
//! `scripts/build-plugins.ps1`) in the real plugin host: a folder with shell scripts, cron lines
//! and settings files; the problems the editor gets for each, again while one is edited; what a
//! script deletes; the settings files side by side, with no secret in what is shown.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use coiman_core::extensions::plugin::manifest::EventKind;
use coiman_core::extensions::plugin::{Block, Document, Event, Permission, PluginHost, Problem, Update, registry};

const ID: &str = "coiman.scripts";

/// What the extension has said so far.
#[derive(Default)]
struct Seen {
    panel: String,
    problems: BTreeMap<String, Vec<Problem>>,
    lenses: BTreeMap<String, Vec<String>>,
    opened: Option<(PathBuf, u32)>,
}

fn text(blocks: &[Block]) -> String {
    let mut out = String::new();
    for b in blocks {
        match b {
            Block::Heading(t) | Block::Text(t) | Block::Code(t) => out.push_str(&format!("{t}\n")),
            Block::Spans(s) => {
                out.push_str(&s.iter().map(|s| s.text.as_str()).collect::<String>());
                out.push('\n');
            }
            Block::Links(links) => {
                for l in links {
                    out.push_str(&format!("{} [{}] -> {}:{}\n", l.text, l.detail, l.path, l.line));
                }
            }
            Block::Rows(rows) => {
                for r in rows {
                    out.push_str(&r.cells.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join(" | "));
                    out.push('\n');
                }
            }
            _ => {}
        }
    }
    out
}

fn wait(host: &PluginHost, seen: &mut Seen, what: &str, until: impl Fn(&Seen) -> bool) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(60) {
        for u in host.poll() {
            match u {
                Update::Stopped { error, .. } => panic!("the extension stopped: {error}"),
                Update::Panel { blocks, .. } => seen.panel = text(&blocks),
                Update::Problems { path, items, .. } => {
                    seen.problems.insert(path, items);
                }
                Update::CodeLenses { path, lenses, .. } => {
                    seen.lenses.insert(path, lenses.iter().map(|l| format!("{}: {}", l.line, l.title)).collect());
                }
                Update::Open { path, line } => seen.opened = Some((path, line)),
                _ => {}
            }
        }
        if until(seen) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("never saw {what}; panel:\n{}\nproblems: {:#?}", seen.panel, seen.problems);
}

fn has(seen: &Seen, path: &str, part: &str) -> bool {
    let of = seen.problems.get(path);
    of.is_some_and(|p| p.iter().any(|p| format!("{}: {}", p.line, p.message).contains(part)))
}

fn write(ws: &Path, path: &str, text: &str) {
    let p = ws.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

const CLEAN: &str = "#!/bin/sh
cd build
rm -rf *
rm -rf \"$OUT/\"*
if [[ -f done ]]; then
  echo ok > log.txt
fi
";

#[test]
fn scripts_extension() {
    alone!();
    let tmp = std::env::temp_dir().join(format!("coiman-scripts-ext-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let ws = tmp.join("project");
    // SAFETY: this test binary has this one test, so nothing reads the environment meanwhile.
    unsafe {
        std::env::set_var("APPDATA", tmp.join("config"));
        std::env::set_var("XDG_CONFIG_HOME", tmp.join("config"));
        std::env::set_var("COIMAN_TEST_FROM_HERE", "1");
    }
    write(&ws, "clean.sh", CLEAN);
    write(&ws, "good.sh", "#!/bin/bash\nset -euo pipefail\ncd build\necho hello\n");
    write(&ws, "deploy/crontab", "*/7 * * * * /bin/true\n30 2 * * 1-5 /opt/backup\n61 * * * * /bin/false\n");
    write(&ws, ".env", "API_URL=http://localhost\nAPI_TOKEN=s3cr3t-one\nCOIMAN_TEST_FROM_HERE=0\n");
    write(&ws, ".env.production", "API_URL=https://example.com\nAPI_TOKEN=s3cr3t-two\n");
    write(&ws, ".env.example", "API_URL=\nAPI_TOKEN=\nNEW_KEY=\n");
    write(&ws, "package.json", "{\"dependencies\": {\"next\": \"15.0.0\"}}\n");

    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/extensions/scripts");
    let pkg = registry::read_folder(&dir).expect("the extension is built");
    let host = PluginHost::start(|| {}).unwrap();
    host.set_workspace(Some(ws.clone()));
    let granted: BTreeSet<Permission> =
        [Permission::WorkspaceRead, Permission::EditorRead, Permission::Environment].into();
    host.load_with_programs(pkg.manifest, pkg.wasm, granted, BTreeSet::new());
    let mut seen = Seen::default();

    // Opening a script checks that one.
    host.event(EventKind::Opened, Event::Opened("clean.sh".into()));
    wait(&host, &mut seen, "the script's problems", |s| s.problems.contains_key("clean.sh"));
    let said = format!("{:#?}", seen.problems["clean.sh"]);
    assert!(has(&seen, "clean.sh", "If this cd fails, line 3 deletes"), "{said}");
    assert!(has(&seen, "clean.sh", "4: If $OUT is empty, this deletes"), "{said}");
    assert!(has(&seen, "clean.sh", "5: This script runs in sh."), "{said}");

    // The panel reads the whole folder.
    host.run_command(ID, "show", "");
    wait(&host, &mut seen, "the panel", |s| s.panel.contains("Scripts (2)"));
    let p = &seen.panel;
    for part in
        ["Cron lines (2)", "clean.sh [sh", "good.sh [bash · no problems]", "    Deletes ", "    Overwrites log.txt"]
    {
        assert!(p.contains(part), "{part} not in\n{p}");
    }
    assert!(p.contains("02:30") && p.contains("next: "), "{p}");
    assert!(has(&seen, "deploy/crontab", "1: Not every 7 minutes"), "{:#?}", seen.problems);
    assert!(has(&seen, "deploy/crontab", "3: 61 isn't a minute"), "{:#?}", seen.problems);
    let lenses = &seen.lenses["deploy/crontab"];
    assert!(lenses.iter().any(|l| l.starts_with("2: At 02:30") && l.contains("next ")), "{lenses:?}");

    // Settings: side by side, the winner for each way of running, no secret shown.
    host.run_command(ID, "settings", "");
    wait(&host, &mut seen, "the settings", |s| s.panel.contains("API_TOKEN"));
    let p = &seen.panel;
    for part in ["Read as Next.js does", ".env lacks NEW_KEY", "Wins in production", "https://example.com"] {
        assert!(p.contains(part), "{part} not in\n{p}");
    }
    let row = |key: &str| p.lines().find(|l| l.starts_with(key)).unwrap_or_default().to_owned();
    assert!(row("API_TOKEN").contains("hidden") && row("API_TOKEN").contains("differs"), "{p}");
    assert!(row("COIMAN_TEST_FROM_HERE").contains("the environment"), "{p}");
    assert!(!p.contains("s3cr3t"), "{p}");
    host.run_command(ID, "open", ".env.production:2");
    wait(&host, &mut seen, "the place opened", |s| s.opened.is_some());
    let (path, line) = seen.opened.clone().unwrap();
    assert!(path.ends_with(".env.production") && line == 2, "{path:?}:{line}");

    // Editing: the unsaved text is checked, and fixed problems go away.
    host.set_document(Some(Document {
        path: "clean.sh".into(),
        language: "shellscript".into(),
        text: CLEAN.replace("cd build\n", "cd build || exit 1\n").replace("$OUT/", "${OUT:?}/"),
        line: 1,
        column: 1,
        dirty: true,
        selection: String::new(),
    }));
    host.event(EventKind::Edited, Event::Edited("clean.sh".into()));
    wait(&host, &mut seen, "the edit checked", |s| !has(s, "clean.sh", "If this cd fails"));
    assert!(!has(&seen, "clean.sh", "is empty"), "{:#?}", seen.problems);
    assert!(has(&seen, "clean.sh", "This script runs in sh."));

    // A deleted file takes its problems along.
    std::fs::remove_file(ws.join("clean.sh")).unwrap();
    host.event(EventKind::Deleted, Event::Deleted(vec!["clean.sh".into()]));
    wait(&host, &mut seen, "its problems gone", |s| s.problems["clean.sh"].is_empty());
    drop(host);
    let _ = std::fs::remove_dir_all(&tmp);
}
