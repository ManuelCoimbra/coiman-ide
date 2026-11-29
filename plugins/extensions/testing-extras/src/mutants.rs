//! What mutation testing tools leave behind, read: cargo-mutants' `mutants.out`, mutmut 3's
//! `mutants/` folder, mutmut 2's `mutmut results` and `mutmut show`, and Stryker's JSON report.

use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// Every test passed with the change in: no test notices it.
    Survived,
    /// No test runs the code at all.
    Uncovered,
}

/// A change to the code that no test noticed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mutant {
    /// Relative to the open folder.
    pub file: String,
    /// 1-based.
    pub line: u32,
    /// 0-based character columns, end exclusive; both 0 when only the line is known.
    pub start: u32,
    pub end: u32,
    pub what: String,
    pub fate: Fate,
    /// The tool's own name for it.
    pub id: String,
}

/// A run's results.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub mutants: Vec<Mutant>,
    pub killed: usize,
    pub survived: usize,
    pub uncovered: usize,
    pub timeout: usize,
    /// Didn't build, skipped, not run yet…
    pub other: usize,
}

impl Report {
    /// The share of mutants the tests noticed, in percent (a test that hangs notices too).
    pub fn score(&self) -> Option<f64> {
        let noticed = self.killed + self.timeout;
        let all = noticed + self.survived + self.uncovered;
        (all > 0).then(|| noticed as f64 * 100.0 / all as f64)
    }

    fn sort(&mut self) {
        self.mutants.sort_by(|a, b| (&a.file, a.line, a.start, &a.what).cmp(&(&b.file, b.line, b.start, &b.what)));
    }
}

// ----- cargo-mutants -------------------------------------------------------------------------

#[derive(Deserialize)]
struct Outcomes {
    outcomes: Vec<Outcome>,
}

#[derive(Deserialize)]
struct Outcome {
    scenario: Scenario,
    summary: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Scenario {
    Mutant {
        #[serde(rename = "Mutant")]
        mutant: CargoMutant,
    },
    /// `"Baseline"`, and anything a later version adds.
    Other(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
struct CargoMutant {
    #[serde(default)]
    name: String,
    file: String,
    #[serde(default)]
    line: Option<u32>,
    #[serde(default)]
    span: Option<Span>,
    #[serde(default)]
    replacement: String,
}

#[derive(Deserialize)]
struct Span {
    start: Place,
    end: Place,
}

/// 1-based, as cargo-mutants and Stryker count.
#[derive(Deserialize, Clone, Copy)]
struct Place {
    line: u32,
    #[serde(default)]
    column: u32,
}

/// The columns of a span on one line; (0, 0) over several lines.
fn columns(start: Place, end: Place) -> (u32, u32) {
    if start.line == end.line && end.column > start.column && start.column > 0 {
        (start.column - 1, end.column - 1)
    } else {
        (0, 0)
    }
}

/// `mutants.out/outcomes.json`.
pub fn cargo_outcomes(json: &str) -> Result<Report, String> {
    let all: Outcomes = serde_json::from_str(json).map_err(|e| format!("outcomes.json: {e}"))?;
    let mut r = Report::default();
    for o in all.outcomes {
        let Scenario::Mutant { mutant: m } = o.scenario else { continue };
        match o.summary.as_str() {
            "CaughtMutant" => r.killed += 1,
            "Timeout" => r.timeout += 1,
            "MissedMutant" => {
                r.survived += 1;
                let line = m.span.as_ref().map(|s| s.start.line).or(m.line).unwrap_or(1);
                let (start, end) = m.span.as_ref().map_or((0, 0), |s| columns(s.start, s.end));
                // Its name starts with the place; what's after is the change.
                let what = missed_line(&m.name).map(|(_, _, _, w)| w).unwrap_or_else(|| {
                    if m.name.is_empty() { format!("replace with {}", m.replacement) } else { m.name.clone() }
                });
                r.mutants.push(Mutant {
                    file: m.file.replace('\\', "/"),
                    line,
                    start,
                    end,
                    what,
                    fate: Fate::Survived,
                    id: m.name,
                });
            }
            _ => r.other += 1,
        }
    }
    r.sort();
    Ok(r)
}

/// `src/lib.rs:5:9: replace + with -`: (file, line, column, what).
fn missed_line(text: &str) -> Option<(String, u32, u32, String)> {
    let at = text.find(".rs:")? + 3;
    let (file, rest) = text.split_at(at);
    let (place, what) = rest[1..].split_once(": ")?;
    let mut numbers = place.split(':');
    let line = numbers.next()?.parse().ok()?;
    let column = numbers.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    Some((file.replace('\\', "/"), line, column, what.trim().to_owned()))
}

/// `mutants.out/missed.txt`, with how many lines the others have: for a run whose
/// `outcomes.json` can't be read.
pub fn cargo_missed(missed: &str, caught: usize, timeout: usize, unviable: usize) -> Report {
    let mut r = Report { killed: caught, timeout, other: unviable, ..Report::default() };
    for text in missed.lines().filter(|l| !l.trim().is_empty()) {
        r.survived += 1;
        if let Some((file, line, column, what)) = missed_line(text) {
            let start = column.saturating_sub(1);
            let end = if column > 0 { start + 1 } else { 0 };
            r.mutants.push(Mutant { file, line, start, end, what, fate: Fate::Survived, id: text.to_owned() });
        }
    }
    r.sort();
    r
}

// ----- Stryker -------------------------------------------------------------------------------

#[derive(Deserialize)]
struct Stryker {
    files: BTreeMap<String, StrykerFile>,
}

#[derive(Deserialize)]
struct StrykerFile {
    mutants: Vec<StrykerMutant>,
}

#[derive(Deserialize)]
struct StrykerMutant {
    id: serde_json::Value,
    #[serde(rename = "mutatorName", default)]
    mutator: String,
    #[serde(default)]
    replacement: Option<String>,
    status: String,
    location: Span,
}

/// Stryker's JSON report (StrykerJS's `mutation.json`, Stryker.NET's `mutation-report.json`).
/// `base` is the folder it ran in, relative to the open one; `root` is the open folder.
pub fn stryker(json: &str, base: &str, root: &str) -> Result<Report, String> {
    let all: Stryker = serde_json::from_str(json).map_err(|e| format!("Stryker's report: {e}"))?;
    let mut r = Report::default();
    for (path, file) in all.files {
        let path = inside(&path, base, root);
        for m in file.mutants {
            let fate = match m.status.as_str() {
                "Killed" => {
                    r.killed += 1;
                    continue;
                }
                "Timeout" => {
                    r.timeout += 1;
                    continue;
                }
                "Survived" => {
                    r.survived += 1;
                    Fate::Survived
                }
                "NoCoverage" => {
                    r.uncovered += 1;
                    Fate::Uncovered
                }
                _ => {
                    r.other += 1;
                    continue;
                }
            };
            let (start, end) = columns(m.location.start, m.location.end);
            let what = match m.replacement.map(|t| one_line(&t)) {
                Some(t) if !t.is_empty() => format!("{}: {t}", m.mutator),
                _ => m.mutator,
            };
            let id = match m.id {
                serde_json::Value::String(s) => s,
                other => other.to_string(),
            };
            r.mutants.push(Mutant {
                file: path.clone(),
                line: m.location.start.line.max(1),
                start,
                end,
                what,
                fate,
                id,
            });
        }
    }
    r.sort();
    Ok(r)
}

/// A path of a report, relative to the open folder.
fn inside(path: &str, base: &str, root: &str) -> String {
    let path = path.replace('\\', "/");
    let root = root.replace('\\', "/");
    let root = root.trim_end_matches('/');
    if path.get(..root.len()).is_some_and(|p| !root.is_empty() && p.eq_ignore_ascii_case(root))
        && path[root.len()..].starts_with('/')
    {
        return path[root.len() + 1..].to_owned();
    }
    let path = path.trim_start_matches("./");
    if base.is_empty() { path.to_owned() } else { format!("{base}/{path}") }
}

/// Text on one line, at most 80 characters.
pub fn one_line(text: &str) -> String {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.chars().count() > 80 { format!("{}…", joined.chars().take(79).collect::<String>()) } else { joined }
}

// ----- mutmut 3 ------------------------------------------------------------------------------

#[derive(Deserialize)]
struct Meta {
    exit_code_by_key: BTreeMap<String, Option<i32>>,
}

/// One source file's results of mutmut 3: its `mutants/<file>.meta`, the file with every mutant
/// in it (`mutants/<file>`), and the source.
pub fn mutmut_meta(file: &str, meta: &str, mutated: &str, source: &str, into: &mut Report) -> Result<(), String> {
    let meta: Meta = serde_json::from_str(meta).map_err(|e| format!("{file}.meta: {e}"))?;
    for (key, code) in meta.exit_code_by_key {
        let fate = match code {
            Some(0) => {
                into.survived += 1;
                Fate::Survived
            }
            Some(5 | 33) => {
                into.uncovered += 1;
                Fate::Uncovered
            }
            Some(1 | 3 | 37) => {
                into.killed += 1;
                continue;
            }
            Some(36 | 24 | -24 | 152 | 255) => {
                into.timeout += 1;
                continue;
            }
            _ => {
                into.other += 1;
                continue;
            }
        };
        let (line, what) = mutmut_place(&key, mutated, source);
        into.mutants.push(Mutant { file: file.to_owned(), line, start: 0, end: 0, what, fate, id: key });
    }
    into.sort();
    Ok(())
}

/// Where a mutmut 3 mutant is in the source, and what it changes: its function in the mutated
/// file against the one kept as it was.
fn mutmut_place(key: &str, mutated: &str, source: &str) -> (u32, String) {
    // `package.module.x_name__mutmut_3`, or `package.module.xǁClassǁname__mutmut_3`.
    let last = key.rsplit('.').next().unwrap_or(key);
    let Some((mangled, _)) = last.rsplit_once("__mutmut_") else { return (1, key.to_owned()) };
    let (class, name) = match mangled.strip_prefix("xǁ").and_then(|m| m.split_once('ǁ')) {
        Some((c, n)) => (Some(c), n),
        None => (None, mangled.strip_prefix("x_").unwrap_or(mangled)),
    };
    let def = def_line(source, class, name).unwrap_or(1);
    let original = body(mutated, &format!("{mangled}__mutmut_orig"));
    let changed = body(mutated, last);
    let orig_name = format!("{mangled}__mutmut_orig");
    for (i, (a, b)) in original.iter().zip(&changed).enumerate() {
        let a = a.replace(&orig_name, name);
        let b = b.replace(last, name);
        if a != b {
            return (def + i as u32, format!("{} → {}", one_line(a.trim()), one_line(b.trim())));
        }
    }
    (def, last.to_owned())
}

/// The lines of a function of the mutated file, from its `def` to the next mutmut name.
fn body<'a>(text: &'a str, function: &str) -> Vec<&'a str> {
    let call = format!("def {function}(");
    let mut lines = text.lines().skip_while(|l| !l.contains(&call));
    let mut out: Vec<&str> = lines.next().into_iter().collect();
    for l in lines {
        if l.contains("__mutmut_") {
            break;
        }
        out.push(l);
    }
    out
}

/// The 1-based line of a function's `def`, in a class or at the top.
fn def_line(source: &str, class: Option<&str>, name: &str) -> Option<u32> {
    let mut in_class = class.is_none();
    for (i, l) in source.lines().enumerate() {
        let t = l.trim_start();
        if let Some(c) = class
            && let Some(rest) = t.strip_prefix("class ")
        {
            let word: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            in_class = word == c;
        }
        let top = l.len() == t.len();
        let t = t.strip_prefix("async ").unwrap_or(t);
        if in_class
            && (class.is_some() != top)
            && t.strip_prefix("def ")
                .is_some_and(|r| r.trim_start().strip_prefix(name).is_some_and(|r| r.trim_start().starts_with('(')))
        {
            return Some(i as u32 + 1);
        }
    }
    None
}

// ----- mutmut 2 ------------------------------------------------------------------------------

/// `mutmut results` of mutmut 2: (file, id) of each surviving mutant.
pub fn mutmut2_results(output: &str) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    let mut survived = false;
    let mut file = String::new();
    for l in output.lines() {
        let t = l.trim();
        if let Some(rest) = t.strip_prefix("---- ") {
            // `---- src/a.py (2) ----`
            let rest = rest.trim_end_matches('-').trim();
            file = rest.rsplit_once(" (").map_or(rest, |(f, _)| f).replace('\\', "/");
        } else if t.starts_with(|c: char| c.is_ascii_digit()) && !file.is_empty() {
            if !survived {
                continue;
            }
            for part in t.split(',') {
                let part = part.trim();
                let (a, b) = part.split_once('-').unwrap_or((part, part));
                if let (Ok(a), Ok(b)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>()) {
                    out.extend((a..=b.min(a + 9999)).map(|id| (file.clone(), id)));
                }
            }
        } else if t.contains('(') && t.ends_with(')') && t.starts_with(char::is_alphabetic) {
            // `Survived 🙁 (2)`, `Timed out ⏰ (1)`
            survived = t.starts_with("Survived");
            file.clear();
        }
    }
    out
}

/// `mutmut show <id>` of mutmut 2, a diff of the whole file: the line changed and how.
pub fn mutmut2_show(output: &str) -> Option<(u32, String)> {
    let mut line = 0u32;
    let mut inside = false;
    let mut removed: Option<(u32, String)> = None;
    for l in output.lines() {
        if let Some(h) = l.strip_prefix("@@ -") {
            line = h.split([',', ' ']).next()?.parse().ok()?;
            inside = true;
        } else if !inside {
        } else if let Some(t) = l.strip_prefix('-') {
            if removed.is_none() {
                removed = Some((line, t.trim().to_owned()));
            }
            line += 1;
        } else if let Some(t) = l.strip_prefix('+') {
            let (at, before) = removed.take().unwrap_or((line, String::new()));
            return Some((at.max(1), format!("{} → {}", one_line(&before), one_line(t.trim()))));
        } else {
            line += 1;
        }
    }
    removed.map(|(at, before)| (at.max(1), format!("{} removed", one_line(&before))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_mutants_output() {
        let json = r#"{"outcomes":[
            {"scenario":"Baseline","summary":"Success","phase_results":[]},
            {"scenario":{"Mutant":{"name":"src/lib.rs:5:7: replace + with - in add","package":"demo","file":"src/lib.rs",
                "function":{"function_name":"add"},"span":{"start":{"line":5,"column":7},"end":{"line":5,"column":8}},
                "replacement":"-","genre":"BinaryOperator"}},"summary":"MissedMutant","log_path":"x"},
            {"scenario":{"Mutant":{"name":"src/lib.rs:2:5: replace f with 0","file":"src\\lib.rs",
                "span":{"start":{"line":2,"column":5},"end":{"line":4,"column":6}},"replacement":"0"}},"summary":"CaughtMutant"},
            {"scenario":{"Mutant":{"name":"n","file":"src/a.rs","replacement":"0"}},"summary":"Timeout"},
            {"scenario":{"Mutant":{"name":"n","file":"src/a.rs","replacement":"0"}},"summary":"Unviable"}],
            "total_mutants":4,"missed":1}"#;
        let r = cargo_outcomes(json).unwrap();
        assert_eq!((r.killed, r.survived, r.timeout, r.other), (1, 1, 1, 1));
        let m = &r.mutants[0];
        assert_eq!((m.file.as_str(), m.line, m.start, m.end), ("src/lib.rs", 5, 6, 7));
        assert_eq!(m.what, "replace + with - in add");
        assert!((r.score().unwrap() - 66.666).abs() < 0.01);
        assert!(cargo_outcomes("{").is_err());

        let r = cargo_missed("src/a.rs:3:9: replace x -> i32 with 0\n\nsrc/b.rs:7: replace y\n", 4, 0, 1);
        assert_eq!((r.killed, r.survived, r.mutants.len()), (4, 2, 2));
        assert_eq!(
            (r.mutants[0].line, r.mutants[0].start, r.mutants[0].what.as_str()),
            (3, 8, "replace x -> i32 with 0")
        );
        assert_eq!((r.mutants[1].line, r.mutants[1].end), (7, 0));
        assert_eq!(Report::default().score(), None);
    }

    #[test]
    fn stryker_report() {
        let json = r#"{"schemaVersion":"1","thresholds":{"high":80,"low":60},"files":{
            "src/a.js":{"language":"javascript","source":"x","mutants":[
                {"id":"0","mutatorName":"ArithmeticOperator","replacement":"a - b","status":"Survived",
                 "location":{"start":{"line":2,"column":10},"end":{"line":2,"column":15}}},
                {"id":"1","mutatorName":"BlockStatement","replacement":"{}","status":"NoCoverage",
                 "location":{"start":{"line":4,"column":1},"end":{"line":6,"column":2}}},
                {"id":"2","mutatorName":"B","status":"Killed","location":{"start":{"line":1,"column":1},"end":{"line":1,"column":2}}},
                {"id":"3","mutatorName":"B","status":"Ignored","location":{"start":{"line":1,"column":1},"end":{"line":1,"column":2}}}]},
            "C:\\proj\\web\\b.cs":{"language":"cs","source":"","mutants":[
                {"id":7,"mutatorName":"S","replacement":"\"\"","status":"Timeout","location":{"start":{"line":1,"column":1},"end":{"line":1,"column":2}}},
                {"id":8,"mutatorName":"S","replacement":"\"\"","status":"Survived","location":{"start":{"line":1,"column":1},"end":{"line":1,"column":2}}}]}}}"#;
        let r = stryker(json, "web", "c:/proj").unwrap();
        assert_eq!((r.killed, r.survived, r.uncovered, r.timeout, r.other), (1, 2, 1, 1, 1));
        let files: Vec<&str> = r.mutants.iter().map(|m| m.file.as_str()).collect();
        assert_eq!(files, ["web/b.cs", "web/src/a.js", "web/src/a.js"]);
        assert_eq!(r.mutants[0].id, "8");
        assert_eq!(r.mutants[1].what, "ArithmeticOperator: a - b");
        assert_eq!((r.mutants[1].start, r.mutants[1].end), (9, 14));
        assert_eq!((r.mutants[2].fate, r.mutants[2].end), (Fate::Uncovered, 0));
        assert_eq!(stryker(json, "", "/elsewhere").unwrap().mutants[1].file, "src/a.js");
    }

    #[test]
    fn mutmut_3() {
        let source = "import os\n\n\ndef add(a, b):\n    # sum\n    return a + b\n\n\nclass Calc:\n    def add(self, a):\n        x = a\n        return x * 2\n";
        let mutated = "import os\n\ndef x_add__mutmut_orig(a, b):\n    # sum\n    return a + b\n\ndef x_add__mutmut_1(a, b):\n    # sum\n    return a - b\n\nx_add__mutmut_mutants = {}\n\nclass Calc:\n    def xǁCalcǁadd__mutmut_orig(self, a):\n        x = a\n        return x * 2\n\n    def xǁCalcǁadd__mutmut_1(self, a):\n        x = None\n        return x * 2\n\n    def xǁCalcǁadd__mutmut_2(self, a):\n        x = a\n        return x * 3\n";
        let meta = r#"{"exit_code_by_key":{"src.m.x_add__mutmut_1":0,"src.m.xǁCalcǁadd__mutmut_1":1,
            "src.m.xǁCalcǁadd__mutmut_2":33,"src.m.x_z__mutmut_1":null,"src.m.x_z__mutmut_2":36},"hash_by_function_name":{}}"#;
        let mut r = Report::default();
        mutmut_meta("src/m.py", meta, mutated, source, &mut r).unwrap();
        assert_eq!((r.killed, r.survived, r.uncovered, r.timeout, r.other), (1, 1, 1, 1, 1));
        assert_eq!((r.mutants[0].line, r.mutants[0].what.as_str()), (6, "return a + b → return a - b"));
        assert_eq!((r.mutants[1].line, r.mutants[1].what.as_str()), (12, "return x * 2 → return x * 3"));
        // The function's gone from the source: still listed.
        assert_eq!(mutmut_place("m.x_gone__mutmut_1", mutated, source), (1, "x_gone__mutmut_1".to_owned()));
    }

    #[test]
    fn mutmut_2() {
        let out = "To apply a mutant on disk:\n    mutmut apply <id>\n\nTo show a mutant:\n    mutmut show <id>\n\n\nTimed out ⏰ (1)\n\n---- src/a.py (1) ----\n\n9\n\nSurvived 🙁 (4)\n\n---- src/a.py (3) ----\n\n1-2, 5\n\n---- src/b.py (1) ----\n\n7\n";
        let ids: Vec<(String, u32)> = mutmut2_results(out);
        let a = "src/a.py".to_owned();
        assert_eq!(ids, [(a.clone(), 1), (a.clone(), 2), (a, 5), ("src/b.py".to_owned(), 7)]);
        let show = "--- src/a.py\n+++ src/a.py\n@@ -3,4 +3,4 @@\n \n def add(a, b):\n-    return a + b\n+    return a - b\n \n";
        assert_eq!(mutmut2_show(show), Some((5, "return a + b → return a - b".to_owned())));
        assert_eq!(mutmut2_show("nothing"), None);
    }
}
