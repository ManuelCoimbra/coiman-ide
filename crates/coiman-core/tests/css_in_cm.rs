//! The same texts for the CSS in CM and in Rust, `crates/coiman-core/src/language/css.rs`: both must give the same.

use coiman_core::language::css::{self, Color};

/// In CM. Not the functions of `css`, which would hide a panic there: they go on in Rust.
mod cm {
    use coiman_core::language::css::{Color, FontList, FoundColor, Gamut};

    fn all(found: Vec<coiman_cm::CssFound>) -> Vec<FoundColor> {
        found.into_iter().map(FoundColor::from).collect()
    }

    pub fn colors(text: &str) -> Vec<FoundColor> {
        all(coiman_cm::css_colors(text).unwrap())
    }

    pub fn colors_for(extension: &str, text: &str) -> Vec<FoundColor> {
        all(coiman_cm::css_colors_for(extension, text).unwrap())
    }

    pub fn color_lines(text: &str) -> Vec<(usize, [u8; 4])> {
        coiman_cm::css_color_lines(text).unwrap()
    }

    pub fn color_at(text: &str, pos: usize) -> Option<FoundColor> {
        coiman_cm::css_color_at(text, pos).unwrap().map(FoundColor::from)
    }

    pub fn counterpart(text: &str, pos: usize) -> Option<Color> {
        coiman_cm::css_counterpart(text, pos).unwrap().map(Color::from)
    }

    pub fn specificity(selector: &str) -> (u32, u32, u32) {
        coiman_cm::css_specificity(selector).unwrap()
    }

    pub fn selector_at(text: &str, pos: usize) -> Option<String> {
        coiman_cm::css_selector(text, pos, false).unwrap()
    }

    pub fn selector_in_page(text: &str, pos: usize) -> Option<String> {
        coiman_cm::css_selector(text, pos, true).unwrap()
    }

    pub fn font_names(extension: &str, text: &str) -> Vec<(usize, usize, String)> {
        coiman_cm::css_font_names(extension, text).unwrap()
    }

    pub fn font_families_at(extension: &str, text: &str, pos: usize) -> Option<FontList> {
        let found = coiman_cm::css_families_at(extension, text, pos).unwrap();
        found.map(|(start, end, families)| FontList { start, end, families })
    }

    pub fn to_css(color: &Color) -> String {
        coiman_cm::css_write(color.into()).unwrap()
    }

    pub fn gamut(color: &Color) -> Gamut {
        [Gamut::Srgb, Gamut::DisplayP3, Gamut::Wider][coiman_cm::css_gamut(color.rgb).unwrap() as usize]
    }

    pub fn oklch(color: &Color) -> [f64; 3] {
        coiman_cm::css_oklch(color.rgb).unwrap()
    }

    pub fn from_oklch(lch: [f64; 3]) -> [f64; 3] {
        coiman_cm::css_from_oklch(lch).unwrap()
    }

    pub fn contrast(color: &Color, on: &Color) -> f64 {
        coiman_cm::css_contrast(color.rgb, color.alpha, on.rgb).unwrap()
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

    /// From `-spread` to `spread`, and now and then something odd.
    fn number(&mut self, spread: f64) -> f64 {
        const ODD: [f64; 12] = [0.0, -0.0, 1.0, 0.5, -1.0, 1e-300, 1e300, 0.0031308, 0.04045, 0.999, 0.00005, 1e-12];
        if self.below(12) == 0 {
            return ODD[self.below(ODD.len())];
        }
        (self.below(1 << 50) as f64 / (1_u64 << 49) as f64 - 1.0) * spread
    }
}

/// Every bit the same: `NaN` is `NaN`, and `-0` is not `0`. On Windows only nearly, because the math library
/// there has other last digits for a sine and a cosine at once, which Rust makes of two calls.
#[derive(Clone, Copy, Debug)]
struct Number(f64);

impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool {
        let near = || (self.0 - other.0).abs() <= 1e-9 * self.0.abs().max(1.0);
        self.0.to_bits() == other.0.to_bits() || (cfg!(windows) && near())
    }
}

fn bits(c: &Color) -> ([Number; 3], Number, css::Format) {
    (c.rgb.map(Number), Number(c.alpha), c.format)
}

fn same_colors(got: &[css::FoundColor], want: &[css::FoundColor], text: &str) {
    let all = |f: &[css::FoundColor]| f.iter().map(|f| (f.start, f.end, bits(&f.color))).collect::<Vec<_>>();
    assert_eq!(all(got), all(want), "{text:?}");
}

/// What a color becomes: text, bytes, other numbers.
fn same_color(c: &Color) {
    assert_eq!(cm::to_css(c), c.to_css_in_rust(), "{c:?}");
    assert_eq!(cm::gamut(c), c.gamut_in_rust(), "{c:?}");
    assert_eq!(cm::oklch(c).map(Number), c.oklch_in_rust().map(Number), "{c:?}");
}

const EXTENSIONS: [&str; 7] = ["css", "html", "tsx", "dart", "svg", "php", "md"];

/// How many colors and families there were.
fn same(text: &str, positions: &[usize]) -> (usize, usize) {
    let want = css::colors_in_rust(text);
    same_colors(&cm::colors(text), &want, text);
    want.iter().for_each(|f| same_color(&f.color));
    assert_eq!(cm::color_lines(text), css::color_lines_in_rust(text), "{text:?}");
    assert_eq!(cm::specificity(text), css::specificity_in_rust(text), "{text:?}");
    let (mut colors, mut fonts) = (0, 0);
    for extension in EXTENSIONS {
        let want = css::colors_for_in_rust(extension, text);
        same_colors(&cm::colors_for(extension, text), &want, text);
        colors += want.len();
        let want = css::font_names_in_rust(extension, text);
        assert_eq!(cm::font_names(extension, text), want, "{extension} {text:?}");
        fonts += want.len();
        for pos in positions {
            let (got, want) =
                (cm::font_families_at(extension, text, *pos), css::font_families_at_in_rust(extension, text, *pos));
            assert_eq!(got, want, "{extension} {pos} {text:?}");
        }
    }
    for pos in positions {
        let at = |f: Option<css::FoundColor>| f.into_iter().collect::<Vec<_>>();
        same_colors(&at(cm::color_at(text, *pos)), &at(css::color_at_in_rust(text, *pos)), text);
        let (got, want) = (cm::counterpart(text, *pos), css::counterpart_in_rust(text, *pos));
        assert_eq!(got.as_ref().map(bits), want.as_ref().map(bits), "{pos} {text:?}");
        assert_eq!(cm::selector_at(text, *pos), css::selector_at_in_rust(text, *pos), "{pos} {text:?}");
        assert_eq!(cm::selector_in_page(text, *pos), css::selector_in_page_in_rust(text, *pos), "{pos} {text:?}");
    }
    (colors, fonts)
}

/// The Rust file itself, and every text in quotes of it, so what its tests read. And every color with a name.
#[test]
fn what_coiman_has() {
    alone!();
    let source = include_str!("../src/language/css.rs");
    same(source, &[0, 1_000, 40_000]);
    for text in source.replace("\\\"", "\u{1}").split('"') {
        let text = text.replace("\\n", "\n").replace("\\\\", "\\").replace('\u{1}', "\"");
        let all: Vec<usize> = (0..=text.chars().count().min(200)).collect();
        same(&text, &all);
        for name in text.split(' ').filter(|_| text.len() > 1_000) {
            same(&format!("a {{ color: {name} }}"), &[]);
        }
    }
}

const BITS: [&str; 125] = [
    "😀",
    "👍🏽 ",
    "\u{85}",
    "math ",
    ".5em ",
    "1px / 2 ",
    "fill=\" ",
    "\u{a0}Red ",
    "/a ",
    "a",
    "b",
    " ",
    " ",
    " ",
    "\n",
    "\t",
    "\r\n",
    "{",
    "{",
    "}",
    "}",
    ";",
    ";",
    ":",
    ":",
    ",",
    ",",
    "(",
    ")",
    ")",
    "[",
    "]",
    "\"",
    "\"",
    "'",
    "'",
    "`",
    "/",
    "/*",
    "*/",
    "//",
    "\\",
    "#",
    ".",
    "&",
    "@",
    "$",
    "--",
    "-",
    "_",
    "=",
    "%",
    "0",
    "1",
    "50",
    "255",
    "0.5",
    ".5",
    "1e3",
    "-3",
    "+7",
    "none",
    "inf",
    "nan",
    "deg",
    "turn",
    "rad",
    "grad",
    "#fff",
    "#1234",
    "#aBcDeF",
    "#12345678",
    "rgb(",
    "rgba(",
    "hsl(",
    "hsla(",
    "hwb(",
    "lab(",
    "lch(",
    "oklab(",
    "oklch(",
    "color(",
    "display-p3 ",
    "srgb ",
    "red",
    "Tan",
    "tomato",
    "color:",
    "background: ",
    "border: ",
    "font:",
    "font-family:",
    "--font-x:",
    "$font: ",
    "12px",
    "/1.5",
    "2em ",
    "Inter",
    "Segoe UI",
    "serif",
    "!important",
    "var(",
    "url(",
    "<style>",
    "</style>",
    "<STYLE a>",
    "style=\"",
    "style='",
    "fill=\"",
    "fontFamily: ",
    "Color(0x",
    "FF12aB34",
    ":is(",
    ":not(",
    ":nth-child(",
    " of ",
    "::",
    "before",
    "é",
    "日本",
    "٣",
    "\u{a0}",
    "\u{2003}",
    "İ",
    "ß",
];

/// What pieces in any order hardly ever make.
#[test]
fn rare_cases() {
    alone!();
    for text in [
        "<p fill=\" red \">",
        "<p fill='\u{a0}Tan'>",
        "p { font: math Inter, x }",
        "p { font: 1px / 2 Inter }",
        "p { font: 1px /1 /2 Inter }",
    ] {
        let all: Vec<usize> = (0..=text.chars().count()).collect();
        let found = same(text, &all);
        assert!(found.0 + found.1 > 0, "{text:?} {found:?}");
    }
}

const START: [&str; 9] = [
    "",
    "",
    "a { color:",
    "a { font-family:",
    "a { --font-a:",
    "a { font: 1px ",
    "<p style=\"font-family:",
    "<style>a { background: red; font-family:",
    "fontFamily: '",
];

/// Pieces of style sheets, pages and code in any order.
#[test]
fn random_texts() {
    alone!();
    let mut random = Random::new();
    let mut sum = (0, 0);
    for _ in 0..25_000 {
        let mut text = START[random.below(START.len())].to_owned();
        text += &random.text(&BITS, 24);
        let n = text.chars().count() + 1;
        let (colors, fonts) = same(&text, &[random.below(n), random.below(n)]);
        sum = (sum.0 + colors, sum.1 + fonts);
    }
    assert!(sum.0 > 10_000 && sum.1 > 5_000, "{sum:?}");
}

/// Functions with numbers that can be read, in every way of writing them.
#[test]
fn random_functions() {
    alone!();
    const NAMES: [&str; 12] = [
        "rgb(",
        "rgba(",
        "hsl(",
        "HSLA(",
        "hwb(",
        "lab(",
        "lch(",
        "oklab(",
        "oklch(",
        "color(display-p3 ",
        "color(srgb ",
        "color(rec2020 ",
    ];
    const UNITS: [&str; 6] = ["", "%", "deg", "turn", "rad", "grad"];
    const BETWEEN: [&str; 5] = [" ", ", ", ",", "\n", " / "];
    let mut random = Random::new();
    let mut found = 0;
    for _ in 0..60_000 {
        let mut text = NAMES[random.below(NAMES.len())].to_owned();
        let between = BETWEEN[random.below(BETWEEN.len())];
        for i in 0..3 + random.below(2) {
            text += if i == 0 { "" } else { between };
            let spread = [1.0, 10.0, 300.0][random.below(3)];
            let number = random.number(spread);
            text += &match random.below(4) {
                0 => ["none", "NONE", "0", "100"][random.below(4)].to_owned(),
                1 => format!("{number:.0}"),
                2 => format!("{number:.3}"),
                _ => format!("{number}"),
            };
            // Units of angles mostly where one can be.
            let hue = (i == 0 && text.starts_with(['h', 'H'])) || (i == 2 && text.contains("lch("));
            let units = if hue || random.below(20) == 0 { UNITS.len() } else { 2 };
            text += UNITS[random.below(units)];
        }
        text.push(')');
        let want = css::colors_in_rust(&text);
        same_colors(&cm::colors(&text), &want, &text);
        want.iter().for_each(|f| same_color(&f.color));
        found += want.len();
    }
    assert!(found > 15_000, "{found}");
}

/// Colors of any numbers in every format.
#[test]
fn random_numbers() {
    alone!();
    let mut random = Random::new();
    for i in 0..200_000 {
        let spread = [0.5, 1.0, 1.5, 100.0][random.below(4)];
        let mut color = || Color {
            rgb: [random.number(spread), random.number(spread), random.number(spread)],
            alpha: random.number(1.0).abs(),
            format: css::FORMATS[i % css::FORMATS.len()],
        };
        let (one, other) = (color(), color());
        same_color(&one);
        let (got, want) = (cm::contrast(&one, &other), one.contrast_in_rust(&other));
        assert_eq!(Number(got), Number(want), "{one:?} {other:?}");
        let lch = [one.rgb[0], one.rgb[1], one.rgb[2] * 360.0];
        let want = Color::from_oklch_in_rust(lch, 1.0, css::Format::Hex).rgb;
        assert_eq!(cm::from_oklch(lch).map(Number), want.map(Number), "{lch:?}");
    }
}

/// Selectors and parentheses inside each other up to and past the limit, and long ones.
#[test]
fn deep_and_long() {
    alone!();
    for n in [98, 99, 100, 101, 1_000] {
        for (open, inside, close) in [
            (":is(", ".a", ")"),
            (":is(#b,", "p", ")"),
            (":nth-child(2 of ", "p", ")"),
            ("rgb(", "#fff", ")"),
            ("<style>", "a{color:red}", "</style>"),
        ] {
            same(&(open.repeat(n) + inside + &close.repeat(n)), &[n]);
            same(&open.repeat(n), &[n]);
        }
    }
    same(&"a { color: red; font: 1px x, y }\n".repeat(2_000), &[30_000]);
}
