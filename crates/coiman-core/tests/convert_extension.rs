//! The Convert Code extension (`plugins/extensions/convert`) in the real plugin host, with the
//! real compilers: C to Assembly and LLVM IR with each source line above what it became, both
//! versions built, run and compared, Rust, Java, Python and TypeScript. What isn't installed is
//! skipped.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use coiman_core::extensions::plugin::{Block, Document, Event, FormValues, Permission, PluginHost, Update, registry};

const ID: &str = "coiman.convert";

const SUM: &str = "#include <stdio.h>\n#include <stdlib.h>\n\nstatic int sum(int n) {\n    int s = 0;\n    \
    for (int i = 1; i <= n; i++)\n        s += i * i;\n    return s;\n}\n\nint main(int argc, char **argv) {\n    \
    int n = argc > 1 ? atoi(argv[1]) : 3;\n    char word[20] = \"\";\n    if (scanf(\"%19s\", word) == 1)\n        \
    printf(\"hello %s\\n\", word);\n    printf(\"%d\\n\", sum(n));\n    return n % 5;\n}\n";

/// Tells whether it was optimized, as code that relies on what C doesn't promise may.
const DIFFERS: &str = "#include <stdio.h>\n\nint main(void) {\n#ifdef __OPTIMIZE__\n    puts(\"optimized\");\n#else\n    \
    puts(\"plain\");\n#endif\n    return 0;\n}\n";

fn has(program: &str, argument: &str) -> bool {
    let there = Command::new(program).arg(argument).output().is_ok_and(|o| o.status.success());
    if !there {
        eprintln!("{program} isn't here: skipped");
    }
    there
}

/// The panel as text, once `until` says it's what is waited for.
fn wait_panel(host: &PluginHost, what: &str, until: impl Fn(&str) -> bool) -> String {
    let start = Instant::now();
    let mut last = String::new();
    while start.elapsed() < Duration::from_secs(90) {
        for u in host.poll() {
            match u {
                Update::Stopped { error, .. } => panic!("the extension stopped: {error}"),
                Update::Panel { blocks, .. } => last = text(&blocks),
                _ => {}
            }
        }
        if until(&last) {
            return last;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the panel never said {what}; last:\n{last}");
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
                    let buttons: Vec<String> = r.buttons.iter().map(|b| format!("[{}]", b.label)).collect();
                    out.push_str(&format!("{} {}\n", cells.join(" | "), buttons.join(" ")));
                }
            }
            Block::Log(l) => l.lines.iter().for_each(|l| out.push_str(&format!("{}\n", l.text))),
            _ => {}
        }
    }
    out
}

struct Test {
    host: PluginHost,
    folder: PathBuf,
}

impl Test {
    fn front(&self, path: &str, line: u32) {
        self.host.set_document(Some(Document {
            path: path.into(),
            language: String::new(),
            text: std::fs::read_to_string(self.folder.join(path)).unwrap(),
            line,
            column: 1,
            dirty: false,
            selection: String::new(),
        }));
    }

    fn form(&self, form: &str, values: &[(&str, &str)]) {
        let values = values.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
        self.host.deliver(ID, Event::FormSubmitted(FormValues { form: form.into(), button: String::new(), values }));
    }

    /// Converts and gives the panel.
    fn convert(&self, path: &str, values: &[(&str, &str)], heading: &str) -> String {
        self.front(path, 1);
        self.form("options", values);
        wait_panel(&self.host, heading, |t| t.contains(heading) && !t.contains("[Stop]"))
    }
}

/// What stands under source line `n` in the panel.
fn under(panel: &str, n: u32) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside = false;
    for l in panel.lines() {
        if let Some((at, _)) = l.split_once("  ").filter(|(at, _)| at.parse::<u32>().is_ok()) {
            inside = at == n.to_string();
        } else if inside && l.starts_with("    ") {
            out.push(l.trim().to_owned());
        }
    }
    out
}

fn start(folder: &Path) -> Test {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/extensions/convert");
    let pkg = registry::read_folder(&dir).expect("the extension is built");
    let host = PluginHost::start(|| {}).unwrap();
    host.set_workspace(Some(folder.to_owned()));
    let granted: BTreeSet<Permission> =
        [Permission::WorkspaceRead, Permission::WorkspaceWrite, Permission::EditorRead].into();
    let programs = pkg.manifest.programs.clone();
    host.load_with_programs(pkg.manifest, pkg.wasm, granted, programs);
    Test { host, folder: folder.to_owned() }
}

#[test]
fn convert_extension() {
    alone!();
    let folder = std::env::temp_dir().join(format!("coiman convert ext {}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("src/org/x")).unwrap();
    for (name, contents) in [
        ("src/sum.c", SUM),
        ("src/differs.c", DIFFERS),
        ("src/broken.c", "int f(void) { return nope; }\n"),
        ("src/forever.c", "int main(void) {\n    volatile int i = 0;\n    for (;;) i++;\n}\n"),
        ("src/add.cpp", "namespace math {\nint add(int a, int b) {\n    return a + b;\n}\n}\n"),
        (
            "src/twice.rs",
            "pub fn twice(n: u64) -> u64 {\n    n ^ 2\n}\n\nfn main() {\n    println!(\"{}\", twice(4));\n}\n",
        ),
        (
            "src/org/x/Two.java",
            "package org.x;\n\nclass Two {\n    static int two(int a) {\n        int b = a * 2;\n        return b;\n    }\n\n    class In {}\n}\n",
        ),
        ("src/p.py", "def f(a):\n    b = a * 3\n    return b\n\n\nprint(f(2))\n"),
        ("src/t.ts", "type Id = number;\n\nexport const a: Id = 3;\n"),
    ] {
        std::fs::write(folder.join(name), contents).unwrap();
    }
    let t = start(&folder);

    if has("gcc", "--version") {
        let asm = t.convert("src/sum.c", &[("to", "Assembly"), ("optimize", "None")], "src/sum.c as Assembly");
        assert!(asm.contains("Exact: gcc's own output"), "{asm}");
        assert!(asm.contains("\n7  s += i * i;"), "{asm}");
        assert!(under(&asm, 7).iter().any(|l| l.contains("mul")), "{asm}");
        assert!(!asm.contains(".loc") && !asm.contains(".debug") && !asm.contains(".cfi"), "{asm}");

        // Only the function around the cursor.
        t.front("src/sum.c", 7);
        t.host.run_command(ID, "view", "function");
        let part = wait_panel(&t.host, "the function", |p| p.contains("▸ This function"));
        assert!(part.contains("s += i * i") && !part.contains("printf"), "{part}");
        t.host.run_command(ID, "view", "all");
        wait_panel(&t.host, "everything", |p| p.contains("▸ Everything"));

        // Both built and run: with arguments, with input, one run after the other.
        t.form("check", &[("arguments", "4\n\"10\""), ("input", "you\n")]);
        let same = wait_panel(&t.host, "the runs", |p| p.contains("in 2 runs") || p.contains("didn't finish"));
        assert!(same.contains("They behaved the same in 2 runs"), "{same}");
        assert!(same.contains("✓ | 4 | the same") && same.contains("✓ | 10 | the same"), "{same}");

        t.convert("src/differs.c", &[("to", "Assembly"), ("optimize", "Usual")], "src/differs.c as Assembly");
        t.form("check", &[]);
        let differ = wait_panel(&t.host, "a difference", |p| p.contains("They differ") || p.contains("didn't finish"));
        let said = "output, line 1: the source prints \"plain\", the result \"optimized\"";
        assert!(differ.contains(said), "{differ}");

        // A program that never ends is stopped.
        t.convert("src/forever.c", &[("to", "Assembly")], "src/forever.c as Assembly");
        t.form("check", &[]);
        wait_panel(&t.host, "the run", |p| p.contains("Run 1 of 1: the source"));
        t.host.run_command(ID, "stop", "");
        let stopped = wait_panel(&t.host, "the stop", |p| p.contains("Stopped"));
        assert!(stopped.contains("The check didn't finish") && !stopped.contains("[Stop]"), "{stopped}");

        // Saved beside the file, and not over a file that was there.
        std::fs::write(folder.join("src/forever.s"), "mine").unwrap();
        t.host.run_command(ID, "save", "");
        t.convert("src/sum.c", &[("to", "Without includes and macros")], "src/sum.c as Without includes and macros");
        t.host.run_command(ID, "save", "");
        let start = Instant::now();
        while !folder.join("src/sum.i").exists() && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(std::fs::read_to_string(folder.join("src/sum.i")).unwrap().contains("static int sum(int n)"));
        assert_eq!(std::fs::read_to_string(folder.join("src/forever.s")).unwrap(), "mine");

        t.front("src/broken.c", 1);
        t.form("options", &[("to", "Assembly")]);
        let broken = wait_panel(&t.host, "the error", |p| p.contains("src/broken.c wasn't converted"));
        assert!(broken.contains("nope"), "{broken}");

        let cpp = t.convert("src/add.cpp", &[("to", "Assembly"), ("optimize", "Usual")], "src/add.cpp as Assembly");
        assert!(cpp.contains("math::add(int, int):") && !cpp.contains("_ZN4math"), "{cpp}");
    }
    if has("clang", "--version") {
        let ir = t.convert("src/sum.c", &[("to", "LLVM IR"), ("optimize", "None")], "src/sum.c as LLVM IR");
        assert!(under(&ir, 7).iter().any(|l| l.contains("mul")), "{ir}");
        t.form("check", &[("arguments", "6")]);
        let same = wait_panel(&t.host, "the run", |p| p.contains("in 1 run") || p.contains("didn't finish"));
        assert!(same.contains("They behaved the same in 1 run."), "{same}");

        let arm = [("to", "Assembly"), ("processor", "ARM64"), ("optimize", "Usual")];
        let arm = t.convert("src/add.cpp", &arm, "src/add.cpp as Assembly");
        assert!(under(&arm, 3).iter().any(|l| l.starts_with("add w0, ")), "{arm}");
        assert!(!arm.contains("Do both behave the same?"), "it doesn't run here: {arm}");
    }
    if has("rustc", "--version") {
        let options = [("to", "Assembly"), ("processor", "This computer"), ("optimize", "None")];
        let rust = t.convert("src/twice.rs", &options, "src/twice.rs as Assembly");
        assert!(rust.contains("twice::twice") && !under(&rust, 2).is_empty(), "{rust}");
        let mir = t.convert("src/twice.rs", &[("to", "Rust MIR")], "src/twice.rs as Rust MIR");
        assert!(mir.contains("fn twice(_1: u64) -> u64"), "{mir}");
    }
    if has("javac", "-version") {
        let java = t.convert("src/org/x/Two.java", &[], "src/org/x/Two.java as Bytecode");
        assert!(under(&java, 5).iter().any(|l| l.ends_with("imul")), "{java}");
        assert!(java.contains("org.x.Two$In"), "the class inside it too: {java}");
    }
    if has("python", "--version") {
        let python = t.convert("src/p.py", &[], "src/p.py as Bytecode");
        assert!(under(&python, 2).iter().any(|l| l.contains("BINARY")), "{python}");
        assert!(python.contains("f:"), "{python}");
    }
    let strips = "process.exit(require('module').stripTypeScriptTypes ? 0 : 1)";
    if Command::new("node").args(["-e", strips]).output().is_ok_and(|o| o.status.success()) {
        let js = t.convert("src/t.ts", &[], "src/t.ts as JavaScript");
        assert!(js.contains("Node.js's own output"), "{js}");
        assert!(under(&js, 3).iter().any(|l| l.starts_with("export const a") && !l.contains("Id")), "{js}");
    }
    let _ = std::fs::remove_dir_all(&folder);
}
