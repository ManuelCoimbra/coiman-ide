//! The same steps with the buffer in CM and with Coiman's own. `CM_BUFFER` names the CM program.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::Command;

use cm_buffer_compare::cm::{CmBuffer, CmPanic, Range};
use cm_buffer_compare::{Runner, shown};
use coiman_core::editor::buffer::{Buffer, Selection};

/// Runs the script in CM, and compares every line with what Rust said.
fn same(name: &str, steps: &[String], want: &[String]) {
    let program = std::env::var("CM_BUFFER").expect("CM_BUFFER names the program: see test.sh");
    let path = std::env::temp_dir().join(format!("cm-buffer-{}-{name}.txt", std::process::id()));
    std::fs::write(&path, steps.join("\n") + "\n").expect("the script is written");
    let out = Command::new(program).arg(&path).env("CM_LEAK_CHECK", "1").output().expect("the program starts");
    let errors = String::from_utf8_lossy(&out.stderr);
    let text = String::from_utf8(out.stdout).expect("UTF-8");
    let got: Vec<&str> = text.lines().collect();
    for (i, want) in want.iter().enumerate() {
        let got = got.get(i).copied().unwrap_or("nothing");
        if got != want {
            let from = steps[..=i].iter().rposition(|s| s.starts_with("new")).unwrap_or(0);
            panic!("step {i}\nRust: {want}\nCM:   {got}\n{errors}\n{}", steps[from..=i].join("\n"));
        }
    }
    assert!(out.status.success() && got.len() == want.len(), "{errors}");
    assert_eq!(errors.trim(), "cm: live allocations at exit: 0");
    std::fs::remove_file(path).expect("the script is removed");
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }

    fn text(&mut self, most: usize) -> String {
        const BITS: [&str; 24] = [
            "a", "b", "word", " ", "  ", "    ", "\n", "\n", "\r\n", "\t", "é", "日本", "😀", "e\u{301}", "(", ")",
            "()", "\"\"", "''", "{}", "_", "\\", ";", "9",
        ];
        (0..self.below(most + 1)).map(|_| BITS[self.below(BITS.len())]).collect()
    }

    fn selection(&mut self, size: usize) -> String {
        let at = self.below(size + 1);
        let head = if self.below(2) == 0 { at } else { self.below(size + 3) };
        format!("{at}:{head}")
    }

    /// The next step, for the buffer as it is.
    fn step(&mut self, r: &Runner, depth: &mut usize) -> String {
        let size = r.buffer.len_chars();
        match self.below(40) {
            0..=9 => {
                let typed = ["a", "b", " ", "é", "\n", "(", "😀"][self.below(7)];
                format!("insert\t{}", shown(typed))
            }
            10 | 11 => format!("insert\t{}", shown(&self.text(6))),
            12 => {
                let texts: Vec<String> = r.buffer.selections().iter().map(|_| shown(&self.text(3))).collect();
                format!("each\t{}", texts.join("\t"))
            }
            13..=15 => format!("back\t{}", ["char", "char", "word"][self.below(3)]),
            16 | 17 => format!("forward\t{}", ["char", "word"][self.below(2)]),
            18..=20 => {
                let many = 1 + self.below(4);
                let all: Vec<String> = (0..many).map(|_| self.selection(size)).collect();
                format!("select\t{}\t{}", self.below(many + 1), all.join("\t"))
            }
            21 => format!("add\t{}", self.selection(size)),
            22 | 23 => {
                let mut places: Vec<usize> = (0..2 * (1 + self.below(3))).map(|_| self.below(size + 1)).collect();
                places.sort_unstable();
                // Two edits at one place have no order.
                places.dedup();
                let edits: Vec<String> =
                    places.chunks_exact(2).map(|p| format!("\t{}\t{}\t{}", p[0], p[1], shown(&self.text(3)))).collect();
                format!("edits\t{}{}", ["alone", "joined"][self.below(2)], edits.concat())
            }
            24 => format!("replace\t{}\t{}", shown(&self.text(12)), self.selection(8)),
            25 => format!("endings\t{}", ["\\n", "\\r\\n"][self.below(2)]),
            26..=28 => "undo".to_owned(),
            29 | 30 => "redo".to_owned(),
            31 => "end run".to_owned(),
            32 if *depth < 2 => {
                *depth += 1;
                "begin".to_owned()
            }
            32 | 33 if *depth > 0 => {
                *depth -= 1;
                "end".to_owned()
            }
            32 | 33 => format!("tabs\t{}", self.below(2) == 0),
            34 => {
                let states = r.buffer.undo_states();
                format!("go\t{}", states[self.below(states.len())].version)
            }
            35 => format!("time\t{}", ["earlier", "later"][self.below(2)]),
            36 | 37 => format!("about\t{}", self.below(size + 1)),
            38 => "tree".to_owned(),
            _ => "parser".to_owned(),
        }
    }
}

fn random_scripts(name: &str, seed: u64) {
    let mut random = Random(seed);
    let (mut steps, mut want) = (Vec::new(), Vec::new());
    let mut panics = Vec::new();
    for _ in 0..500 {
        let mut runner = Runner::default();
        let mut depth = 0;
        let first = format!("new\t{}", shown(&random.text(30)));
        let from = steps.len();
        want.push(runner.step(&first));
        steps.push(first);
        for _ in 0..100 {
            let step = random.step(&runner, &mut depth);
            match catch_unwind(AssertUnwindSafe(|| runner.step(&step))) {
                Ok(line) => {
                    want.push(line);
                    steps.push(step);
                }
                Err(_) => {
                    panics.push([&steps[from..], &[step]].concat().join("\n"));
                    break;
                }
            }
        }
    }
    assert!(steps.len() > 30_000);
    same(name, &steps, &want);
    assert!(panics.is_empty(), "Coiman's buffer panics, {} times. The shortest:\n{}", panics.len(), {
        panics.sort_by_key(String::len);
        &panics[0]
    });
}

#[test]
fn random_steps_1() {
    random_scripts("random-1", 0x9E37_79B9_7F4A_7C15);
}

#[test]
fn random_steps_2() {
    random_scripts("random-2", 0xD1B5_4A32_D192_ED03);
}

#[test]
fn undo_keeps_to_its_limits() {
    let mut steps = vec!["new\tstart".to_owned()];
    for round in 0..3 {
        for n in 0..700 {
            steps.push(format!("insert\t{}", if n % 2 == 0 { "ab" } else { "c\\n" }));
        }
        steps.extend(std::iter::repeat_n("undo".to_owned(), 650 + round));
    }
    steps.push("insert\tlast one".to_owned());
    steps.push("tree".to_owned());
    for _ in 0..1200 {
        steps.push("insert\txy".to_owned());
    }
    steps.push("tree".to_owned());
    let mut runner = Runner::default();
    let want: Vec<String> = steps.iter().map(|s| runner.step(s)).collect();
    same("limits", &steps, &want);
}

#[test]
fn every_character_is_the_same_kind() {
    let mut steps = Vec::new();
    for c in (0..=0x10_FFFFu32).filter_map(char::from_u32) {
        for after in ["+", "_"] {
            steps.push(format!("words\t{}{after}", shown(&c.to_string())));
        }
    }
    // Lines of the script end with these.
    steps.retain(|s| !s.contains(['\n', '\r']));
    let mut runner = Runner::default();
    let want: Vec<String> = steps.iter().map(|s| runner.step(s)).collect();
    let program = std::env::var("CM_BUFFER").expect("CM_BUFFER names the program: see test.sh");
    let path = std::env::temp_dir().join(format!("cm-buffer-{}-words.txt", std::process::id()));
    std::fs::write(&path, steps.join("\n") + "\n").expect("the script is written");
    let out = Command::new(program).arg(&path).output().expect("the program starts");
    std::fs::remove_file(path).expect("the script is removed");
    let text = String::from_utf8(out.stdout).expect("UTF-8");
    let got: Vec<&str> = text.lines().collect();
    assert_eq!(got.len(), want.len());
    let others: Vec<&String> =
        steps.iter().zip(got.iter().zip(&want)).filter(|(_, (g, w))| g != w).map(|(s, _)| s).collect();
    assert!(others.is_empty(), "{} differ: {:?}", others.len(), &others[..others.len().min(20)]);
}

/// The same through calls from Rust, in several threads.
#[test]
fn called_from_rust() {
    std::thread::scope(|s| {
        for seed in 1..=4 {
            s.spawn(move || (0..200).for_each(|n| calls(&mut Random(seed * 0x9E37_79B9 + n)).expect("no panic in CM")));
        }
    });
}

fn calls(random: &mut Random) -> Result<(), CmPanic> {
    let text = random.text(40);
    let (mut rust, mut cm) = (Buffer::new(&text), CmBuffer::new(&text)?);
    rust.track_syntax_edits();
    cm.track_syntax_edits()?;
    for _ in 0..100 {
        let size = rust.len_chars();
        match random.below(12) {
            0..=3 => {
                let text = random.text(4);
                rust.insert(&text);
                cm.insert(&text)?;
            }
            4 => {
                let word = random.below(2) == 0;
                rust.delete_backward(word);
                cm.delete_backward(word)?;
            }
            5 => {
                let word = random.below(2) == 0;
                rust.delete_forward(word);
                cm.delete_forward(word)?;
            }
            6 | 7 => {
                let many = 1 + random.below(4);
                let all: Vec<(usize, usize)> =
                    (0..many).map(|_| (random.below(size + 1), random.below(size + 1))).collect();
                let primary = random.below(many);
                rust.set_selections(all.iter().map(|(a, h)| Selection::new(*a, *h)).collect(), primary);
                let ranges: Vec<Range> =
                    all.iter().map(|(a, h)| Range { anchor: *a as i64, head: *h as i64 }).collect();
                cm.set_selections(&ranges, primary)?;
            }
            8 => {
                let (a, b) = (random.below(size + 1), random.below(size + 1));
                let edits = vec![(a.min(b), a.max(b), random.text(3))];
                cm.apply_edits(&edits)?;
                rust.apply_edits(edits);
            }
            9 | 10 => assert_eq!(rust.undo(), cm.undo()?),
            _ => assert_eq!(rust.redo(), cm.redo()?),
        }
        assert_eq!(rust.text(), *cm.text()?);
        assert_eq!((rust.len_chars(), rust.len_lines()), (cm.len_chars()?, cm.len_lines()?));
        assert_eq!(rust.version() as i64, cm.version()?);
        let main = rust.primary();
        assert_eq!(cm.selection()?, Range { anchor: main.anchor as i64, head: main.head as i64 });
        let pos = random.below(rust.len_chars() + 1);
        let line = rust.char_to_line(pos);
        assert_eq!((line, rust.next_word_boundary(pos)), (cm.char_to_line(pos)?, cm.word_after(pos)?));
        assert_eq!((rust.line_end(line), rust.line_text(line).as_str()), (cm.line_end(line)?, &*cm.line_text(line)?));
        assert_eq!(rust.take_syntax_edits().len(), cm.take_syntax_edits()?);
    }
    Ok(())
}

/// A panic in CM is an error in Rust, and a copy keeps the work.
#[test]
fn goes_on_after_a_panic() -> Result<(), CmPanic> {
    let mut cm = CmBuffer::new("one\ntwo\n")?;
    let wrong = cm.line_text(99).err().expect("there is no such line");
    assert!(wrong.0.starts_with("there is no line 99"), "{wrong}");
    assert!(wrong.0.contains("rope.cm:"), "{wrong}");
    // It was only read, so it is still good.
    cm.insert("zero\n")?;
    let copy = cm.copy()?;
    // A main selection that is not there: found when the selections are changed already.
    let places = [Range { anchor: 0, head: 0 }, Range { anchor: 2, head: 2 }];
    assert!(cm.set_selections(&places, usize::MAX).is_err());
    let after = cm.text().err().expect("it may be half changed");
    assert!(after.0.contains("half changed"), "{after}");
    assert!(cm.insert("x").is_err() && cm.undo().is_err() && cm.copy().is_err());
    drop(cm);
    let mut cm = copy;
    assert_eq!(&*cm.text()?, "zero\none\ntwo\n");
    assert!(cm.undo()?);
    assert_eq!(&*cm.text()?, "one\ntwo\n");
    Ok(())
}
