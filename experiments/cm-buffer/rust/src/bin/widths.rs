//! Writes `src/widths.cm`: how many columns each character takes, as Coiman counts them.
//! `cargo run --bin widths > ../src/widths.cm`

use coiman_core::editor::buffer::char_width;

fn main() {
    // From each of these on, until the next, characters are as wide as it says.
    let mut from: Vec<(u32, usize)> = Vec::new();
    for c in (0..=0x10_FFFF).filter_map(char::from_u32) {
        let width = if c == '\t' { 1 } else { char_width(c, 0) };
        if from.last().is_none_or(|(_, w)| *w != width) {
            from.push((c as u32, width));
        }
    }
    println!("// How many columns a character takes. Made by `rust/src/bin/widths.rs`: do not change it by hand.\n");
    println!("// From each of these on, until the next, characters are as wide as the second number says.");
    println!("const FROM: (Int, Int)[] = [");
    for row in from.chunks(9) {
        let row: Vec<String> = row.iter().map(|(c, w)| format!("({c}, {w})")).collect();
        println!("    {},", row.join(", "));
    }
    println!("]");
    print!(
        "
// How wide the character `code` is in this column.
pub fn char_width(code: Int, column: Int, tab_width: Int) -> Int {{
    if code == b'\\t' {{ return tab_width - column % tab_width }}
    if code < 768 && code != 173 {{ return 1 }}
    var low = 0
    var high = FROM.len()
    while high - low > 1 {{
        let middle = (low + high) / 2
        if FROM[middle].0 <= code {{ low = middle }} else {{ high = middle }}
    }}
    FROM[low].1
}}
"
    );
}
