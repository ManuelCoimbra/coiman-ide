//! How long the table reader takes in CM and in Rust, taken in turns: `
//! `cargo run --release -p coiman-core --example table_speed`.

use std::hint::black_box;
use std::time::Instant;

use coiman_core::data::table::{self, TableInRust};

const RUNS: usize = 5;

/// Milliseconds for one call, the median of the runs.
fn time<T>(mut call: impl FnMut() -> T) -> f64 {
    let mut times: Vec<f64> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            let made = black_box(call());
            let taken = start.elapsed().as_secs_f64() * 1e3;
            drop(made);
            taken
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[RUNS / 2]
}

/// What the program has in memory, in MB. 0 where it isn't known.
fn memory() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"));
    line.and_then(|l| l.trim().split(' ').next()?.parse::<usize>().ok()).unwrap_or(0) / 1024
}

fn main() {
    let rows = std::env::args().nth(1).map_or(1_000_000, |n| n.parse::<usize>().expect("a number of rows"));
    let mut text = String::from("id,name,value,note\n");
    for i in 0..rows {
        let note = if i % 10 == 0 { "\"a, \"\"quoted\"\" note\"" } else { "é" };
        text.push_str(&format!("{i},name{i},{},{note}\n", i % 97));
    }
    // The app gives CM no more for this.
    let first = &text[..text.match_indices('\n').nth(49).map_or(text.len(), |(i, _)| i)];
    // First, while no freed memory waits to be used again.
    let before = memory();
    let c = coiman_cm::Table::parse(&text, b',').expect("CM failed");
    let middle = memory();
    let r = TableInRust::parse(text.as_str(), b',');
    let after = memory();
    println!(
        "{rows} rows, {:.1} MB\n\n| Milliseconds | CM | Rust | CM / Rust |\n|---|---|---|---|",
        text.len() as f64 / 1e6
    );
    let show = |name: &str, cm: f64, rust: f64| println!("| {name} | {cm:.2} | {rust:.2} | {:.1} |", cm / rust);
    show(
        "Find the delimiter",
        time(|| coiman_cm::table_detect_delimiter(first, "csv")),
        time(|| table::detect_delimiter_in_rust(&text, "csv")),
    );
    show(
        "Read the file",
        time(|| coiman_cm::Table::parse(&text, b',').expect("CM failed")),
        time(|| TableInRust::parse(text.as_str(), b',')),
    );
    let screen = rows / 2..rows / 2 + 50;
    show(
        "Cells of 50 rows",
        time(|| screen.clone().map(|i| c.cells(i)).collect::<Vec<_>>()),
        time(|| screen.clone().map(|i| r.cells(i)).collect::<Vec<_>>()),
    );
    show("Widths of the columns", time(|| c.column_widths()), time(|| r.column_widths()));
    for (name, filter, sort) in [
        ("Filter", "NAME77", None),
        ("Filter with a quote", "\"quo", None),
        ("Sort by numbers", "", Some((2, true))),
        ("Sort by words", "", Some((1, false))),
    ] {
        show(name, time(|| c.view(1, filter, sort)), time(|| r.view(1, filter, sort)));
    }
    let part = &text[..text.len().min(1_000_000)];
    let part = &part[..part.rfind('\n').unwrap_or(0)];
    show(
        "Colors of the first MB",
        time(|| coiman_cm::table_colored_fields(part, b',')),
        time(|| table::colored_fields_in_rust(part, b',')),
    );
    println!("\nMemory for the table: CM {} MB, Rust {} MB", middle - before, after - middle);
}
