//! How long the rules of the project tree take in CM and in Rust, taken in turns: `cargo run --release --bin bench`.

use std::hint::black_box;
use std::time::Instant;

use cm_tree_compare as cm;
use coiman_core::project::project_tree::{self as rust, FileRole};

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

fn main() {
    let show = |name: &str, cm: f64, rust: f64| println!("| {name} | {cm:.4} | {rust:.4} | {:.1} |", cm / rust);
    println!("| Milliseconds | CM | Rust | CM / Rust |\n|---|---|---|---|");
    let children = [("App.java", false), ("AppTest.java", false), ("util", true), ("README.md", false)];
    let path = "app/src/main/java/org/example/demo";
    show(
        "The kind of a folder with 4 in it",
        time(|| cm::folder_kind_beside(path, &children, true)),
        time(|| rust::folder_kind_beside(path, &children, true)),
    );
    let path = "app/src/main/java/org/example/demo/Users.java";
    show("What a file is, by its name", time(|| cm::role_of_name(path)), time(|| FileRole::of_name(path)));
    let text =
        format!("package org.example;\n\n{}public class Users {{\n}}\n", "import org.example.util.List;\n".repeat(200));
    // Without where programs start, which is in Rust for both.
    let path = "app/src/main/java/org/example/demo/users.scala";
    show(
        "What a file of 200 lines is",
        time(|| cm::role_with(path, "users", "scala", &text, false)),
        time(|| FileRole::of(path, &text)),
    );
    let names: Vec<String> =
        (0..3_000).map(|i| format!("part{}{}", i / 3, [".tsx", ".module.css", ".test.tsx"][i % 3])).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    show(
        "What belongs under what, 3,000 files",
        time(|| cm::nested_files(&names)),
        time(|| rust::nested_files(&names)),
    );
    show(
        "The badge of a project",
        time(|| cm::project_badge("coiman-ide")),
        time(|| rust::project_badge("coiman-ide")),
    );
}
