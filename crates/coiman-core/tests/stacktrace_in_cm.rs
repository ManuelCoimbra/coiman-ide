//! The same texts for the stack traces in CM and in Rust, `crates/coiman-core/src/launch/stacktrace.rs`: both must give the same.

use coiman_core::launch::stacktrace::{self, Frame};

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
}

// In CM not the functions of `stacktrace`, which would hide a panic there: they go on in Rust.
fn same_frame(line: &str) -> bool {
    let want = stacktrace::parse_frame_in_rust(line);
    let got = coiman_cm::trace_frame(line).unwrap().map(|f| Frame::try_from(f).unwrap());
    assert_eq!(got, want, "{line:?}");
    want.is_some()
}

fn same_trace(text: &str) {
    let want = stacktrace::repair_in_rust(text);
    assert_eq!(coiman_cm::trace_repair(text).unwrap(), want, "{text:?}");
    want.0.iter().for_each(|l| {
        same_frame(l);
    });
}

fn same(text: &str) {
    same_frame(text);
    same_trace(text);
}

/// The file itself, and every text in quotes of it, so what its tests read.
#[test]
fn what_coiman_has() {
    alone!();
    let source = include_str!("../src/launch/stacktrace.rs");
    same(source);
    for text in source.replace("\\\"", "\u{1}").split('"') {
        same(&text.replace('\u{1}', "\\\""));
        let text = text.replace("\\n", "\n").replace("\\t", "\t").replace("\\\\", "\\").replace("\\x1b", "\x1b");
        same(&text.replace('\u{1}', "\""));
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
    alone!();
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
    alone!();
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
fn large_numbers() {
    alone!();
    for n in ["0", "007", "4294967295", "4294967296", "04294967295", "99999999999999999999999", "٣"] {
        same(&format!("at f (/a/x.js:{n}:1)"));
        same(&format!("at f (/a/x.js:1:{n})"));
    }
}

/// Every kind of frame alone: only one pattern knows each, so none may be passed over.
#[test]
fn starts_of_frames() {
    alone!();
    for blank in ["", " ", "\t", "\u{a0}", "\u{2003}", "\u{1f}", "\u{85}"] {
        for frame in FRAMES {
            same(&format!("{blank}{}", frame.trim_start()));
        }
        for word in ["at", "à", "bei", "en", "At", "a"] {
            for place in [":line 3", ":Zeile 3", ":ligne ٣", ":línea 3", ":3", ": 3"] {
                same(&format!("{blank}{word} A.B() in C:\\x.cs{place}"));
                same(&format!("{blank}{word} A.B(x.kt{place})"));
            }
        }
        for file in ["x.rb", "x.rake", "x.erb", "x.ex", "x.exs", "x.go", "x.zig", "x.foo", "٣.c"] {
            for rest in [":3", ":٣", ":3:in 'f'", ":3: f", ":3 +0x1d", "(3)", ":3:4"] {
                same(&format!("{blank}{file}{rest}"));
                same(&format!("{blank}from {file}{rest}"));
                same(&format!("{blank}#1 f {file}{rest}"));
                same(&format!("{blank}#1 f at {file}{rest}"));
                same(&format!("{blank}panicked at {file}{rest}"));
            }
        }
    }
}

/// Lines and traces that are longer than they should be.
#[test]
fn long() {
    alone!();
    let mut texts = vec![FRAMES.join("\n").repeat(200), "at a.B.c(\n".repeat(500)];
    for bit in ["a", " ", "#1 ", "at ", "(", "/a", ".rb:", "1", ">", "é", "\\n", " at a("] {
        texts.push(bit.repeat(2_000));
        texts.push(format!("at {}", bit.repeat(2_000)));
        texts.push(format!("#1 {}(x.c:3", bit.repeat(2_000)));
    }
    texts.iter().for_each(|text| same(text));
}

/// The panel of tests reads frames while another thread reads a trace that was pasted.
#[test]
fn in_threads() {
    alone!();
    std::thread::scope(|scope| {
        for n in 0..4 {
            scope.spawn(move || {
                for i in 0..400 {
                    same_frame(FRAMES[(i + n) % FRAMES.len()]);
                    if i % 40 == n {
                        same_trace(&FRAMES.join("\n"));
                    }
                }
            });
        }
    });
}
