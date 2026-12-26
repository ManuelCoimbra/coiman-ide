//! How long Emmet takes in CM and in Rust, taken in turns: `cargo run --release -p coiman-core --example emmet_speed`.

use std::hint::black_box;
use std::time::Instant;

use coiman_cm::{EmmetSyntax, emmet_expand};
use coiman_core::editor::emmet::{self, Syntax};

const RUNS: usize = 5;

fn median(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

/// Microseconds for one call.
fn time(calls: usize, call: impl Fn()) -> f64 {
    let start = Instant::now();
    (0..calls).for_each(|_| call());
    start.elapsed().as_secs_f64() * 1e6 / calls as f64
}

/// What the program has in memory, in KB. 0 where it isn't known.
fn memory() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"));
    line.and_then(|l| l.trim().split(' ').next()?.parse().ok()).unwrap_or(0)
}

fn main() {
    let page = |lines: usize| "<div class=\"card\"><p>Some words, é and more.</p></div>\n".repeat(lines);
    let sheet = |lines: usize| "a { color: red; margin: 0 auto; }\n".repeat(lines) + "b {\n  ";
    let cases = [
        ("`p`, nothing before it", String::from("p"), Syntax::Html),
        ("`ul#nav>li.item$*5>a{Item $}`", String::from("ul#nav>li.item$*5>a{Item $}"), Syntax::Html),
        ("`table>tr*40>td*40`", String::from("table>tr*40>td*40"), Syntax::Html),
        ("`m10-20` in CSS", String::from("a { m10-20"), Syntax::Css),
        ("a word that is none", String::from("sentence"), Syntax::Html),
        ("`p` after 1,000 lines", page(1_000) + "p", Syntax::Html),
        ("`p` after 100,000 lines", page(100_000) + "p", Syntax::Html),
        ("`m10` after 100,000 lines of CSS", sheet(100_000) + "m10", Syntax::Css),
        ("`p` after a line of 1 MB", page(18_000).replace('\n', "") + "p", Syntax::Html),
    ];
    println!("| Microseconds | CM | Rust | CM / Rust |\n|---|---|---|---|");
    for (name, before, syntax) in &cases {
        let calls = (2_000_000 / (before.len() + 1_000)).max(3);
        let in_cm = if *syntax == Syntax::Css { EmmetSyntax::Css } else { EmmetSyntax::Html };
        let (mut cm, mut rust) = (Vec::new(), Vec::new());
        for _ in 0..RUNS {
            cm.push(time(calls, || drop(black_box(emmet_expand(black_box(before), in_cm, true)))));
            rust.push(time(calls, || drop(black_box(emmet::expand_in_rust(black_box(before), *syntax, true)))));
        }
        let (cm, rust) = (median(&mut cm), median(&mut rust));
        println!("| {name} | {cm:.1} | {rust:.1} | {:.1} |", cm / rust);
    }
    let before = memory();
    for _ in 0..300_000 {
        drop(black_box(emmet_expand("ul#nav>li.item$*5>a{Item $}", EmmetSyntax::Html, true)));
    }
    println!("\nMemory after 300,000 more calls: {} KB more", memory().saturating_sub(before));
}
