//! The Testing Extras extension (`plugins/extensions/testing-extras`, rebuilt with
//! `scripts/build-plugins.ps1`) in the real plugin host, with stand-ins for `cargo`, `python` and
//! `node` on PATH: mutation results read and shown on their lines, failing examples of
//! property-based tests, fuzz targets with the inputs they failed on, environments with a value
//! read from a variable and never shown, and tools that aren't there said plainly.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use coiman_core::extensions::plugin::manifest::EventKind;
use coiman_core::extensions::plugin::{
    Block, Document, Event, FormValues, Permission, PluginHost, Problem, Update, registry,
};

const ID: &str = "coiman.testing-extras";
const KEY: &str = "very-secret-key-1234";

/// What the extension has said so far.
#[derive(Default)]
struct Seen {
    panel: String,
    problems: BTreeMap<String, Vec<Problem>>,
    log: String,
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
            Block::Rows(rows) => {
                for r in rows {
                    let cells: Vec<&str> = r.cells.iter().map(|c| c.text.as_str()).collect();
                    let buttons: Vec<&str> = r.buttons.iter().map(|b| b.label.as_str()).collect();
                    out.push_str(&format!("{} [{}]\n", cells.join(" | "), buttons.join(", ")));
                }
            }
            Block::Form(f) => {
                let fields: Vec<String> = f.fields.iter().map(|f| format!("{}={}", f.id, f.value)).collect();
                out.push_str(&format!("form {} ({}) [{}]\n", f.id, fields.join(", "), f.buttons.join(", ")));
            }
            Block::Log(l) => {
                // A stand-in's arguments come quoted or not, as the system passes them.
                l.lines.iter().for_each(|l| out.push_str(&format!("> {}\n", l.text.replace('"', ""))));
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
                Update::Log { line, .. } => seen.log.push_str(&format!("{line}\n")),
                Update::Open { path, line } => seen.opened = Some((path, line)),
                _ => {}
            }
        }
        if until(seen) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("never saw {what}; panel:\n{}\nproblems: {:#?}\nlog:\n{}", seen.panel, seen.problems, seen.log);
}

/// Waits for the panel to say `part`, with nothing running.
fn panel(host: &PluginHost, seen: &mut Seen, part: &str) {
    wait(host, seen, part, |s| {
        s.panel.contains(part) && !s.panel.contains("Running: ") && !s.panel.contains("Reading the project")
    });
}

fn problems(seen: &Seen, path: &str) -> Vec<String> {
    let list = seen.problems.get(path).map(Vec::as_slice).unwrap_or_default();
    list.iter().map(|p| format!("{}:{}-{} {}", p.line, p.start, p.end, p.message)).collect()
}

fn write(dir: &Path, path: &str, text: &str) {
    let p = dir.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// A program on PATH that says how it was run and the variables it got, prints `<name>.txt`
/// (or `<name>-<third argument>.txt`) and exits with what `<name>-code.txt` says.
fn stand_in(bin: &Path, name: &str) {
    if cfg!(windows) {
        let script = format!(
            "@echo off\r\necho ran {name} %*\r\necho url=%TEST_URL% key=%API_KEY% auto=%RUSTUP_AUTO_INSTALL%\r\n\
             if exist \"%~dp0{name}-%~3.txt\" (type \"%~dp0{name}-%~3.txt\") else (type \"%~dp0{name}.txt\")\r\n\
             set /p code=<\"%~dp0{name}-code.txt\"\r\nexit /b %code%\r\n"
        );
        std::fs::write(bin.join(format!("{name}.cmd")), script).unwrap();
    } else {
        let script = format!(
            "#!/bin/sh\nd=$(dirname \"$0\")\necho ran {name} \"$@\"\necho \"url=$TEST_URL key=$API_KEY auto=$RUSTUP_AUTO_INSTALL\"\n\
             if [ -f \"$d/{name}-$3.txt\" ]; then cat \"$d/{name}-$3.txt\"; else cat \"$d/{name}.txt\"; fi\n\
             exit $(cat \"$d/{name}-code.txt\")\n"
        );
        std::fs::write(bin.join(name), script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(bin.join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    prints(bin, name, "", 0);
}

fn prints(bin: &Path, name: &str, output: &str, code: i32) {
    std::fs::write(bin.join(format!("{name}.txt")), output).unwrap();
    std::fs::write(bin.join(format!("{name}-code.txt")), format!("{code}\n")).unwrap();
}

fn submit(host: &PluginHost, form: &str, button: &str, values: &[(&str, &str)]) {
    host.deliver(
        ID,
        Event::FormSubmitted(FormValues {
            form: form.into(),
            button: button.into(),
            values: values.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect(),
        }),
    );
}

const LIB: &str = "pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn adds(a in 0..10i32, b in 0..10i32) {
            prop_assert!(super::add(a, b) < 5);
        }
    }
}
";

const OUTCOMES: &str = r#"{"outcomes":[
{"scenario":"Baseline","summary":"Success"},
{"scenario":{"Mutant":{"name":"src/lib.rs:2:7: replace + with - in add","file":"src/lib.rs",
 "span":{"start":{"line":2,"column":7},"end":{"line":2,"column":8}},"replacement":"-"}},"summary":"MissedMutant"},
{"scenario":{"Mutant":{"name":"src/lib.rs:1:1: replace add with 0","file":"src/lib.rs",
 "span":{"start":{"line":1,"column":1},"end":{"line":3,"column":2}},"replacement":"0"}},"summary":"CaughtMutant"}]}"#;

const STRYKER: &str = r#"{"schemaVersion":"1","files":{"web.js":{"source":"","mutants":[
{"id":"1","mutatorName":"ArithmeticOperator","replacement":"a - b","status":"NoCoverage",
 "location":{"start":{"line":1,"column":12},"end":{"line":1,"column":17}}}]}}}"#;

#[test]
fn testing_extras_extension() {
    alone!();
    let tmp = std::env::temp_dir().join(format!("coiman-testing-extras-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let bin = tmp.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let ws = tmp.join("project");
    std::fs::create_dir_all(&ws).unwrap();
    for name in ["cargo", "python", "node"] {
        stand_in(&bin, name);
    }
    // SAFETY: this test binary has this one test, so nothing reads the environment meanwhile.
    unsafe {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut dirs = vec![bin.clone()];
        dirs.extend(std::env::split_paths(&path));
        std::env::set_var("PATH", std::env::join_paths(dirs).unwrap());
        std::env::set_var("APPDATA", tmp.join("config"));
        std::env::set_var("XDG_CONFIG_HOME", tmp.join("config"));
        std::env::set_var("COIMAN_TE_KEY", KEY);
        std::env::remove_var("COIMAN_TE_MISSING");
    }
    write(&ws, "Cargo.toml", "[package]\nname = \"demo\"\n");
    write(&ws, "src/lib.rs", LIB);
    write(&ws, "package.json", "{}");
    write(&ws, "web.js", "const f = (a, b) => a + b;\n");
    write(&ws, "src/m.py", "def sub(a, b):\n    return a - b\n");
    write(
        &ws,
        "tests/test_a.py",
        "from hypothesis import given, strategies as st\n\nclass TestN:\n    @given(st.integers())\n    def test_n(self, n):\n        assert n == 0\n",
    );
    write(
        &ws,
        ".coiman/test-environments.toml",
        "# ours\n[local]\nTEST_URL = \"http://localhost\"\nAPI_KEY = { env = \"COIMAN_TE_KEY\" }\n\n[broken]\nAPI_KEY = { env = \"COIMAN_TE_MISSING\" }\n",
    );
    write(
        &ws,
        "fuzz/Cargo.toml",
        "[package]\nname = \"demo-fuzz\"\n[package.metadata]\ncargo-fuzz = true\n[[bin]]\nname = \"parse\"\npath = \"fuzz_targets/parse.rs\"\n",
    );
    write(&ws, "fuzz/fuzz_targets/parse.rs", "// parse\n");
    write(&ws, "fuzz/artifacts/parse/crash-aa11", "Hello\u{0}world");
    write(&ws, "fz/eat.py", "import sys, atheris\natheris.Setup(sys.argv, print)\natheris.Fuzz()\n");
    // Nothing here is for Git; the failing inputs are read all the same.
    write(&ws, ".gitignore", "fuzz/artifacts\nmutants.out\nmutants\nreports\nnode_modules\n");

    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/extensions/testing-extras");
    let pkg = registry::read_folder(&dir).expect("the extension is built");
    let host = PluginHost::start(|| {}).unwrap();
    host.set_workspace(Some(ws.clone()));
    let granted: BTreeSet<Permission> =
        [Permission::WorkspaceRead, Permission::WorkspaceWrite, Permission::EditorRead, Permission::Environment].into();
    let programs = ["cargo", "python", "node"].map(str::to_owned).into();
    host.load_with_programs(pkg.manifest, pkg.wasm, granted, programs);
    let mut seen = Seen::default();
    let s = &mut seen;

    // ----- mutation testing -----
    host.run_command(ID, "mutation", "");
    panel(&host, s, "No results in the open folder yet.");
    assert!(s.panel.contains("Run cargo-mutants, Only the Rust file in front, Run mutmut, Run Stryker"), "{}", s.panel);

    // cargo-mutants isn't there: said, with how to get it.
    prints(&bin, "cargo", "error: no such command: `mutants`\n", 101);
    submit(&host, "run", "Run cargo-mutants", &[("env", "None"), ("args", "")]);
    panel(&host, s, "cargo-mutants isn't installed. To install it: cargo install --locked cargo-mutants");

    // With an environment and more arguments; the key is given to the tool and never shown.
    write(&ws, "mutants.out/outcomes.json", OUTCOMES);
    write(&ws, "mutants.out/missed.txt", "src/lib.rs:2:7: replace + with - in add\n");
    prints(&bin, "cargo", "Found 2 mutants to test\n\u{1b}[31mMISSED\u{1b}[0m src/lib.rs:2:7\n", 2);
    submit(&host, "run", "Run cargo-mutants", &[("env", "local"), ("args", "--jobs 1")]);
    panel(&host, s, "1 change no test noticed, score 50%");
    assert!(s.panel.contains("> ran cargo mutants --jobs 1"), "{}", s.panel);
    assert!(s.panel.contains("> url=http://localhost key=••• auto=0"), "{}", s.panel);
    assert!(s.panel.contains("> MISSED src/lib.rs:2:7"), "{}", s.panel);
    assert!(s.panel.contains("cargo-mutants: 1 survived, 1 noticed, score 50%"), "{}", s.panel);
    assert!(s.panel.contains("replace + with - in add | survived | src/lib.rs:2 [Open]"), "{}", s.panel);
    assert!(s.panel.contains("(environment local)"), "{}", s.panel);
    assert!(!s.panel.contains(KEY) && !s.log.contains(KEY), "{}", s.panel);
    assert_eq!(
        problems(s, "src/lib.rs"),
        ["2:6-7 No test notices this change (cargo-mutants): replace + with - in add"]
    );
    host.run_command(ID, "open", "src/lib.rs:2");
    wait(&host, s, "the mutant opened", |s| s.opened.as_ref().is_some_and(|(p, l)| p.ends_with("lib.rs") && *l == 2));

    // An earlier run's results aren't taken for those of a run that failed.
    prints(&bin, "cargo", "error: something else\n", 4);
    submit(&host, "run", "Run cargo-mutants", &[("env", "local"), ("args", "")]);
    panel(&host, s, "The tests fail even without a change to the code");

    // A variable that isn't set: nothing is run.
    submit(&host, "run", "Run cargo-mutants", &[("env", "broken"), ("args", "")]);
    panel(&host, s, "broken: API_KEY reads COIMAN_TE_MISSING, which isn't set where Coiman was started");
    submit(&host, "run", "Keep these", &[("env", "None"), ("args", "")]);
    panel(&host, s, "Kept for the next runs");

    // Only the file in front.
    host.set_document(Some(Document {
        path: "src/lib.rs".into(),
        language: "rust".into(),
        text: LIB.into(),
        line: 1,
        column: 1,
        dirty: false,
        selection: String::new(),
    }));
    prints(&bin, "cargo", "ok\n", 2);
    submit(&host, "run", "Only the Rust file in front", &[("env", "None"), ("args", "")]);
    panel(&host, s, "> ran cargo mutants --file src/lib.rs");
    assert!(s.panel.contains("key= auto=0"), "no environment: {}", s.panel);

    // The file changes: its lines aren't marked any more, and the list says so.
    write(
        &ws,
        "src/lib.rs",
        &format!(
            "{LIB}// changed
"
        ),
    );
    host.event(EventKind::Saved, Event::Saved("src/lib.rs".into()));
    wait(&host, s, "the marks go", |s| s.problems.get("src/lib.rs").is_some_and(Vec::is_empty));
    panel(&host, s, "src/lib.rs:2 | file changed since [Open]");

    // Stryker: not in the project, then there.
    submit(&host, "run", "Run Stryker", &[("env", "None"), ("args", "")]);
    panel(&host, s, "Stryker isn't installed. To install it: npm install --save-dev @stryker-mutator/core");
    write(&ws, "node_modules/@stryker-mutator/core/package.json", r#"{"bin": {"stryker": "./bin/stryker.js"}}"#);
    write(&ws, "reports/mutation/mutation.json", STRYKER);
    prints(&bin, "node", "done\n", 0);
    submit(&host, "run", "Run Stryker", &[("env", "None"), ("args", "")]);
    panel(&host, s, "Stryker: 0 survived, 1 with no test at all");
    assert!(
        s.panel
            .contains("> ran node node_modules/@stryker-mutator/core/bin/stryker.js run --reporters json,clear-text"),
        "{}",
        s.panel
    );
    assert!(s.panel.contains("ArithmeticOperator: a - b | no test runs it | web.js:1 [Open]"), "{}", s.panel);
    assert_eq!(problems(s, "web.js"), ["1:11-16 No test runs this (Stryker): ArithmeticOperator: a - b"]);

    // mutmut 3, read from its folder.
    write(
        &ws,
        "mutants/src/m.py.meta",
        r#"{"exit_code_by_key":{"src.m.x_sub__mutmut_1":0,"src.m.x_sub__mutmut_2":1}}"#,
    );
    write(
        &ws,
        "mutants/src/m.py",
        "def x_sub__mutmut_orig(a, b):\n    return a - b\n\ndef x_sub__mutmut_1(a, b):\n    return a + b\n\ndef x_sub__mutmut_2(a, b):\n    return None\n",
    );
    host.run_command(ID, "refresh", "");
    panel(&host, s, "mutmut: 1 survived, 1 noticed, score 50%");
    assert!(s.panel.contains("return a - b → return a + b | survived | src/m.py:2 [Open]"), "{}", s.panel);
    assert_eq!(problems(s, "src/m.py").len(), 1);

    // mutmut 2, asked.
    std::fs::remove_dir_all(ws.join("mutants")).unwrap();
    write(&ws, ".mutmut-cache", "");
    write(&bin, "python-results.txt", "Survived (1)\n\n---- src/m.py (1) ----\n\n4\n");
    write(
        &bin,
        "python-show.txt",
        "--- src/m.py\n+++ src/m.py\n@@ -1,2 +1,2 @@\n def sub(a, b):\n-    return a - b\n+    return a * b\n",
    );
    host.run_command(ID, "refresh", "");
    panel(&host, s, "mutmut 2 keeps its results in .mutmut-cache [Ask mutmut for them]");
    host.run_command(ID, "mutmut2", "");
    panel(&host, s, "return a - b → return a * b | survived | src/m.py:2 [Open]");
    assert!(s.panel.contains("> ran python -m mutmut show 4"), "{}", s.panel);

    // ----- property-based tests -----
    write(
        &ws,
        "proptest-regressions/lib.txt",
        "# Seeds for failure cases\ncc 1a2b # shrinks to a = 5, b = 0\ncc 3c4d # shrinks to z = 1\n",
    );
    host.run_command(ID, "properties", "");
    host.run_command(ID, "refresh", "");
    let kept = "failed on | a = 5, b = 0 | proptest-regressions/lib.txt [Open where it's kept]";
    panel(&host, s, kept);
    assert!(s.panel.contains("2 property-based tests"), "{}", s.panel);
    assert!(s.panel.contains("adds | proptest | src/lib.rs:11 [Open, Run]"), "{}", s.panel);
    assert!(s.panel.contains("test_n | Hypothesis | tests/test_a.py:5 [Open, Run]"), "{}", s.panel);
    let loose = s.panel.split("Examples whose test can't be told").nth(1).expect("the example of no test");
    assert!(loose.contains("z = 1"), "{loose}");

    prints(
        &bin,
        "cargo",
        "thread 'tests::adds' (7) panicked at src/lib.rs:9:5:\nTest failed: no at src/lib.rs:12.\nminimal failing input: a = 4, b = 1\n\tsuccesses: 1\n",
        101,
    );
    host.run_command(ID, "run-property", "src/lib.rs\tadds");
    panel(&host, s, "1 failing example found");
    assert!(s.panel.contains("> ran cargo test adds"), "{}", s.panel);
    assert!(s.panel.contains("failed on | a = 4, b = 1 | the last run"), "{}", s.panel);
    wait(&host, s, "the failing example on its line", |s| {
        problems(s, "src/lib.rs").contains(&"11:0-200 adds failed on: a = 4, b = 1".to_owned())
    });
    prints(&bin, "cargo", "test result: ok\n", 0);
    host.run_command(ID, "run-property", "src/lib.rs\tadds");
    panel(&host, s, "Passed: no failing example found");
    assert!(!s.panel.contains("a = 4, b = 1") && s.panel.contains(kept), "{}", s.panel);
    assert!(problems(s, "src/lib.rs").is_empty());

    prints(
        &bin,
        "python",
        "E       Falsifying example: test_n(\nE           self=<TestN>,\nE           n=1,\nE       )\n",
        1,
    );
    host.run_command(ID, "run-property", "tests/test_a.py\ttest_n");
    panel(&host, s, "failed on | n=1 | the last run");
    assert!(s.panel.contains("> ran python -m pytest -q tests/test_a.py::TestN::test_n"), "{}", s.panel);
    prints(&bin, "python", "python: No module named pytest\n", 1);
    submit(&host, "run", "Run the Hypothesis tests", &[("env", "None"), ("args", "")]);
    panel(&host, s, "pytest isn't installed. To install it: python -m pip install pytest");

    // ----- fuzzing -----
    host.run_command(ID, "fuzz", "");
    panel(&host, s, "parse | cargo-fuzz | fuzz/fuzz_targets/parse.rs [Fuzz, Open]");
    assert!(s.panel.contains("crash-aa11 | crash | 11 bytes [Show, Run again]"), "{}", s.panel);
    assert!(s.panel.contains("eat | Atheris | fz/eat.py [Fuzz, Open]"), "{}", s.panel);
    host.run_command(ID, "input", "fuzz/artifacts/parse/crash-aa11");
    panel(&host, s, "00000000  48 65 6c 6c 6f 00 77 6f  72 6c 64");
    assert!(s.panel.contains("As text\nHello\\u{0}world\n"), "{}", s.panel);

    prints(&bin, "cargo", "error: no such command: `fuzz`\n", 101);
    host.run_command(ID, "run-fuzz", "fuzz/fuzz_targets/parse.rs");
    panel(&host, s, "cargo-fuzz isn't installed. To install it: cargo install cargo-fuzz");
    prints(&bin, "cargo", "error: toolchain 'nightly-x86_64-pc-windows-msvc' is not installed\n", 1);
    host.run_command(ID, "run-fuzz", "fuzz/fuzz_targets/parse.rs");
    panel(&host, s, "nightly Rust isn't installed. To install it: rustup toolchain install nightly");

    write(&ws, "fuzz/artifacts/parse/oom-bb22", "xx");
    prints(&bin, "cargo", "SUMMARY: libFuzzer\nTest unit written to C:\\p\\fuzz\\artifacts\\parse\\oom-bb22\n", 77);
    submit(&host, "run", "Keep these", &[("env", "None"), ("args", ""), ("seconds", "5"), ("nightly", "false")]);
    host.run_command(ID, "run-fuzz", "fuzz/fuzz_targets/parse.rs");
    panel(&host, s, "parse failed: the input is kept as oom-bb22");
    assert!(s.panel.contains("> ran cargo fuzz run --fuzz-dir fuzz parse -- -max_total_time=5"), "{}", s.panel);
    assert!(s.panel.contains("oom-bb22 | out of memory | 2 bytes"), "{}", s.panel);
    host.run_command(ID, "run-input", "fuzz/fuzz_targets/parse.rs\tfuzz/artifacts/parse/crash-aa11");
    panel(&host, s, "crash-aa11: it still fails (exit code 77)");
    assert!(
        s.panel.contains("> ran cargo fuzz run --fuzz-dir fuzz parse fuzz/artifacts/parse/crash-aa11"),
        "{}",
        s.panel
    );
    prints(&bin, "cargo", "Executed\n", 0);
    host.run_command(ID, "run-input", "fuzz/fuzz_targets/parse.rs\tfuzz/artifacts/parse/crash-aa11");
    panel(&host, s, "crash-aa11: it doesn't fail any more");

    prints(&bin, "python", "ModuleNotFoundError: No module named 'atheris'\n", 1);
    host.run_command(ID, "run-fuzz", "fz/eat.py");
    panel(&host, s, "atheris isn't installed. To install it: python -m pip install atheris");
    assert!(
        s.panel.contains("> ran python fz/eat.py -max_total_time=5 -artifact_prefix=fz/fuzz-artifacts/eat/"),
        "{}",
        s.panel
    );
    assert_eq!(std::fs::read_to_string(ws.join("fz/fuzz-artifacts/eat/.gitignore")).unwrap(), "*\n");
    submit(&host, "run", "Keep these", &[("env", "None"), ("args", ""), ("seconds", "soon")]);
    panel(&host, s, "Type the seconds, from 1 to 86400");

    // ----- environments -----
    host.run_command(ID, "environments", "");
    panel(&host, s, "API_KEY | read from COIMAN_TE_KEY | set []");
    assert!(
        s.panel.contains("API_KEY | read from COIMAN_TE_MISSING | not set where Coiman was started"),
        "{}",
        s.panel
    );
    assert!(s.panel.contains("TEST_URL | http://localhost []") && !s.panel.contains(KEY), "{}", s.panel);
    let file = || std::fs::read_to_string(ws.join(".coiman/test-environments.toml")).unwrap();
    let before = file();
    submit(&host, "set", "Set", &[("env", "ci"), ("var", "API_TOKEN"), ("value", "abcdef"), ("from", "")]);
    panel(&host, s, "API_TOKEN looks like a secret, so it isn't written to the project");
    assert_eq!(file(), before);
    submit(&host, "set", "Set", &[("env", "ci"), ("var", "API_TOKEN"), ("value", ""), ("from", "CI_TOKEN")]);
    panel(&host, s, "API_TOKEN set in ci");
    assert_eq!(file(), format!("{before}\n[ci]\nAPI_TOKEN = {{ env = \"CI_TOKEN\" }}\n"));

    prints(&bin, "cargo", "test result: ok\n", 0);
    submit(&host, "run", "Run cargo test", &[("env", "local"), ("args", "--lib")]);
    panel(&host, s, "cargo test: passed");
    assert!(s.panel.contains("> ran cargo test --lib\n> url=http://localhost key=•••"), "{}", s.panel);
    assert!(!s.panel.contains(KEY) && !s.log.contains(KEY));

    // A broken file is said, and no run goes on without its environment.
    write(&ws, ".coiman/test-environments.toml", "[local\n");
    host.event(EventKind::Saved, Event::Saved(".coiman/test-environments.toml".into()));
    panel(&host, s, ".coiman/test-environments.toml: ");
    submit(&host, "run", "Run cargo test", &[("env", "local"), ("args", "")]);
    wait(&host, s, "the refusal", |s| s.panel.matches(".coiman/test-environments.toml: ").count() == 2);

    // Made when it isn't there.
    std::fs::remove_file(ws.join(".coiman/test-environments.toml")).unwrap();
    host.run_command(ID, "refresh", "");
    panel(&host, s, ".coiman/test-environments.toml [Make it]");
    host.run_command(ID, "make-envs", "");
    panel(&host, s, "No environments in it yet.");
    assert!(file().starts_with("# Environment variables for test runs"));
    submit(&host, "run", "Run cargo test", &[("env", "local"), ("args", "")]);
    panel(&host, s, "There's no environment local in .coiman/test-environments.toml any more");
    drop(host);
    let _ = std::fs::remove_dir_all(&tmp);
}
