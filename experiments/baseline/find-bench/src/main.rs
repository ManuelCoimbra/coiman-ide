//! Times `find.rs` on texts that are the same on every run and every computer.
//! `find-bench` prints a table; `find-bench --write <folder>` writes the texts, for a port to read.

#[allow(dead_code)]
#[path = "../../../../crates/coiman-core/src/editor/find.rs"]
mod find;

use find::{FindOptions, find_all, replace_in_text};
use std::hint::black_box;
use std::time::Instant;

/// What the editor asks for at most (`MAX_FIND_MATCHES`).
const LIMIT: usize = 10_000;
const RUNS: usize = 40;

/// Lines like those of a program. Each fifth one has letters beyond ASCII.
fn text(lines: usize, ending: &str) -> String {
    let mut out = String::new();
    for n in 0..lines {
        let line = match n % 5 {
            0 => format!("fn handler_{n}(value: usize) -> usize {{"),
            1 => format!("    let total = value + {n};"),
            2 => format!("    // Verificação número {n}: a ação é válida, Été ÉTÉ"),
            3 => "    total.max(value)".to_owned(),
            _ => "}".to_owned(),
        };
        out.push_str(&line);
        out.push_str(ending);
    }
    out
}

fn options(query: &str, match_case: bool, whole_word: bool, regex: bool) -> FindOptions {
    FindOptions { query: query.to_owned(), match_case, whole_word, regex }
}

/// The median and the 95th percentile, in milliseconds, and what the last run gave.
fn time(mut work: impl FnMut() -> usize) -> (f64, f64, usize) {
    let mut found = work();
    let mut times: Vec<f64> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            found = black_box(work());
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    (times[RUNS / 2], times[RUNS * 95 / 100], found)
}

/// The most memory the process has used, where the system tells (Linux).
fn peak_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    status.lines().find_map(|l| l.strip_prefix("VmHWM:"))?.split_whitespace().next()?.parse().ok()
}

fn main() {
    let texts = [("1k", text(1_000, "\n")), ("100k", text(100_000, "\n")), ("100k-crlf", text(100_000, "\r\n"))];
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--write") {
        let folder = std::path::Path::new(args.get(2).expect("a folder after --write"));
        for (name, text) in &texts {
            std::fs::write(folder.join(format!("{name}.txt")), text).expect("write the text");
        }
        return;
    }

    let searches = [
        ("literal, any case", options("total", false, false, false)),
        ("literal, match case", options("total", true, false, false)),
        ("literal, whole word", options("value", true, true, false)),
        ("accents, any case", options("été", false, false, false)),
        ("no match", options("not_there", false, false, false)),
        ("regex, groups", options(r"(\w+)\((\w+): (\w+)\)", true, false, true)),
        ("regex, line end", options(r"\w+;$", true, false, true)),
    ];
    println!("| Text | Bytes | Operation | Search | Found | p50 ms | p95 ms |");
    println!("|---|---:|---|---|---:|---:|---:|");
    for (name, text) in &texts {
        for (label, opts) in &searches {
            let (p50, p95, found) = time(|| find_all(text, opts, LIMIT).expect("a valid pattern").len());
            println!("| {name} | {} | find_all | {label} | {found} | {p50:.3} | {p95:.3} |", text.len());
        }
        for (label, opts, with) in
            [("literal, any case", &searches[0].1, "sum"), ("regex, groups", &searches[5].1, "$1($3: $2)")]
        {
            let (p50, p95, found) = time(|| replace_in_text(text, opts, with).expect("a valid pattern").1);
            println!("| {name} | {} | replace_in_text | {label} | {found} | {p50:.3} | {p95:.3} |", text.len());
        }
    }
    if let Some(kb) = peak_kb() {
        println!("\nPeak memory of the process, with all three texts: {:.1} MB", kb as f64 / 1024.0);
    }
}
