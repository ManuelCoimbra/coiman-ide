//! What the comparisons share: running a script in CM, and random texts.

use std::process::Command;

/// Runs the script in CM, and compares every line with what Rust said.
pub fn same(name: &str, steps: &[String], want: &[String]) {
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

pub struct Random(pub u64);

impl Random {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }

    pub fn text(&mut self, most: usize) -> String {
        const BITS: [&str; 24] = [
            "a", "b", "word", " ", "  ", "    ", "\n", "\n", "\r\n", "\t", "é", "日本", "😀", "e\u{301}", "(", ")",
            "()", "\"\"", "''", "{}", "_", "\\", ";", "9",
        ];
        (0..self.below(most + 1)).map(|_| BITS[self.below(BITS.len())]).collect()
    }
}
