//! The same as `src/main.cm`, with Coiman's own host: runs an extension through a script, and prints everything that
//! it asks the editor to do.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use coiman_core::extensions::plugin::{
    Block, Document, Event, FormValues, Permission, PickAction, PickChoice, PluginHost, Severity, Update, registry,
};

fn text(t: &str) -> String {
    format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

fn list<T>(items: &[T], f: impl Fn(&T) -> String) -> String {
    format!("[{}]", items.iter().map(f).collect::<Vec<_>>().join(", "))
}

fn option<T>(x: &Option<T>, f: impl Fn(&T) -> String) -> String {
    x.as_ref().map_or("none".into(), f)
}

fn block(b: &Block) -> String {
    match b {
        Block::Heading(t) => format!("heading({})", text(t)),
        Block::Text(t) => format!("text({})", text(t)),
        Block::Bullets(items) => format!("bullets({})", list(items, |t| text(t))),
        Block::Separator => "separator".into(),
        Block::Button(b) => format!(
            "button({{label: {}, command: {}, argument: {}}})",
            text(&b.label),
            text(&b.command),
            text(&b.argument)
        ),
        other => panic!("the extensions of the tests do not show {other:?}"),
    }
}

/// One line for each thing, as `src/main.cm` prints them. The host notices a crash after what came before it.
fn line(u: &Update, workspace: &PathBuf) -> String {
    match u {
        Update::Activated { .. } => "activated: ".into(),
        Update::Stopped { error, .. } => format!("stopped: {}", text(error)),
        Update::Log { line, .. } => format!("log: {}", text(line)),
        Update::Message { text: t, .. } => format!("message: {}", text(t)),
        Update::Status { id: item, text: t, tooltip, .. } => {
            format!("status: {}, {}, {}", text(item), text(t), text(tooltip))
        }
        Update::Insert { text: t, .. } => format!("insert: {}", text(t)),
        Update::Panel { panel, blocks, .. } => format!("panel: {}, {}", text(panel), list(blocks, block)),
        Update::Tree { view, items, .. } => format!(
            "tree: {}, {}",
            text(view),
            list(items, |i| format!(
                "{{id: {}, parent: {}, label: {}, description: {}, tooltip: {}, command: {}}}",
                text(&i.id),
                text(&i.parent),
                text(&i.label),
                text(&i.description),
                text(&i.tooltip),
                option(&i.command, |c| text(c))
            ))
        ),
        Update::Decorations { path, items, .. } => format!(
            "decorations: {}, {}",
            text(path),
            list(items, |d| format!(
                "{{line: {}, start: {}, end: {}, foreground: {}, background: {}, italic: {}}}",
                d.line,
                d.start,
                d.end,
                option(&d.foreground, u32::to_string),
                option(&d.background, u32::to_string),
                d.italic
            ))
        ),
        Update::Problems { path, items, .. } => format!(
            "problems: {}, {}",
            text(path),
            list(items, |p| format!(
                "{{line: {}, start: {}, end: {}, severity: {}, message: {}}}",
                p.line,
                p.start,
                p.end,
                match p.severity {
                    Severity::Error => "error",
                    Severity::Warning => "warning",
                    Severity::Information => "information",
                    Severity::Hint => "hint",
                },
                text(&p.message)
            ))
        ),
        Update::Open { path, line, .. } => {
            let path = path.strip_prefix(workspace).unwrap_or(path);
            format!("open: {}, {line}", text(&path.to_string_lossy()))
        }
        other => panic!("the extensions of the tests do not ask for {other:?}"),
    }
}

fn event(kind: &str, rest: &str) -> Event {
    let parts: Vec<String> = rest.split('|').map(str::to_owned).collect();
    let t = |i: usize| parts[i].clone();
    match kind {
        "saved" => Event::Saved(rest.into()),
        "active-changed" => Event::ActiveChanged(rest.into()),
        "opened" => Event::Opened(rest.into()),
        "edited" => Event::Edited(rest.into()),
        "deleted" => Event::Deleted(parts),
        "renamed" => Event::Renamed((t(0), t(1))),
        "picked" => Event::Picked(PickChoice { pick: t(0), text: t(1), action: PickAction::Forget }),
        "form-submitted" => Event::FormSubmitted(FormValues { form: t(0), button: t(1), values: vec![(t(0), t(1))] }),
        other => panic!("unknown event {other}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let workspace = PathBuf::from(&args[2]);
    let package = registry::read_folder(&PathBuf::from(&args[1])).expect("the extension");
    let manifest = package.manifest;
    let id = manifest.id.clone();
    let mut script = String::new();
    std::io::stdin().read_to_string(&mut script).unwrap();

    let host = PluginHost::start(|| {}).unwrap();
    host.set_workspace(Some(workspace.clone()));
    let mut running = false;
    let mut calls = 0;
    for l in script.lines() {
        let (what, rest) = l.split_once(' ').unwrap_or((l, ""));
        let mut called = false;
        match what {
            "load" => {
                host.load(manifest.clone(), package.wasm.clone(), manifest.permissions.iter().copied().collect());
                (running, called) = (true, true);
            }
            "grant" => {
                let granted: BTreeSet<Permission> =
                    Permission::ALL.into_iter().filter(|p| rest.split(' ').any(|r| r == p.name())).collect();
                host.grant(&id, granted);
            }
            "document" => host.set_document((!rest.is_empty()).then(|| Document {
                path: rest.into(),
                language: "Plain Text".into(),
                text: std::fs::read_to_string(workspace.join(rest)).unwrap(),
                line: 1,
                column: 1,
                dirty: false,
                selection: String::new(),
            })),
            "run" if running => {
                let (command, argument) = rest.split_once(' ').unwrap_or((rest, ""));
                host.run_command(&id, command, argument);
                called = true;
            }
            // Not to compare: how long a command takes, over and over.
            "time" if running => {
                let (n, command) = rest.split_once(' ').unwrap();
                let (command_id, argument) = command.split_once(' ').unwrap_or((command, ""));
                let n: u32 = n.parse().unwrap();
                let before = host.timings()[&id].total;
                for _ in 0..n {
                    host.run_command(&id, command_id, argument);
                }
                calls += u64::from(n);
                while host.timings()[&id].calls < calls {
                    std::thread::sleep(Duration::from_millis(1));
                }
                eprintln!("{command}: {} µs", ((host.timings()[&id].total - before) / n).as_micros());
                host.poll();
            }
            "event" if running => {
                let (kind, values) = rest.split_once(' ').unwrap_or((rest, ""));
                host.deliver(&id, event(kind, values));
                called = true;
            }
            _ => {}
        }
        // The host works in another thread: waits until the call is over, for what the script says next.
        if called {
            calls += 1;
            let start = Instant::now();
            while host.timings().get(&id).is_none_or(|t| t.calls < calls) {
                assert!(start.elapsed() < Duration::from_secs(20), "`{l}` does not end");
                std::thread::sleep(Duration::from_micros(200));
            }
            if what == "load" {
                eprintln!("load: {} µs", start.elapsed().as_micros());
            }
        }
        // What a call says at its end comes a moment after it was counted.
        std::thread::sleep(Duration::from_millis(if called { 20 } else { 1 }));
        for u in host.poll() {
            println!("{}", line(&u, &workspace));
            if matches!(u, Update::Stopped { .. }) {
                running = false;
            }
        }
    }
}
