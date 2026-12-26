//! How long CSS takes in CM and in Rust, taken in turns: `cargo run --release --bin bench`.

use std::hint::black_box;
use std::time::Instant;

use cm_css_compare as cm;
use coiman_core::language::css;

const RUNS: usize = 7;

/// Milliseconds for one call, the median of the runs. Short ones are repeated in each run.
fn time<T>(mut call: impl FnMut() -> T) -> f64 {
    let start = Instant::now();
    drop(call());
    let many = (0.01 / start.elapsed().as_secs_f64()).clamp(1.0, 10_000.0) as u32;
    let mut times: Vec<f64> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..many {
                black_box(call());
            }
            start.elapsed().as_secs_f64() * 1e3 / f64::from(many)
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[RUNS / 2]
}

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

fn main() {
    let show = |name: &str, cm: f64, rust: f64| println!("| {name} | {cm:.4} | {rust:.4} | {:.1} |", cm / rust);
    println!("| Milliseconds | CM | Rust | CM / Rust |\n|---|---|---|---|");
    let long = RULE.repeat(1_000);
    let middle = long.len() / 2 + 60;
    let page = format!("<html><style>\n{long}</style><p style=\"color: red\">x</p></html>");
    let code = "const s = { color: \"#a0b1c2\", fontFamily: 'Inter, serif', n: width + 12 };\n".repeat(4_000);
    show("Colors of one rule", time(|| cm::colors(RULE)), time(|| css::colors(RULE)));
    show("Colors of 9,000 lines", time(|| cm::colors(&long)), time(|| css::colors(&long)));
    show("Colors of a page with them", time(|| cm::colors_for("html", &page)), time(|| css::colors_for("html", &page)));
    show("Colors of 4,000 lines of code", time(|| cm::colors_for("ts", &code)), time(|| css::colors_for("ts", &code)));
    show("Families of 9,000 lines", time(|| cm::font_names("css", &long)), time(|| css::font_names("css", &long)));
    show(
        "The selector in 9,000 lines",
        time(|| cm::selector_at(&long, middle)),
        time(|| css::selector_at(&long, middle)),
    );
    let selector = "#main .card > .title:not(.small, #x):nth-child(2n + 1 of .a):hover::before";
    show("How specific a selector is", time(|| cm::specificity(selector)), time(|| css::specificity(selector)));
    let color = css::colors("oklch(0.7 0.1 200)")[0].color;
    show("Write an `oklch` color", time(|| cm::to_css(&color)), time(|| color.to_css()));
}
