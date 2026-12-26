//! The same texts for Emmet in CM and in Rust, `crates/coiman-core/src/editor/emmet.rs`: both must give the same.

use coiman_core::editor::emmet::{self, Expansion, Syntax};

/// In CM. Not `emmet::expand`, which would hide a panic there: it goes on in Rust.
fn expand(before: &str, syntax: Syntax, on_tab: bool) -> Result<Option<Expansion>, String> {
    let in_cm = match syntax {
        Syntax::Html => coiman_cm::EmmetSyntax::Html,
        Syntax::Jsx => coiman_cm::EmmetSyntax::Jsx,
        Syntax::Css => coiman_cm::EmmetSyntax::Css,
    };
    let found = coiman_cm::emmet_expand(before, in_cm, on_tab)?;
    Ok(found.map(|(length, body)| Expansion { length, body }))
}

const ALL: [Syntax; 3] = [Syntax::Html, Syntax::Jsx, Syntax::Css];

/// Whether there was something to expand.
fn same(before: &str) -> usize {
    let mut found = 0;
    for syntax in ALL {
        for on_tab in [true, false] {
            let want = emmet::expand_in_rust(before, syntax, on_tab);
            let got = expand(before, syntax, on_tab).unwrap_or_else(|panic| panic!("{panic}\n{before:?}"));
            assert_eq!(got, want, "{syntax:?}, on Tab: {on_tab}\n{before:?}");
            found += usize::from(want.is_some());
        }
    }
    found
}

/// Every text in quotes of `emmet.rs`: its tests, all names and all short forms.
#[test]
fn what_coiman_has() {
    alone!();
    let source = include_str!("../src/editor/emmet.rs");
    let mut found = 0;
    let texts: Vec<String> =
        source.split('"').map(|t| t.replace("\\n", "\n").replace('\\', "\"")).filter(|t| t.len() < 200).collect();
    for text in &texts {
        for before in ["", "a {\n  ", "<style>a {", "<p>", "words "] {
            found += same(&format!("{before}{text}"));
            for after in [
                "#a.b$$",
                "[x=1 y='2 3' z]",
                "{it is $}*3",
                ">li*2",
                "-10",
                "0",
                "1.5r-2",
                "50p",
                "#fff",
                ":1-2x",
                "*0",
                ".",
            ] {
                found += same(&format!("{before}{text}{after}"));
            }
        }
    }
    println!("{} texts, {found} expansions", texts.len());
    assert!(found > 50_000);
}

struct Random(u64);

impl Random {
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

/// Whole abbreviations, so that most of them mean something. `SEED=2 cargo test` tries others.
fn abbreviation(random: &mut Random, deep: usize) -> String {
    const NAMES: [&str; 26] = [
        "div",
        "ul",
        "li",
        "a",
        "b",
        "em",
        "span",
        "img",
        "br",
        "input",
        "btn",
        "a:mail",
        "input:radio",
        "meta:vp",
        "table",
        "tr",
        "select",
        "label",
        "my-tag",
        "Card",
        "Ünder",
        "",
        "",
        "p",
        "nope",
        "video",
    ];
    let mut out = String::new();
    for i in 0..=random.below(4) {
        if i > 0 {
            out.push_str(["+", ">", ">", ">", "^", "^^"][random.below(6)]);
        }
        if deep > 0 && random.below(5) == 0 {
            out.push_str(&format!("({})", abbreviation(random, deep - 1)));
        } else {
            out.push_str(NAMES[random.below(NAMES.len())]);
            for _ in 0..random.below(4) {
                let bits = [
                    "#a",
                    ".b",
                    ".c$",
                    "#é$$$",
                    "[x=1]",
                    "[href='a b' src]",
                    "[ class=\"$\"  y ]",
                    "{one $ two}",
                    "{\\ } $$ \"é}",
                    "{$}",
                ];
                out.push_str(bits[random.below(bits.len())]);
            }
        }
        if random.below(4) == 0 {
            out.push_str(["*2", "*3", "*12", "*0", "*", "*700", "*99999999999999999999"][random.below(7)]);
        }
    }
    out
}

fn seed() -> u64 {
    0x9E37_79B9_7F4A_7C15 + std::env::var("SEED").map_or(0, |s| s.parse::<u64>().expect("SEED is a number"))
}

#[test]
fn random_abbreviations() {
    alone!();
    let mut random = Random(seed());
    let mut found = 0;
    for _ in 0..40_000 {
        let before = ["", "\t", "<b>é</b>", "<div class=\"", "<!-- -->\r\n", "words "][random.below(6)];
        found += same(&format!("{before}{}", abbreviation(&mut random, 3)));
    }
    println!("{found} expansions");
    assert!(found > 20_000);
}

#[test]
fn random_texts() {
    alone!();
    const BITS: [&str; 52] = [
        "div", "ul", "li", "a", "p", "m", "mt", "bg", "z", "df", "tac", "#", ".", "+", ">", ">", "^", "*", "2", "0",
        "10", "1.5", "-", "$", "$$", "(", ")", "[", "]", "{", "}", "{", "=", "\"", "'", ":", ";", " ", " ", "\n",
        "\r\n", "\t", "\u{a0}", "é", "日本", "😀", "\\", "<", "<!--", "-->", "<STYLE>", "</script",
    ];
    let mut random = Random(seed());
    let mut found = 0;
    for _ in 0..150_000 {
        found += same(&random.text(&BITS, 14));
    }
    println!("{found} expansions");
    assert!(found > 10_000);
}

/// What is a letter, a blank or a capital.
#[test]
fn every_character() {
    alone!();
    for c in (0..0x11_0000).filter_map(char::from_u32) {
        for text in [format!("{c}-x"), format!("p{c}q>li"), format!("a{{{c}m1")] {
            let on_tab = (c as u32).is_multiple_of(2);
            for syntax in ALL {
                assert_eq!(expand(&text, syntax, on_tab), Ok(emmet::expand_in_rust(&text, syntax, on_tab)), "{text:?}");
            }
        }
        let text = format!("{c}x");
        assert_eq!(expand(&text, Syntax::Jsx, false), Ok(emmet::expand_in_rust(&text, Syntax::Jsx, false)), "{text:?}");
    }
}

/// Both have the same limits, also with as little stack as the main thread has on Windows.
#[test]
fn long_and_deep() {
    alone!();
    let run = || {
        for n in [1, 2, 49, 50, 98, 99, 100, 101, 102, 1_999, 2_000, 2_001, 4_998, 4_999, 9_997, 9_998, 100_000] {
            let climbs = "ul>li^".repeat(n);
            let (open, close) = ("(".repeat(n), ")".repeat(n));
            for text in [
                format!("{open}a{close}"),
                format!("{open}a{close}+{open}b>i{close}"),
                format!("{open}ul>li{close}^^p"),
                vec!["div"; n].join(">"),
                vec!["b"; n].join(">"),
                vec!["b"; n].join("+"),
                format!("{climbs}p"),
                format!("p*{n}"),
                format!("p{{{}}}", "$".repeat(n)),
                format!("p{{{}}}", "é".repeat(n)),
                "{".repeat(n),
                format!("<{}>p", " ".repeat(n)),
            ] {
                same(&text);
            }
        }
    };
    std::thread::Builder::new().stack_size(1 << 20).spawn(run).unwrap().join().unwrap();
}
