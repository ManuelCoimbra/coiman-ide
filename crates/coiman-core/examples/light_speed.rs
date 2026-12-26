//! How long simple syntax colors take in CM and in Rust, taken in turns:
//! `cargo run --release -p coiman-core --example light_speed`.

use std::hint::black_box;
use std::time::Instant;

use coiman_core::language::light_syntax;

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

const LEAN: &str = "/- A lemma about sums -/
theorem add_zero' (n : Nat) : n + 0 = n := by
  induction n with -- for each number
  | zero => rfl
  | succ k ih => simp [ih, \"text\", 42]
";
const COBOL: &str = "000100* What it does
       IDENTIFICATION DIVISION.
       MOVE \"it\"\"s\" TO WS-NAME *> a note
       PERFORM UNTIL WS-COUNT = 10
";
const APL: &str = "avg←{(+⌿⍵)÷≢⍵} ⍝ the mean\n:If 0<≢x ⋄ 'yes' ⋄ :EndIf\n";

fn main() {
    let cm_code = include_str!("../../coiman-cm/cm/light_colors.cm");
    println!("| Milliseconds | CM | Rust | CM / Rust |\n|---|---|---|---|");
    for (name, extension, text, times) in [
        ("5 lines of Lean", "lean", LEAN, 1),
        ("10,000 lines of Lean", "lean", LEAN, 2_000),
        ("8,000 lines of COBOL", "cbl", COBOL, 2_000),
        ("4,000 lines of APL", "apl", APL, 2_000),
        ("This component's own CM code, ten times", "cm", cm_code, 10),
    ] {
        let text = text.repeat(times);
        let (cm, rust) = (
            time(|| coiman_cm::light_tokens(extension, &text)),
            time(|| light_syntax::tokens_in_rust(extension, &text)),
        );
        println!("| {name} | {cm:.4} | {rust:.4} | {:.1} |", cm / rust);
    }
}
