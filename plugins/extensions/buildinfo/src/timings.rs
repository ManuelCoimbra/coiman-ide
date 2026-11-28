//! Cargo's build timings: the report `cargo build --timings` writes
//! (`target/cargo-timings/cargo-timing.html`, with its units as JSON in `const UNIT_DATA`), and
//! the `timing-info` lines `--timings=json` prints where cargo has it (nightly).

/// A unit of the build: a crate's library, binary, build script, or the build script's run.
#[derive(Clone, PartialEq, Debug)]
pub struct Unit {
    pub name: String,
    pub version: String,
    /// "", "build-script", "build-script (run)", `b "bin"`...
    pub target: String,
    /// Seconds from the build's start (None when only durations are known).
    pub start: Option<f64>,
    pub duration: f64,
}

impl Unit {
    pub fn label(&self) -> String {
        let mut s = format!("{} v{}", self.name, self.version);
        if !self.target.is_empty() {
            s.push(' ');
            s.push_str(&self.target);
        }
        s
    }
}

/// What a timings run gave.
#[derive(Default, Debug, PartialEq)]
pub struct Timings {
    pub units: Vec<Unit>,
    /// (seconds, units running, units waiting), from `CONCURRENCY_DATA`.
    pub concurrency: Vec<(f64, u32, u32)>,
    /// "2.7s", as the report says it.
    pub total_time: String,
    /// The `-j` the build ran with, and the computer's CPUs, when the report says.
    pub jobs: Option<u32>,
    pub cpus: Option<u32>,
    /// Most units running at once, as the report says.
    pub max_concurrency: Option<u32>,
    pub fresh_units: Option<u32>,
    pub dirty_units: Option<u32>,
    pub total_units: Option<u32>,
    pub profile: String,
}

// ----- a small JSON reader ------------------------------------------------------------------

#[derive(Clone, PartialEq, Debug)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn num(&self) -> Option<f64> {
        if let Json::Num(n) = self { Some(*n) } else { None }
    }

    pub fn str(&self) -> Option<&str> {
        if let Json::Str(s) = self { Some(s) } else { None }
    }
}

struct Reader<'a> {
    s: &'a [u8],
    at: usize,
    depth: usize,
}

impl Reader<'_> {
    fn space(&mut self) {
        while self.at < self.s.len() && self.s[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
    }

    fn eat(&mut self, c: u8) -> Option<()> {
        self.space();
        (self.s.get(self.at) == Some(&c)).then(|| self.at += 1)
    }

    fn value(&mut self) -> Option<Json> {
        self.space();
        self.depth += 1;
        if self.depth > 64 {
            return None;
        }
        let v = match *self.s.get(self.at)? {
            b'{' => {
                self.at += 1;
                let mut fields = Vec::new();
                if self.eat(b'}').is_none() {
                    loop {
                        self.space();
                        let Json::Str(key) = self.string()? else { return None };
                        self.eat(b':')?;
                        fields.push((key, self.value()?));
                        if self.eat(b',').is_none() {
                            self.eat(b'}')?;
                            break;
                        }
                    }
                }
                Json::Obj(fields)
            }
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                if self.eat(b']').is_none() {
                    loop {
                        items.push(self.value()?);
                        if self.eat(b',').is_none() {
                            self.eat(b']')?;
                            break;
                        }
                    }
                }
                Json::Arr(items)
            }
            b'"' => self.string()?,
            b't' => self.word("true", Json::Bool(true))?,
            b'f' => self.word("false", Json::Bool(false))?,
            b'n' => self.word("null", Json::Null)?,
            _ => {
                let start = self.at;
                while self.at < self.s.len()
                    && matches!(self.s[self.at], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')
                {
                    self.at += 1;
                }
                Json::Num(std::str::from_utf8(&self.s[start..self.at]).ok()?.parse().ok()?)
            }
        };
        self.depth -= 1;
        Some(v)
    }

    fn word(&mut self, w: &str, v: Json) -> Option<Json> {
        self.s[self.at..].starts_with(w.as_bytes()).then(|| {
            self.at += w.len();
            v
        })
    }

    fn string(&mut self) -> Option<Json> {
        if self.s.get(self.at) != Some(&b'"') {
            return None;
        }
        self.at += 1;
        let mut out = Vec::new();
        loop {
            let c = *self.s.get(self.at)?;
            self.at += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    let e = *self.s.get(self.at)?;
                    self.at += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'r' => out.push(b'\r'),
                        b'b' | b'f' => {}
                        b'u' => {
                            let hex = std::str::from_utf8(self.s.get(self.at..self.at + 4)?).ok()?;
                            self.at += 4;
                            let c = char::from_u32(u32::from_str_radix(hex, 16).ok()?).unwrap_or('\u{fffd}');
                            out.extend_from_slice(c.to_string().as_bytes());
                        }
                        other => out.push(other),
                    }
                }
                _ => out.push(c),
            }
        }
        Some(Json::Str(String::from_utf8_lossy(&out).into_owned()))
    }
}

/// Reads one JSON value from the start of `text`; also how many bytes it took.
pub fn json(text: &str) -> Option<(Json, usize)> {
    let mut r = Reader { s: text.as_bytes(), at: 0, depth: 0 };
    let v = r.value()?;
    Some((v, r.at))
}

// ----- the HTML report ----------------------------------------------------------------------

/// The value after `const NAME = ` in the report's script.
fn constant(html: &str, name: &str) -> Option<Json> {
    let at = html.find(&format!("const {name} = "))? + name.len() + 9;
    json(&html[at..]).map(|(v, _)| v)
}

/// The cell after `<td>LABEL:</td>` in the report's summary table, tags removed.
fn summary(html: &str, label: &str) -> Option<String> {
    let key = format!("<td>{label}:</td>");
    let at = html.find(&key)? + key.len();
    let rest = html[at..].trim_start().strip_prefix("<td>")?;
    let cell = &rest[..rest.find("</td>")?];
    let mut out = String::new();
    let mut tag = false;
    for c in cell.chars() {
        match c {
            '<' => tag = true,
            '>' => {
                tag = false;
                out.push(' ');
            }
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    Some(out.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn first_number(s: &str) -> Option<u32> {
    let digits: String = s.trim_start().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The number after `key=` ("jobs=2 ncpu=12").
fn after_key(s: &str, key: &str) -> Option<u32> {
    first_number(&s[s.find(key)? + key.len()..])
}

/// Reads `cargo-timing.html`. None when it isn't one.
pub fn parse_html(html: &str) -> Option<Timings> {
    let Some(Json::Arr(items)) = constant(html, "UNIT_DATA") else { return None };
    let units = items
        .iter()
        .filter_map(|u| {
            Some(Unit {
                name: u.get("name")?.str()?.to_owned(),
                version: u.get("version").and_then(Json::str).unwrap_or("").to_owned(),
                target: u.get("target").and_then(Json::str).unwrap_or("").trim().to_owned(),
                start: u.get("start").and_then(Json::num),
                duration: u.get("duration").and_then(Json::num).unwrap_or(0.0),
            })
        })
        .collect();
    let concurrency = match constant(html, "CONCURRENCY_DATA") {
        Some(Json::Arr(points)) => points
            .iter()
            .filter_map(|p| {
                let n = |k: &str| p.get(k).and_then(Json::num).unwrap_or(0.0) as u32;
                Some((p.get("t")?.num()?, n("active"), n("waiting")))
            })
            .collect(),
        _ => Vec::new(),
    };
    // "2 (jobs=2 ncpu=12)" in cargo 1.7x and later; older reports had a "Jobs:" row.
    let max = summary(html, "Max concurrency").or_else(|| summary(html, "Max (global) concurrency"));
    let jobs = max
        .as_deref()
        .and_then(|m| after_key(m, "jobs="))
        .or_else(|| summary(html, "Jobs").as_deref().and_then(first_number));
    let cpus = max.as_deref().and_then(|m| after_key(m, "ncpu="));
    let count = |label: &str| summary(html, label).as_deref().and_then(first_number);
    Some(Timings {
        units,
        concurrency,
        total_time: summary(html, "Total time").unwrap_or_default(),
        jobs,
        cpus,
        max_concurrency: max.as_deref().and_then(first_number),
        fresh_units: count("Fresh units"),
        dirty_units: count("Dirty units"),
        total_units: count("Total units"),
        profile: summary(html, "Profile").unwrap_or_default(),
    })
}

/// The units in `{"reason":"timing-info",...}` lines (`--timings=json`): durations only.
pub fn parse_json_lines(output: &str) -> Vec<Unit> {
    output
        .lines()
        .filter(|l| l.contains("\"timing-info\""))
        .filter_map(|l| {
            let (v, _) = json(l.trim())?;
            if v.get("reason")?.str()? != "timing-info" {
                return None;
            }
            let target = v.get("target")?;
            let name = target.get("name")?.str()?.to_owned();
            let kind = match target.get("kind") {
                Some(Json::Arr(k)) => k.iter().filter_map(Json::str).collect::<Vec<_>>().join(","),
                _ => String::new(),
            };
            // "path+file:///C:/x/a#0.1.0" or "registry+...#serde@1.0.0".
            let id = v.get("package_id").and_then(Json::str).unwrap_or("");
            let version = id.rsplit(['#', '@']).next().unwrap_or("").to_owned();
            let mode = v.get("mode").and_then(Json::str).unwrap_or("");
            let target = match (kind.as_str(), mode) {
                ("lib" | "rlib", "build") => String::new(),
                (_, "run-custom-build") => "build-script (run)".to_owned(),
                (k, _) => k.to_owned(),
            };
            Some(Unit { name, version, target, start: None, duration: v.get("duration")?.num()? })
        })
        .collect()
}

/// Whether a failed run means `--timings=json` (or `-Z`) isn't in this cargo, so it is run
/// again with plain `--timings`.
pub fn json_unsupported(output: &str) -> bool {
    let o = output.to_ascii_lowercase();
    [
        "unexpected value",
        "only accepted on the nightly",
        "unstable",
        "invalid value",
        "unknown -z flag",
        "-z unstable-options",
    ]
    .iter()
    .any(|s| o.contains(s))
}

/// Where cargo saved the report ("Timing report saved to <path>").
pub fn report_path(output: &str) -> Option<String> {
    output.lines().rev().find_map(|l| l.split_once("Timing report saved to ").map(|(_, p)| p.trim().to_owned()))
}

impl Timings {
    /// How long the build took, in seconds: the end of its last unit.
    pub fn span(&self) -> f64 {
        self.units.iter().map(|u| u.start.unwrap_or(0.0) + u.duration).fold(0.0, f64::max)
    }

    /// The longest units first, at most `n`.
    pub fn longest(&self, n: usize) -> Vec<&Unit> {
        let mut v: Vec<&Unit> = self.units.iter().collect();
        v.sort_by(|a, b| b.duration.total_cmp(&a.duration));
        v.truncate(n);
        v
    }

    /// Units running at `samples` even steps over the build (from their starts and durations).
    pub fn running(&self, samples: usize) -> Vec<f64> {
        let span = self.span();
        if span <= 0.0 || samples == 0 || self.units.iter().all(|u| u.start.is_none()) {
            return Vec::new();
        }
        (0..samples)
            .map(|i| {
                let t = span * (i as f64 + 0.5) / samples as f64;
                self.units.iter().filter(|u| u.start.is_some_and(|s| s <= t && t < s + u.duration)).count() as f64
            })
            .collect()
    }

    /// Units ready but waiting for a free job, at the same steps (from `CONCURRENCY_DATA`).
    pub fn waiting(&self, samples: usize) -> Vec<f64> {
        let span = self.span();
        if span <= 0.0 || samples == 0 || self.concurrency.is_empty() {
            return Vec::new();
        }
        (0..samples)
            .map(|i| {
                let t = span * (i as f64 + 0.5) / samples as f64;
                self.concurrency.iter().take_while(|(at, ..)| *at <= t).last().map_or(0.0, |(_, _, w)| f64::from(*w))
            })
            .collect()
    }

    /// The most units running at once, from the units when the report didn't say.
    pub fn peak(&self) -> u32 {
        self.max_concurrency.unwrap_or_else(|| self.running(400).into_iter().fold(0.0, f64::max) as u32)
    }

    /// Busy time of all units over the build's time: how many jobs were busy on average.
    pub fn average_parallelism(&self) -> f64 {
        let span = self.span();
        if span <= 0.0 { 0.0 } else { self.units.iter().map(|u| u.duration).sum::<f64>() / span }
    }
}

/// "0.4s", "12.3s", "2m 05s".
pub fn seconds(s: f64) -> String {
    if s < 60.0 {
        format!("{s:.1}s")
    } else {
        let whole = s.round() as u64;
        format!("{}m {:02}s", whole / 60, whole % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts of a report cargo 1.99 wrote for a two-crate workspace (`a` with a build
    /// script, `b` a binary using it), built with `-j 2`.
    pub const REPORT: &str = r#"<html><body><table class="my-table summary-table">
<tr>
<td>Targets:</td><td>a 0.1.0 (lib)<br>b 0.1.0 ( b "bin")</td>
</tr>
<tr>
<td>Profile:</td><td>dev</td>
</tr>
<tr>
<td>Fresh units:</td><td>0</td>
</tr>
<tr>
<td>Dirty units:</td><td>4</td>
</tr>
<tr>
<td>Total units:</td><td>4</td>
</tr>
<tr>
<td>Max concurrency:</td><td>2 (jobs=2 ncpu=12)</td>
</tr>
<tr>
<td>Total time:</td><td>2.7s</td>
</tr>
</table>
<script>
const UNIT_DATA = [
  {
    "i": 1, "name": "a", "version": "0.1.0", "mode": "todo", "target": " build-script",
    "features": [], "start": 0.31, "duration": 0.94, "unblocked_units": [2], "unblocked_rmeta_units": [], "sections": null
  },
  {
    "i": 2, "name": "a", "version": "0.1.0", "mode": "run-custom-build", "target": " build-script (run)",
    "features": [], "start": 1.25, "duration": 0.26, "unblocked_units": [0], "unblocked_rmeta_units": [], "sections": null
  },
  {
    "i": 0, "name": "a", "version": "0.1.0", "mode": "todo", "target": "", "features": [], "start": 1.5, "duration": 0.24,
    "unblocked_units": [3], "unblocked_rmeta_units": [],
    "sections": [["frontend", {"start": 0.0, "end": 0.1}], ["codegen", {"start": 0.1, "end": 0.24}]]
  },
  {
    "i": 3, "name": "b", "version": "0.1.0", "mode": "todo", "target": " b \"bin\"", "features": [],
    "start": 1.74, "duration": 1.0, "unblocked_units": [], "unblocked_rmeta_units": [], "sections": null
  }
];
const CONCURRENCY_DATA = [
  {"t": 0.31, "active": 1, "waiting": 0, "inactive": 3},
  {"t": 1.25, "active": 1, "waiting": 0, "inactive": 2},
  {"t": 1.5, "active": 2, "waiting": 1, "inactive": 1},
  {"t": 1.74, "active": 1, "waiting": 0, "inactive": 0}
];
const CPU_USAGE = [[0.0, 12.5]];
</script></body></html>"#;

    #[test]
    fn report() {
        let t = parse_html(REPORT).unwrap();
        assert_eq!(t.units.len(), 4);
        assert_eq!(t.units[0].label(), "a v0.1.0 build-script");
        assert_eq!(t.units[3].label(), "b v0.1.0 b \"bin\"");
        assert_eq!(t.units[3].start, Some(1.74));
        assert_eq!(t.total_time, "2.7s");
        assert_eq!((t.jobs, t.cpus, t.max_concurrency), (Some(2), Some(12), Some(2)));
        assert_eq!((t.fresh_units, t.dirty_units, t.total_units), (Some(0), Some(4), Some(4)));
        assert_eq!(t.profile, "dev");
        assert_eq!(t.concurrency.len(), 4);
        assert_eq!(t.concurrency[2], (1.5, 2, 1));
        assert!((t.span() - 2.74).abs() < 1e-9);
    }

    #[test]
    fn longest_first() {
        let t = parse_html(REPORT).unwrap();
        let l: Vec<String> = t.longest(2).iter().map(|u| u.name.clone() + &u.target).collect();
        assert_eq!(l, ["bb \"bin\"", "abuild-script"]);
    }

    #[test]
    fn running_over_time() {
        let t = parse_html(REPORT).unwrap();
        let r = t.running(274);
        assert_eq!(r.len(), 274);
        assert_eq!(r[0], 0.0); // 0.005s: nothing yet
        assert_eq!(r[100], 1.0); // ~1.0s: the build script compiles
        assert_eq!(r[150], 2.0); // 1.505s: the build script's run ends as a's library starts
        assert_eq!(r[160], 1.0); // 1.605s: a's library alone
        assert_eq!(r.iter().cloned().fold(0.0, f64::max), 2.0);
        assert_eq!(t.peak(), 2);
        let w = t.waiting(274);
        assert_eq!(w[160], 1.0);
        assert_eq!(w[200], 0.0);
        assert!((t.average_parallelism() - 2.44 / 2.74).abs() < 1e-9);
    }

    #[test]
    fn older_jobs_row() {
        let html = REPORT
            .replace(
                "<td>Max concurrency:</td><td>2 (jobs=2 ncpu=12)</td>",
                "<td>Max (global) concurrency:</td><td>3</td>",
            )
            .replace("<td>Profile:</td>", "<td>Jobs:</td><td>8</td></tr><tr><td>Profile:</td>");
        let t = parse_html(&html).unwrap();
        assert_eq!((t.jobs, t.cpus, t.max_concurrency), (Some(8), None, Some(3)));
    }

    #[test]
    fn not_a_report() {
        assert!(parse_html("<html>nothing</html>").is_none());
        assert!(parse_html("const UNIT_DATA = [ {broken").is_none());
    }

    #[test]
    fn json_reader() {
        let (v, n) = json(r#"{"a": [1, 2.5e1, -3], "b": "x\"y\\z\u00e9", "c": null, "d": true} tail"#).unwrap();
        assert_eq!(&r#"{"a": [1, 2.5e1, -3], "b": "x\"y\\z\u00e9", "c": null, "d": true} tail"#[n..], " tail");
        assert_eq!(v.get("a"), Some(&Json::Arr(vec![Json::Num(1.0), Json::Num(25.0), Json::Num(-3.0)])));
        assert_eq!(v.get("b").and_then(Json::str), Some("x\"y\\zé"));
        assert_eq!(v.get("c"), Some(&Json::Null));
        assert_eq!(v.get("d"), Some(&Json::Bool(true)));
        assert!(json("[1, 2").is_none());
        assert!(json(&"[".repeat(100)).is_none());
    }

    #[test]
    fn json_lines() {
        let out = r#"   Compiling a v0.1.0
{"reason":"timing-info","package_id":"path+file:///C:/x/a#0.1.0","target":{"kind":["lib"],"crate_types":["lib"],"name":"a","src_path":"C:\\x\\a\\src\\lib.rs"},"mode":"build","duration":0.24,"rmeta_time":0.1}
{"reason":"timing-info","package_id":"registry+https://github.com/rust-lang/crates.io-index#serde@1.0.210","target":{"kind":["custom-build"],"name":"build-script-build"},"mode":"run-custom-build","duration":0.3}
{"reason":"compiler-artifact","package_id":"x"}
"#;
        let u = parse_json_lines(out);
        assert_eq!(u.len(), 2);
        assert_eq!((u[0].name.as_str(), u[0].version.as_str(), u[0].target.as_str()), ("a", "0.1.0", ""));
        assert_eq!(
            (u[1].version.as_str(), u[1].target.as_str(), u[1].duration),
            ("1.0.210", "build-script (run)", 0.3)
        );
        assert!(u.iter().all(|u| u.start.is_none()));
        let t = Timings { units: u, ..Timings::default() };
        assert!(t.running(10).is_empty());
    }

    #[test]
    fn json_fallback() {
        assert!(json_unsupported("error: unexpected value 'html,json' for '--timings' found; no more were expected"));
        assert!(json_unsupported(
            "error: the `-Z` flag is only accepted on the nightly channel of Cargo, but this is the `stable` channel"
        ));
        assert!(!json_unsupported("error[E0308]: mismatched types"));
    }

    #[test]
    fn saved_to() {
        let out = "   Compiling a v0.1.0\n      Timing report saved to C:\\x\\target\\cargo-timings\\cargo-timing-2026.html\n    Finished\n";
        assert_eq!(report_path(out).as_deref(), Some(r"C:\x\target\cargo-timings\cargo-timing-2026.html"));
        assert_eq!(report_path("nothing"), None);
    }

    #[test]
    fn times() {
        assert_eq!(seconds(0.43), "0.4s");
        assert_eq!(seconds(59.94), "59.9s");
        assert_eq!(seconds(125.2), "2m 05s");
    }
}
