//! Math written in TeX (`$…$` in Markdown), laid out as KaTeX does by RaTeX and given as an SVG
//! picture whose letters are outlines, so nothing else is needed to draw it. Nothing in a
//! formula can read a file, reach the network or run: it is layout only, with limits on size.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write;

use ratex_layout::{LayoutOptions, layout, to_display_list, validate_layout};
use ratex_types::color::Color;
use ratex_types::display_item::DisplayItem;
use ratex_types::math_style::MathStyle;
use ratex_types::path_command::PathCommand;

/// Longer TeX than this isn't laid out.
const MAX_BYTES: usize = 8 * 1024;
/// Room around the formula, for strokes and letters that reach past their box.
const PAD: f64 = 2.0;
/// A formula larger than this (in points a side) isn't drawn.
const MAX_SIDE: f64 = 8192.0;

/// A formula laid out. Sizes are in points and take in the room left around it.
#[derive(Clone, Debug)]
pub struct Formula {
    pub svg: String,
    pub width: f32,
    /// How far it reaches above the line it's written on, and below.
    pub above: f32,
    pub below: f32,
}

/// Lays out TeX at `size` points per em in a color. A command that isn't known shows as it's
/// written; what can't be read at all is an error that says why.
pub fn formula(tex: &str, display: bool, size: f32, color: [u8; 3]) -> Result<Formula, String> {
    if tex.len() > MAX_BYTES {
        return Err(crate::t!("too long to draw").to_owned());
    }
    let (tex, nodes) = read(tex)?;
    if nodes.is_empty() {
        return Err(if tex.trim().is_empty() { "empty" } else { "nothing to draw" }.to_owned());
    }
    let [r, g, b] = color.map(|c| f32::from(c) / 255.0);
    let options = LayoutOptions {
        style: if display { MathStyle::Display } else { MathStyle::Text },
        color: Color::rgb(r, g, b),
        ..LayoutOptions::default()
    };
    let root = layout(&nodes, &options);
    validate_layout(&root).map_err(|e| e.to_string())?;
    let list = to_display_list(&root);
    let em = f64::from(size);
    let (width, height) = (list.width * em + 2.0 * PAD, (list.height + list.depth) * em + 2.0 * PAD);
    if !(width > 0.0 && height > 0.0 && width < MAX_SIDE && height < MAX_SIDE) {
        return Err(crate::t!("too large to draw").to_owned());
    }
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width:.3}" height="{height:.3}" viewBox="0 0 {width:.3} {height:.3}">"#
    );
    let mut fonts = Fonts::default();
    for item in &list.items {
        draw(&mut svg, item, em, &mut fonts);
    }
    svg.push_str("</svg>");
    let above = list.height * em + PAD;
    Ok(Formula { svg, width: width as f32, above: above as f32, below: (height - above) as f32 })
}

/// Reads TeX, writing out commands that aren't known as their own names.
fn read(tex: &str) -> Result<(String, Vec<ratex_parser::ParseNode>), String> {
    let mut tex = tex.to_owned();
    for _ in 0..32 {
        let why = match ratex_parser::parse(&tex) {
            Ok(nodes) => return Ok((tex, nodes)),
            Err(e) => e.to_string(),
        };
        let shown = why
            .split_once("Undefined control sequence: ")
            .and_then(|(_, rest)| rest.split_whitespace().next())
            .and_then(|name| as_written(&tex, name));
        match shown {
            Some(changed) if changed.len() <= MAX_BYTES * 4 => tex = changed,
            _ => return Err(why),
        }
    }
    Err(crate::t!("too many commands that aren't known").to_owned())
}

/// `tex` with each `\name` as text that reads `\name`.
fn as_written(tex: &str, name: &str) -> Option<String> {
    let letters = name.strip_prefix('\\').filter(|l| !l.is_empty())?;
    let word = letters.chars().all(|c| c.is_ascii_alphabetic());
    // `\@x` and the like can't be written inside \texttt.
    let safe: String = letters.chars().filter(|c| c.is_alphanumeric()).collect();
    let new = format!(r"{{\texttt{{\textbackslash {safe}}}}}");
    let (mut out, mut rest, mut found) = (String::new(), tex, false);
    while let Some(at) = rest.find(name) {
        let after = &rest[at + name.len()..];
        let whole = !word || !after.starts_with(|c: char| c.is_ascii_alphabetic());
        // `\\name` is a line break and a word.
        let escaped = rest[..at].chars().rev().take_while(|c| *c == '\\').count() % 2 == 1;
        out.push_str(&rest[..at]);
        if whole && !escaped {
            out.push_str(&new);
            found = true;
        } else {
            out.push_str(name);
        }
        rest = after;
    }
    out.push_str(rest);
    found.then_some(out)
}

/// KaTeX's font files, as they're needed.
#[derive(Default)]
struct Fonts(HashMap<String, Option<Cow<'static, [u8]>>>);

impl Fonts {
    fn get(&mut self, font: &str) -> Option<&[u8]> {
        if !self.0.contains_key(font) {
            let data = ratex_katex_fonts::ttf_bytes(&format!("KaTeX_{font}.ttf"));
            self.0.insert(font.to_owned(), data);
        }
        self.0.get(font)?.as_deref()
    }
}

/// A letter's outline as an SVG path: its origin, and points per font unit.
struct Outline<'a> {
    out: &'a mut String,
    x: f64,
    y: f64,
    scale: f64,
}

impl Outline<'_> {
    fn point(&mut self, x: f32, y: f32) {
        let (x, y) = (self.x + f64::from(x) * self.scale, self.y - f64::from(y) * self.scale);
        let _ = write!(self.out, "{x:.3} {y:.3} ");
    }
}

impl ttf_parser::OutlineBuilder for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.out.push('M');
        self.point(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.out.push('L');
        self.point(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.out.push('Q');
        self.point(x1, y1);
        self.point(x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.out.push('C');
        self.point(x1, y1);
        self.point(x2, y2);
        self.point(x, y);
    }
    fn close(&mut self) {
        self.out.push('Z');
    }
}

/// `fill="…"` (or `stroke`) with its opacity.
fn paint(what: &str, color: &Color) -> String {
    let [r, g, b] = [color.r, color.g, color.b].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    let opaque = if color.a.is_finite() { color.a.clamp(0.0, 1.0) } else { 1.0 };
    format!(r##"{what}="#{r:02x}{g:02x}{b:02x}" {what}-opacity="{opaque:.3}""##)
}

fn draw(svg: &mut String, item: &DisplayItem, em: f64, fonts: &mut Fonts) {
    let at = |v: f64| v * em + PAD;
    match item {
        DisplayItem::GlyphPath { x, y, scale, font, char_code, color } => {
            let Some(letter) = char::from_u32(*char_code) else { return };
            let (x, y, size) = (at(*x), at(*y), scale * em);
            let outlined = fonts.get(font).and_then(|data| {
                let face = ttf_parser::Face::parse(data, 0).ok()?;
                let glyph = face.glyph_index(letter)?;
                let mut path = String::new();
                let scale = size / f64::from(face.units_per_em());
                let outline = Outline { out: &mut path, x, y, scale };
                // A space has no outline, and nothing to draw.
                face.outline_glyph(glyph, &mut { outline });
                Some(path)
            });
            match outlined {
                Some(path) if path.is_empty() => {}
                Some(path) => {
                    let _ = write!(svg, r#"<path d="{path}" {}/>"#, paint("fill", color));
                }
                // A letter KaTeX's fonts lack (in \text): the system's.
                None => {
                    let letter = match letter {
                        '&' => "&amp;".to_owned(),
                        '<' => "&lt;".to_owned(),
                        c if c.is_control() => return,
                        c => c.to_string(),
                    };
                    let _ = write!(
                        svg,
                        r#"<text x="{x:.3}" y="{y:.3}" font-family="sans-serif" font-size="{size:.3}" {}>{letter}</text>"#,
                        paint("fill", color)
                    );
                }
            }
        }
        DisplayItem::Line { x, y, width, thickness, color, dashed } => {
            // Never thinner than can be seen.
            let thick = (thickness * em).max(0.6);
            let dash = if *dashed { format!(r#" stroke-dasharray="{:.3}""#, 0.1 * em) } else { String::new() };
            let _ = write!(
                svg,
                r#"<path d="M{:.3} {:.3}H{:.3}" fill="none" stroke-width="{thick:.3}" {}{dash}/>"#,
                at(*x),
                at(*y),
                at(x + width),
                paint("stroke", color)
            );
        }
        DisplayItem::Rect { x, y, width, height, color } => {
            let _ = write!(
                svg,
                r#"<rect x="{:.3}" y="{:.3}" width="{:.3}" height="{:.3}" {}/>"#,
                at(*x),
                at(*y),
                (width * em).max(0.0),
                (height * em).max(0.0),
                paint("fill", color)
            );
        }
        DisplayItem::Path { x, y, commands, fill, color } => {
            let (px, py) = (|v: &f64| at(x + v), |v: &f64| at(y + v));
            let mut path = String::new();
            for command in commands {
                let _ = match command {
                    PathCommand::MoveTo { x, y } => write!(path, "M{:.3} {:.3}", px(x), py(y)),
                    PathCommand::LineTo { x, y } => write!(path, "L{:.3} {:.3}", px(x), py(y)),
                    PathCommand::CubicTo { x1, y1, x2, y2, x, y } => write!(
                        path,
                        "C{:.3} {:.3} {:.3} {:.3} {:.3} {:.3}",
                        px(x1),
                        py(y1),
                        px(x2),
                        py(y2),
                        px(x),
                        py(y)
                    ),
                    PathCommand::QuadTo { x1, y1, x, y } => {
                        write!(path, "Q{:.3} {:.3} {:.3} {:.3}", px(x1), py(y1), px(x), py(y))
                    }
                    PathCommand::Close => write!(path, "Z"),
                };
            }
            let paint = if *fill {
                paint("fill", color)
            } else {
                format!(r#"fill="none" stroke-width="{:.3}" {}"#, 0.04 * em, paint("stroke", color))
            };
            let _ = write!(svg, r#"<path d="{path}" {paint}/>"#);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(tex: &str) -> Formula {
        formula(tex, true, 16.0, [1, 2, 3]).unwrap_or_else(|e| panic!("{tex}: {e}"))
    }

    #[test]
    fn markdown_math_is_laid_out() {
        for tex in [
            r"\frac{a+b}{c}",
            r"\sqrt[3]{x^2+1}",
            r"x_i^2 + \alpha\beta\Gamma",
            r"\sum_{n=1}^{\infty}\frac1{n^2}=\frac{\pi^2}{6}",
            r"\int_0^1 f(x)\,dx",
            r"\begin{pmatrix}a&b\\c&d\end{pmatrix}",
            r"\begin{cases}1&x>0\\0&\text{otherwise}\end{cases}",
            r"\begin{aligned}a&=b\\&=c\end{aligned}",
            r"\left(\frac{1}{2}\right)\le\infty\in\mathbb{R}\to\forall\vec{v}\hat{x}\overline{ab}",
        ] {
            let f = drawn(tex);
            assert!(f.svg.contains("<path"), "{tex}");
            assert!(f.width > 8.0 && f.above > 4.0 && f.below >= 2.0, "{tex}: {f:?}");
            assert!(f.svg.contains("#010203"), "{tex}");
        }
        // A fraction is taller than a letter, and reaches below the line.
        let (letter, fraction) = (drawn("x"), drawn(r"\frac{x}{y}"));
        assert!(fraction.above > letter.above && fraction.below > letter.below);
        // A matrix has its rows one above the other.
        let (one, two) = (drawn(r"\begin{pmatrix}a&b\end{pmatrix}"), drawn(r"\begin{pmatrix}a&b\\c&d\end{pmatrix}"));
        assert!(two.above + two.below > one.above + one.below + 8.0);
        assert!((two.width - one.width).abs() < 12.0, "{} {}", two.width, one.width);
        // Inside a line, sums are smaller than on their own.
        let sum = r"\sum_{i=1}^n i";
        let small = formula(sum, false, 16.0, [0; 3]).unwrap();
        assert!(small.above + small.below < drawn(sum).above + drawn(sum).below);
    }

    #[test]
    fn commands_not_known_show_as_written() {
        let f = drawn(r"a + \nosuchthing{b} + \nosuch^2");
        let plain = drawn("a + b");
        assert!(f.width > plain.width * 2.0, "{f:?}");
        assert_eq!(as_written(r"\foo\foobar\\foo", r"\foo").unwrap(), r"{\texttt{\textbackslash foo}}\foobar\\foo");
        assert!(formula(r"\frac{a", true, 16.0, [0; 3]).is_err());
        assert!(formula("", true, 16.0, [0; 3]).is_err());
    }

    #[test]
    fn hostile_math_ends() {
        let deep = "{".repeat(3000) + &"}".repeat(3000);
        let doubling = r"\def\a{xxxxxxxxxx}\def\b{\a\a\a\a\a\a\a\a\a\a}\def\c{\b\b\b\b\b\b\b\b\b\b}\def\d{\c\c\c\c\c\c\c\c\c\c}\d\d\d\d\d\d\d\d\d\d\d\d\d";
        for tex in [
            deep.as_str(),
            doubling,
            r"\def\a{\a\a}\a",
            r"\rule{99999em}{99999em}",
            r"\hspace{-9999999em}x",
            "x".repeat(MAX_BYTES + 1).as_str(),
            r"\includegraphics{\\host\share\a.png}",
            r"\href{javascript:alert(1)}{x}",
            r"\text{<&>日本}",
        ] {
            let _ = formula(tex, true, 16.0, [0; 3]);
        }
        // Whatever it draws names nothing outside itself.
        for tex in [r"\includegraphics{a.png}", r"\href{http://x}{y}", r"\url{http://x}"] {
            if let Ok(f) = formula(tex, true, 16.0, [0; 3]) {
                assert!(!f.svg.contains("href") && !f.svg.contains("<image"), "{}", f.svg);
            }
        }
    }
}
