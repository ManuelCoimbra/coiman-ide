//! How long stack traces take in CM and in Rust, taken in turns:
//! `cargo run --release -p coiman-core --example stacktrace_speed`.

use std::hint::black_box;
use std::time::Instant;

use coiman_core::launch::stacktrace;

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

fn main() {
    let show = |name: &str, cm: f64, rust: f64| println!("| {name} | {cm:.2} | {rust:.2} | {:.1} |", cm / rust);
    let start = Instant::now();
    coiman_cm::trace_repair(TRACE).expect("CM failed");
    in_cm("nothing here");
    let cm_first = start.elapsed().as_secs_f64() * 1e3;
    let start = Instant::now();
    stacktrace::repair_in_rust(TRACE);
    stacktrace::parse_frame_in_rust("nothing here");
    let rust_first = start.elapsed().as_secs_f64() * 1e3;
    println!("| Milliseconds | CM | Rust | CM / Rust |\n|---|---|---|---|");
    show("The first trace, with making the patterns", cm_first, rust_first);
    let long = TRACE.repeat(1_000);
    show(
        "Repair a trace of 11 lines",
        time(|| coiman_cm::trace_repair(TRACE).expect("CM failed")),
        time(|| stacktrace::repair_in_rust(TRACE)),
    );
    show(
        "Repair 11,000 lines",
        time(|| coiman_cm::trace_repair(&long).expect("CM failed")),
        time(|| stacktrace::repair_in_rust(&long)),
    );
    let frames = time(|| long.lines().filter_map(in_cm).count());
    show("Frames of 11,000 lines", frames, time(|| long.lines().filter_map(stacktrace::parse_frame_in_rust).count()));
    let plain = "the server said that all is well, and went on with the next one\n".repeat(11_000);
    show(
        "Frames of 11,000 lines without any",
        time(|| plain.lines().filter_map(in_cm).count()),
        time(|| plain.lines().filter_map(stacktrace::parse_frame_in_rust).count()),
    );
}

fn in_cm(line: &str) -> Option<coiman_cm::TraceFrame> {
    coiman_cm::trace_frame(line).expect("CM failed")
}
