//! Times the CM process and `find.rs` with the texts and searches of `experiments/baseline/find-bench`.

use cm_find_client::find::{self, FindOptions};
use cm_find_client::{Client, program};
use std::hint::black_box;
use std::time::{Duration, Instant};

/// What the editor asks for at most (`MAX_FIND_MATCHES`).
const LIMIT: usize = 10_000;

fn text(lines: usize) -> String {
    let line = |n| match n % 5 {
        0 => format!("fn handler_{n}(value: usize) -> usize {{\n"),
        1 => format!("    let total = value + {n};\n"),
        2 => format!("    // Verificação número {n}: a ação é válida, Été ÉTÉ\n"),
        3 => "    total.max(value)\n".to_owned(),
        _ => "}\n".to_owned(),
    };
    (0..lines).map(line).collect()
}

/// The median and the 95th percentile, in milliseconds.
fn time(runs: usize, mut work: impl FnMut()) -> String {
    let mut times: Vec<f64> = (0..runs)
        .map(|_| {
            let start = Instant::now();
            work();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    format!("{:.2} | {:.2}", times[runs / 2], times[runs * 95 / 100])
}

/// The most memory a process has used, where the system tells (Linux).
fn peak_mb(id: u32) -> Option<u64> {
    let status = std::fs::read_to_string(format!("/proc/{id}/status")).ok()?;
    let kb = status.lines().find_map(|l| l.strip_prefix("VmHWM:"))?.split_whitespace().next()?.parse::<u64>().ok()?;
    Some(kb / 1024)
}

fn main() {
    let start = || Client::start(program(), Duration::from_secs(60)).expect("the CM program (CM_FIND)");
    println!("| What | p50 ms | p95 ms |\n|---|---:|---:|");
    println!("| Start, until it says that it is ready | {} |", time(100, || drop(start())));
    let mut cm = start();
    println!("| A request without work | {} |", time(1000, || drop(cm.ask("hello", serde_json::json!({})).unwrap())));

    let options = |query: &str, match_case, whole_word, regex| FindOptions {
        query: query.to_owned(),
        match_case,
        whole_word,
        regex,
    };
    let searches = [
        ("literal, any case", options("total", false, false, false)),
        ("literal, match case", options("total", true, false, false)),
        ("literal, whole word", options("value", true, true, false)),
        ("accents, any case", options("été", false, false, false)),
        ("no match", options("not_there", false, false, false)),
        ("regex, groups", options(r"(\w+)\((\w+): (\w+)\)", true, false, true)),
        ("regex, line end", options(r"\w+;$", true, false, true)),
    ];
    println!("\n| Lines | Operation | Search | CM p50 ms | CM p95 ms | Rust p50 ms | Rust p95 ms |");
    println!("|---:|---|---|---:|---:|---:|---:|");
    for (lines, runs) in [(1_000, 40), (100_000, 20)] {
        let text = text(lines);
        for (label, opts) in &searches {
            assert_eq!(cm.find_all(&text, opts, LIMIT).unwrap(), find::find_all(&text, opts, LIMIT).unwrap());
            let ours = time(runs, || drop(black_box(cm.find_all(&text, opts, LIMIT).unwrap())));
            let rust = time(runs, || drop(black_box(find::find_all(&text, opts, LIMIT).unwrap())));
            println!("| {lines} | `find_all` | {label} | {ours} | {rust} |");
        }
        for (label, opts, with) in
            [("literal, any case", &searches[0].1, "sum"), ("regex, groups", &searches[5].1, "$1($2)")]
        {
            assert_eq!(
                cm.replace_in_text(&text, opts, with).unwrap(),
                find::replace_in_text(&text, opts, with).unwrap()
            );
            let ours = time(runs, || drop(black_box(cm.replace_in_text(&text, opts, with).unwrap())));
            let rust = time(runs, || drop(black_box(find::replace_in_text(&text, opts, with).unwrap())));
            println!("| {lines} | `replace_in_text` | {label} | {ours} | {rust} |");
        }
    }
    if let Some(mb) = peak_mb(cm.id()) {
        println!("\nThe CM process used at most {mb} MB.");
    }
}
