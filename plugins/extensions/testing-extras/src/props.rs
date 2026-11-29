//! Property-based tests: found in the sources (proptest, quickcheck, Hypothesis), and the
//! failing example each shrank to, from what a run printed, proptest's regression files and
//! Hypothesis' patches.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Proptest,
    Quickcheck,
    Hypothesis,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Proptest => "proptest",
            Kind::Quickcheck => "quickcheck",
            Kind::Hypothesis => "Hypothesis",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Property {
    pub name: String,
    /// The classes it's in (Hypothesis), outermost first.
    pub classes: Vec<String>,
    /// 1-based.
    pub line: u32,
    pub kind: Kind,
    /// What its arguments are called (Rust): a regression file says their values.
    pub args: Vec<String>,
}

/// A failing example: of which test, and what it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub test: String,
    pub example: String,
}

/// The property-based tests of a file, by its extension.
pub fn find(path: &str, text: &str) -> Vec<Property> {
    if path.ends_with(".rs") {
        rust(text)
    } else if path.ends_with(".py") {
        python(text)
    } else {
        Vec::new()
    }
}

// ----- Rust ----------------------------------------------------------------------------------

/// Rust text with the insides of comments and strings blanked, the same length in characters.
fn blank(text: &str) -> Vec<char> {
    let src: Vec<char> = text.chars().collect();
    let mut out = src.clone();
    let wipe = |out: &mut Vec<char>, from: usize, to: usize| {
        let to = to.min(out.len());
        for c in &mut out[from.min(to)..to] {
            if *c != '\n' {
                *c = ' ';
            }
        }
    };
    let mut i = 0;
    while i < src.len() {
        let next = src.get(i + 1).copied().unwrap_or(' ');
        let word_before = i > 0 && (src[i - 1].is_alphanumeric() || src[i - 1] == '_');
        match src[i] {
            '/' if next == '/' => {
                let end = src[i..].iter().position(|c| *c == '\n').map_or(src.len(), |n| i + n);
                wipe(&mut out, i, end);
                i = end;
            }
            '/' if next == '*' => {
                let mut depth = 1;
                let mut j = i + 2;
                while j < src.len() && depth > 0 {
                    match (src[j], src.get(j + 1)) {
                        ('/', Some('*')) => {
                            depth += 1;
                            j += 2;
                        }
                        ('*', Some('/')) => {
                            depth -= 1;
                            j += 2;
                        }
                        _ => j += 1,
                    }
                }
                wipe(&mut out, i, j);
                i = j;
            }
            'r' if !word_before && (next == '"' || next == '#') => {
                let hashes = src[i + 1..].iter().take_while(|c| **c == '#').count();
                if src.get(i + 1 + hashes) != Some(&'"') {
                    i += 1;
                    continue;
                }
                let mut j = i + 2 + hashes;
                while j < src.len()
                    && !(src[j] == '"' && src[j + 1..].iter().take(hashes).filter(|c| **c == '#').count() == hashes)
                {
                    j += 1;
                }
                wipe(&mut out, i, j + 1 + hashes);
                i = j + 1 + hashes;
            }
            '"' => {
                let mut j = i + 1;
                while j < src.len() && src[j] != '"' {
                    j += if src[j] == '\\' { 2 } else { 1 };
                }
                wipe(&mut out, i, j + 1);
                i = j + 1;
            }
            // A character, not a lifetime.
            '\'' if next == '\\' || src.get(i + 2) == Some(&'\'') => {
                let mut j = i + 1;
                while j < src.len() && src[j] != '\'' {
                    j += if src[j] == '\\' { 2 } else { 1 };
                }
                wipe(&mut out, i, j + 1);
                i = j + 1;
            }
            _ => i += 1,
        }
    }
    out
}

fn rust(text: &str) -> Vec<Property> {
    if !["proptest", "quickcheck", "property_test"].iter().any(|w| text.contains(w)) {
        return Vec::new();
    }
    let code = blank(text);
    let mut out = Vec::new();
    // Where a macro's braces end, and its kind.
    let mut block: Option<(usize, Kind)> = None;
    // An attribute seen, for the next `fn`.
    let mut attribute: Option<Kind> = None;
    let mut line = 1u32;
    let mut i = 0;
    while i < code.len() {
        if code[i] == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if block.is_some_and(|(end, _)| i >= end) {
            block = None;
        }
        if code[i] == '#' && code.get(i + 1) == Some(&'[') {
            let inner: String = code[i + 2..].iter().take_while(|c| **c != ']').collect();
            let name = inner.split('(').next().unwrap_or("").trim();
            match name.rsplit("::").next().unwrap_or("").trim() {
                "quickcheck" => attribute = Some(Kind::Quickcheck),
                "proptest" | "property_test" => attribute = Some(Kind::Proptest),
                _ => {}
            }
            i += 2;
            continue;
        }
        let starts_word = i == 0 || !(code[i - 1].is_alphanumeric() || code[i - 1] == '_');
        if !starts_word || !(code[i].is_alphabetic() || code[i] == '_') {
            i += 1;
            continue;
        }
        let word: String = code[i..].iter().take_while(|c| c.is_alphanumeric() || **c == '_').collect();
        let after = i + word.chars().count();
        match word.as_str() {
            "proptest" | "quickcheck" if code.get(after) == Some(&'!') => {
                let open = code[after + 1..].iter().position(|c| !c.is_whitespace()).map(|n| after + 1 + n);
                if let Some(open) = open
                    && matches!(code[open], '{' | '(')
                    && let Some(end) = closing(&code, open)
                {
                    let kind = if word == "proptest" { Kind::Proptest } else { Kind::Quickcheck };
                    block = Some((end, kind));
                }
            }
            "fn" => {
                let kind = attribute.take().or(block.map(|(_, k)| k));
                if let Some(kind) = kind {
                    let name: String = code[after..]
                        .iter()
                        .skip_while(|c| c.is_whitespace())
                        .take_while(|c| c.is_alphanumeric() || **c == '_')
                        .collect();
                    let open = code[after..].iter().position(|c| *c == '(').map(|n| after + n);
                    if let Some(open) = open
                        && let Some(end) = closing(&code, open)
                        && !name.is_empty()
                    {
                        let args = arguments(&code[open + 1..end]);
                        out.push(Property { name, classes: Vec::new(), line, kind, args });
                        line += code[i..end].iter().filter(|c| **c == '\n').count() as u32;
                        i = end;
                        // The functions inside it aren't tests.
                        if let Some(b) = code[end..].iter().position(|c| *c == '{').map(|n| end + n)
                            && let Some(e) = closing(&code, b)
                        {
                            line += code[i..e].iter().filter(|c| **c == '\n').count() as u32;
                            i = e;
                        }
                        continue;
                    }
                }
            }
            _ => {}
        }
        i = after;
    }
    out
}

/// Where the bracket at `open` closes.
fn closing(code: &[char], open: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in code.iter().enumerate().skip(open) {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// What the arguments between a function's brackets are called: `x in 0..10, ref s: String`.
fn arguments(code: &[char]) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0;
    let mut part = String::new();
    for c in code {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut part));
                continue;
            }
            _ => {}
        }
        part.push(*c);
    }
    parts.push(part);
    parts
        .iter()
        .filter_map(|p| {
            let p = p.split_whitespace().collect::<Vec<_>>().join(" ");
            // A strategy that is a string is blanked: nothing is left after `in`.
            let name = p
                .split_once(" in ")
                .map(|(n, _)| n)
                .or_else(|| p.strip_suffix(" in"))
                .or_else(|| p.split_once(':').map(|(n, _)| n))?;
            let name = name.trim().trim_start_matches("mut ").trim();
            (!name.is_empty()).then(|| name.to_owned())
        })
        .collect()
}

// ----- Python --------------------------------------------------------------------------------

fn python(text: &str) -> Vec<Property> {
    if !text.contains("given") {
        return Vec::new();
    }
    let mut out = Vec::new();
    // Classes around the line: (indent, name).
    let mut classes: Vec<(usize, String)> = Vec::new();
    let mut given = false;
    for (i, raw) in text.lines().enumerate() {
        let t = raw.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let indent = raw.len() - t.len();
        let word = |rest: &str| rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<String>();
        if t.starts_with("@given(") || t.starts_with("@hypothesis.given(") || t.starts_with("@hp.given(") {
            given = true;
        } else if let Some(rest) = t.strip_prefix("class ") {
            classes.retain(|(n, _)| *n < indent);
            classes.push((indent, word(rest)));
        } else if let Some(rest) = t.strip_prefix("def ").or_else(|| t.strip_prefix("async def ")) {
            if given {
                classes.retain(|(n, _)| *n < indent);
                out.push(Property {
                    name: word(rest),
                    classes: classes.iter().map(|(_, c)| c.clone()).collect(),
                    line: i as u32 + 1,
                    kind: Kind::Hypothesis,
                    args: Vec::new(),
                });
            }
            given = false;
        }
    }
    out
}

// ----- What a run printed --------------------------------------------------------------------

/// The failing examples in what `cargo test` or pytest printed, the last of each test.
pub fn failures(output: &str) -> Vec<Failure> {
    let mut out: Vec<Failure> = Vec::new();
    let mut add = |test: &str, example: String| {
        let test = test.rsplit("::").next().unwrap_or(test).to_owned();
        let example = example.trim().to_owned();
        match out.iter_mut().find(|f| f.test == test) {
            Some(f) => f.example = example,
            None => out.push(Failure { test, example }),
        }
    };
    let lines: Vec<&str> = output.lines().collect();
    let mut thread = "";
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        // `thread 'tests::adds' panicked at …`, with a number in newer Rust.
        if let Some(rest) = l.trim_start().strip_prefix("thread '")
            && let Some((name, after)) = rest.split_once('\'')
            && after.contains("panicked at")
        {
            thread = name;
        }
        // Older Rust prints the panic's message on one line, its line breaks and all.
        if let Some((_, rest)) = l.split_once("minimal failing input: ") {
            let mut example = rest.to_owned();
            while i + 1 < lines.len() && !lines[i + 1].trim_start().starts_with("successes:") {
                // Nothing after it says where it ends: only this line is sure.
                if lines[i + 1].trim().is_empty() || example.len() > 2000 {
                    break;
                }
                i += 1;
                example.push(' ');
                example.push_str(lines[i].trim());
            }
            add(thread, example);
        } else if let Some((_, rest)) = l.split_once("[quickcheck] TEST FAILED")
            && let Some((_, args)) = rest.split_once("Arguments: ")
        {
            let args = args.trim_end();
            add(thread, args.strip_prefix('(').and_then(|a| a.strip_suffix(')')).unwrap_or(args).to_owned());
        } else if let Some((_, rest)) = l.split_once("Falsifying example: ")
            && let Some((name, args)) = rest.split_once('(')
        {
            let name = name.trim().to_owned();
            let mut parts = vec![args.trim().to_owned()];
            if !args.trim_end().ends_with(')') {
                while i + 1 < lines.len() && parts.len() < 200 {
                    i += 1;
                    // pytest puts `E   ` before each line.
                    let t = lines[i].trim_start_matches("E ").trim();
                    if t == ")" {
                        break;
                    }
                    parts.push(t.to_owned());
                }
            } else if let Some(last) = parts.last_mut() {
                last.pop();
            }
            parts.retain(|p| !p.is_empty() && !p.starts_with("self="));
            add(&name, parts.join(" ").trim_end_matches(',').to_owned());
        }
        i += 1;
    }
    out
}

// ----- proptest's regression files -----------------------------------------------------------

/// The source a regression file is about: where it may be.
pub fn regression_sources(path: &str) -> Vec<String> {
    if let Some(stem) = path.strip_suffix(".proptest-regressions") {
        return vec![format!("{stem}.rs")];
    }
    let Some(stem) = path.strip_suffix(".txt") else { return Vec::new() };
    let Some(at) = stem.find("proptest-regressions/") else { return Vec::new() };
    let (base, rest) = (&stem[..at], &stem[at + "proptest-regressions/".len()..]);
    vec![format!("{base}src/{rest}.rs"), format!("{base}tests/{rest}.rs"), format!("{base}{rest}.rs")]
}

/// The examples a regression file keeps: (1-based line, `x = 0, s = ""`).
pub fn regressions(text: &str) -> Vec<(u32, String)> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| l.starts_with("cc "))
        .filter_map(|(i, l)| Some((i as u32 + 1, l.split_once("# shrinks to ")?.1.trim().to_owned())))
        .collect()
}

/// The tests whose arguments a kept example names, in order.
pub fn matching<'a>(example: &str, tests: &'a [Property]) -> Vec<&'a Property> {
    tests
        .iter()
        .filter(|t| t.kind == Kind::Proptest && !t.args.is_empty())
        .filter(|t| {
            // test-strategy names a struct of them: `input = _AddsArgs { x: 0 }`.
            let mut rest = example;
            let direct = t.args.iter().enumerate().all(|(n, a)| {
                let want = if n == 0 { format!("{a} = ") } else { format!(", {a} = ") };
                match rest.find(&want) {
                    Some(at) if n > 0 || at == 0 => {
                        rest = &rest[at + want.len()..];
                        true
                    }
                    _ => false,
                }
            });
            direct || example.to_lowercase().contains(&format!("_{}args", t.name.replace('_', "")))
        })
        .collect()
}

// ----- Hypothesis' patches -------------------------------------------------------------------

/// The examples a patch of Hypothesis' adds (`.hypothesis/patches/*.patch`): the file, the test
/// and its example.
pub fn patch(text: &str) -> Vec<(String, Failure)> {
    let mut out = Vec::new();
    let mut file = String::new();
    let mut waiting: Vec<String> = Vec::new();
    for l in text.lines() {
        if let Some(p) = l.strip_prefix("+++ ") {
            let p = p.trim().replace('\\', "/");
            file = p.trim_start_matches("b/").trim_start_matches("./").to_owned();
            waiting.clear();
        } else if l.starts_with("@@") {
            waiting.clear();
        } else if let Some(added) = l.strip_prefix('+') {
            if let Some(args) = added.trim().strip_prefix("@example(") {
                // `@example(x=0).via('discovered failure')`
                let args = args.split(").via(").next().unwrap_or(args);
                waiting.push(args.trim_end().trim_end_matches(')').to_owned());
            }
        } else if let Some(rest) =
            l.trim_start().strip_prefix("def ").or_else(|| l.trim_start().strip_prefix("async def "))
        {
            let test: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            for example in waiting.drain(..) {
                out.push((file.clone(), Failure { test: test.clone(), example }));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_rust_properties() {
        let src = "use proptest::prelude::*;\n// proptest! { fn no() {} }\nconst S: &str = \"proptest! { fn no2(x in 0..1) {} }\";\n\nproptest! {\n    #![proptest_config(ProptestConfig::with_cases(10))]\n    #[test]\n    fn adds(a in 0..10i32, (b, c) in pair(0, '}'),\n            mut s in \"\\\\PC*\") {\n        fn helper() {}\n        prop_assert!(a >= 0);\n    }\n\n    #[test]\n    fn parses(s: String) { let _ = s; }\n}\n\nfn plain(x: i32) {}\n\n#[quickcheck]\nfn reversed(xs: Vec<i32>) -> bool { true }\n\nquickcheck! {\n    fn sorted(xs: Vec<(i32, u8)>, n: u8) -> bool { true }\n}\n\n#[test_strategy::proptest]\nfn derived(#[strategy(0..3)] n: i32) {}\n\nprop_compose! { fn not_a_test()(x in 0..1) -> i32 { x } }\n";
        let found = find("src/lib.rs", src);
        let names: Vec<(&str, u32, Kind)> = found.iter().map(|p| (p.name.as_str(), p.line, p.kind)).collect();
        assert_eq!(
            names,
            [
                ("adds", 8, Kind::Proptest),
                ("parses", 15, Kind::Proptest),
                ("reversed", 21, Kind::Quickcheck),
                ("sorted", 24, Kind::Quickcheck),
                ("derived", 28, Kind::Proptest),
            ]
        );
        assert_eq!(found[0].args, ["a", "(b, c)", "s"]);
        assert_eq!(found[3].args, ["xs", "n"]);
        assert!(find("a.rs", "fn main() {}").is_empty());
        // Cut short: nothing is said, nothing breaks.
        assert!(find("a.rs", "proptest! { fn a(x in \"").is_empty());
    }

    #[test]
    fn finds_hypothesis_tests() {
        let src = "from hypothesis import given, strategies as st\n\n@given(st.integers())\n@settings(max_examples=5)\ndef test_a(n):\n    pass\n\nclass TestX:\n    class TestY:\n        @given(\n            x=st.text(),\n        )\n        async def test_b(self, x):\n            pass\n\n    @given(st.none())\n    def test_c(self, n): ...\n\ndef test_plain(): ...\n";
        let found = find("tests/test_a.py", src);
        let names: Vec<(String, &str, u32)> =
            found.iter().map(|p| (p.classes.join("."), p.name.as_str(), p.line)).collect();
        assert_eq!(
            names,
            [
                (String::new(), "test_a", 5),
                ("TestX.TestY".to_owned(), "test_b", 13),
                ("TestX".to_owned(), "test_c", 17)
            ]
        );
    }

    #[test]
    fn reads_failing_examples() {
        let rust = "---- tests::adds stdout ----\n\nthread 'tests::adds' (4242) panicked at src/lib.rs:20:1:\nTest failed: assertion failed: a < 5 at src/lib.rs:24.\nminimal failing input: a = 5, s = P {\n    x: 0,\n}\n\tsuccesses: 3\n\tlocal rejects: 0\n\nthread 'sorted' panicked at /x/quickcheck/src/tester.rs:165:28:\n[quickcheck] TEST FAILED. Arguments: ([0, 1], 0)\nnote: run with `RUST_BACKTRACE=1`\nthread 'old' panicked at 'Test failed: no; minimal failing input: n = 1\n\tsuccesses: 0\n";
        let got = failures(rust);
        let got: Vec<(&str, &str)> = got.iter().map(|f| (f.test.as_str(), f.example.as_str())).collect();
        assert_eq!(got, [("adds", "a = 5, s = P { x: 0, }"), ("sorted", "[0, 1], 0"), ("old", "n = 1")]);

        let py = "E       assert 0 > 0\nE       Falsifying example: test_a(\nE           n=0,\nE           s='',\nE       )\nFalsifying example: test_b(self=<T>, x=1)\nFalsifying example: test_c(\n    self=<tests.T object>,\n    x=2,  # or any other\n)\n";
        let got = failures(py);
        let got: Vec<(&str, &str)> = got.iter().map(|f| (f.test.as_str(), f.example.as_str())).collect();
        assert_eq!(got[0], ("test_a", "n=0, s=''"));
        assert_eq!(got[2], ("test_c", "x=2,  # or any other"));
        assert_eq!(got.len(), 3);
        assert!(failures("test result: ok").is_empty());
    }

    #[test]
    fn reads_regression_files_and_patches() {
        assert_eq!(regression_sources("a/proptest-regressions/x/y.txt")[0], "a/src/x/y.rs");
        assert_eq!(regression_sources("tests/z.proptest-regressions"), ["tests/z.rs"]);
        assert!(regression_sources("notes.txt").is_empty());
        let file = "# Seeds for failure cases\n#\ncc 1a2b3c # shrinks to a = 5, (b, c) = (0, 1), s = \"\"\ncc 99 # shrinks to s = \"x\"\n";
        let kept = regressions(file);
        assert_eq!(kept[0], (3, "a = 5, (b, c) = (0, 1), s = \"\"".to_owned()));
        let tests = find(
            "src/lib.rs",
            "proptest! {\n fn adds(a in 0..1, (b, c) in p(), s in \"\") {}\n fn parses(s in \"\") {}\n}\n",
        );
        let of = |i: usize| matching(&kept[i].1, &tests).iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        assert_eq!((of(0), of(1)), (vec!["adds".to_owned()], vec!["parses".to_owned()]));
        let diff = "From 000\n--- ./tests/test_a.py\n+++ ./tests/test_a.py\n@@ -3,6 +3,7 @@\n\n @given(st.integers())\n+@example(n=0).via('discovered failure')\n def test_a(n):\n     pass\n";
        assert_eq!(
            patch(diff),
            [("tests/test_a.py".to_owned(), Failure { test: "test_a".into(), example: "n=0".into() })]
        );
    }
}
