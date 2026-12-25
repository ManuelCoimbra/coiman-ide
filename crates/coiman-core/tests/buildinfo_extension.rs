//! The Build Insights extension (`plugins/extensions/buildinfo`) in the real plugin host: a
//! project with fake build folders (Rust's target by profile, node_modules, __pycache__, a
//! Python environment, Maven, CMake, Gradle) measured, and a stand-in `cargo` on PATH that
//! answers as the real one does for `cargo clean`, `cargo build -v` with the fingerprint log,
//! `--timings=html,json` (refused, as stable cargo does) and `--timings`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use coiman_core::extensions::plugin::{Block, Event, FormValues, Permission, PluginHost, Update, registry};

const ID: &str = "coiman.buildinfo";

fn wait_panel(host: &PluginHost, until: &str) -> String {
    let start = Instant::now();
    let mut last = String::new();
    while start.elapsed() < Duration::from_secs(60) {
        for u in host.poll() {
            match u {
                Update::Stopped { error, .. } => panic!("the extension stopped: {error}"),
                Update::Panel { blocks, .. } => last = text(&blocks),
                _ => {}
            }
        }
        if last.contains(until) {
            return last;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the panel never said {until:?}; last:\n{last}");
}

fn text(blocks: &[Block]) -> String {
    let mut out = String::new();
    for b in blocks {
        match b {
            Block::Heading(t) | Block::Text(t) | Block::Code(t) => out.push_str(&format!("{t}\n")),
            Block::Bullets(items) => out.push_str(&format!("{}\n", items.join("\n"))),
            Block::Spans(s) => {
                out.push_str(&s.iter().map(|s| s.text.as_str()).collect::<String>());
                out.push('\n');
            }
            Block::Rows(rows) => {
                for r in rows {
                    let cells: Vec<&str> = r.cells.iter().map(|c| c.text.as_str()).collect();
                    let buttons: Vec<String> = r.buttons.iter().map(|b| format!("[{}]", b.label)).collect();
                    out.push_str(&format!("{} {}\n", cells.join(" | "), buttons.join(" ")));
                }
            }
            Block::Table(t) => {
                for row in &t.rows {
                    out.push_str(&format!("{}\n", row.join(" | ")));
                }
            }
            Block::Plot(series) => {
                for s in series {
                    out.push_str(&format!("plot {}: {:?}\n", s.name, s.values));
                }
            }
            Block::Log(log) => {
                for l in &log.lines {
                    out.push_str(&format!("log {}\n", l.text));
                }
            }
            _ => {}
        }
    }
    out
}

fn submit(host: &PluginHost, form: &str, button: &str, values: &[(&str, &str)]) {
    let values = values.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
    host.deliver(ID, Event::FormSubmitted(FormValues { form: form.into(), button: button.into(), values }));
}

fn write(path: PathBuf, bytes: usize) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, vec![b'x'; bytes]).unwrap();
}

/// A stand-in `cargo`: it logs its arguments with `CARGO_LOG`, and answers each kind of call.
const CARGO_CMD: &str = "@echo off\r\n\
>>\"%~dp0calls.txt\" echo %* [%CARGO_LOG%]\r\n\
if \"%1\"==\"clean\" goto clean\r\n\
echo %* | findstr /c:\"-Zunstable-options\" >nul && goto nojson\r\n\
echo %* | findstr /c:\"--timings\" >nul && goto timings\r\n\
type \"%~dp0why.txt\"\r\n\
exit /b 0\r\n\
:clean\r\n\
echo      Removed 3 files, 1.5KiB total 1>&2\r\n\
exit /b 0\r\n\
:nojson\r\n\
echo error: unexpected value 'html,json' for '--timings' found; no more were expected 1>&2\r\n\
exit /b 1\r\n\
:timings\r\n\
type \"%~dp0compiling.txt\"\r\n\
if exist \"%~dp0outside.txt\" goto outside\r\n\
ping -n 3 127.0.0.1 >nul\r\n\
if not exist target\\cargo-timings mkdir target\\cargo-timings\r\n\
copy /y \"%~dp0timing.html\" target\\cargo-timings\\cargo-timing.html >nul\r\n\
echo       Timing report saved to %CD%\\target\\cargo-timings\\cargo-timing.html\r\n\
echo     Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.74s\r\n\
exit /b 0\r\n\
:outside\r\n\
echo       Timing report saved to %~dp0cargo-timing.html\r\n\
exit /b 0\r\n";

const CARGO_SH: &str = "#!/bin/sh\n\
d=$(dirname \"$0\")\n\
echo \"$* [$CARGO_LOG]\" >> \"$d/calls.txt\"\n\
case \"$*\" in\n\
  clean*) echo '     Removed 3 files, 1.5KiB total' >&2; exit 0;;\n\
  *-Zunstable-options*) echo \"error: unexpected value 'html,json' for '--timings' found; no more were expected\" >&2; exit 1;;\n\
  *--timings*) cat \"$d/compiling.txt\"; \
if [ -f \"$d/outside.txt\" ]; then echo \"      Timing report saved to $d/cargo-timing.html\"; exit 0; fi; sleep 2; mkdir -p target/cargo-timings; \
cp \"$d/timing.html\" target/cargo-timings/cargo-timing.html; \
echo \"      Timing report saved to $PWD/target/cargo-timings/cargo-timing.html\"; \
echo '    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.74s'; exit 0;;\n\
esac\n\
cat \"$d/why.txt\"\n";

const NPM_CMD: &str = "@echo off\r\necho Cache verified and compressed (~\\npm-cache\\_cacache)\r\necho Content verified: 12 (3456 bytes)\r\n";
const NPM_SH: &str =
    "#!/bin/sh\necho 'Cache verified and compressed (~/.npm/_cacache)'\necho 'Content verified: 12 (3456 bytes)'\n";

/// What cargo 1.99 printed with `-v` and the fingerprint log after `a/src/lib.rs` changed.
fn why(ws: &str) -> String {
    let esc = ws.replace('\\', "\\\\");
    let sep = std::path::MAIN_SEPARATOR;
    format!(
        "   0.059s  INFO compile{{unit=Unit {{}}}}: cargo::compiler::fingerprint: stale: changed \"{esc}{sep}{sep}a{sep}{sep}src{sep}{sep}lib.rs\"\n\
         \x20  0.059s  INFO compile{{unit=Unit {{}}}}: cargo::compiler::fingerprint: fingerprint dirty for a v0.1.0 ({ws}{sep}a)/Build/TargetInner {{ name_inferred: true }}\n\
         \x20  0.059s  INFO compile{{unit=Unit {{}}}}: cargo::compiler::fingerprint:     dirty: FsStatusOutdated(StaleItem(ChangedFile {{ stale: \"{esc}\" }}))\n\
         \x20      Fresh serde v1.0.210\n\
         \x20      Dirty a v0.1.0 ({ws}{sep}a): the file `a{sep}src{sep}lib.rs` has changed (13440356851.68s, 2s after last build at 13440356849.45s)\n\
         \x20  Compiling a v0.1.0 ({ws}{sep}a)\n\
         \x20    Running `rustc --crate-name a --edition=2021 a{sep}src{sep}lib.rs`\n\
         \x20      Dirty b v0.1.0 ({ws}{sep}b): the dependency `a` was rebuilt\n\
         \x20  Compiling b v0.1.0 ({ws}{sep}b)\n\
         \x20   Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.26s\n"
    )
}

/// Parts of the report cargo 1.99 wrote for a two-crate workspace built with `-j 2`.
const REPORT: &str = r#"<html><body><table class="my-table summary-table">
<tr><td>Profile:</td><td>dev</td></tr>
<tr><td>Fresh units:</td><td>0</td></tr>
<tr><td>Dirty units:</td><td>4</td></tr>
<tr><td>Total units:</td><td>4</td></tr>
<tr><td>Max concurrency:</td><td>2 (jobs=2 ncpu=12)</td></tr>
<tr><td>Total time:</td><td>2.7s</td></tr>
</table><script>
const UNIT_DATA = [
  {"i": 1, "name": "a", "version": "0.1.0", "mode": "todo", "target": " build-script", "start": 0.31, "duration": 0.94},
  {"i": 2, "name": "a", "version": "0.1.0", "mode": "run-custom-build", "target": " build-script (run)", "start": 1.25, "duration": 0.26},
  {"i": 0, "name": "a", "version": "0.1.0", "mode": "todo", "target": "", "start": 1.5, "duration": 0.24},
  {"i": 3, "name": "b", "version": "0.1.0", "mode": "todo", "target": " b \"bin\"", "start": 1.74, "duration": 1.0}
];
const CONCURRENCY_DATA = [
  {"t": 0.31, "active": 1, "waiting": 0, "inactive": 3},
  {"t": 1.5, "active": 2, "waiting": 1, "inactive": 1},
  {"t": 1.74, "active": 1, "waiting": 0, "inactive": 0}
];
</script></body></html>"#;

fn calls(bin: &Path) -> String {
    std::fs::read_to_string(bin.join("calls.txt")).unwrap_or_default()
}

#[test]
fn buildinfo_extension() {
    alone!();
    let tmp = std::env::temp_dir().join(format!("coiman-buildinfo-ext-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let bin = tmp.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let ws = tmp.join("project");
    std::fs::create_dir_all(&ws).unwrap();
    let ws = ws.canonicalize().unwrap();
    // `canonicalize` gives `\\?\C:\...` on Windows, which cargo never prints.
    let ws_text = ws.to_string_lossy().trim_start_matches(r"\\?\").to_owned();
    let ws = PathBuf::from(&ws_text);
    if cfg!(windows) {
        std::fs::write(bin.join("cargo.cmd"), CARGO_CMD).unwrap();
        std::fs::write(bin.join("npm.cmd"), NPM_CMD).unwrap();
    } else {
        for (name, script) in [("cargo", CARGO_SH), ("npm", NPM_SH)] {
            std::fs::write(bin.join(name), script).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(bin.join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
    }
    std::fs::write(bin.join("why.txt"), why(&ws_text)).unwrap();
    std::fs::write(
        bin.join("compiling.txt"),
        format!("       Fresh serde v1.0.210\n   Compiling a v0.1.0 ({ws_text})\n   Compiling b v0.1.0 ({ws_text})\n"),
    )
    .unwrap();
    std::fs::write(bin.join("timing.html"), REPORT).unwrap();
    // SAFETY: this test binary has this one test, so nothing reads the environment meanwhile.
    unsafe {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut dirs = vec![bin.clone()];
        dirs.extend(std::env::split_paths(&path));
        std::env::set_var("PATH", std::env::join_paths(dirs).unwrap());
        std::env::set_var("APPDATA", tmp.join("config"));
        std::env::set_var("XDG_CONFIG_HOME", tmp.join("config"));
    }

    // The project and its build folders.
    std::fs::write(ws.join("Cargo.toml"), "[workspace]\nmembers = [\"a\", \"b\"]\n").unwrap();
    std::fs::write(
        ws.join("Cargo.lock"),
        "version = 4\n\n[[package]]\nname = \"a\"\n\n[[package]]\nname = \"b\"\n\n[[package]]\nname = \"serde\"\n",
    )
    .unwrap();
    write(ws.join("target/CACHEDIR.TAG"), 43);
    write(ws.join("target/debug/deps/liba.rlib"), 3000);
    write(ws.join("target/debug/b.exe"), 1000);
    write(ws.join("target/release/b.exe"), 5000);
    write(ws.join("target/doc/index.html"), 200);
    write(ws.join("target/x86_64-unknown-linux-gnu/debug/b"), 700);
    write(ws.join("web/package.json"), 2);
    write(ws.join("web/node_modules/left-pad/index.js"), 400);
    write(ws.join("web/dist/app.js"), 100);
    write(ws.join("py/a/__pycache__/m.cpython-312.pyc"), 50);
    write(ws.join("py/b/__pycache__/n.cpython-312.pyc"), 70);
    write(ws.join("py/.venv/pyvenv.cfg"), 10);
    write(ws.join("py/.venv/Lib/site-packages/x.py"), 1000);
    write(ws.join("notes/target/readme.txt"), 9);
    write(ws.join("java/pom.xml"), 5);
    write(ws.join("java/target/classes/A.class"), 300);
    write(ws.join("cpp/build/CMakeCache.txt"), 20);
    write(ws.join("cpp/build/obj.o"), 80);
    write(ws.join(".gradle/8.10/x.bin"), 10);

    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/extensions/buildinfo");
    let pkg = registry::read_folder(&dir).expect("the extension is built");
    let host = PluginHost::start(|| {}).unwrap();
    host.set_workspace(Some(ws.clone()));
    let granted: BTreeSet<Permission> = [Permission::WorkspaceRead].into();
    host.load_with_programs(pkg.manifest, pkg.wasm, granted, ["cargo".to_owned(), "npm".to_owned()].into());

    // ----- build caches
    host.run_command(ID, "caches", "");
    let p = wait_panel(&host, "[Scan again]");
    // 9943 + 400 + 100 + 120 + 300 + 100 + 10 bytes.
    assert!(p.contains("10.7 KB in build and cache folders   plus 1010 B in environments (not caches)"), "{p}");
    assert!(p.contains("Rust target | target | 9.7 KB |"), "{p}");
    assert!(p.contains("[cargo clean] [Release] [Docs]"), "{p}");
    for part in ["  debug | 3.9 KB", "  release | 4.9 KB", "  doc | 200 B", "  other | 743 B"] {
        assert!(p.contains(part), "{part}: {p}");
    }
    assert!(p.contains("node_modules | web/node_modules | 400 B |"), "{p}");
    assert!(p.contains("JavaScript output | web/dist | 100 B |"), "{p}");
    assert!(p.contains("__pycache__ | 2 folders | 120 B |"), "{p}");
    assert!(p.contains("Python environment | py/.venv | 1010 B |"), "{p}");
    assert!(p.contains("Maven target | java/target | 300 B |"), "{p}");
    assert!(p.contains("CMake build | cpp/build | 100 B |"), "{p}");
    assert!(p.contains("Gradle cache | .gradle | 10 B |"), "{p}");
    assert!(!p.contains("notes/target"), "a folder named target with no Cargo.toml or pom.xml: {p}");
    assert!(p.contains("Python environment: an environment, not a cache"), "{p}");
    assert!(p.contains("node_modules: delete the folder; npm install"), "{p}");

    // Cleaning asks first, says what goes, and runs nothing until the yes.
    host.run_command(ID, "clean-release", "target");
    let p = wait_panel(&host, "It can't be undone");
    assert!(p.contains("cargo clean --release deletes target/release (4.9 KB): the release builds."), "{p}");
    assert!(calls(&bin).is_empty(), "nothing ran before the yes");
    host.run_command(ID, "cancel", "");
    let p = wait_panel(&host, "[Scan again]");
    assert!(!p.contains("It can't be undone"), "{p}");
    submit(&host, "crate", "cargo clean -p", &[("crate", "a; rm")]);
    wait_panel(&host, "Type a crate name");
    submit(&host, "crate", "cargo clean -p", &[("crate", "a")]);
    let p = wait_panel(&host, "cargo clean -p a deletes what was built for a in target/");
    assert!(calls(&bin).is_empty(), "{p}");
    host.run_command(ID, "confirm", "");
    wait_panel(&host, "Cleaned. Removed 3 files, 1.5KiB total");
    assert!(calls(&bin).starts_with("clean -p a"), "{}", calls(&bin));

    host.run_command(ID, "npm-verify", "");
    let p = wait_panel(&host, "npm's cache checked");
    assert!(p.contains("Content verified: 12 (3456 bytes)"), "{p}");

    // ----- why did it rebuild?
    host.run_command(ID, "why", "");
    let p = wait_panel(&host, "2 crates built again");
    let sep = std::path::MAIN_SEPARATOR;
    assert!(p.contains("1 fresh, 2 compiled of 3 crates"), "{p}");
    assert!(p.contains("a source file changed: 1 crate\na dependency was rebuilt: 1 crate"), "{p}");
    assert!(
        p.contains(&format!(
            "a v0.1.0 | a source file changed | a{sep}src{sep}lib.rs | the file `a{sep}src{sep}lib.rs` has changed"
        )),
        "{p}"
    );
    assert!(p.contains("b v0.1.0 | a dependency was rebuilt | a | the dependency `a` was rebuilt"), "{p}");
    let c = calls(&bin);
    assert!(
        c.contains("build -v [cargo::compiler::fingerprint=info,cargo::core::compiler::fingerprint=info]"),
        "the fingerprint log is asked for through CARGO_LOG: {c}"
    );

    // ----- build timings
    host.run_command(ID, "tab", "timings");
    submit(&host, "timings", "Read the last report", &[("jobs", "")]);
    wait_panel(&host, "No timing report yet");
    submit(&host, "timings", "Build with timings", &[("jobs", "x")]);
    wait_panel(&host, "Jobs: a number from 1 to 1024, or empty");
    submit(&host, "timings", "Build with timings", &[("jobs", "2")]);
    // Live, from the Compiling and Fresh lines, against Cargo.lock's packages.
    let p = wait_panel(&host, "3 of about 3 crates");
    assert!(p.contains("2 compiled, 1 fresh"), "{p}");
    let p = wait_panel(&host, "Built with timings");
    let c = calls(&bin);
    // Windows quotes the argument with a comma in it.
    let json = c.replace('"', "");
    assert!(json.contains("build -v --timings=html,json -Zunstable-options -j 2"), "json tried first: {c}");
    assert!(c.contains("build -v --timings -j 2"), "then plain --timings: {c}");
    assert!(
        p.contains("Total 2.7s   -j 2 of 12 CPUs   at most 2 at once, 0.9 on average   4 units, 0 fresh   dev profile"),
        "{p}"
    );
    assert!(p.contains("plot Running: [0.0,"), "{p}");
    assert!(p.contains("plot Waiting for a job: ["), "{p}");
    assert!(p.contains("b v0.1.0 b \"bin\" | 1.0s | 1.7s | 41.0%\na v0.1.0 build-script | 0.9s | 0.3s | 38.5%"), "{p}");
    assert!(p.contains("From target/cargo-timings/cargo-timing.html"), "{p}");

    // The report is read again without building.
    let before = calls(&bin).lines().count();
    submit(&host, "timings", "Read the last report", &[("jobs", "2")]);
    wait_panel(&host, "Read the last timing report");
    assert_eq!(calls(&bin).lines().count(), before);

    // CARGO_TARGET_DIR puts the report outside the open folder: said, and no older one stands in.
    std::fs::write(bin.join("outside.txt"), "").unwrap();
    submit(&host, "timings", "Build with timings", &[("jobs", "")]);
    let p = wait_panel(&host, "The timing report was saved outside the open folder, where it can't be read: ");
    assert!(p.contains("cargo-timing.html"), "{p}");
    let c = calls(&bin);
    assert!(c.lines().last().unwrap().starts_with("build -v --timings ["), "{c}");

    drop(host);
    let _ = std::fs::remove_dir_all(&tmp);
}
