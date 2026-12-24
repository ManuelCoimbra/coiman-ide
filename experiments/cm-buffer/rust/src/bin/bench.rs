//! Measures Coiman's buffer: `bench <file>`. `src/bench.cm` does the same steps. Prints name, median, 99th percentile
//! and the longest, in microseconds; then the memory, in KB. Linux only.

use std::hint::black_box;
use std::time::Instant;

use coiman_core::editor::buffer::{Buffer, Selection};

fn measure(name: &str, times: usize, mut work: impl FnMut(usize)) {
    let mut all: Vec<u128> = (0..times)
        .map(|i| {
            let start = Instant::now();
            work(i);
            start.elapsed().as_nanos()
        })
        .collect();
    all.sort_unstable();
    let at = |p: usize| all[(times - 1) * p / 100] as f64 / 1000.0;
    println!("{name}\t{:.1}\t{:.1}\t{:.1}", at(50), at(99), at(100));
}

fn memory(name: &str) {
    let status = std::fs::read_to_string("/proc/self/status").expect("Linux");
    let line = status.lines().find(|l| l.starts_with("VmRSS")).expect("VmRSS");
    println!("{name}\t{}", line.split_whitespace().nth(1).expect("a number"));
}

fn main() {
    let path = std::env::args().nth(1).expect("a file");
    let text = std::fs::read_to_string(path).expect("the file is read");
    memory("memory: the text alone");
    let mut b = Buffer::new(&text);
    memory("memory: and the buffer");
    b.track_syntax_edits();
    let lines = b.len_lines();
    let size = b.len_chars();
    let middle = b.line_end(lines / 2);

    measure("open", 9, |_| drop(black_box(Buffer::new(&text))));
    let mut pos = middle;
    measure("type a letter", 5000, |_| {
        b.set_single(Selection::cursor(pos));
        b.insert("x");
        pos += 1;
        black_box(b.take_syntax_edits());
    });
    measure("delete a letter", 5000, |_| {
        b.delete_backward(false);
        black_box(b.take_syntax_edits());
    });
    memory("memory: and 1000 undo steps in one place");
    measure("undo", 900, |_| {
        b.undo();
    });
    measure("redo", 900, |_| {
        b.redo();
    });
    measure("type at another place", 5000, |i| {
        b.set_single(Selection::cursor(i * 7919 % size));
        b.insert("x");
        black_box(b.take_syntax_edits());
    });
    memory("memory: and 1000 undo steps all over");
    measure("50 lines to show", 2000, |i| {
        let first = i * 7919 % (lines - 60);
        for line in first..first + 50 {
            black_box(b.line_text(line));
        }
    });
    measure("line of 1000 places", 200, |i| {
        for n in 0..1000 {
            black_box(b.char_to_line((i * 1000 + n) * 7919 % size));
        }
    });
    measure("type with 100 cursors", 200, |i| {
        b.set_selections((0..100).map(|n| Selection::cursor((n * 97 + i) * 31 % size)).collect(), 0);
        b.insert("y");
        black_box(b.take_syntax_edits());
    });
    measure("1000 edits in one step", 20, |i| {
        let edits = (0..1000).map(|n| (n * (size / 1000), n * (size / 1000) + 3, format!("edit {i}"))).collect();
        b.apply_edits(edits);
        black_box(b.take_syntax_edits());
    });
    measure("the whole text", 9, |_| drop(black_box(b.text())));
    memory("memory: at the end");
}
