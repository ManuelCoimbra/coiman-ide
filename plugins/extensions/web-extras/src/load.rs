//! Load and stress tests: how k6, oha, hey, ab and wrk are started for a number of requests, what
//! each prints read into one kind of result, the limits, and k6 scripts and commands to keep.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::net::{self, Target, is_secret};
use crate::request;

/// In the order tried.
pub const TOOLS: [Tool; 5] = [Tool::Oha, Tool::K6, Tool::Hey, Tool::Ab, Tool::Wrk];

/// Requests in all, and at once, to this computer and to others.
pub const LOCAL: (u64, u64) = (100_000, 500);
pub const FAR: (u64, u64) = (10_000, 50);
pub const MOST_STEPS: u64 = 10;
pub const MOST_SECONDS: u64 = 60;
/// A body wrk gets in its environment.
const WRK_BODY: usize = 20_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tool {
    Oha,
    K6,
    Hey,
    Ab,
    Wrk,
}

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Tool::Oha => "oha",
            Tool::K6 => "k6",
            Tool::Hey => "hey",
            Tool::Ab => "ab",
            Tool::Wrk => "wrk",
        }
    }

    pub fn named(name: &str) -> Option<Tool> {
        TOOLS.into_iter().find(|t| t.name() == name)
    }
}

/// What is sent, its values filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub target: Target,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
    /// Why it can't be on a command line: "Authorization holds a secret". None when it can.
    pub secret: Option<String>,
}

/// So many requests, so many at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub requests: u64,
    pub at_once: u64,
}

/// A program to start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Call {
    pub args: Vec<String>,
    pub stdin: String,
    pub env: Vec<(String, String)>,
    /// Written in the extension's own folder, where it runs.
    pub files: Vec<(String, String)>,
}

/// What a run came to. Times are in milliseconds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub requests: u64,
    /// With no answer, or one that says no (a status from 400; for ab and wrk from 300).
    pub errors: u64,
    pub seconds: f64,
    pub rps: f64,
    pub average: Option<f64>,
    pub p50: Option<f64>,
    pub p90: Option<f64>,
    pub p95: Option<f64>,
    pub p99: Option<f64>,
    pub max: Option<f64>,
    /// "200 × 990", "connection refused × 10".
    pub answers: Vec<(String, u64)>,
}

impl Outcome {
    /// Errors in a hundred.
    pub fn error_rate(&self) -> f64 {
        if self.requests == 0 { 100.0 } else { self.errors as f64 * 100.0 / self.requests as f64 }
    }
}

/// What's wrong with a plan, by whose computer it's for.
pub fn check(target: &Target, steps: &[Step]) -> Result<(), String> {
    let local = target.is_local();
    let (most, most_at_once) = if local { LOCAL } else { FAR };
    let whose = if local { "this computer".to_owned() } else { target.name() };
    let total: u64 = steps.iter().map(|s| s.requests).sum();
    if steps.is_empty() || steps.iter().any(|s| s.requests == 0 || s.at_once == 0) {
        return Err("Type how many requests, and how many at once: 1 or more".to_owned());
    }
    if total > most {
        return Err(format!(
            "{} is too many for {whose}: {} at most",
            net::count(total, "request", "requests"),
            net::thousands(most)
        ));
    }
    if let Some(s) = steps.iter().find(|s| s.at_once > most_at_once) {
        return Err(format!("{} at once is too many for {whose}: {most_at_once} at most", s.at_once));
    }
    if steps.iter().any(|s| s.at_once > s.requests) {
        return Err("There are fewer requests than go at once".to_owned());
    }
    Ok(())
}

/// The steps of a stress test: the load from one number at once to another, in even steps.
pub fn ramp(from: u64, to: u64, steps: u64, requests: u64) -> Result<Vec<Step>, String> {
    if !(2..=MOST_STEPS).contains(&steps) {
        return Err(format!("Type the steps, from 2 to {MOST_STEPS}"));
    }
    if from == 0 || to <= from {
        return Err("The load goes up: from 1 or more at once, to more than that".to_owned());
    }
    if to > LOCAL.1 {
        return Err(format!("{to} at once is too many: {} at most", LOCAL.1));
    }
    let mut at: Vec<u64> = (0..steps).map(|i| from + (to - from) * i / (steps - 1)).collect();
    at.dedup();
    // Each step sends what was asked, but never fewer than go at once.
    Ok(at.into_iter().map(|at_once| Step { requests: requests.max(at_once), at_once }).collect())
}

/// How a tool is started. `inline` puts the body on the command line (for a command to copy).
pub fn call(tool: Tool, r: &Request, step: Step, seconds: u64, old_oha: bool, inline: bool) -> Result<Call, String> {
    let mut c = Call::default();
    if let (Some(why), Tool::Oha | Tool::Hey | Tool::Ab) = (&r.secret, tool)
        && !inline
    {
        return Err(format!(
            "{why}, and {} takes it on its command line, where other programs can see it: use k6 or wrk",
            tool.name()
        ));
    }
    let mut add = |args: &[&str]| c.args.extend(args.iter().map(|a| (*a).to_owned()));
    let (n, at_once) = (step.requests.to_string(), step.at_once.to_string());
    let url = r.target.url();
    let body_file = "load-body";
    match tool {
        Tool::Oha => {
            add(&["--no-tui"]);
            if !inline {
                add(if old_oha { &["--json"] } else { &["--output-format", "json"] });
            }
            add(&["-n", &n, "-c", &at_once, "--redirect", "0", "-t", "10s", "-m", &r.method]);
            for (k, v) in &r.headers {
                add(&["-H", &format!("{k}: {v}")]);
            }
            match &r.body {
                Some(b) if inline => add(&["-d", b]),
                Some(_) => add(&["-D", body_file]),
                None => {}
            }
            add(&[&url]);
        }
        Tool::Hey => {
            add(&["-n", &n, "-c", &at_once, "-disable-redirects", "-t", "10", "-m", &r.method]);
            for (k, v) in &r.headers {
                // hey has its own option for this one, and sends text/html without it.
                if k.eq_ignore_ascii_case("content-type") {
                    add(&["-T", v]);
                } else {
                    add(&["-H", &format!("{k}: {v}")]);
                }
            }
            match &r.body {
                Some(b) if inline => add(&["-d", b]),
                Some(_) => add(&["-D", body_file]),
                None => {}
            }
            add(&[&url]);
        }
        Tool::Ab => {
            // -l: an answer of another length is no error.
            add(&["-q", "-l", "-n", &n, "-c", &at_once, "-s", "10"]);
            if r.body.is_some() {
                if inline {
                    return Err("ab reads the body from a file: write a k6 script instead".to_owned());
                }
                add(&["-p", body_file]);
            }
            // After -p, which says POST.
            match r.method.as_str() {
                "GET" if r.body.is_none() => {}
                "POST" if r.body.is_some() => {}
                "HEAD" => add(&["-i"]),
                m => add(&["-m", m]),
            }
            for (k, v) in &r.headers {
                if k.eq_ignore_ascii_case("content-type") {
                    add(&["-T", v]);
                } else {
                    add(&["-H", &format!("{k}: {v}")]);
                }
            }
            add(&[&url]);
        }
        Tool::K6 => {
            add(&["run", "--quiet", "--no-usage-report", "--address", "", "-"]);
            c.stdin = k6_run(r, step);
            return Ok(c);
        }
        Tool::Wrk => {
            let threads = step.at_once.min(4).to_string();
            let time = format!("{seconds}s");
            add(&[
                "-t",
                &threads,
                "-c",
                &at_once,
                "-d",
                &time,
                "--timeout",
                "10s",
                "--latency",
                "-s",
                "load.lua",
                &url,
            ]);
            let mut lua = format!("wrk.method = {}\n", lua_text(&r.method));
            for (i, (k, v)) in r.headers.iter().enumerate() {
                let _ = writeln!(lua, "wrk.headers[{}] = os.getenv(\"COIMAN_HEADER_{i}\")", lua_text(k));
                c.env.push((format!("COIMAN_HEADER_{i}"), v.clone()));
            }
            if let Some(b) = &r.body {
                if b.len() > WRK_BODY {
                    return Err(format!("wrk takes bodies up to {} bytes here", net::thousands(WRK_BODY as u64)));
                }
                lua.push_str("wrk.body = os.getenv(\"COIMAN_BODY\")\n");
                c.env.push(("COIMAN_BODY".into(), b.clone()));
            }
            c.files.push(("load.lua".into(), lua));
            return Ok(c);
        }
    }
    if let Some(b) = &r.body
        && !inline
    {
        c.files.push((body_file.into(), b.clone()));
    }
    Ok(c)
}

fn lua_text(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

const K6_MARK: &str = "@@coiman-k6@@";

/// The script a run gives k6 on its standard input, the request in it.
fn k6_run(r: &Request, step: Step) -> String {
    let request = serde_json::json!({"method": r.method, "url": r.target.url(), "body": r.body,
        "headers": r.headers.iter().cloned().collect::<std::collections::BTreeMap<_, _>>()});
    format!(
        "import http from 'k6/http';\n\
         const r = {request};\n\
         export const options = {{\n  \
           scenarios: {{ load: {{ executor: 'shared-iterations', vus: {}, iterations: {}, maxDuration: '10m' }} }},\n  \
           summaryTrendStats: ['avg', 'min', 'med', 'max', 'p(90)', 'p(95)', 'p(99)'],\n\
         }};\n\
         export default function () {{\n  \
           http.request(r.method, r.url, r.body, {{ headers: r.headers, redirects: 0, timeout: '10s' }});\n\
         }}\n\
         export function handleSummary(data) {{\n  return {{ stdout: '{K6_MARK}' + JSON.stringify(data) + '\\n' }};\n}}\n",
        step.at_once, step.requests
    )
}

// ----- what they print ----------------------------------------------------------------------

/// What a tool's run came to, from what it printed.
pub fn read(tool: Tool, code: Option<i32>, stdout: &str, stderr: &str) -> Result<Outcome, String> {
    let out = match tool {
        Tool::Oha => read_oha(stdout),
        Tool::K6 => read_k6(stdout),
        Tool::Hey => read_hey(stdout),
        Tool::Ab => read_ab(stdout),
        Tool::Wrk => read_wrk(stdout),
    };
    match out {
        Some(o) if o.requests > 0 => Ok(o),
        _ => {
            let said = stderr.lines().chain(stdout.lines()).map(str::trim);
            let mut said: Vec<&str> = said
                .filter(|l| !l.is_empty() && !l.starts_with("This is ApacheBench") && !l.contains("Copyright"))
                .collect();
            // The line that says what's wrong, else the last ones.
            if let Some(l) = said.iter().find(|l| {
                let l = l.to_ascii_lowercase();
                l.contains("error") || l.contains("refused") || l.contains("unable") || l.contains("unexpected")
            }) {
                said = vec![l];
            }
            let last = said[said.len().saturating_sub(3)..].join(" ");
            Err(match (code, last.is_empty()) {
                (None, _) => "Stopped".to_owned(),
                (Some(c), true) => format!("{} said nothing (exit code {c})", tool.name()),
                (Some(c), false) => format!("{} (exit code {c}): {}", tool.name(), net::cut(&last, 600)),
            })
        }
    }
}

fn read_oha(text: &str) -> Option<Outcome> {
    let v: Value = serde_json::from_str(text.get(text.find('{')?..)?.trim()).ok()?;
    let s = &v["summary"];
    let p = &v["latencyPercentiles"];
    let ms = |v: &Value| v.as_f64().map(|s| s * 1000.0);
    let mut out = Outcome {
        seconds: s["total"].as_f64()?,
        rps: s["requestsPerSec"].as_f64().unwrap_or(0.0),
        average: ms(&s["average"]),
        max: ms(&s["slowest"]),
        p50: ms(&p["p50"]),
        p90: ms(&p["p90"]),
        p95: ms(&p["p95"]),
        p99: ms(&p["p99"]),
        ..Outcome::default()
    };
    for (status, n) in v["statusCodeDistribution"].as_object()? {
        let n = n.as_u64()?;
        out.requests += n;
        if status.parse::<u16>().is_ok_and(|s| s >= 400) {
            out.errors += n;
        }
        out.answers.push((status.clone(), n));
    }
    for (why, n) in v["errorDistribution"].as_object().into_iter().flatten() {
        let n = n.as_u64()?;
        out.requests += n;
        out.errors += n;
        out.answers.push((why.clone(), n));
    }
    Some(out)
}

fn read_k6(text: &str) -> Option<Outcome> {
    let json = text.split_once(K6_MARK)?.1;
    let v: Value = serde_json::from_str(json.lines().next()?).ok()?;
    let m = &v["metrics"];
    let d = &m["http_req_duration"]["values"];
    let requests = m["http_reqs"]["values"]["count"].as_f64()? as u64;
    // A rate's "passes" are the requests that failed.
    let failed = &m["http_req_failed"]["values"];
    let errors = failed["passes"]
        .as_f64()
        .or_else(|| failed["rate"].as_f64().map(|r| r * requests as f64))
        .unwrap_or(0.0)
        .round() as u64;
    let rps = m["http_reqs"]["values"]["rate"].as_f64().unwrap_or(0.0);
    let seconds = v["state"]["testRunDurationMs"].as_f64().map(|ms| ms / 1000.0);
    Some(Outcome {
        requests,
        errors,
        seconds: seconds.unwrap_or(if rps > 0.0 { requests as f64 / rps } else { 0.0 }),
        rps,
        average: d["avg"].as_f64(),
        max: d["max"].as_f64(),
        p50: d["med"].as_f64().or_else(|| d["p(50)"].as_f64()),
        p90: d["p(90)"].as_f64(),
        p95: d["p(95)"].as_f64(),
        p99: d["p(99)"].as_f64(),
        answers: vec![("answered".into(), requests.saturating_sub(errors)), ("failed".into(), errors)]
            .into_iter()
            .filter(|(_, n)| *n > 0)
            .collect(),
    })
}

fn read_hey(text: &str) -> Option<Outcome> {
    let mut out = Outcome::default();
    let mut part = "";
    for line in text.lines().map(str::trim) {
        if line.ends_with(':') && !line.contains('\t') {
            part = line;
            continue;
        }
        let first = |s: &str| s.split_whitespace().next().and_then(|n| n.parse::<f64>().ok());
        match part {
            "Summary:" => {
                if let Some((k, v)) = line.split_once(':') {
                    match k {
                        "Total" => out.seconds = first(v)?,
                        "Slowest" => out.max = first(v).map(|s| s * 1000.0),
                        "Average" => out.average = first(v).map(|s| s * 1000.0),
                        "Requests/sec" => out.rps = first(v)?,
                        _ => {}
                    }
                }
            }
            "Latency distribution:" => {
                // "50% in 0.0020 secs" (newer ones print "50%% in").
                let Some((p, rest)) = line.split_once('%') else { continue };
                let ms = rest.split_whitespace().find_map(|w| w.parse::<f64>().ok()).map(|s| s * 1000.0);
                match p {
                    "50" => out.p50 = ms,
                    "90" => out.p90 = ms,
                    "95" => out.p95 = ms,
                    "99" => out.p99 = ms,
                    _ => {}
                }
            }
            "Status code distribution:" => {
                if let Some((status, rest)) = line.strip_prefix('[').and_then(|l| l.split_once(']')) {
                    let n = first(rest).unwrap_or(0.0) as u64;
                    out.requests += n;
                    if status.parse::<u16>().is_ok_and(|s| s >= 400) {
                        out.errors += n;
                    }
                    out.answers.push((status.to_owned(), n));
                }
            }
            "Error distribution:" => {
                if let Some((n, why)) = line.strip_prefix('[').and_then(|l| l.split_once(']')) {
                    let n = n.parse().unwrap_or(0);
                    out.requests += n;
                    out.errors += n;
                    out.answers.push((why.trim().to_owned(), n));
                }
            }
            _ => {}
        }
    }
    Some(out)
}

fn read_ab(text: &str) -> Option<Outcome> {
    let mut out = Outcome::default();
    let mut no = 0;
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |i: usize| words.get(i).and_then(|w| w.parse::<f64>().ok());
        if line.starts_with("Complete requests:") {
            out.requests = number(2)? as u64;
        } else if line.starts_with("Failed requests:") {
            out.errors += number(2)? as u64;
        } else if line.starts_with("Non-2xx responses:") {
            no = number(2)? as u64;
            out.errors += no;
        } else if line.starts_with("Time taken for tests:") {
            out.seconds = number(4)?;
        } else if line.starts_with("Requests per second:") {
            out.rps = number(3)?;
        } else if line.starts_with("Time per request:") && out.average.is_none() {
            // The first of the two is what a request took.
            out.average = number(3);
        } else if let [p, ms, ..] = words[..]
            && let Some(p) = p.strip_suffix('%')
        {
            let ms = ms.parse::<f64>().ok();
            match p {
                "50" => out.p50 = ms,
                "90" => out.p90 = ms,
                "95" => out.p95 = ms,
                "99" => out.p99 = ms,
                "100" => out.max = ms,
                _ => {}
            }
        }
    }
    // One that failed may be counted in both.
    out.errors = out.errors.min(out.requests);
    out.answers = vec![
        ("2xx".into(), out.requests - out.errors),
        ("not 2xx".into(), no),
        ("failed".into(), out.errors - no.min(out.errors)),
    ]
    .into_iter()
    .filter(|(_, n)| *n > 0)
    .collect();
    Some(out)
}

/// "635.91us", "12.92ms", "1.20s" or "1.00m", in milliseconds.
fn wrk_time(s: &str) -> Option<f64> {
    let at = s.find(|c: char| c.is_ascii_alphabetic())?;
    let n: f64 = s[..at].parse().ok()?;
    Some(match &s[at..] {
        "us" => n / 1000.0,
        "ms" => n,
        "s" => n * 1000.0,
        "m" => n * 60_000.0,
        "h" => n * 3_600_000.0,
        _ => return None,
    })
}

fn read_wrk(text: &str) -> Option<Outcome> {
    let mut out = Outcome::default();
    for line in text.lines().map(str::trim) {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            ["Latency", avg, _, max, ..] if avg != "Distribution" => {
                out.average = wrk_time(avg);
                out.max = wrk_time(max);
            }
            ["50%", t] => out.p50 = wrk_time(t),
            ["90%", t] => out.p90 = wrk_time(t),
            ["95%", t] => out.p95 = wrk_time(t),
            ["99%", t] => out.p99 = wrk_time(t),
            [n, "requests", "in", t, ..] => {
                out.requests = n.parse().ok()?;
                out.seconds = wrk_time(t.trim_end_matches(','))? / 1000.0;
            }
            ["Socket", "errors:", ..] => {
                for w in words[2..].chunks(2) {
                    if let [what, n] = w {
                        let n: u64 = n.trim_end_matches(',').parse().ok()?;
                        out.errors += n;
                        if n > 0 {
                            out.answers.push((format!("{what} failed"), n));
                        }
                    }
                }
                // Those that got no answer aren't among wrk's requests.
                out.requests += out.errors;
            }
            ["Non-2xx", .., n] => {
                let n: u64 = n.parse().ok()?;
                out.errors += n;
                out.answers.push(("not 2xx or 3xx".into(), n));
            }
            ["Requests/sec:", n] => out.rps = n.parse().ok()?,
            _ => {}
        }
    }
    let good = out.requests.saturating_sub(out.errors);
    if good > 0 {
        out.answers.insert(0, ("2xx or 3xx".into(), good));
    }
    Some(out)
}

// ----- to keep ------------------------------------------------------------------------------

/// Text of a `.http` file as a JavaScript expression: its variables filled in where they're
/// plain, read from k6's environment (`__ENV.name`) where they aren't.
fn js(text: &str, vars: &[(String, String)], depth: usize, needs: &mut Vec<String>) -> String {
    let quote = |s: &str| serde_json::to_string(s).unwrap_or_default();
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("{{") {
        let Some((name, tail)) = after.split_once("}}") else { break };
        if !before.is_empty() {
            parts.push(quote(before));
        }
        rest = tail;
        let name = name.trim();
        let words: Vec<&str> = name.split_whitespace().collect();
        let number = |i: usize, or: i64| words.get(i).and_then(|w| w.parse::<i64>().ok()).unwrap_or(or);
        let plain = vars.iter().rev().find(|(n, _)| n == name).filter(|_| !is_secret(name) && depth < 8);
        let mut environment = |name: &str| {
            let name: String =
                name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
            if !needs.contains(&name) {
                needs.push(name.clone());
            }
            format!("__ENV.{name}")
        };
        parts.push(match words[..] {
            ["$timestamp"] => "Math.floor(Date.now() / 1000)".to_owned(),
            ["$isoTimestamp"] => "new Date().toISOString()".to_owned(),
            ["$uuid" | "$guid" | "$random.uuid"] => "crypto.randomUUID()".to_owned(),
            ["$randomInt", ..] => {
                let (lo, hi) = (number(1, 0), number(2, 1000));
                format!("({lo} + Math.floor(Math.random() * {}))", (hi - lo).max(1))
            }
            ["$processEnv" | "$dotenv", var] => environment(var.trim_start_matches('%')),
            _ => match plain {
                Some((_, v)) => js(v, vars, depth + 1, needs),
                None => environment(name.trim_start_matches('$')),
            },
        });
    }
    if !rest.is_empty() || parts.is_empty() {
        parts.push(quote(rest));
    }
    parts.join(" + ")
}

/// A k6 script for a request of a `.http` file, to keep and change. It holds no secret.
pub fn k6_script(r: &request::Request, vars: &[(String, String)], step: Step) -> String {
    let mut needs = Vec::new();
    let url =
        if r.url.contains("://") || r.url.starts_with("{{") { r.url.clone() } else { format!("http://{}", r.url) };
    let url = js(&url, vars, 0, &mut needs);
    let mut headers = String::new();
    for (k, v) in &r.headers {
        let value = if is_secret(k) && !v.contains("{{") {
            // Written out in the file: it stays there.
            let var = k.to_uppercase();
            js(&format!("{{{{$processEnv {}}}}}", var.replace('-', "_")), vars, 0, &mut needs)
        } else {
            js(v, vars, 0, &mut needs)
        };
        let _ = writeln!(headers, "    {}: {value},", serde_json::to_string(k).unwrap_or_default());
    }
    let body = match &r.body {
        None => "null".to_owned(),
        Some(request::Body::Text(t)) => js(t, vars, 0, &mut needs),
        Some(request::Body::File(_)) => "file".to_owned(),
    };
    let open = match &r.body {
        Some(request::Body::File(p)) => {
            format!("const file = open({});\n", serde_json::to_string(p).unwrap_or_default())
        }
        _ => String::new(),
    };
    let set: String = needs.iter().map(|n| format!(" -e {n}=…")).collect();
    format!(
        "// {}\n// Run it with: k6 run{set} script.js\n\
         // Test only servers you may test.\n\
         import http from 'k6/http';\nimport {{ check }} from 'k6';\n\n{open}\
         export const options = {{\n  vus: {},\n  iterations: {},\n  thresholds: {{\n    \
         http_req_failed: ['rate<0.01'],\n    http_req_duration: ['p(95)<500'],\n  }},\n}};\n\n\
         export default function () {{\n  const url = {url};\n  const headers = {{\n{headers}  }};\n  \
         const body = {body};\n  \
         const res = http.request({}, url, body, {{ headers }});\n  \
         check(res, {{ 'status is below 400': (r) => r.status > 0 && r.status < 400 }});\n}}\n",
        r.label().replace(['\r', '\n'], " "),
        step.at_once,
        step.requests,
        serde_json::to_string(&r.method).unwrap_or_default(),
    )
}

/// Around an environment variable's name in a request made for `command_line`.
pub const VAR: (char, char) = ('\u{1}', '\u{2}');

/// A command as one could paste it in a shell. Environment variables stay named.
pub fn command_line(program: &str, args: &[String]) -> String {
    let quote = |a: &String| {
        if a.contains(VAR.0) {
            let mut out = String::from("\"");
            for c in a.chars() {
                match c {
                    c if c == VAR.0 => out.push_str("${"),
                    c if c == VAR.1 => out.push('}'),
                    '\\' | '"' | '$' | '`' => {
                        out.push('\\');
                        out.push(c);
                    }
                    c => out.push(c),
                }
            }
            out.push('"');
            out
        } else if !a.is_empty() && a.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=%,".contains(c)) {
            a.clone()
        } else {
            format!("'{}'", a.replace('\'', "'\\''"))
        }
    };
    let args: Vec<String> = args.iter().map(quote).collect();
    format!("{program} {}", args.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const OHA: &str = r#"{"summary":{"successRate":1.0,"total":0.5,"slowest":0.02,"fastest":0.001,"average":0.004,"requestsPerSec":200.0,"totalData":1200,"sizePerRequest":12,"sizePerSec":2400.0},
"responseTimeHistogram":{"0.001":1},"latencyPercentiles":{"p10":0.001,"p25":0.002,"p50":0.003,"p75":0.004,"p90":0.005,"p95":0.006,"p99":0.01,"p99.9":0.02,"p99.99":0.02},
"statusCodeDistribution":{"200":95,"503":3},"errorDistribution":{"connection refused":2}}"#;
    const HEY: &str = "\nSummary:\n  Total:\t0.5000 secs\n  Slowest:\t0.0200 secs\n  Fastest:\t0.0010 secs\n  Average:\t0.0040 secs\n  Requests/sec:\t200.0000\n  \n  Total data:\t1200 bytes\n  Size/request:\t12 bytes\n\nResponse time histogram:\n  0.001 [1]\t|\n  0.003 [90]\t|■■■■\n\n\nLatency distribution:\n  10% in 0.0010 secs\n  50% in 0.0030 secs\n  90% in 0.0050 secs\n  95% in 0.0060 secs\n  99% in 0.0100 secs\n\nDetails (average, fastest, slowest):\n  DNS+dialup:\t0.0010 secs, 0.0000 secs, 0.0020 secs\n\nStatus code distribution:\n  [200]\t95 responses\n  [503]\t3 responses\n\nError distribution:\n  [2]\tGet \"http://localhost:1/\": dial tcp: connection refused\n\n";
    const AB: &str = "This is ApacheBench, Version 2.3 <$Revision: 1 $>\nCopyright 1996 Adam Twiss, Zeus Technology Ltd, http://www.zeustech.net/\n\nBenchmarking localhost (be patient).....done\n\n\nServer Software:        x\nServer Hostname:        localhost\nServer Port:            8080\n\nDocument Path:          /\nDocument Length:        Variable\n\nConcurrency Level:      10\nTime taken for tests:   0.500 seconds\nComplete requests:      100\nFailed requests:        2\n   (Connect: 0, Receive: 2, Length: 0, Exceptions: 0)\nNon-2xx responses:      3\nTotal transferred:      1 bytes\nRequests per second:    200.00 [#/sec] (mean)\nTime per request:       4.000 [ms] (mean)\nTime per request:       0.400 [ms] (mean, across all concurrent requests)\nTransfer rate:          1 [Kbytes/sec] received\n\nConnection Times (ms)\n              min  mean[+/-sd] median   max\nConnect:        0    0   0.1      0       1\nTotal:          1    4   1.0      3      20\n\nPercentage of the requests served within a certain time (ms)\n  50%      3\n  66%      4\n  75%      4\n  80%      4\n  90%      5\n  95%      6\n  98%      9\n  99%     10\n 100%     20 (longest request)\n";
    const WRK: &str = "Running 1s test @ http://localhost:8080/\n  2 threads and 10 connections\n  Thread Stats   Avg      Stdev     Max   +/- Stdev\n    Latency     4.00ms    0.89ms  20.00ms   93.69%\n    Req/Sec    56.20k     8.07k   62.00k    86.54%\n  Latency Distribution\n     50%    3.00ms\n     75%    4.00ms\n     90%    5.00ms\n     99%   10.00ms\n  98 requests in 0.50s, 17.76KB read\n  Socket errors: connect 0, read 2, write 0, timeout 0\n  Non-2xx or 3xx responses: 3\nRequests/sec:    200.00\nTransfer/sec:    606.33KB\n";
    const K6: &str = r#"some log
@@coiman-k6@@{"options":{},"state":{"isStdOutTTY":false,"testRunDurationMs":500},"metrics":{"http_reqs":{"type":"counter","contains":"default","values":{"count":100,"rate":200}},"http_req_duration":{"type":"trend","values":{"avg":4,"min":1,"med":3,"max":20,"p(90)":5,"p(95)":6,"p(99)":10}},"http_req_failed":{"type":"rate","values":{"rate":0.05,"passes":5,"fails":95}}}}
"#;

    fn target(url: &str) -> Target {
        Target::read(url, &["http", "https"]).unwrap()
    }

    #[test]
    fn results() {
        for (tool, text) in [(Tool::Oha, OHA), (Tool::Hey, HEY), (Tool::Ab, AB), (Tool::Wrk, WRK), (Tool::K6, K6)] {
            let o = read(tool, Some(0), text, "").unwrap_or_else(|e| panic!("{}: {e}", tool.name()));
            assert_eq!((o.requests, o.errors, o.rps, o.seconds), (100, 5, 200.0, 0.5), "{}", tool.name());
            assert_eq!(o.error_rate(), 5.0);
            let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-6);
            let name = tool.name();
            assert!(near(o.average, 4.0) && near(o.max, 20.0), "{name}: {o:?}");
            assert!(near(o.p50, 3.0) && near(o.p90, 5.0) && near(o.p99, 10.0), "{name}: {o:?}");
            assert!(tool == Tool::Wrk || near(o.p95, 6.0), "{name}: {o:?}");
        }
        let newer = HEY.replace("% in", "%% in");
        assert_eq!(read(Tool::Hey, Some(0), &newer, "").unwrap().p50, Some(3.0));
        assert_eq!(
            read(
                Tool::Ab,
                Some(111),
                "This is ApacheBench\nBenchmarking x",
                "apr_socket_recv: Connection refused (111)"
            )
            .unwrap_err(),
            "ab (exit code 111): apr_socket_recv: Connection refused (111)"
        );
        assert!(read(Tool::Oha, Some(2), "", "error: unexpected argument '--output-format' found").is_err());
        assert_eq!(read(Tool::K6, None, "", "").unwrap_err(), "Stopped");
        for tool in TOOLS {
            assert!(read(tool, Some(0), "{\n%% : [\n] 50% x", "").is_err());
        }
    }

    #[test]
    fn limits() {
        let (here, there) = (target("http://localhost:1"), target("https://example.com"));
        let one = |requests, at_once| vec![Step { requests, at_once }];
        assert!(check(&here, &one(100_000, 500)).is_ok() && check(&there, &one(10_000, 50)).is_ok());
        assert_eq!(
            check(&here, &one(100_001, 5)).unwrap_err(),
            "100,001 requests is too many for this computer: 100,000 at most"
        );
        assert_eq!(
            check(&there, &one(10_001, 5)).unwrap_err(),
            "10,001 requests is too many for example.com: 10,000 at most"
        );
        assert!(check(&there, &one(1000, 51)).is_err() && check(&here, &one(1000, 501)).is_err());
        assert!(check(&here, &one(0, 1)).is_err() && check(&here, &one(5, 10)).is_err() && check(&here, &[]).is_err());
        // The steps count together.
        assert!(check(&there, &ramp(1, 50, 10, 1001).unwrap()).is_err());
        let at: Vec<u64> = ramp(10, 100, 4, 50).unwrap().iter().map(|s| s.at_once).collect();
        assert_eq!(at, [10, 40, 70, 100]);
        assert_eq!(ramp(10, 100, 4, 50).unwrap()[3].requests, 100);
        assert_eq!(ramp(1, 2, 5, 10).unwrap().len(), 2);
        assert!(ramp(5, 5, 3, 1).is_err() && ramp(1, 9, 1, 1).is_err() && ramp(0, 9, 3, 1).is_err());
        assert!(ramp(1, u64::MAX, 3, 1).is_err());
    }

    #[test]
    fn calls() {
        let mut r = Request {
            method: "POST".into(),
            target: target("http://localhost:8080/a?b=1"),
            headers: vec![("Content-Type".into(), "application/json".into()), ("X-A".into(), "1".into())],
            body: Some("{\"a\": 1}".into()),
            secret: None,
        };
        let step = Step { requests: 100, at_once: 10 };
        let args = |tool, r: &Request| call(tool, r, step, 5, false, false).unwrap().args.join(" ");
        assert_eq!(
            args(Tool::Oha, &r),
            "--no-tui --output-format json -n 100 -c 10 --redirect 0 -t 10s -m POST -H Content-Type: application/json -H X-A: 1 -D load-body http://localhost:8080/a?b=1"
        );
        assert_eq!(
            args(Tool::Hey, &r),
            "-n 100 -c 10 -disable-redirects -t 10 -m POST -T application/json -H X-A: 1 -D load-body http://localhost:8080/a?b=1"
        );
        assert_eq!(
            args(Tool::Ab, &r),
            "-q -l -n 100 -c 10 -s 10 -p load-body -T application/json -H X-A: 1 http://localhost:8080/a?b=1"
        );
        r.method = "PATCH".into();
        assert!(args(Tool::Ab, &r).contains("-p load-body -m PATCH"));
        let k6 = call(Tool::K6, &r, step, 5, false, false).unwrap();
        assert_eq!(k6.args.join(" "), "run --quiet --no-usage-report --address  -");
        assert!(
            k6.stdin.contains(r#""body":"{\"a\": 1}""#) && k6.stdin.contains("vus: 10, iterations: 100"),
            "{}",
            k6.stdin
        );
        assert!(k6.stdin.contains("redirects: 0"));
        let wrk = call(Tool::Wrk, &r, step, 5, false, false).unwrap();
        assert!(wrk.args.join(" ").starts_with("-t 4 -c 10 -d 5s"));
        assert!(wrk.files[0].1.contains("wrk.headers[\"X-A\"] = os.getenv(\"COIMAN_HEADER_1\")"), "{}", wrk.files[0].1);
        assert!(wrk.env.contains(&("COIMAN_BODY".into(), "{\"a\": 1}".into())));
        // A secret isn't put on a command line.
        r.secret = Some("Authorization holds a secret".into());
        for tool in [Tool::Oha, Tool::Hey, Tool::Ab] {
            assert!(call(tool, &r, step, 5, false, false).unwrap_err().contains("use k6 or wrk"));
        }
        assert!(
            call(Tool::K6, &r, step, 5, false, false).is_ok() && call(Tool::Wrk, &r, step, 5, false, false).is_ok()
        );
        r.body = None;
        r.headers =
            vec![("Authorization".into(), format!("Bearer {}TOKEN{} $x", VAR.0, VAR.1)), ("B".into(), "it's".into())];
        let c = call(Tool::Hey, &r, step, 5, false, true).unwrap();
        assert_eq!(
            command_line("hey", &c.args),
            "hey -n 100 -c 10 -disable-redirects -t 10 -m PATCH -H \"Authorization: Bearer ${TOKEN} \\$x\" -H 'B: it'\\''s' 'http://localhost:8080/a?b=1'"
        );
    }

    #[test]
    fn scripts() {
        let f = request::parse(
            "@host = http://localhost:{{port}}\n@port = 8080\n@token = abc\n\n### Make\nPOST {{host}}/x?id={{$randomInt 1 5}}\nAuthorization: Bearer {{token}}\nX-Key: {{$processEnv KEY}}\nCookie: a=written\n\n{\"at\": {{$timestamp}}, \"n\": {{other}}}\n",
        );
        let s = k6_script(&f.requests[0], &f.vars, Step { requests: 50, at_once: 5 });
        assert!(
            s.contains("// Make\n// Run it with: k6 run -e token=… -e KEY=… -e COOKIE=… -e other=… script.js"),
            "{s}"
        );
        assert!(
            s.contains(r#"const url = "http://localhost:" + "8080" + "/x?id=" + (1 + Math.floor(Math.random() * 4));"#),
            "{s}"
        );
        assert!(
            s.contains(r#""Authorization": "Bearer " + __ENV.token,"#) && s.contains(r#""Cookie": __ENV.COOKIE,"#),
            "{s}"
        );
        assert!(s.contains(r#""{\"at\": " + Math.floor(Date.now() / 1000) + ", \"n\": " + __ENV.other + "}""#), "{s}");
        assert!(!s.contains("abc") && !s.contains("written"), "{s}");
        assert!(s.contains("vus: 5,\n  iterations: 50"));
    }
}
