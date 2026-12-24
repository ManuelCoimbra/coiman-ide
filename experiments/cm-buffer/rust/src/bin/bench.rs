//! Measures Coiman's buffer, or the one in CM called from Rust: `bench rust <file>` or `bench cm <file>`. `src/bench.cm`
//! does the same steps inside CM. Prints name, median, 99th percentile
//! and the longest, in microseconds; then the memory, in KB. Linux only.

use std::hint::black_box;
use std::time::Instant;

use cm_buffer_compare::cm::{CmBuffer, Range};
use coiman_core::editor::buffer::{Buffer, Selection};

/// What is measured, the same for both.
trait Measured {
    fn open(text: &str) -> Self;
    fn track(&mut self);
    fn take_edits(&mut self) -> usize;
    fn version(&self) -> i64;
    fn len_lines(&self) -> usize;
    fn len_chars(&self) -> usize;
    fn line_end(&self, line: usize) -> usize;
    fn char_to_line(&self, pos: usize) -> usize;
    /// Makes the text of a line, and gives its length.
    fn line_text(&self, line: usize) -> usize;
    fn text(&self) -> usize;
    fn cursors(&mut self, at: &[usize]);
    fn insert(&mut self, text: &str);
    fn delete(&mut self);
    fn undo(&mut self);
    fn redo(&mut self);
    fn edits(&mut self, edits: Vec<(usize, usize, String)>);
}

impl Measured for Buffer {
    fn open(text: &str) -> Self {
        Buffer::new(text)
    }
    fn track(&mut self) {
        self.track_syntax_edits();
    }
    fn take_edits(&mut self) -> usize {
        self.take_syntax_edits().len()
    }
    fn version(&self) -> i64 {
        self.version() as i64
    }
    fn len_lines(&self) -> usize {
        self.len_lines()
    }
    fn len_chars(&self) -> usize {
        self.len_chars()
    }
    fn line_end(&self, line: usize) -> usize {
        self.line_end(line)
    }
    fn char_to_line(&self, pos: usize) -> usize {
        self.char_to_line(pos)
    }
    fn line_text(&self, line: usize) -> usize {
        black_box(self.line_text(line)).len()
    }
    fn text(&self) -> usize {
        black_box(self.text()).len()
    }
    fn cursors(&mut self, at: &[usize]) {
        match at {
            [pos] => self.set_single(Selection::cursor(*pos)),
            all => self.set_selections(all.iter().map(|p| Selection::cursor(*p)).collect(), 0),
        }
    }
    fn insert(&mut self, text: &str) {
        self.insert(text);
    }
    fn delete(&mut self) {
        self.delete_backward(false);
    }
    fn undo(&mut self) {
        self.undo();
    }
    fn redo(&mut self) {
        self.redo();
    }
    fn edits(&mut self, edits: Vec<(usize, usize, String)>) {
        self.apply_edits(edits);
    }
}

/// Every place here is in the text.
const GOOD: &str = "no panic in CM";

impl Measured for CmBuffer {
    fn open(text: &str) -> Self {
        CmBuffer::new(text).expect(GOOD)
    }
    fn track(&mut self) {
        self.track_syntax_edits().expect(GOOD);
    }
    fn take_edits(&mut self) -> usize {
        self.take_syntax_edits().expect(GOOD)
    }
    fn version(&self) -> i64 {
        self.version().expect(GOOD)
    }
    fn len_lines(&self) -> usize {
        self.len_lines().expect(GOOD)
    }
    fn len_chars(&self) -> usize {
        self.len_chars().expect(GOOD)
    }
    fn line_end(&self, line: usize) -> usize {
        self.line_end(line).expect(GOOD)
    }
    fn char_to_line(&self, pos: usize) -> usize {
        self.char_to_line(pos).expect(GOOD)
    }
    fn line_text(&self, line: usize) -> usize {
        self.line_text(line).expect(GOOD).len()
    }
    fn text(&self) -> usize {
        self.text().expect(GOOD).len()
    }
    fn cursors(&mut self, at: &[usize]) {
        let cursor = |p: &usize| Range { anchor: *p as i64, head: *p as i64 };
        let set = match at {
            [pos] => self.set_selections(&[cursor(pos)], 0),
            all => self.set_selections(&all.iter().map(cursor).collect::<Vec<_>>(), 0),
        };
        set.expect(GOOD);
    }
    fn insert(&mut self, text: &str) {
        self.insert(text).expect(GOOD);
    }
    fn delete(&mut self) {
        self.delete_backward(false).expect(GOOD);
    }
    fn undo(&mut self) {
        self.undo().expect(GOOD);
    }
    fn redo(&mut self) {
        self.redo().expect(GOOD);
    }
    fn edits(&mut self, edits: Vec<(usize, usize, String)>) {
        self.apply_edits(&edits).expect(GOOD);
    }
}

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
    let args: Vec<String> = std::env::args().collect();
    let text = std::fs::read_to_string(&args[2]).expect("the file is read");
    match args[1].as_str() {
        "rust" => all::<Buffer>(&text),
        "cm" => all::<CmBuffer>(&text),
        other => panic!("`rust` or `cm`, not {other}"),
    }
}

fn all<B: Measured>(text: &str) {
    memory("memory: the text alone");
    let mut b = B::open(text);
    memory("memory: and the buffer");
    b.track();
    let lines = b.len_lines();
    let size = b.len_chars();
    let middle = b.line_end(lines / 2);

    measure("open", 9, |_| drop(black_box(B::open(text))));
    let mut pos = middle;
    measure("type a letter", 5000, |_| {
        b.cursors(&[pos]);
        b.insert("x");
        pos += 1;
        black_box(b.take_edits());
    });
    measure("delete a letter", 5000, |_| {
        b.delete();
        black_box(b.take_edits());
    });
    memory("memory: and 1000 undo steps in one place");
    measure("undo", 900, |_| {
        b.undo();
    });
    measure("redo", 900, |_| {
        b.redo();
    });
    measure("type at another place", 5000, |i| {
        b.cursors(&[i * 7919 % size]);
        b.insert("x");
        black_box(b.take_edits());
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
    measure("1000 calls that do nothing", 1000, |_| {
        for _ in 0..1000 {
            black_box(black_box(&b).version());
        }
    });
    measure("type with 100 cursors", 200, |i| {
        b.cursors(&(0..100).map(|n| (n * 97 + i) * 31 % size).collect::<Vec<_>>());
        b.insert("y");
        black_box(b.take_edits());
    });
    measure("1000 edits in one step", 20, |i| {
        let edits = (0..1000).map(|n| (n * (size / 1000), n * (size / 1000) + 3, format!("edit {i}"))).collect();
        b.edits(edits);
        black_box(b.take_edits());
    });
    measure("the whole text", 9, |_| {
        black_box(b.text());
    });
    memory("memory: at the end");
}
