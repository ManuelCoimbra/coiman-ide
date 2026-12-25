//! Measures Coiman's Vim mode: `vim_bench <file> <steps>`. `src/vim_bench.cm` does the same steps in CM, and says what
//! is printed.

use std::time::Instant;

use coiman_core::editor::buffer::Buffer;
use coiman_core::editor::vim::{Flavor, Vim, parse_keys};

fn main() {
    let mut args = std::env::args().skip(1).map(|p| std::fs::read_to_string(p).expect("a file of text"));
    let (text, steps) = (args.next().expect("a file"), args.next().expect("the steps"));
    let mut b = Buffer::new(&text);
    let mut vim = Vim::new(Flavor::Vim);
    vim.autoindent = false;
    vim.reset(&mut b);
    for line in steps.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let keys = parse_keys(f[2]);
        let mut all: Vec<u128> = Vec::new();
        for _ in 0..f[1].parse().expect("a number") {
            let start = Instant::now();
            for key in &keys {
                std::hint::black_box(vim.handle(&mut b, *key));
            }
            all.push(start.elapsed().as_nanos());
        }
        all.sort_unstable();
        // As in CM: tenths of a microsecond.
        println!("{}\t{}\t{}", f[0], all[(all.len() - 1) / 2] / 100, all[all.len() - 1] / 100);
    }
    let sum = b.text().bytes().fold(7u64, |sum, byte| (sum * 31 + u64::from(byte)) % 1_000_000_007);
    println!("text\t{sum}\t{}", b.primary().head);
}
