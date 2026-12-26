//! The same texts for the output of `dbg!` in CM and in Rust, `launch/dbgout.rs` in `crates/coiman-core/src`: both must
//! give the same.

use coiman_core::launch::dbgout::{self, Entry, Parser, Removal, RustParser};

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

fn same_values(text: &str) -> usize {
    let (mut want, mut got) = (RustParser::default(), coiman_cm::DbgValues::new().unwrap());
    for line in text.lines() {
        want.feed(line);
        // Not `Parser`, which would hide a panic in CM: it goes on in Rust.
        assert_eq!(got.feed(line).unwrap(), want.in_value(), "{line:?} of {text:?}");
    }
    let want = want.finish();
    let found = got.found().unwrap().into_iter();
    let found: Vec<Entry> = found
        .map(|(file, line, column, expr, value)| Entry {
            file: file.to_owned(),
            line,
            column,
            expr: expr.to_owned(),
            value: value.to_owned(),
        })
        .collect();
    assert_eq!(found, want, "{text:?}");
    // What the app calls leaves lines out that cannot matter.
    let mut parser = Parser::default();
    text.lines().for_each(|line| parser.feed(line));
    assert_eq!(parser.finish(), want, "{text:?}");
    want.len()
}

fn same_removal(text: &str) -> usize {
    let want = dbgout::remove_in_rust(text);
    let (edits, skipped) = coiman_cm::dbg_remove(text).unwrap();
    assert_eq!(Removal { edits, skipped }, want, "{text:?}");
    want.edits.len()
}

fn same(text: &str) {
    same_values(text);
    same_removal(text);
}

/// The file, and every text in quotes of it, so what its tests read.
#[test]
fn what_coiman_has() {
    alone!();
    let source = include_str!("../src/launch/dbgout.rs");
    same(source);
    for text in source.replace("\\\"", "\u{1}").split('"') {
        same(&text.replace('\u{1}', "\\\""));
        let text = text.replace("\\n", "\n").replace("\\t", "\t").replace("\\\\", "\\");
        same(&text.replace('\u{1}', "\""));
    }
}

#[test]
fn values() {
    alone!();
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
    alone!();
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
    alone!();
    for depth in [2, 50, 99, 100, 101, 102, 1_000] {
        assert_eq!(same_removal(&("dbg!(".repeat(depth) + "f()" + &")".repeat(depth))), 1);
    }
}

#[test]
fn large_numbers() {
    alone!();
    for n in ["0", "007", "4294967295", "4294967296", "04294967295", "99999999999999999999999", "٣"] {
        same(&format!("[a.rs:{n}:{n}] x = 1"));
    }
}
