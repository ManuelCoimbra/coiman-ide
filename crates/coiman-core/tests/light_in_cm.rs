//! The same texts for the simple syntax colors in CM and in Rust, `language/light_syntax.rs` in `crates/coiman-core/src`:
//! both must give the same.

use coiman_core::language::light_syntax::{self, Kind, Token};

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

const EXTENSIONS: [&str; 14] =
    ["lean", "agda", "v", "apl", "dyalog", "aplf", "apln", "cbl", "cob", "cpy", "hc", "hh", "cm", "💀"];

/// How many parts there are of each kind.
fn same(extension: &str, text: &str, sum: &mut [usize; 5]) {
    let want = light_syntax::tokens_in_rust(extension, text);
    // Not `tokens` of that file, which would hide a panic in CM: it goes on in Rust.
    let parts = coiman_cm::light_tokens(extension, text).unwrap();
    let parts: Vec<Token> = parts.into_iter().map(|part| Token::try_from(part).unwrap()).collect();
    assert_eq!(parts, want, "{extension} {text:?}");
    want.iter().for_each(|t| sum[t.kind as usize] += 1);
}

/// The Rust file, each text in quotes of it with every word that it knows, and the CM code that Coiman uses.
#[test]
fn what_coiman_has() {
    alone!();
    let source = include_str!("../src/language/light_syntax.rs");
    let mut sum = [0; 5];
    for extension in EXTENSIONS.into_iter().chain(["rs", "", "CM"]) {
        same(extension, source, &mut sum);
        for text in source.replace("\\\"", "\u{1}").split('"') {
            let text = text.replace("\\n", "\n").replace("\\\\", "\\").replace('\u{1}', "\"");
            same(extension, &text, &mut sum);
            same(extension, &text.to_lowercase(), &mut sum);
        }
    }
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../coiman-cm/cm");
    let mut files = 0;
    for file in std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()) {
        let text = std::fs::read_to_string(&file).unwrap();
        EXTENSIONS.iter().for_each(|e| same(e, &text, &mut sum));
        files += 1;
    }
    assert!(files > 15, "{files}");
}

const BITS: [&str; 112] = [
    // These have a `K` that is not of ASCII.
    "WOR\u{212a}ING-STORAGE",
    "LIN\u{212a}AGE",
    "lin\u{212a}age",
    ":namespace",
    "WORKING-STORAGE",
    "/",
    "*",
    "aඞ",
    "a",
    "b",
    "r",
    "x",
    " ",
    " ",
    " ",
    " ",
    "\n",
    "\n",
    "\n",
    "\r\n",
    "\r",
    "\t",
    "{",
    "{",
    "}",
    "}",
    "(",
    ")",
    "\"",
    "\"",
    "\"",
    "\"\"\"",
    "\"\"",
    "'",
    "'",
    "''",
    "b'",
    "r\"",
    "r\"\"\"",
    "\\",
    "\\",
    "\\\"",
    "\\{",
    "--",
    "/-",
    "-/",
    "{-",
    "-}",
    "(*",
    "*)",
    "/*",
    "*/",
    "//",
    "#",
    "fr fr",
    "no cap",
    "on god",
    "*>",
    "⍝",
    "0",
    "12",
    "9a",
    "0.5",
    "٣",
    "Ⅻ",
    "_",
    "!",
    "?",
    "-",
    ":",
    "+",
    "*",
    "/",
    "theorem",
    "by",
    "Type",
    "module",
    "where",
    "Set",
    "Theorem",
    "Qed",
    "forall",
    ":If",
    ":endif",
    ":EndNamespace",
    "move",
    "END-IF",
    "Program-Id",
    "PIC",
    "U0",
    "I64",
    "class",
    "return",
    "let",
    "fn",
    "test",
    "slay",
    "based",
    "be_like",
    "←",
    "⍳",
    "⍺",
    "∆",
    "ඞ",
    "é",
    "ß",
    "日本",
    "\u{301}",
    "\u{a0}",
    "\u{85}",
    "\u{2028}",
    "💀",
];

/// Pieces of all the languages in any order.
#[test]
fn random_texts() {
    alone!();
    let mut random = Random::new();
    let mut sum = [0; 5];
    for _ in 0..80_000 {
        let text: String = (0..random.below(30)).map(|_| BITS[random.below(BITS.len())]).collect();
        // More of CM, which has rules of its own.
        same(EXTENSIONS[random.below(EXTENSIONS.len())], &text, &mut sum);
        same("cm", &text, &mut sum);
        if random.below(8) == 0 {
            same(
                "cbl",
                &format!("{}{}{text}", &"001 20"[..random.below(7)], ["*", "/", "-"][random.below(3)]),
                &mut sum,
            );
        }
    }
    assert!(sum[Kind::Comment as usize] > 30_000 && sum.iter().all(|n| *n > 10_000), "{sum:?}");
}

/// Every character alone and in a word.
#[test]
fn every_character() {
    alone!();
    let mut sum = [0; 5];
    for extension in ["lean", "apl", "cbl", "cm"] {
        let mut text = String::new();
        for (i, c) in (0..=0x10FFFF).filter_map(char::from_u32).enumerate() {
            text.extend([c, ' ', 'a', c, '1', ' ']);
            if i % 50 == 0 {
                text.push('\n');
            }
        }
        same(extension, &text, &mut sum);
    }
}
