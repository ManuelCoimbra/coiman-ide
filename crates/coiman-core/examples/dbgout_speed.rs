//! How long the output of `dbg!` takes in CM and in Rust, taken in turns:
//! `cargo run --release -p coiman-core --example dbgout_speed`.

use std::hint::black_box;
use std::time::Instant;

use coiman_core::launch::dbgout;

const RUNS: usize = 7;

/// Milliseconds for one call, the median of the runs. The first call is not counted.
fn time<T>(mut call: impl FnMut() -> T) -> f64 {
    drop(call());
    let mut times: Vec<f64> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            black_box(call());
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[RUNS / 2]
}

fn values(mut feed: impl FnMut(&str), text: &str) {
    text.lines().for_each(&mut feed);
}

fn main() {
    let show = |name: &str, cm: f64, rust: f64| println!("| {name} | {cm:.3} | {rust:.3} | {:.1} |", cm / rust);
    println!("| Milliseconds | CM | Rust | CM / Rust |\n|---|---|---|---|");
    let printed = "[src/main.rs:3:5] x = Foo {\n    a: 1,\n    b: \"two\",\n}\nother output\n[src/main.rs:4:5] y = 2\n"
        .repeat(2_000);
    // As the app calls it, with the lines kept for Rust.
    let in_cm = time(|| {
        let mut p = dbgout::Parser::default();
        values(|l| p.feed(l), &printed);
        p.finish()
    });
    let in_rust = time(|| {
        let mut p = dbgout::RustParser::default();
        values(|l| p.feed(l), &printed);
        p.finish()
    });
    let log = "   Compiling something v1.0.0\n".repeat(12_000);
    let log_in_cm = time(|| {
        let mut p = dbgout::Parser::default();
        values(|l| p.feed(l), &log);
        p.finish()
    });
    let log_in_rust = time(|| {
        let mut p = dbgout::RustParser::default();
        values(|l| p.feed(l), &log);
        p.finish()
    });
    show("12,000 lines without a value", log_in_cm, log_in_rust);
    show("Values in 12,000 lines of output", in_cm, in_rust);
    let code = "fn f(a: &str) -> u32 {\n    // what it does\n    dbg!(a);\n    let n = dbg!(a.len()) as u32;\n    n + 1\n}\n\n".repeat(1_500);
    show(
        "Take 3,000 calls out of 10,500 lines",
        time(|| coiman_cm::dbg_remove(&code)),
        time(|| dbgout::remove_in_rust(&code)),
    );
}
