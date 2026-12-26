//! How long the help for HTML takes in CM and in Rust, taken in turns:
//! `cargo run --release -p coiman-core --example html_speed`.

use std::hint::black_box;
use std::time::Instant;

use coiman_cm::HtmlMode;
use coiman_core::editor::auto_tags::{self, TagMode};
use coiman_core::language::html_complete::{self, Flavor};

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

const PART: &str =
    "  <li class=\"item {active}\"><a href=\"/a?b=1&c=2\" title=\"a > b\">One</a> &amp; <img src=\"x.png\"><br></li>\n";

fn main() {
    let show = |name: &str, cm: f64, rust: f64| println!("| {name} | {cm:.4} | {rust:.4} | {:.1} |", cm / rust);
    println!("| Milliseconds | CM | Rust | CM / Rust |\n|---|---|---|---|");
    let small = format!("<ul>\n{}</ul>\n", PART.repeat(10));
    let large = format!("<ul>\n{}</ul>\n", PART.repeat(10_000));
    let chars = |text: &str| text.chars().collect::<Vec<char>>();
    // Coiman gives characters to its own, and would have to make a text of them for CM: that is a part of the time here.
    let (few, many) = (chars(&small), chars(&large));
    let text = |chars: &[char]| chars.iter().collect::<String>();
    show(
        "The partner of a tag, 12 lines",
        time(|| coiman_cm::html_matching_tag(HtmlMode::Html, &text(&few), 2)),
        time(|| auto_tags::matching_tag_in_rust(TagMode::Html, &few, 2)),
    );
    show(
        "The partner of a tag, 10,000 lines",
        time(|| coiman_cm::html_matching_tag(HtmlMode::Html, &text(&many), 2)),
        time(|| auto_tags::matching_tag_in_rust(TagMode::Html, &many, 2)),
    );
    show(
        "The same, the cursor in no tag",
        time(|| auto_tags::matching_tag(TagMode::Html, &many, 16)),
        time(|| auto_tags::matching_tag_in_rust(TagMode::Html, &many, 16)),
    );
    let middle = large.find("<a ").unwrap() + 1;
    show(
        "The partner of a tag on the first line",
        time(|| coiman_cm::html_matching_tag(HtmlMode::Html, &text(&many), middle)),
        time(|| auto_tags::matching_tag_in_rust(TagMode::Html, &many, middle)),
    );
    // As much as the app looks at.
    let before = format!("{}<", &large[..65_535]);
    show(
        "`</` after 64 KB",
        time(|| coiman_cm::html_on_type(HtmlMode::Html, '/', &before, "", true)),
        time(|| auto_tags::on_type_in_rust(TagMode::Html, '/', &before, "", true)),
    );
    let before = large[..large.len() - 6].to_owned() + "<";
    show(
        "`</` after 10,000 lines",
        time(|| coiman_cm::html_on_type(HtmlMode::Html, '/', &before, "", true)),
        time(|| auto_tags::on_type_in_rust(TagMode::Html, '/', &before, "", true)),
    );
    let before = small.clone() + "<input type=\"text\" na";
    show(
        "Suggest attributes",
        time(|| coiman_cm::html_suggest(true, &before)),
        time(|| html_complete::suggest_in_rust(Flavor::Vue, &before)),
    );
    let before = small.clone() + "<input type=\"te";
    show(
        "Suggest values",
        time(|| coiman_cm::html_suggest(true, &before)),
        time(|| html_complete::suggest_in_rust(Flavor::Vue, &before)),
    );
}
