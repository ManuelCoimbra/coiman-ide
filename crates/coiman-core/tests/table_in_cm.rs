//! The same files for the tables in CM and in Rust, `crates/coiman-core/src/data/table.rs`: both must give the same.

use coiman_core::data::table as rust;

/// In CM. Not the functions of `table`, which would hide a panic there: they go on in Rust.
mod cm {
    pub use coiman_cm::Table;

    pub fn detect_delimiter(text: &str, extension: &str) -> u8 {
        coiman_cm::table_detect_delimiter(text, extension).unwrap()
    }

    pub fn quote_cell(value: &str, delimiter: u8) -> String {
        coiman_cm::table_quote_cell(value, delimiter).unwrap()
    }

    pub fn colored_fields(text: &str, delimiter: u8) -> Vec<coiman_cm::ColoredLine> {
        coiman_cm::table_colored_fields(text, delimiter).unwrap()
    }
}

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

const FILTERS: [&str; 24] = [
    "",
    "a",
    " A ",
    "é",
    "É",
    "\"",
    "say \"h",
    "\"\"",
    "1",
    "-",
    ",",
    "\u{a0}x\u{2003}",
    "ΑΣ",
    "none",
    "k",
    "K",
    "i",
    "a,B",
    "ab",
    "a,",
    "\u{212a}",
    "x,y",
    "1a",
    "q,r",
];

/// Everything that both can tell about a file.
fn same(text: &str, delimiter: u8) {
    let (want, got) = (rust::TableInRust::parse(text, delimiter), cm::Table::parse(text, delimiter).unwrap());
    assert_eq!(
        (got.records, got.columns, got.uneven, got.unclosed_quote),
        (want.records(), want.columns, want.uneven, want.unclosed_quote),
        "{text:?}"
    );
    assert_eq!(got.first_row_is_header().unwrap(), want.first_row_is_header(), "{text:?}");
    assert_eq!(got.column_widths().unwrap(), want.column_widths(), "{text:?}");
    for r in 0..want.records().min(50) + 1 {
        assert_eq!(got.line_of(r).unwrap(), want.line_of(r), "record {r} of {text:?}");
        assert_eq!(got.cells(r).unwrap(), want.cells(r), "record {r} of {text:?}");
        for c in 0..want.columns.min(20) + 1 {
            assert_eq!(got.cell_range(r, c).unwrap(), want.cell_range(r, c), "cell {r}, {c} of {text:?}");
        }
    }
    for (i, filter) in FILTERS.into_iter().enumerate() {
        for sort in [None, Some((i % 3, false)), Some((i % 4, true))] {
            assert_eq!(
                got.view(i % 2, filter, sort).unwrap(),
                want.view(i % 2, filter, sort),
                "{filter:?}, {sort:?} of {text:?}"
            );
        }
    }
    for extension in ["csv", "tsv", "tab"] {
        assert_eq!(cm::detect_delimiter(text, extension), rust::detect_delimiter_in_rust(text, extension), "{text:?}");
    }
    assert_eq!(cm::colored_fields(text, delimiter), rust::colored_fields_in_rust(text, delimiter), "{text:?}");
    // What the app calls gives CM only the first lines.
    assert_eq!(rust::detect_delimiter(text, "csv"), rust::detect_delimiter_in_rust(text, "csv"), "{text:?}");
    assert_eq!(cm::quote_cell(text, delimiter), rust::quote_cell_in_rust(text, delimiter));
}

/// Every text in quotes of `table.rs`, so what its tests read.
#[test]
fn what_coiman_has() {
    alone!();
    let source = include_str!("../src/data/table.rs").replace("\\\"", "\u{1}");
    for text in source
        .split('"')
        .map(|t| t.replace("\\n", "\n").replace("\\r", "\r").replace("\\t", "\t").replace('\u{1}', "\""))
    {
        for delimiter in *b",;\t|" {
            same(&text, delimiter);
        }
    }
}

#[test]
fn random_texts() {
    alone!();
    const BITS: [&str; 37] = [
        "a",
        "k",
        "\u{212a}",
        "I",
        "B",
        "é",
        "É",
        "日",
        "😀",
        "1",
        "-2",
        "10",
        "1.5",
        ",",
        ",",
        ",",
        ";",
        "\t",
        "|",
        "\"",
        "\"",
        "\"\"",
        "\n",
        "\n",
        "\r\n",
        "\r",
        " ",
        "\u{a0}",
        "\u{2003}",
        "ΑΣ",
        "İ",
        "say \"\"hi\"\"",
        "x,y\n",
        "\"q,r\"",
        ",\n",
        "\u{85}",
        "\0",
    ];
    let mut random = Random::new();
    for _ in 0..15_000 {
        let text = random.text(&BITS, 24);
        same(&text, b",,,;\t|"[random.below(6)]);
    }
}

/// What reads as a number, and in what order it sorts.
#[test]
fn numbers() {
    alone!();
    const BITS: [&str; 24] = [
        "0", "1", "9", "00", "12", ".", ".", "-", "+", "e", "E", "e5", "e-3", "e308", "e999", "x", "0x1F", "inf",
        "Infinity", "NaN", "nan(1)", "p1", "_", " ",
    ];
    let mut random = Random::new();
    for round in 0..4_000_u32 {
        let mut text = if round.is_multiple_of(2) { String::from("h\n") } else { String::new() };
        for _ in 0..random.below(20) {
            text.push_str(&random.text(&BITS, 4));
            text.push('\n');
        }
        let (want, got) = (rust::TableInRust::parse(text.as_str(), b','), cm::Table::parse(&text, b',').unwrap());
        assert_eq!(got.first_row_is_header().unwrap(), want.first_row_is_header(), "{text:?}");
        for descending in [false, true] {
            assert_eq!(
                got.view(0, "", Some((0, descending))).unwrap(),
                want.view(0, "", Some((0, descending))),
                "{text:?}"
            );
        }
    }
    same("h\n0\n-0\n-0.0\n0.0\n1e-400\n-1e-400\n1e400\n1.7976931348623157e308\n1.7976931348623159e308\n", b',');
}

/// Widths come from both ends of a file.
#[test]
fn long_files() {
    alone!();
    for records in [1, 49, 50, 51, 999, 1_000, 1_001, 1_999, 2_000, 2_001, 5_000] {
        let line = |i: usize| {
            format!("{i},{},\"x \"\"{i}\"\"\"\n", "w".repeat(if i.is_multiple_of(500) { i / 100 } else { 1 }))
        };
        same(&(0..records).map(line).collect::<String>(), b',');
        // Blank lines do not count for the delimiter.
        same(&("\n \n\u{a0}\n".repeat(records) + "a;b\n"), b';');
    }
}

/// One table, read by many threads at once, as the app draws a table while another thread sorts it.
#[test]
fn shared_by_threads() {
    alone!();
    let text: String = (0..2_000).map(|i| format!("{},n{i},\"é \"\"{}\"\"\"\n", (i * 7) % 1_000, i % 13)).collect();
    let (got, want) = (cm::Table::parse(&text, b',').unwrap(), rust::TableInRust::parse(text, b','));
    std::thread::scope(|scope| {
        for n in 0..4 {
            let (got, want) = (&got, &want);
            scope.spawn(move || {
                for i in 0..50 {
                    assert_eq!(got.cells(i * n).unwrap(), want.cells(i * n));
                    let sort = Some((n % 3, i.is_multiple_of(2)));
                    assert_eq!(got.view(0, "1", sort).unwrap(), want.view(0, "1", sort));
                }
            });
        }
    });
}

/// A table can go to another thread, as Coiman does with it.
#[test]
fn in_threads() {
    alone!();
    let threads: Vec<_> = (0..4)
        .map(|n| {
            std::thread::spawn(move || {
                let text: String = (0..2_000).map(|i| format!("{},n{i},{}\n", (i * 7 + n) % 1_000, i % 13)).collect();
                (cm::Table::parse(&text, b',').unwrap(), rust::TableInRust::parse(text, b','))
            })
        })
        .collect();
    for thread in threads {
        let (got, want) = thread.join().unwrap();
        assert_eq!(got.view(0, "1", Some((0, true))).unwrap(), want.view(0, "1", Some((0, true))));
    }
}
