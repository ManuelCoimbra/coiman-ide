//! How long stack traces and `dbg!` take in CM and in Rust, taken in turns: `cargo run --release --bin bench`.

use std::hint::black_box;
use std::time::Instant;

use cm_launch_compare as cm;
use coiman_core::launch::{dbgout, stacktrace};

const RUNS: usize = 7;

/// Milliseconds for one call, the median of the runs. The first call, which makes the patterns ready, is not counted.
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

const TRACE: &str = "java.lang.IllegalStateException: boom
\tat com.foo.Bar$In.baz(Bar.java:12) ~[app.jar:1.0]
\tat java.base/java.util.List.of(List.java:3)
Caused by: java.io.IOException: nope
Traceback (most recent call last):
  File \"app/x.py\", line 3, in main
   at App.Svc.Run(Int32 a) in C:\\src\\App\\Svc.cs:line 42
#1 0x4f4 in main /src/a.cc:12:3
2026-10-31 12:00:00,123 INFO [main] a line of a log without a frame in it
    at async run (/app/src/x.js:10:5)
thread 'main' panicked at src/main.rs:2:5:
";

fn values(mut feed: impl FnMut(&str), text: &str) {
    text.lines().for_each(&mut feed);
}

fn main() {
    let show = |name: &str, cm: f64, rust: f64| println!("| {name} | {cm:.2} | {rust:.2} | {:.1} |", cm / rust);
    let start = Instant::now();
    cm::repair(TRACE);
    cm::parse_frame("nothing here");
    let cm_first = start.elapsed().as_secs_f64() * 1e3;
    let start = Instant::now();
    stacktrace::repair(TRACE);
    stacktrace::parse_frame("nothing here");
    let rust_first = start.elapsed().as_secs_f64() * 1e3;
    println!("| Milliseconds | CM | Rust | CM / Rust |\n|---|---|---|---|");
    show("The first trace, with making the patterns", cm_first, rust_first);
    let long = TRACE.repeat(1_000);
    show("Repair a trace of 11 lines", time(|| cm::repair(TRACE)), time(|| stacktrace::repair(TRACE)));
    show("Repair 11,000 lines", time(|| cm::repair(&long)), time(|| stacktrace::repair(&long)));
    let frames = time(|| long.lines().filter_map(cm::parse_frame).count());
    show("Frames of 11,000 lines", frames, time(|| long.lines().filter_map(stacktrace::parse_frame).count()));
    let printed = "[src/main.rs:3:5] x = Foo {\n    a: 1,\n    b: \"two\",\n}\nother output\n[src/main.rs:4:5] y = 2\n"
        .repeat(2_000);
    let in_cm = time(|| {
        let mut p = cm::Parser::default();
        values(|l| p.feed(l), &printed);
        p.finish()
    });
    let in_rust = time(|| {
        let mut p = dbgout::Parser::default();
        values(|l| p.feed(l), &printed);
        p.finish()
    });
    show("Values in 12,000 lines of output", in_cm, in_rust);
    let code = "fn f(a: &str) -> u32 {\n    // what it does\n    dbg!(a);\n    let n = dbg!(a.len()) as u32;\n    n + 1\n}\n\n".repeat(1_500);
    show("Take 3,000 calls out of 10,500 lines", time(|| cm::remove(&code)), time(|| dbgout::remove(&code)));
}
