//! Times the CM process, the same in Rust (`server.rs`) and `find.rs` by itself, with the texts and searches of `experiments/baseline/find-bench`.

use cm_find_client::Client;
use cm_find_client::find::{self, FindOptions};
use std::hint::black_box;
use std::process::Command;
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

fn start(program: &str) -> Client {
    Client::start(Command::new(program), Duration::from_secs(60)).unwrap_or_else(|e| panic!("{program}: {e:?}"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [cm_program, rust_program] = args.as_slice() else { panic!("bench <the CM program> <the Rust server>") };
    let programs = [("CM", cm_program.as_str()), ("Rust", rust_program.as_str())];
    println!("| What | Process | p50 ms | p95 ms |\n|---|---|---:|---:|");
    for (name, program) in programs {
        println!("| Start, until it says that it is ready | {name} | {} |", time(100, || drop(start(program))));
        let mut p = start(program);
        let hello = time(1000, || drop(p.ask("hello", serde_json::json!({})).unwrap()));
        println!("| A request without work | {name} | {hello} |");
        println!("| Memory after that, MB | {name} | {} | |", peak_mb(p.id()).unwrap_or(0));
    }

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
    println!(
        "\n| Lines | Operation | Search | CM p50 | CM p95 | CM, text kept p50 | p95 | Rust process p50 | p95 | Rust process, text kept p50 | p95 | Rust function p50 | p95 |"
    );
    println!("|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    let mut peaks = Vec::new();
    for (lines, runs) in [(1_000, 40), (10_000, 40), (100_000, 20)] {
        let text = text(lines);
        let mut both = programs.map(|(_, program)| start(program));
        for (label, opts) in &searches {
            let want = find::find_all(&text, opts, LIMIT).unwrap();
            let mut row = Vec::new();
            for p in &mut both {
                assert_eq!(p.find_all(&text, opts, LIMIT).unwrap(), want);
                row.push(time(runs, || drop(black_box(p.find_all(&text, opts, LIMIT).unwrap()))));
                p.open("text", &text).unwrap();
                assert_eq!(p.find_all_in("text", opts, LIMIT).unwrap(), want);
                row.push(time(runs, || drop(black_box(p.find_all_in("text", opts, LIMIT).unwrap()))));
                p.close_document("text").unwrap();
            }
            row.push(time(runs, || drop(black_box(find::find_all(&text, opts, LIMIT).unwrap()))));
            println!("| {lines} | `find_all` | {label} | {} |", row.join(" | "));
        }
        for (label, opts, with) in
            [("literal, any case", &searches[0].1, "sum"), ("regex, groups", &searches[5].1, "$1($2)")]
        {
            let want = find::replace_in_text(&text, opts, with).unwrap();
            let mut row = Vec::new();
            for p in &mut both {
                assert_eq!(p.replace_in_text(&text, opts, with).unwrap(), want);
                row.push(time(runs, || drop(black_box(p.replace_in_text(&text, opts, with).unwrap()))));
                row.push("- | -".to_owned());
            }
            row.push(time(runs, || drop(black_box(find::replace_in_text(&text, opts, with).unwrap()))));
            println!("| {lines} | `replace_in_text` | {label} | {} |", row.join(" | "));
        }
        for (p, (name, _)) in both.iter().zip(programs) {
            peaks.push(format!("| {lines} | {name} | {} |", peak_mb(p.id()).unwrap_or(0)));
        }
        if lines == 100_000 {
            println!(
                "\nIn the client, {lines} lines: a request as JSON takes {} ms (p50 | p95).",
                time(runs, || {
                    black_box(serde_json::json!({"text": text, "limit": LIMIT}).to_string());
                })
            );
        }
    }
    println!("\n| Lines | Process | Most memory, MB |\n|---:|---|---:|\n{}", peaks.join("\n"));
}
