//! The same texts for the HTML help in CM and in Rust, `editor/auto_tags.rs` and `language/html_complete.rs` in
//! `crates/coiman-core/src`: both must give the same.

use coiman_core::editor::auto_tags::{self, TagMode, Typed};
use coiman_core::language::html_complete::{self, Flavor, Suggestions};

/// In CM. Not the functions of those files, which would hide a panic there: they go on in Rust.
mod cm {
    use super::*;

    pub fn matching_tag(mode: TagMode, text: &str, pos: usize) -> Option<[(usize, usize); 2]> {
        coiman_cm::html_matching_tag(mode.into(), text, pos).unwrap()
    }

    pub fn on_type(mode: TagMode, c: char, before: &str, after: &str, quotes: bool) -> Option<Typed> {
        let found = coiman_cm::html_on_type(mode.into(), c, before, after, quotes).unwrap();
        found.map(|(text, cursor)| Typed { text, cursor })
    }

    pub fn suggest(flavor: Flavor, before: &str) -> Option<Suggestions> {
        let found = coiman_cm::html_suggest(flavor == Flavor::Vue, before).unwrap();
        found.map(|found| Suggestions::try_from(found).unwrap())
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

    fn text(&mut self, most: usize) -> String {
        (0..self.below(most + 1)).map(|_| BITS[self.below(BITS.len())]).collect()
    }
}

/// An element with others in it, sometimes without its end, and the pieces of `BITS` between them.
fn element(random: &mut Random, deep: usize, out: &mut String) {
    const NAMES: [&str; 12] = ["div", "p", "DIV", "Card", "br", "script", "b", "a-b", "x:y", "İx", "Style", "img"];
    let name = NAMES[random.below(NAMES.len())];
    *out += &format!(
        "<{name}{}",
        ["", " ", " a=\"x>y\"", " b={x > y}", " on={() => {a <b}}", " c=\"a <b\"", " {", " c='", "\n d", "/"]
            [random.below(10)]
    );
    *out += [">", ">", ">", ">", "/>", ""][random.below(6)];
    for _ in 0..random.below(4) {
        if deep > 0 && random.below(2) == 0 { element(random, deep - 1, out) } else { *out += &random.text(2) }
    }
    if random.below(5) > 0 {
        *out += &format!("</{}>", if random.below(4) == 0 { name.to_uppercase() } else { name.to_owned() });
    }
}

/// How often there was something: partners, tags and quotes, suggestions.
#[derive(Debug, Default)]
struct Sum(usize, usize, usize);

const MODES: [TagMode; 4] = [TagMode::Off, TagMode::Html, TagMode::Xml, TagMode::Jsx];

/// Every mode, with the cursor after `at` characters, and after `at` and one of `<`, `>`.
fn same(text: &str, at: usize, sum: &mut Sum) {
    let chars: Vec<char> = text.chars().collect();
    let before: String = chars[..at].iter().collect();
    let after: String = chars[at..].iter().collect();
    for mode in MODES {
        let want = auto_tags::matching_tag_in_rust(mode, &chars, at);
        assert_eq!(cm::matching_tag(mode, text, at), want, "{mode:?} {at} {text:?}");
        // What the app calls doesn't read the text if it can tell at once.
        assert_eq!(auto_tags::matching_tag(mode, &chars, at), want, "{mode:?} {at} {text:?}");
        sum.0 += usize::from(want.is_some());
        for c in ['>', '/', '=', 'a'] {
            for quotes in [true, false] {
                let want = auto_tags::on_type_in_rust(mode, c, &before, &after, quotes);
                assert_eq!(cm::on_type(mode, c, &before, &after, quotes), want, "{mode:?} {c} {before:?} {after:?}");
                sum.1 += usize::from(want.is_some());
            }
        }
        assert_eq!(
            cm::matching_tag(mode, text, chars.len() + 1),
            auto_tags::matching_tag_in_rust(mode, &chars, chars.len() + 1)
        );
    }
    for flavor in [Flavor::Html, Flavor::Vue] {
        let want = html_complete::suggest_in_rust(flavor, &before);
        sum.2 += usize::from(want.is_some());
        assert_eq!(cm::suggest(flavor, &before), want, "{flavor:?} {before:?}");
    }
}

/// The Rust files, and every text in quotes of them at every place, so what their tests read.
#[test]
fn what_coiman_has() {
    alone!();
    let mut sum = Sum::default();
    for source in [include_str!("../src/editor/auto_tags.rs"), include_str!("../src/language/html_complete.rs")] {
        same(source, source.chars().count() / 2, &mut sum);
        for text in source.replace("\\\"", "\u{1}").split('"') {
            let text = text.replace("\\n", "\n").replace('\u{1}', "\"");
            for at in 0..=text.chars().count().min(80) {
                same(&text, at, &mut sum);
            }
        }
    }
}

/// Each element and each attribute.
#[test]
fn every_name() {
    alone!();
    let mut sum = Sum::default();
    let source = include_str!("../src/language/html_attributes.rs");
    let more = include_str!("../src/language/html_complete.rs");
    let names = |s: &'static str| s.split('"').filter(|n| !n.is_empty() && n.len() < 30 && !n.contains([' ', '\n']));
    for name in names(source).chain(names(more)) {
        for text in [
            format!("<{name} "),
            format!("<{} ", name.to_uppercase()),
            format!("<{name}"),
            format!("<div {name}=\""),
            format!("<input {name}='"),
            format!("<p {name} "),
        ] {
            same(&text, text.chars().count(), &mut sum);
        }
    }
    assert!(sum.2 > 2_000, "{sum:?}");
}

const BITS: [&str; 93] = [
    "<",
    "<",
    "<",
    "<",
    ">",
    ">",
    ">",
    "/",
    "/>",
    "</",
    "</",
    " ",
    " ",
    " ",
    "\n",
    "\t",
    "=",
    "=\"",
    "='",
    "\"",
    "\"",
    "'",
    "{",
    "}",
    "(",
    ")",
    "!",
    "?",
    "<!--",
    "-->",
    "<![CDATA[",
    "]]>",
    "<!doctype html>",
    "<?xml",
    "a",
    "b",
    "div",
    "div",
    "DIV",
    "p",
    "P",
    "br",
    "img",
    "input",
    "Card",
    "<div>",
    "</div>",
    "<p>",
    "</p>",
    "<b ",
    "<br>",
    "<script",
    "script",
    "</script>",
    "<SCRIPT>",
    "</Script",
    "<style>",
    "style",
    "</style>",
    "template",
    "class",
    "type",
    "rel",
    "href=\"x\"",
    "disabled",
    "v-if",
    ":",
    "@",
    ":sr",
    "@cl",
    "#",
    "-",
    "_",
    ".",
    "noopener ",
    "x > y",
    "a < b",
    "return ",
    "&&",
    "=>",
    "é",
    "日本",
    "ß",
    "İ",
    "K",
    "\u{a0}",
    "\u{2003}",
    "\u{301}",
    "٣",
    "0",
    "slot",
    "button type=\"",
    "<link rel=\"",
];

/// Pieces of markup in any order.
#[test]
fn random_texts() {
    alone!();
    let mut random = Random::new();
    let mut sum = Sum::default();
    for _ in 0..30_000 {
        let mut text = random.text(24);
        if random.below(2) == 0 {
            text.clear();
            element(&mut random, 3, &mut text);
        }
        // Half of the time in or at a name, where most happens.
        let chars: Vec<char> = text.chars().collect();
        let mut at = random.below(chars.len() + 1);
        while random.below(2) == 0 && at < chars.len() && chars[at] != '<' {
            at += 1;
        }
        let at = (at + random.below(3)).min(chars.len());
        same(&text, at, &mut sum);
    }
    assert!(sum.0 > 3_000 && sum.1 > 5_000 && sum.2 > 5_000, "{sum:?}");
}

/// What pieces in any order hardly ever make, at every place.
#[test]
fn rare_cases() {
    alone!();
    let mut sum = Sum::default();
    for text in [
        "<p><!--><p></p>--></p>",
        "<p>a</p/>",
        "<p a={\"} ><b></b>\"} >x</p>",
        "<p on={() => {a <b}} c",
        "f<b>(<p>a <b>c</b> {x}<",
        "<p a=\"x <b\" c",
        "x$<b><",
        "<p>{() => {}} <b",
        "<p a={\"} >\"} >x</p>",
        "<p a={'}' >x</p>",
        "<p>a</ p ><",
        "<div>a</\u{a0}div\t><",
        "<input type = \"te",
        "<input TYPE= 'te",
        "<a REL =\"no",
        // The sign for kelvin is a `k` in lower case, but not for HTML.
        "<lin\u{212a}>",
        "<lin\u{212a} rel=\"",
    ] {
        for at in 0..=text.chars().count() {
            same(text, at, &mut sum);
        }
    }
}

/// Thousands of elements in each other, and as many that are not closed.
#[test]
fn deep_and_long() {
    alone!();
    let mut sum = Sum::default();
    for (open, close) in [("<div>", "</div>"), ("<a b='", ""), ("<script>", "</script>"), ("<!--", "-->"), ("{<", "}")]
    {
        let text = open.repeat(3_000) + "x" + &close.repeat(3_000);
        for at in [2, 15_001, text.chars().count()] {
            same(&text, at.min(text.chars().count()), &mut sum);
        }
    }
}
