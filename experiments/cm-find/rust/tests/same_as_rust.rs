//! The process finds and replaces what `find.rs` does.

use cm_find_client::find::{self, FindOptions};
use cm_find_client::{Client, Failure, program};
use std::time::Duration;

fn options(query: &str, match_case: bool, whole_word: bool, regex: bool) -> FindOptions {
    FindOptions { query: query.to_owned(), match_case, whole_word, regex }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pattern {
    Good,
    Wrong,
    /// Rust takes it and CM says that it doesn't.
    OnlyInRust,
    /// CM takes it and Rust says that it is wrong.
    OnlyInCm,
    /// Both take it, and what they do is not the same.
    Different,
}

/// Asks both the same.
fn compare(cm: &mut Client, text: &str, opts: &FindOptions, with: &str, limit: usize) -> Pattern {
    let got = (cm.find_all(text, opts, limit), cm.replacements(text, opts, with), cm.replace_in_text(text, opts, with));
    let refused = match &got {
        (Err(a), Err(b), Err(c)) => {
            [a, b, c].iter().all(|f| matches!(f, Failure::Refused { code, .. } if code == "invalid_pattern"))
        }
        _ => false,
    };
    match (find::find_all(text, opts, limit), refused) {
        (Err(_), true) => Pattern::Wrong,
        (Ok(_), true) => Pattern::OnlyInRust,
        (Err(_), false) => Pattern::OnlyInCm,
        (Ok(found), false) => {
            let all = find::replacements(text, opts, with).unwrap();
            let new = find::replace_in_text(text, opts, with).unwrap();
            if got == (Ok(found), Ok(all), Ok(new)) { Pattern::Good } else { Pattern::Different }
        }
    }
}

/// What the tests in `find.rs` ask for, and the cases of docs/cm-integration/TESTING_STRATEGY.md.
#[test]
fn chosen_cases() {
    let mut cm = Client::start(program(), Duration::from_secs(20)).unwrap();
    let texts = [
        "",
        "Foo foo",
        "foobar foo",
        "a.b axb",
        "é é x",
        "aaa",
        "a é a",
        "x=1, é=2",
        "ab\r\nb\r\n",
        "xyz",
        "abc",
        "É é e",
        "Привет",
        "café caf",
        "😀 x 日x",
        "😀 É 日",
        "baac",
        "a\nb",
        "bbba",
        "k=v",
        "a b",
        "ab\r\nab",
        "ab\r\ncd",
        "b\nb\r\nb",
        "aa",
        "xaaay",
        "e\u{301} é",
        "ab\n",
        "a\0b \"q\" \\ \t\u{7f}\u{2028}",
    ];
    let queries = [
        "",
        "foo",
        "a.b",
        "x",
        "(",
        "a",
        r"(\w+)=(\w+)",
        "b$",
        "q",
        "é",
        "ПРИВЕТ",
        "caf",
        "a*",
        "^",
        r"(?<n>\w)=",
        "(a)|(b)",
        "(a)",
        "^a",
        ".+",
        "[",
        "\\",
        "a{2}",
        r"\s+",
        "a?b?",
        "\"",
        "e\u{301}",
        "\0",
    ];
    let withs = ["", "b", "$1b", "$2=$1", "${n}s: ", "[$1|$2]", "$9$nope$$", "$1x-${1}x", "ñ😀", "\r\n\"\\", "$", "${"];
    for text in texts {
        for query in queries {
            for (i, with) in withs.iter().enumerate() {
                let flags = i % 8;
                let limit = [10, 0, 1][i % 3];
                for (opts, limit) in [
                    (options(query, flags & 1 > 0, flags & 2 > 0, flags & 4 > 0), limit),
                    (options(query, false, false, true), 100),
                ] {
                    let result = compare(&mut cm, text, &opts, with, limit);
                    assert!(matches!(result, Pattern::Good | Pattern::Wrong), "{result:?} {text:?} {opts:?} {with:?}");
                }
            }
        }
    }
}

/// Random texts, patterns and replacements. The same ones on every run, in four processes.
#[test]
fn random_cases() {
    let parts: Vec<_> = (1..=4).map(|n| std::thread::spawn(move || random(n))).collect();
    let mut total = [0; 4];
    for part in parts {
        let counts = part.join().expect("no difference");
        total.iter_mut().zip(counts).for_each(|(t, n)| *t += n);
    }
    let [good, with_matches, wrong, only_in_rust] = total;
    println!("{good} good patterns, {with_matches} with matches; {wrong} wrong ones; {only_in_rust} only in Rust");
    assert!(with_matches > 4_000 && wrong > 1_000, "too few of them say something");
}

fn random(seed: u64) -> [usize; 4] {
    let mut cm = Client::start(program(), Duration::from_secs(20)).unwrap();
    let mut seed = 0x2545_F491_4F6C_DD1Du64.wrapping_mul(seed);
    let mut next = move |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let letters = ["a", "b", "A", "é", "É", "_", " ", "1", "\n", "\r\n", "😀", ".", "σ", "ς", "K", "k", "-", "\r"];
    let parts = [
        "a", "b", "é", ".", "*", "+", "?", "|", "(", ")", "(?:", "(?<n>", "[ab]", "[^a]", r"\w", r"\b", r"\s", "^",
        "$", "{2}", r"\d", "k", "σ", r"\.", " ", "(a)", "(é|b)", "*?", "(?i)", "(?-m)", "[", "]", "&&", r"\<",
    ];
    let withs = ["x", "$1", "$n", "${1}", "${n}", "$$", "$", "{", "}", "é", "$0", "$+1", "${+1}", "$2a", " "];
    let (mut good, mut wrong, mut only_in_rust, mut with_matches) = (0, 0, 0, 0);
    for _ in 0..15_000 {
        let text: String = (0..next(16)).map(|_| letters[next(letters.len())]).collect();
        let regex = next(4) > 0;
        let from: &[&str] = if regex { &parts } else { &letters };
        let query: String = (0..1 + next(if regex { 6 } else { 2 })).map(|_| from[next(from.len())]).collect();
        let with: String = (0..next(4)).map(|_| withs[next(withs.len())]).collect();
        let opts = options(&query, next(2) == 0, next(3) == 0, regex);
        match compare(&mut cm, &text, &opts, &with, next(6)) {
            Pattern::Good => {
                good += 1;
                with_matches += usize::from(find::find_all(&text, &opts, 1).is_ok_and(|f| !f.is_empty()));
            }
            Pattern::Wrong => wrong += 1,
            Pattern::OnlyInRust => {
                // All that these parts can make and CM refuses. "Has no": with whole words Coiman takes `a)(b`, and then
                // the error is that of the query by itself.
                let failure = format!("{:?}", cm.find_all("", &opts, 1).unwrap_err());
                assert!(
                    ["already repeated", "not supported", "is written", "has no"].iter().any(|w| failure.contains(w)),
                    "{failure} {opts:?}"
                );
                only_in_rust += 1;
            }
            other => panic!("{other:?} {text:?} {opts:?} {with:?}"),
        }
    }
    [good, with_matches, wrong, only_in_rust]
}

/// The syntax of the crate `regex` that the random patterns don't have. What CM doesn't know it must refuse, not
/// take for something else.
#[test]
fn other_syntax() {
    let mut cm = Client::start(program(), Duration::from_secs(20)).unwrap();
    let text = "aB1 _-é&~#ab\t[:alpha:] \x41A\u{7} x{2}\n\tQ <b> ٣ \u{1f600}😀\r\n\x07&&--~~ a#b (a) ẞß\u{2028}ǆ";
    let mut seen = Vec::new();
    for query in [
        r"\p{L}",
        r"\pL",
        r"\P{Lu}",
        r"\p{Greek}",
        r"[\p{L}\d]",
        "[[:alpha:]]",
        "[[:^alpha:]]",
        "[a-z&&[^b]]",
        "[a&&b]",
        "[a-z--b]",
        "[a~~b]",
        "[a[b1]]",
        "[a&b]",
        "[ --b]",
        "[--a]",
        "[+-[]",
        r"[\<]",
        "(?-)a",
        "(?i-)a",
        r"[\w-a]",
        r"[\w-.]",
        "[a~#-]",
        "[]a]",
        "[^]a]",
        "[a-]",
        "[-a]",
        "[a^]",
        r"[\]\[]",
        r"[\w-]",
        "(?P<n>a)",
        "(?<n.x>a)",
        "(?<n[0]>a)",
        "(?<é>a)",
        "(?<n1>a)",
        "(?x) a b",
        "(?x)a#b",
        "(?U)a+",
        "(?U)a+?",
        "(?s).+",
        "(?-m)^a",
        "(?-i)b",
        "(?i-m:B$)",
        "(?-u)é",
        r"(?-u)\w+",
        "(?R)$",
        "(?-R).$",
        "(?)a",
        "(?:)",
        "()",
        "(|a)",
        r"\a",
        r"\f",
        r"\v",
        r"\n",
        r"\t",
        r"\0",
        r"\x41",
        r"\x{41}",
        r"\u0041",
        r"\u{41}",
        r"\U00000041",
        r"\U{41}",
        r"\A.",
        r".\z",
        r"\Z",
        r"\G",
        r"\B.",
        r"\b{start}a",
        r"\b{end}",
        r"\b{start-half}a",
        r"\<a",
        r"b\>",
        r"\h",
        r"\R",
        r"\-",
        r"\#",
        r"\&",
        r"\~",
        r"\ ",
        r"\_",
        r"\<",
        r"\é",
        r"\/",
        r"\'",
        r"\Qa\E",
        r"\1",
        r"\k<n>",
        "a{2",
        "x{",
        "{2}",
        "x{2}",
        "x{,2}",
        "x{2,}",
        "x{ 2 }",
        "a{1001}",
        "a{0}",
        "}",
        "]",
        "a||b",
        "|",
        "(?=a)",
        "(?<!a)",
        "(?>a)",
        "a**",
        "a+*",
        "a?+",
        "a{2}{3}",
        "^*",
        r"\b+",
        "(?i)*",
        "(?i)ß",
        "(?i)ǅ",
        "(?i)[ß-ẞ]",
        r"\d",
        r"[^\W\d]",
        ".",
        "#",
        "&&",
    ] {
        for flags in 0..4 {
            let opts = options(query, flags & 1 > 0, flags & 2 > 0, true);
            let result = compare(&mut cm, text, &opts, "<$0>", 1_000);
            match result {
                Pattern::Good | Pattern::Wrong => {}
                Pattern::OnlyInRust if flags == 0 => seen.push(query),
                Pattern::OnlyInRust => {}
                // A set with a class, a `-` and a character. CM takes the `-` as itself.
                Pattern::OnlyInCm if query.starts_with(r"[\w-") => {}
                other => panic!("{other:?} {opts:?}"),
            }
        }
    }
    println!("only in Rust: {}", seen.join("  "));
}
