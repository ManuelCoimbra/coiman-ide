//! How long reading CSS takes in CM and in Rust, taken in turns: `cargo run --release -p coiman-core --example css_speed`.

use std::hint::black_box;
use std::time::Instant;

use coiman_core::language::css;

const RUNS: usize = 9;

const RULE: &str = "/* A card of the list */
.card > .title:not(.small), #main .card:hover::before {
  color: tomato;
  background: rgb(20 30 40 / 0.5) url(card.png);
  border: 1px solid #a0b1c2;
  font-family: \"Segoe UI\", Roboto, sans-serif;
  box-shadow: 0 1px 2px oklch(0.7 0.1 200);
  margin: 0 auto calc(1rem + 2px);
}
";

fn median(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

/// Microseconds for one call.
fn time(calls: usize, call: &dyn Fn()) -> f64 {
    let start = Instant::now();
    (0..calls).for_each(|_| call());
    start.elapsed().as_secs_f64() * 1e6 / calls as f64
}

fn row(name: &str, bytes: usize, in_cm: &dyn Fn(), in_rust: &dyn Fn()) {
    let calls = (2_000_000 / (bytes * 10 + 1_000)).max(3);
    let (mut cm, mut rust) = (Vec::new(), Vec::new());
    for _ in 0..RUNS {
        cm.push(time(calls, in_cm));
        rust.push(time(calls, in_rust));
    }
    let (cm, rust) = (median(&mut cm), median(&mut rust));
    println!("| {name} | {cm:.1} | {rust:.1} | {:.1} |", cm / rust);
}

/// Both ways to call a function with these arguments, neither hiding a failure.
macro_rules! both {
    ($name:expr, $bytes:expr, $cm:ident($($a:expr),*), $rust:ident($($b:expr),*)) => {
        row(
            $name,
            $bytes,
            &|| _ = black_box(coiman_cm::$cm($(black_box($a)),*).expect("CM failed")),
            &|| _ = black_box(css::$rust($(black_box($b)),*)),
        )
    };
}

fn main() {
    let sheet = RULE.repeat(1_000);
    let accents = sheet.replace("A card", "Eine Übersicht");
    let page = format!(
        "<html><style>\n{sheet}</style><body>{}</body>",
        "<p style=\"color: red\">Some words</p>\n".repeat(1_000)
    );
    let code = "const s = { color: \"#a0b1c2\", fontFamily: 'Inter, serif', n: width + 12 };\n".repeat(4_000);
    let plain = "fn plain(first: Int, second: String) -> Bool { first > 12 && second.is_empty() }\n".repeat(4_000);
    let middle = sheet.len() / 2;
    println!("| Microseconds | CM | Rust | CM / Rust |\n|---|---|---|---|");
    println!("| **For every change of the text** | | | |");
    both!("colors of a rule", RULE.len(), css_colors_for("css", RULE), colors_for_in_rust("css", RULE));
    both!(
        "colors of 9,000 lines of CSS",
        sheet.len(),
        css_colors_for("css", &sheet),
        colors_for_in_rust("css", &sheet)
    );
    both!("the same with accents", sheet.len(), css_colors_for("css", &accents), colors_for_in_rust("css", &accents));
    both!("colors of a page with them", page.len(), css_colors_for("html", &page), colors_for_in_rust("html", &page));
    both!(
        "colors of 4,000 lines of TypeScript",
        code.len(),
        css_colors_for("ts", &code),
        colors_for_in_rust("ts", &code)
    );
    both!("colors of 4,000 lines of Rust", plain.len(), css_colors_for("rs", &plain), colors_for_in_rust("rs", &plain));
    both!("colors beside 9,000 lines of CSS", sheet.len(), css_color_lines(&sheet), color_lines_in_rust(&sheet));
    both!("fonts of 9,000 lines of CSS", sheet.len(), css_font_names("css", &sheet), font_names_in_rust("css", &sheet));
    both!("fonts of a page with them", page.len(), css_font_names("html", &page), font_names_in_rust("html", &page));
    both!(
        "fonts of 4,000 lines of TypeScript",
        code.len(),
        css_font_names("ts", &code),
        font_names_in_rust("ts", &code)
    );
    both!("fonts of 4,000 lines of Rust", plain.len(), css_font_names("rs", &plain), font_names_in_rust("rs", &plain));
    println!("| **When the pointer rests, or for a command** | | | |");
    both!(
        "color at a place in 9,000 lines",
        sheet.len(),
        css_color_at(&sheet, middle),
        color_at_in_rust(&sheet, middle)
    );
    both!("the color against it", sheet.len(), css_counterpart(&sheet, middle), counterpart_in_rust(&sheet, middle));
    both!("selector there", sheet.len(), css_selector(&sheet, middle, false), selector_at_in_rust(&sheet, middle));
    both!(
        "fonts there",
        sheet.len(),
        css_families_at("css", &sheet, middle),
        font_families_at_in_rust("css", &sheet, middle)
    );
    let selector = "#main .card:not(.small, a > b)::before";
    both!("how specific a selector is", selector.len(), css_specificity(selector), specificity_in_rust(selector));
    both!("colors of a completion", 7, css_colors("#a0b1c2"), colors_in_rust("#a0b1c2"));
}
