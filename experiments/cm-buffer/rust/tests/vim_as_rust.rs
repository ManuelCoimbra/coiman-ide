//! The same keys for Vim mode in CM and for Coiman's own. `CM_BUFFER` names the CM program.

mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};

use cm_buffer_compare::{Runner, shown};
use coiman_core::editor::vim::Mode;
use common::{Random, same};

/// Commands of Vim, whole and in parts. `Q` and `<C-x>` are none.
const VIM: &str = r#"
    h l j k j k w W b B e E 0 ^ $ G gg % } { ; , n N <CR> <Space> <Left> <Right> <Up> <Down> <BS> fa Fa t(
    T<Space> f) fé ta d c y > <lt> g~ gu gU g r f " dd cc yy >> <lt><lt> g~~ guu gUU dw cw cW yw de ce db d$ d0 dj
    dk dG dgg d% c% d} d{ dn dfa ct) ciw caw diw daw yiw diW daW ci( da( di{ ca{ yi[ di<lt> da" ci" di' gUiw g~w
    guw >j <lt>j x X s S D C Y p P p P J ~ u u u U <C-r> <C-r> . . . i a I A o O v V v V "add "ap "Ayw "+yy "*yw
    "_dd "0p "byiw "bP rx ré r<CR> 3r- : / ? * # /a<CR> ?word<CR> /<CR> ?<CR> /nothing<CR> :w<CR> :q<CR> :q!<CR>
    :wq<CR> :x<CR> :noh<CR> :3<CR> :0<CR> :999<CR> :s/a/bb/<CR> :%s/a/é/g<CR> :%s/word/a/<CR> :s/x<CR> :what<CR>
    :<Space>w<Space><CR> v v V iw aw iW aW i( a( ib i{ a{ iB i[ a< i" a" a' iw aw i( a( p P 2iw 2a( vi( va{ viwp yiwviwP . . . vld. viwd. Vd. 
    yyviwp vjyVp :99999999999999999999<CR> 2 3 9 10 99999999999 99999999999 <Esc> <Esc> <Esc> <Tab> Q <C-x> é
"#;

const HELIX: &str = r#"
    h l j k <Left> <Right> <Up> <Down> w W e E b B w e b x x % ; v v <Esc> <Esc> d c y p P p i a I A o O u u u U U
    r ra ré r<Esc> ~ > <lt> J g gg ge gh gl gs gz g<Esc> fa ta Fa T<Space> f / ? : /a<CR> ?word<CR> /nothing<CR>
    :w<CR> :2<CR> :%s/a/bb/g<CR> n N 2 3 10 99999999999 <CR> <Tab> Q .
"#;

const INSERT: &str = r#"
    a b <Space> word é ( ) { " 😀 <Tab> <BS> <BS> <Left> <Right> <Up> <Down> <C-x> <Esc> <Esc> <Esc> <Esc> <Esc>
"#;

const TYPED: &str = r#"
    a bc <Space>/ : <BS> <BS> <CR> <CR> <CR> <Esc> <Left> é
"#;

fn step(random: &mut Random, r: &Runner, helix: bool, indents: bool, was_count: &mut bool) -> String {
    let size = r.buffer.len_chars();
    let counted = std::mem::take(was_count);
    if size > 300 {
        return format!("new\t{}", shown(&random.text(30)));
    }
    match random.below(40) {
        0 => {
            let (a, h) = (random.below(size + 1), random.below(size + 1));
            return format!("select\t0\t{a}:{}", if random.below(3) > 0 { a } else { h });
        }
        1 => return format!("edits\talone\t{0}\t{0}\t{1}", random.below(size + 1), shown(&random.text(3))),
        2 => return ["undo", "redo", "reset", "tree"][random.below(4)].to_owned(),
        3 => {
            let states = r.buffer.undo_states();
            return format!("go\t{}", states[random.below(states.len())].version);
        }
        4 if random.below(2) == 0 => return "no hint".to_owned(),
        4 => {
            let line = random.below(r.buffer.len_lines());
            let pairs = (0..random.below(4)).map(|_| {
                let (at, a, b) = (random.below(size + 1), random.below(size + 1), random.below(size + 1));
                if random.below(3) == 0 { format!("\t{at}") } else { format!("\t{at},{a}:{b}") }
            });
            return format!("hint\t{line}{}", pairs.collect::<String>());
        }
        5 => return format!("typed\t{}", ["a", "é", "( "][random.below(3)]),
        6 => return format!("near\t{}\t{}", random.below(size + 1), random.below(30)),
        7 => {
            let line = random.below(r.buffer.len_lines());
            return format!("column\t{}\t{line}\t{}", random.below(size + 1), random.below(20));
        }
        _ => {}
    }
    let from = match r.vim.mode() {
        Mode::Insert if !indents && random.below(12) == 0 => return "keys\t<CR>".to_owned(),
        Mode::Insert => INSERT,
        Mode::Command => TYPED,
        _ if helix => HELIX,
        _ => VIM,
    };
    let from: Vec<&str> = from.split_whitespace().collect();
    let mut keys = from[random.below(from.len())];
    // Enter while inserting is not the same with indentation: README.md says why. Here it could come after an `i`.
    if indents && keys.len() > 4 && keys.ends_with("<CR>") {
        keys = "<Esc>";
    }
    // Two counts after each other are a large number.
    if counted && keys.starts_with(|c: char| c.is_ascii_digit()) {
        keys = ".";
    }
    *was_count = keys.ends_with(|c: char| c.is_ascii_digit());
    // `parse_keys` has no name for it.
    format!("keys\t{}", keys.replace("<Space>", " "))
}

/// `SEED=2 cargo test` tries other keys.
fn random_keys(name: &str, seed: u64, helix: bool, indents: bool) {
    let other: u64 = std::env::var("SEED").map_or(0, |s| s.parse().expect("SEED is a number"));
    let mut random = Random(seed.wrapping_add(other));
    let (mut steps, mut want, mut panics) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..500 {
        let mut runner = Runner::default();
        let mut was_count = false;
        let from = steps.len();
        let first = [
            // Some start with more spaces than `<` takes away at once.
            format!("new\t{}{}", " ".repeat([0, 0, 12][random.below(3)]), shown(&random.text(40))),
            format!("vim\t{}\t{indents}", if helix { "helix" } else { "vim" }),
        ];
        for step in first {
            want.push(runner.step(&step));
            steps.push(step);
        }
        for _ in 0..150 {
            let step = step(&mut random, &runner, helix, indents, &mut was_count);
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
    println!("{} steps, {} panics", steps.len(), panics.len());
    same(name, &steps, &want);
    panics.sort_by_key(String::len);
    assert!(panics.is_empty(), "Coiman's Vim mode panics, {} times. The shortest:\n{}", panics.len(), panics[0]);
}

#[test]
fn vim_keys() {
    random_keys("vim", 0x9E37_79B9_7F4A_7C15, false, false);
}

#[test]
fn vim_keys_with_indentation() {
    random_keys("vim-indents", 0xD1B5_4A32_D192_ED03, false, true);
}

#[test]
fn helix_keys() {
    random_keys("helix", 0x94D0_49BB_1331_11EB, true, false);
}

#[test]
fn helix_keys_with_indentation() {
    random_keys("helix-indents", 0xBF58_476D_1CE4_E5B9, true, true);
}

/// The cases of `crates/coiman-core/tests/vim_golden.rs`, which compares them with Vim itself.
#[test]
fn golden_cases() {
    let vim = include_str!("../../../../crates/coiman-core/tests/golden/vim.txt");
    let helix = include_str!("../../../../crates/coiman-core/tests/golden/helix.txt");
    let (mut steps, mut cases) = (Vec::new(), 0);
    for (flavor, all) in [("vim", vim), ("helix", helix)] {
        for case in all.replace("\r\n", "\n").split("\n=== ").skip(1) {
            let (text, rest) = case.split_once('\n').unwrap().1.split_once("--- ").expect("keys");
            let keys = rest.lines().next().unwrap().replace("<sync>", "");
            let cursor = text.chars().position(|c| c == '|').expect("a | cursor marker");
            steps.push(format!("new\t{}", shown(&text.replacen('|', "", 1))));
            steps.push(format!("select\t0\t{cursor}:{cursor}"));
            steps.push(format!("vim\t{flavor}\tfalse"));
            steps.push(format!("keys\t{}", shown(&keys)));
            cases += 1;
        }
    }
    assert!(cases >= 119, "{cases} cases");
    let mut runner = Runner::default();
    let want: Vec<String> = steps.iter().map(|s| runner.step(s)).collect();
    same("golden", &steps, &want);
}

/// Capital and small letters, and how wide characters are.
#[test]
fn every_character() {
    let mut steps: Vec<String> = (0..0x11_0000).step_by(4096).map(|c| format!("widths\t{c}")).collect();
    let all: Vec<char> = (0x20..0x11_0000).filter_map(char::from_u32).filter(|c| *c != '\u{7f}').collect();
    for chars in all.chunks(1000) {
        let text = shown(&chars.iter().collect::<String>());
        steps.extend(["gUU", "guu", "g~~"].map(|keys| format!("case\t{text}\t{keys}")));
    }
    let mut runner = Runner::default();
    let want: Vec<String> = steps.iter().map(|s| runner.step(s)).collect();
    same("characters", &steps, &want);
}
