//! The same texts for the code in CM and for Coiman's own, `stacktrace.rs` and `dbgout.rs` in `crates/coiman-core/src/launch`.

use cm_launch_compare as cm;
use coiman_core::launch::{dbgout, stacktrace};

struct Random(u64);

impl Random {
    fn new() -> Self {
        Self(0x9E37_79B9_7F4A_7C15 + std::env::var("SEED").map_or(0, |s| s.parse::<u64>().expect("SEED is a number")))
    }

    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }

    fn text(&mut self, bits: &[&str], most: usize) -> String {
        (0..self.below(most + 1)).map(|_| bits[self.below(bits.len())]).collect()
    }
}

fn same_frame(line: &str) -> bool {
    let want = stacktrace::parse_frame(line).map(|f| cm::Frame {
        language: f.language.to_owned(),
        symbol: f.symbol,
        file: f.file,
        folder_hint: f.folder_hint,
        line: f.line,
        column: f.column,
    });
    assert_eq!(cm::parse_frame(line), want, "{line:?}");
    want.is_some()
}

fn same_trace(text: &str) {
    let want = stacktrace::repair(text);
    assert_eq!(cm::repair(text), want, "{text:?}");
    want.0.iter().for_each(|l| {
        same_frame(l);
    });
}

fn same_values(text: &str) -> usize {
    let (mut want, mut got) = (dbgout::Parser::default(), cm::Parser::default());
    for line in text.lines() {
        want.feed(line);
        got.feed(line);
        assert_eq!(got.in_value(), want.in_value(), "{line:?} of {text:?}");
    }
    let want = want.finish();
    assert_eq!(got.finish(), want, "{text:?}");
    want.len()
}

fn same_removal(text: &str) -> usize {
    let want = dbgout::remove(text);
    assert_eq!(cm::remove(text), want, "{text:?}");
    want.edits.len()
}

fn same(text: &str) {
    same_frame(text);
    same_trace(text);
    same_values(text);
    same_removal(text);
}

/// The two files, and every text in quotes of them, so what their tests read.
#[test]
fn what_coiman_has() {
    for source in [
        include_str!("../../../../crates/coiman-core/src/launch/stacktrace.rs"),
        include_str!("../../../../crates/coiman-core/src/launch/dbgout.rs"),
    ] {
        same(source);
        for text in source.replace("\\\"", "\u{1}").split('"') {
            same(&text.replace('\u{1}', "\\\""));
            let text = text.replace("\\n", "\n").replace("\\t", "\t").replace("\\\\", "\\").replace("\\x1b", "\x1b");
            same(&text.replace('\u{1}', "\""));
        }
    }
}

const FRAMES: [&str; 20] = [
    "\tat com.foo.Bar$In.baz(Bar.java:12) ~[app.jar:1.0]",
    "    at java.base/java.util.List.of(List.kt:3)",
    "   at App.Svc.Run(Int32 a) in C:\\src\\App\\Svc.cs:line 42",
    "   à A.B() dans /src/é.cs:ligne 3",
    "  File \"app/x.py\", line 3, in main",
    "  File \"C:\\a b\\x.py\", line 9",
    "#1 0x4f4 in main /src/a.cc:12:3",
    "#0  0x0000 in f (x=1) at a.cpp:12",
    "#0 /var/www/a.php(12): f()",
    "#2 main (package:app/src/m.dart:3:4)",
    "\tfrom /a/b.rb:3:in `f'",
    "    (app 1.0) lib/x.ex:12: M.f/1",
    "\t/src/a/b.go:12 +0x1d",
    "thread 'main' panicked at src/main.rs:2:5:",
    "    at async run (/app/src/x.js:10:5)",
    "    at file:///C:/app/z.mjs:4:1",
    "    at file:///app/z.vue:4:1",
    "error in src/thing.zig:4:2 oh no",
    "2026-10-31 12:00:00,123 ERROR [main] boom",
    "> > \x1b[31mat g.H.i(H.java:3)\x1b[0m",
];

/// Lines of traces with something taken out, put in or put twice.
#[test]
fn damaged_frames() {
    const BITS: [&str; 36] = [
        " ",
        "  ",
        "\t",
        "(",
        ")",
        ":",
        "\"",
        ".",
        "/",
        "\\",
        "1",
        "0",
        "٣",
        "4294967295",
        "4294967296",
        "at ",
        " in ",
        " at ",
        "é",
        "日",
        "\u{a0}",
        "\u{2003}",
        "\u{85}",
        "\u{301}",
        "file:///",
        "x.java",
        ".JS",
        ".c",
        "<",
        "`",
        "'",
        "#",
        "0x1F",
        "node:",
        "İ",
        "Σ",
    ];
    let mut random = Random::new();
    let mut found = 0;
    for _ in 0..60_000 {
        let mut line: Vec<char> = FRAMES[random.below(FRAMES.len())].chars().collect();
        for _ in 0..random.below(4) {
            let at = random.below(line.len() + 1);
            let end = (at + random.below(4)).min(line.len());
            let new = if random.below(3) == 0 { "" } else { BITS[random.below(BITS.len())] };
            line.splice(at..end, new.chars());
        }
        found += usize::from(same_frame(&line.into_iter().collect::<String>()));
    }
    assert!(found > 20_000, "{found}");
}

/// Traces that are wrapped, flattened, escaped and quoted.
#[test]
fn damaged_traces() {
    const BETWEEN: [&str; 12] =
        ["\n", "\n", "\n", "\r\n", "\r", " ", "\\n", "\\n\\t", "\\r\\n", "\n> ", "\n\n", "\u{85}"];
    const BITS: [&str; 16] = [
        "\n",
        "\n",
        "\n  ",
        "\r\n",
        "\\n",
        "\\\"",
        " at a.B.c(",
        "(",
        ")",
        "\"",
        ",\n",
        "\n(",
        "\x1b[0m",
        "2026-01-02T03:04:05.6+01:00 ",
        "[x] INFO: ",
        " ",
    ];
    let mut random = Random::new();
    for _ in 0..12_000 {
        let mut text = String::new();
        for _ in 0..random.below(6) {
            text += FRAMES[random.below(FRAMES.len())];
            text += BETWEEN[random.below(BETWEEN.len())];
        }
        for _ in 0..random.below(6) {
            let at = random.below(text.len() + 1);
            if text.is_char_boundary(at) {
                text.insert_str(at, BITS[random.below(BITS.len())]);
            }
        }
        same_trace(&text);
    }
}

#[test]
fn values() {
    const BITS: [&str; 28] = [
        "[a.rs:1:2] ",
        "[a.rs:1:2] x = ",
        "[src/é.rs:3] ",
        "[a.rs:+4:0]",
        "[a.rs:",
        "x",
        " = ",
        " = ",
        "=",
        "{",
        "}",
        "[",
        "]",
        "(",
        ")",
        "\"",
        "\\",
        "\n",
        "\n",
        "\n    ",
        "\n]",
        "\n}",
        "\n\t",
        "\r\n",
        "日",
        " ",
        "1",
        ",",
    ];
    let mut random = Random::new();
    let found: usize = (0..60_000).map(|_| same_values(&random.text(&BITS, 16))).sum();
    assert!(found > 4_000, "{found}");
    // Where a long value is cut off.
    for lines in [4_998, 4_999, 5_000, 5_001] {
        same_values(&format!("[a.rs:1:1] x = [\n{}]\n[a.rs:2:1] y = 1", "    1,\n".repeat(lines)));
    }
}

#[test]
fn calls() {
    const BITS: [&str; 56] = [
        "dbg!(",
        "dbg!(",
        "dbg!(x)",
        "dbg!(x);",
        "std::dbg!(",
        "::std::dbg!(",
        ":::std::dbg!(",
        "dbg",
        "!",
        " ",
        " ",
        "\n",
        "\n    ",
        "\r\n",
        "(",
        ")",
        ")",
        ")",
        ");",
        "[",
        "]",
        "{",
        "}",
        ",",
        ";",
        ";",
        ":",
        "::",
        "x",
        "a.b",
        "&y",
        "f(",
        "é",
        "日",
        "٣",
        "²",
        "Ⅷ",
        "\u{301}",
        "\u{a0}",
        "\"",
        "\\",
        "'",
        "'a",
        "'é'",
        "'\\''",
        "r\"",
        "r#\"",
        "\"#",
        "br##\"",
        "\"##",
        "b\"",
        "//",
        "/*",
        "*/",
        "_",
        "= ",
    ];
    let mut random = Random::new();
    let found: usize = (0..150_000).map(|_| same_removal(&random.text(&BITS, 18))).sum();
    assert!(found > 25_000, "{found}");
}

/// Coiman leaves calls alone that are deeper than 100, and so does CM.
#[test]
fn deep() {
    for depth in [2, 50, 99, 100, 101, 102, 1_000] {
        assert_eq!(same_removal(&("dbg!(".repeat(depth) + "f()" + &")".repeat(depth))), 1);
    }
}

#[test]
fn large_numbers() {
    for n in ["0", "007", "4294967295", "4294967296", "04294967295", "99999999999999999999999", "٣"] {
        same(&format!("at f (/a/x.js:{n}:1)"));
        same(&format!("at f (/a/x.js:1:{n})"));
        same(&format!("[a.rs:{n}:{n}] x = 1"));
    }
}
