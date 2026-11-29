//! Load and stress tests in the panel: what is sent, how many times and by which tool; a yes
//! before any host but this computer; the results, kept and compared.

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::coiman::plugin::host;
use crate::coiman::plugin::types::{Block, FieldKind, FormValues, JobResult, JobSpec, PlotSeries, Row, Span};
use crate::load::{self, Outcome, Request, Step, TOOLS, Tool};
use crate::net::{self, Target, is_secret};
use crate::request;
use crate::ui::{
    AMBER, DIM, GREEN, RED, bar, bold, button, choice, environment, field, form, mono, save, span, time_of_day, value,
    with,
};

const HTTP: [&str; 2] = ["http", "https"];
const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];
const ANY: &str = "The first that's here";
/// Runs kept.
const KEEP: usize = 60;
/// Files a run writes in the extension's own folder; the body may be private, so they go after.
const FILES: [&str; 2] = ["load-body", "load.lua"];

/// A run, as it's kept.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Run {
    when: i64,
    label: String,
    tool: Tool,
    at_once: u64,
    /// When the stress test it's a step of started, 0 for none.
    stress: i64,
    outcome: Outcome,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    method: String,
    address: String,
    headers: String,
    requests: String,
    at_once: String,
    seconds: String,
    tool: String,
    from: String,
    to: String,
    steps: String,
    each: String,
    limit: String,
    runs: Vec<Run>,
}

impl Default for Kept {
    fn default() -> Self {
        let s = |t: &str| t.to_owned();
        Kept {
            method: s("GET"),
            address: String::new(),
            headers: String::new(),
            requests: s("200"),
            at_once: s("10"),
            seconds: s("10"),
            tool: s(ANY),
            from: s("5"),
            to: s("50"),
            steps: s("5"),
            each: s("200"),
            limit: s("5"),
            runs: vec![],
        }
    }
}

/// A request of a `.http` file chosen to be sent.
#[derive(Clone)]
struct Chosen {
    path: String,
    request: request::Request,
    vars: Vec<(String, String)>,
    env: String,
}

/// What is to be run, perhaps waiting for a yes.
#[derive(Clone)]
struct Plan {
    /// Those to try, in order.
    tools: Vec<Tool>,
    request: Request,
    label: String,
    steps: VecDeque<Step>,
    seconds: u64,
    /// The errors in a hundred a stress test stops at; None for one run.
    limit: Option<f64>,
    stress: i64,
    secrets: Vec<String>,
}

struct Running {
    plan: Plan,
    job: u64,
    tool: Tool,
    step: Step,
    old_oha: bool,
    /// Steps there are in all.
    of: usize,
    stopped: bool,
    /// Why the tools before it couldn't.
    passed: Vec<String>,
}

#[derive(Default)]
pub struct State {
    pub kept: Kept,
    body: String,
    chosen: Option<Chosen>,
    ask: Option<Plan>,
    running: Option<Running>,
    error: Option<String>,
    note: Option<String>,
    pick: (Option<usize>, Option<usize>),
}

pub fn clean() {
    for f in FILES {
        let _ = host::data_remove(f);
    }
}

// ----- what is sent -------------------------------------------------------------------------

struct Editor;

impl request::Outside for Editor {
    fn now_millis(&self) -> i64 {
        host::now().unix_millis
    }

    fn random(&self) -> u64 {
        host::random()
    }

    fn env_var(&self, name: &str) -> Result<Option<String>, String> {
        environment(name)
    }
}

fn read(path: &str) -> Option<String> {
    host::read_file(path).ok()
}

/// The request at a line (or the cursor) of the `.http` file in front.
pub fn choose(line: &str) -> Result<(), String> {
    let doc = host::active_document()?.ok_or("Open a .http file first")?;
    if !request::is_http_file(&doc.path) {
        return Err("Put the cursor in a request of a .http file".into());
    }
    let line = line.parse::<usize>().unwrap_or(doc.line.saturating_sub(1) as usize);
    let file = request::parse(&doc.text);
    let request = request::request_at(&file, line).ok_or("There's no request in this file")?.clone();
    with(|s| {
        let l = &mut s.load;
        let env = l.chosen.take().filter(|c| c.path == doc.path).map(|c| c.env).unwrap_or_default();
        l.chosen = Some(Chosen { path: doc.path, request, vars: file.vars, env });
        l.error = None;
        l.note = None;
        l.ask = None;
    });
    Ok(())
}

/// Whether a text of a `.http` file leads to a secret: a variable named like one, one of the
/// environment, or one of the private environment file.
fn leads_to_secret(text: &str, vars: &[(String, String)], private: &[String], depth: usize) -> bool {
    text.split("{{").skip(1).filter_map(|p| p.split_once("}}")).any(|(name, _)| {
        let name = name.trim();
        name.starts_with("$processEnv")
            || name.starts_with("$dotenv")
            || is_secret(name)
            || private.iter().any(|p| p == name)
            || (depth < 8 && vars.iter().any(|(n, v)| n == name && leads_to_secret(v, vars, private, depth + 1)))
    })
}

/// The chosen request's values filled in, or the one typed; with its label and its secrets.
fn ready() -> Result<(Request, String, Vec<String>), String> {
    let (chosen, kept, body) = with(|s| (s.load.chosen.clone(), s.load.kept.clone(), s.load.body.clone()));
    let Some(c) = chosen else {
        let target = Target::read(&kept.address, &HTTP)?;
        let (mut headers, mut secrets, mut secret) = (Vec::new(), Vec::new(), None);
        for (k, v) in net::headers(&kept.headers)? {
            let (v, found) = net::fill(&v, &environment)?;
            if !found.is_empty() {
                secret = Some(format!("{k} holds a secret"));
            }
            secrets.extend(found);
            headers.push((k, v));
        }
        if target.shown() != target.url() {
            secret = Some("The address holds a secret".to_owned());
        }
        let label = format!("{} {}", kept.method, target.shown());
        let body = (!body.is_empty()).then_some(body);
        return Ok((Request { method: kept.method, target, headers, body, secret }, label, secrets));
    };
    let r = &c.request;
    let mut texts: Vec<(&str, &str)> = vec![("The address", &r.url)];
    texts.extend(r.headers.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    if let Some(request::Body::Text(t)) = &r.body {
        texts.push(("The body", t));
    }
    if texts.iter().any(|(_, t)| t.contains(".response.")) {
        return Err("This request uses another one's response, so it can't be sent on its own many times".to_owned());
    }
    let envs = request::environments(&c.path, &read);
    let env: Option<&HashMap<String, String>> = envs.iter().find(|(n, _)| *n == c.env).map(|(_, v)| v);
    let values = request::Values {
        file_vars: &c.vars,
        env,
        responses: &HashMap::new(),
        dotenv: request::dotenv(&c.path, &read),
        outside: &Editor,
    };
    let made = request::prepare(r, &values, &c.path, &|p| host::read_file(p))?;
    let target = Target::read(&made.url, &HTTP)?;
    for (k, v) in &made.headers {
        if v.contains(['\r', '\n']) {
            return Err(format!("{k} holds more than one line"));
        }
    }
    let private = private_names(&c.path);
    let mut all_vars = c.vars.clone();
    all_vars.extend(env.into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())));
    let secret = texts
        .iter()
        .find(|(k, t)| is_secret(k) || leads_to_secret(t, &all_vars, &private, 0))
        .map(|(k, _)| format!("{k} holds a secret"));
    // The address may be one: only its host and path are shown then.
    let shown = if leads_to_secret(&r.url, &all_vars, &private, 0) {
        let name = format!("{}://{}/…", target.scheme, target.name());
        r.title.clone().or_else(|| r.name.clone()).unwrap_or_else(|| format!("{} {name}", r.method))
    } else {
        r.title.clone().or_else(|| r.name.clone()).unwrap_or_else(|| format!("{} {}", r.method, target.shown()))
    };
    let mut secrets: Vec<String> = made.headers.iter().filter(|(k, _)| is_secret(k)).map(|(_, v)| v.clone()).collect();
    for (name, v) in &all_vars {
        if is_secret(name) || private.contains(name) {
            secrets.push(values.fill(v).unwrap_or_default());
        }
    }
    if leads_to_secret(&r.url, &all_vars, &private, 0) {
        secrets.push(made.url.clone());
        secrets.push(target.path.clone());
    }
    Ok((Request { method: made.method, target, headers: made.headers, body: made.body, secret }, shown, secrets))
}

/// The names in the private environment file beside (or above) a `.http` file.
fn private_names(path: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut dir = request::folder_of(path);
    loop {
        let file = if dir.is_empty() {
            "http-client.private.env.json".to_owned()
        } else {
            format!("{dir}/http-client.private.env.json")
        };
        if let Some(text) = read(&file)
            && let Ok(v) = serde_json::from_str::<serde_json::Value>(&request::strip_jsonc(&text))
        {
            let envs = v.as_object().into_iter().flatten();
            names.extend(envs.flat_map(|(_, vars)| vars.as_object().into_iter().flatten().map(|(k, _)| k.clone())));
        }
        if dir.is_empty() {
            return names;
        }
        dir = request::folder_of(&dir);
    }
}

// ----- running ------------------------------------------------------------------------------

fn number(text: &str, what: &str) -> Result<u64, String> {
    text.trim()
        .replace([',', ' '], "")
        .parse()
        .map_err(|_| format!("Type {what} as a whole number, not {}", text.trim()))
}

fn plan(stress: bool) -> Result<Plan, String> {
    let k = with(|s| s.load.kept.clone());
    let (request, label, secrets) = ready()?;
    let local = request.target.is_local();
    let seconds = number(&k.seconds, "the seconds")?;
    if !(1..=load::MOST_SECONDS).contains(&seconds) {
        return Err(format!("Type the seconds, from 1 to {}", load::MOST_SECONDS));
    }
    let steps = if stress {
        load::ramp(
            number(&k.from, "how many at once it starts with")?,
            number(&k.to, "how many at once it ends with")?,
            number(&k.steps, "the steps")?,
            number(&k.each, "the requests of each step")?,
        )?
    } else {
        vec![Step { requests: number(&k.requests, "the requests")?, at_once: number(&k.at_once, "how many at once")? }]
    };
    load::check(&request.target, &steps)?;
    let limit = if stress {
        let limit: f64 = k.limit.trim().trim_end_matches('%').trim().parse().unwrap_or(-1.0);
        if !(0.0..=100.0).contains(&limit) {
            return Err("Type the errors it stops at, from 0 to 100 in a hundred".to_owned());
        }
        Some(limit)
    } else {
        None
    };
    let mut tools: Vec<Tool> = Tool::named(&k.tool).map_or_else(|| TOOLS.to_vec(), |t| vec![t]);
    if !local {
        // wrk sends as many as it can in a time: there's no number to ask about.
        tools.retain(|t| *t != Tool::Wrk);
        if tools.is_empty() {
            return Err(format!(
                "wrk can't be told a number of requests, so it's for this computer only, not for {}",
                request.target.name()
            ));
        }
    }
    let stress = if stress { host::now().unix_millis } else { 0 };
    Ok(Plan { tools, request, label, steps: steps.into(), seconds, limit, stress, secrets })
}

/// Runs a plan for this computer at once; one for another host waits for a yes.
fn go(stress: bool) -> Result<(), String> {
    if with(|s| s.load.running.is_some()) {
        return Err("A test is running: wait for it, or stop it".to_owned());
    }
    let plan = plan(stress)?;
    with(|s| {
        s.load.error = None;
        s.load.note = None;
        s.load.ask = None;
    });
    if plan.request.target.is_local() {
        return start(plan);
    }
    with(|s| s.load.ask = Some(plan));
    Ok(())
}

fn start(mut plan: Plan) -> Result<(), String> {
    let of = plan.steps.len();
    let Some(step) = plan.steps.pop_front() else { return Ok(()) };
    launch(plan, step, of, false)
}

/// Starts a step with the first tool that's here and can.
fn launch(plan: Plan, step: Step, of: usize, old_oha: bool) -> Result<(), String> {
    let mut passed = Vec::new();
    for tool in plan.tools.clone() {
        match begin(&plan, step, tool, old_oha) {
            Ok(job) => {
                let mut plan = plan;
                // The steps after it go through the same one.
                plan.tools = vec![tool];
                with(|s| {
                    s.load.running = Some(Running { plan, job, tool, step, old_oha, of, stopped: false, passed });
                });
                return Ok(());
            }
            Err(e) => passed.push(e),
        }
    }
    clean();
    Err(match &passed[..] {
        [one] => one.clone(),
        none if none.iter().all(|e| e.contains("not approved")) => {
            "None of k6, oha, hey, ab and wrk is approved for this extension. If you have one, tick it under              Extensions; if not, install it yourself first"
                .to_owned()
        }
        many => format!(
            "No load test tool here could: install k6, oha, hey, ab or wrk yourself, and approve it for this extension. {}",
            many.join("; ")
        ),
    })
}

fn begin(plan: &Plan, step: Step, tool: Tool, old_oha: bool) -> Result<u64, String> {
    let call = load::call(tool, &plan.request, step, plan.seconds, old_oha, false)?;
    for (path, text) in &call.files {
        host::data_write(path, text)?;
    }
    host::start_job_with(&JobSpec {
        program: tool.name().to_owned(),
        args: call.args,
        stdin: call.stdin,
        env: call.env,
        in_own_folder: true,
    })
}

/// Whether the job was this view's.
pub fn finished(job: &JobResult) -> bool {
    let Some(r) = with(|s| s.load.running.take_if(|r| r.job == job.id)) else { return false };
    clean();
    // An oha from before 1.9 says JSON its own way.
    if r.tool == Tool::Oha && !r.old_oha && job.exit_code != Some(0) && job.stderr.contains("--output-format") {
        if let Err(e) = launch(r.plan, r.step, r.of, true) {
            with(|s| s.load.error = Some(e));
        }
        return true;
    }
    let outcome = match load::read(r.tool, if r.stopped { None } else { job.exit_code }, &job.stdout, &job.stderr) {
        Ok(_) if r.stopped => Err("Stopped".to_owned()),
        other => other,
    };
    let outcome = match outcome {
        Ok(o) => o,
        Err(e) => {
            with(|s| s.load.error = Some(net::hide(&e, &r.plan.secrets)));
            return true;
        }
    };
    let rate = outcome.error_rate();
    let mut outcome = outcome;
    for (why, _) in &mut outcome.answers {
        *why = net::cut(&net::hide(why, &r.plan.secrets), 200).to_owned();
    }
    with(|s| {
        let l = &mut s.load;
        let run = Run {
            when: host::now().unix_millis,
            label: r.plan.label.clone(),
            tool: r.tool,
            at_once: r.step.at_once,
            stress: r.plan.stress,
            outcome,
        };
        l.kept.runs.insert(0, run);
        l.kept.runs.truncate(KEEP);
        // Picks now point one further down.
        let shift = |p: Option<usize>| p.map(|i| i + 1).filter(|i| *i < KEEP);
        l.pick = (shift(l.pick.0), shift(l.pick.1));
    });
    save();
    let Some(limit) = r.plan.limit else { return true };
    if rate > limit {
        with(|s| {
            s.load.note = Some(format!(
                "Stopped: {} of the requests failed at {} at once, over the limit of {}. {}",
                percent(rate),
                r.step.at_once,
                percent(limit),
                held(&s.load.kept.runs, r.plan.stress, limit)
            ))
        });
    } else if r.plan.steps.is_empty() {
        with(|s| {
            s.load.note =
                Some(format!("It held up to the end: {} at once, with {} failing", r.step.at_once, percent(rate)))
        });
    } else {
        let (mut plan, of, old) = (r.plan, r.of, r.old_oha);
        if let Some(step) = plan.steps.pop_front()
            && let Err(e) = launch(plan, step, of, old)
        {
            with(|s| s.load.error = Some(e));
        }
    }
    true
}

/// "20 at once was the most it took."
fn held(runs: &[Run], stress: i64, limit: f64) -> String {
    let most = runs.iter().filter(|r| r.stress == stress && r.outcome.error_rate() <= limit).map(|r| r.at_once).max();
    match most {
        Some(n) => format!("{n} at once was the most it took within it."),
        None => "Not even the first step was within it.".to_owned(),
    }
}

fn percent(p: f64) -> String {
    if p == 0.0 || p >= 10.0 || p.fract() == 0.0 { format!("{p:.0}%") } else { format!("{p:.1}%") }
}

// ----- commands -----------------------------------------------------------------------------

/// None when the command isn't this view's.
pub fn command(id: &str, arg: &str) -> Option<Result<(), String>> {
    let index = arg.parse::<usize>().ok();
    let result = match id {
        "load-yes" => match with(|s| if s.load.running.is_some() { None } else { s.load.ask.take() }) {
            Some(plan) => start(plan),
            None => Ok(()),
        },
        "load-no" => {
            with(|s| s.load.ask = None);
            Ok(())
        }
        "load-stop" => {
            let job = with(|s| {
                s.load.running.as_mut().map(|r| {
                    r.stopped = true;
                    r.job
                })
            });
            if let Some(job) = job {
                host::cancel_job(job);
            }
            Ok(())
        }
        "load-drop" => {
            with(|s| {
                s.load.chosen = None;
                s.load.ask = None;
            });
            Ok(())
        }
        "load-env" => {
            with(|s| {
                s.load.ask = None;
                if let Some(c) = &mut s.load.chosen {
                    c.env = arg.to_owned();
                }
            });
            Ok(())
        }
        "load-script" => script(),
        "load-command" => copy_command(),
        "load-a" => {
            with(|s| s.load.pick.0 = index);
            Ok(())
        }
        "load-b" => {
            with(|s| s.load.pick.1 = index);
            Ok(())
        }
        "load-forget" => {
            with(|s| {
                s.load.kept.runs.clear();
                s.load.pick = (None, None);
            });
            save();
            Ok(())
        }
        _ => return None,
    };
    Some(result.or_else(|e| {
        with(|s| s.load.error = Some(e));
        Ok(())
    }))
}

/// The request as a `.http` file writes it, and the file's variables: typed, its parts are the
/// same text.
fn written() -> Result<(request::Request, Vec<(String, String)>), String> {
    let (chosen, kept, body) = with(|s| (s.load.chosen.clone(), s.load.kept.clone(), s.load.body.clone()));
    if let Some(c) = chosen {
        return Ok((c.request, c.vars));
    }
    let target = Target::read(&kept.address, &HTTP)?;
    let r = request::Request {
        method: kept.method,
        url: target.shown().replace(net::HIDDEN, "{{secret}}"),
        headers: net::headers(&kept.headers)?,
        body: (!body.is_empty()).then_some(request::Body::Text(body)),
        ..request::Request::default()
    };
    Ok((r, vec![]))
}

fn step() -> Result<Step, String> {
    let k = with(|s| s.load.kept.clone());
    Ok(Step { requests: number(&k.requests, "the requests")?, at_once: number(&k.at_once, "how many at once")? })
}

fn script() -> Result<(), String> {
    let (r, vars) = written()?;
    host::open_text(&load::k6_script(&r, &vars, step()?));
    Ok(())
}

/// The command of the tool chosen, with environment variables named, not filled in.
fn copy_command() -> Result<(), String> {
    let tool = with(|s| Tool::named(&s.load.kept.tool)).unwrap_or(Tool::Oha);
    if matches!(tool, Tool::K6 | Tool::Wrk) {
        return Err(format!("{} takes a script, not only a command: press Write a k6 script", tool.name()));
    }
    let (r, vars) = written()?;
    // Only the variables that are plain are filled in.
    let name_it = |text: &str| -> Result<String, String> {
        let mut out = String::new();
        let mut rest = text.to_owned();
        let mut rounds = 0;
        while let Some((before, after)) = rest.clone().split_once("{{") {
            rounds += 1;
            if rounds > 200 {
                return Err("The variables refer to each other in a loop".to_owned());
            }
            let Some((name, tail)) = after.split_once("}}") else { break };
            out.push_str(before);
            let name = name.trim();
            let plain = vars.iter().rev().find(|(n, _)| n == name).filter(|_| !is_secret(name));
            match plain {
                Some((_, v)) => rest = format!("{v}{tail}"),
                None => {
                    let var = name.trim_start_matches("$processEnv").trim_start_matches("$dotenv").trim();
                    let var: String =
                        var.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
                    out.push_str(&format!("{}{var}{}", load::VAR.0, load::VAR.1));
                    rest = tail.to_owned();
                }
            }
        }
        Ok(out + &rest)
    };
    let mut headers = Vec::new();
    for (k, v) in &r.headers {
        let v = if is_secret(k) && !v.contains("{{") { format!("{{{{{}}}}}", k.to_uppercase()) } else { v.clone() };
        headers.push((k.clone(), name_it(&v)?));
    }
    let body = match &r.body {
        None => None,
        Some(request::Body::Text(t)) => Some(name_it(t)?),
        Some(request::Body::File(_)) => return Err("The body is a file: write a k6 script instead".to_owned()),
    };
    let url = name_it(&r.url)?;
    // A stand-in, then the address as it's written: it may hold variables.
    let target = Target::read("http://localhost/", &HTTP)?;
    let place = target.url();
    let made = Request { method: r.method.clone(), target, headers, body, secret: None };
    let mut c = load::call(tool, &made, step()?, 10, false, true)?;
    if let Some(last) = c.args.last_mut().filter(|a| **a == place) {
        *last = url;
    }
    host::copy_text(&load::command_line(tool.name(), &c.args));
    host::show_message(&format!("Copied the {} command", tool.name()));
    Ok(())
}

/// Whether the form was this view's.
pub fn submitted(f: &FormValues) -> bool {
    let result = match f.form.as_str() {
        "load-what" => {
            let (address, headers) = (value(f, "address"), value(f, "headers"));
            Target::read(&address, &HTTP).and_then(|t| net::headers(&headers).map(|_| t)).and_then(|t| {
                if t.shown() != t.url() {
                    return Err(
                        "The address holds a secret: put it in a header that names an environment variable, or \
                                use a .http file"
                            .to_owned(),
                    );
                }
                with(|s| {
                    let l = &mut s.load;
                    l.kept.method = value(f, "method");
                    l.kept.address = t.url();
                    l.kept.headers = headers;
                    l.body = value(f, "body");
                    l.error = None;
                    l.ask = None;
                });
                save();
                Ok(())
            })
        }
        "load-run" | "load-stress" => {
            with(|s| {
                let k = &mut s.load.kept;
                let set = |old: &mut String, id: &str| {
                    if f.values.iter().any(|(i, _)| i == id) {
                        *old = value(f, id);
                    }
                };
                set(&mut k.requests, "requests");
                set(&mut k.at_once, "at_once");
                set(&mut k.seconds, "seconds");
                set(&mut k.tool, "tool");
                set(&mut k.from, "from");
                set(&mut k.to, "to");
                set(&mut k.steps, "steps");
                set(&mut k.each, "each");
                set(&mut k.limit, "limit");
                s.load.error = None;
            });
            save();
            match f.button.as_str() {
                "Write a k6 script" => script(),
                "Copy the command" => copy_command(),
                b if b.starts_with("Load test ") => go(false),
                b if b.starts_with("Stress test ") => go(true),
                _ => Ok(()),
            }
        }
        _ => return false,
    };
    if let Err(e) = result {
        with(|s| s.load.error = Some(e));
    }
    true
}

// ----- the panel ----------------------------------------------------------------------------

fn ms(v: Option<f64>) -> String {
    match v {
        None => "—".to_owned(),
        Some(v) if v >= 1000.0 => format!("{:.2} s", v / 1000.0),
        Some(v) if v >= 100.0 => format!("{v:.0} ms"),
        Some(v) => format!("{v:.1} ms"),
    }
}

fn rps(v: f64) -> String {
    if v >= 100.0 { net::thousands(v.round() as u64) } else { format!("{v:.1}") }
}

fn error_color(o: &Outcome) -> u32 {
    if o.errors == 0 { GREEN } else { RED }
}

/// The question before a host that isn't this computer.
fn question(plan: &Plan, b: &mut Vec<Block>) {
    let total: u64 = plan.steps.iter().map(|s| s.requests).sum();
    let most = plan.steps.iter().map(|s| s.at_once).max().unwrap_or(0);
    let (host, requests) = (plan.request.target.name(), net::count(total, "request", "requests"));
    let steps = match plan.steps.len() {
        1 => format!("{most} at once"),
        n => format!("in {n} steps, up to {most} at once"),
    };
    b.push(Block::Spans(vec![Span {
        text: format!("Send {requests} ({}) to {host}, {steps}?", plan.request.method),
        color: Some(AMBER),
        bold: true,
        monospace: false,
    }]));
    b.push(Block::Text(
        "Test only servers you may test: to their owner, this looks like an attack, and it may slow or stop the server \
         for others."
            .to_owned(),
    ));
    b.push(bar(vec![
        button(&format!("I may test it: send {requests} to {host}"), "load-yes", ""),
        button("Cancel", "load-no", ""),
    ]));
}

fn run_row(i: usize, r: &Run, pick: (Option<usize>, Option<usize>)) -> Row {
    let o = &r.outcome;
    let a = if pick.0 == Some(i) { "▸ A" } else { "A" };
    let bb = if pick.1 == Some(i) { "▸ B" } else { "B" };
    let i = i.to_string();
    let mut what = r.label.clone();
    if r.stress > 0 {
        what.push_str("  (stress)");
    }
    Row {
        cells: vec![
            span(time_of_day(r.when), Some(DIM)),
            span(r.tool.name(), Some(DIM)),
            span(format!("{} at once", r.at_once), None),
            mono(format!("{}/s", rps(o.rps)), None),
            mono(ms(o.p50), None),
            mono(ms(o.p95.or(o.p90)), None),
            mono(ms(o.p99), None),
            span(
                match o.errors {
                    0 => "no errors".to_owned(),
                    n => format!("{} ({})", net::count(n, "error", "errors"), percent(o.error_rate())),
                },
                Some(error_color(o)),
            ),
            span(net::cut(&what, 80), Some(DIM)),
        ],
        buttons: vec![button(a, "load-a", &i), button(bb, "load-b", &i)],
    }
}

fn details(r: &Run, b: &mut Vec<Block>) {
    let o = &r.outcome;
    b.push(Block::Spans(vec![
        bold(&format!("{} requests/s", rps(o.rps))),
        span(
            format!(
                "   {} in {:.1} s, {} at once, through {}",
                net::count(o.requests, "request", "requests"),
                o.seconds,
                r.at_once,
                r.tool.name()
            ),
            Some(DIM),
        ),
    ]));
    b.push(Block::Rows(vec![Row {
        cells: [
            ("average", o.average),
            ("50%", o.p50),
            ("90%", o.p90),
            ("95%", o.p95),
            ("99%", o.p99),
            ("slowest", o.max),
        ]
        .iter()
        .map(|(k, v)| span(format!("{k} {}", ms(*v)), None))
        .collect(),
        buttons: vec![],
    }]));
    let answers: Vec<String> = o.answers.iter().take(8).map(|(a, n)| format!("{a} × {}", net::thousands(*n))).collect();
    if !answers.is_empty() {
        b.push(Block::Spans(vec![span(answers.join("   "), Some(error_color(o)))]));
    }
}

/// Two runs side by side, with how far the second is from the first.
fn compare(x: &Run, y: &Run, b: &mut Vec<Block>) {
    b.push(Block::Spans(vec![bold("A and B compared")]));
    let (o, p) = (&x.outcome, &y.outcome);
    let change = |a: f64, c: f64, more_is_better: bool| {
        if a == 0.0 {
            return span("", None);
        }
        let by = (c - a) * 100.0 / a;
        // Within a twentieth, it's noise more often than not.
        let color = if by.abs() < 5.0 {
            DIM
        } else if (by > 0.0) == more_is_better {
            GREEN
        } else {
            RED
        };
        span(format!("{by:+.0}%"), Some(color))
    };
    let mut rows = vec![
        Row {
            cells: vec![
                span("", None),
                bold(&format!("A  {} {}", time_of_day(x.when), x.tool.name())),
                bold(&format!("B  {} {}", time_of_day(y.when), y.tool.name())),
            ],
            buttons: vec![],
        },
        Row {
            cells: vec![
                span("requests/s", Some(DIM)),
                mono(rps(o.rps), None),
                mono(rps(p.rps), None),
                change(o.rps, p.rps, true),
            ],
            buttons: vec![],
        },
        Row {
            cells: vec![
                span("at once", Some(DIM)),
                mono(x.at_once.to_string(), None),
                mono(y.at_once.to_string(), None),
            ],
            buttons: vec![],
        },
    ];
    for (name, a, c) in [
        ("average", o.average, p.average),
        ("50%", o.p50, p.p50),
        ("90%", o.p90, p.p90),
        ("95%", o.p95, p.p95),
        ("99%", o.p99, p.p99),
        ("slowest", o.max, p.max),
    ] {
        let mut cells = vec![span(name, Some(DIM)), mono(ms(a), None), mono(ms(c), None)];
        if let (Some(a), Some(c)) = (a, c) {
            cells.push(change(a, c, false));
        }
        rows.push(Row { cells, buttons: vec![] });
    }
    rows.push(Row {
        cells: vec![
            span("errors", Some(DIM)),
            mono(percent(o.error_rate()), Some(error_color(o))),
            mono(percent(p.error_rate()), Some(error_color(p))),
        ],
        buttons: vec![],
    });
    b.push(Block::Rows(rows));
    if x.tool != y.tool {
        b.push(Block::Spans(vec![span("Two tools measure a little differently.", Some(AMBER))]));
    }
    if x.label != y.label {
        b.push(Block::Spans(vec![span("They're of different requests.", Some(AMBER))]));
    }
}

pub fn panel(b: &mut Vec<Block>) {
    let (chosen, kept) = with(|s| (s.load.chosen.clone(), s.load.kept.clone()));
    let envs = chosen.as_ref().map(|c| request::environments(&c.path, &read)).unwrap_or_default();
    // Whose computer it is, as far as it's known before anything is sent.
    let host = match &chosen {
        None => Target::read(&kept.address, &HTTP).map(|t| t.name()),
        Some(_) => ready().map(|(r, _, _)| r.target.name()),
    };
    with(|s| {
        let l = &s.load;
        match &chosen {
            Some(c) => {
                b.push(Block::Spans(vec![bold(&c.request.label()), span(format!("   {}", c.path), Some(DIM))]));
                let mut buttons = vec![button("Type an address instead", "load-drop", "")];
                if !envs.is_empty() {
                    let mark = |on: bool, t: &str| if on { format!("▸ {t}") } else { t.to_owned() };
                    buttons.push(button(&mark(c.env.is_empty(), "No environment"), "load-env", ""));
                    buttons.extend(envs.iter().map(|(n, _)| button(&mark(c.env == *n, n), "load-env", n)));
                }
                b.push(bar(buttons));
            }
            None => b.push(form(
                "load-what",
                vec![
                    choice("method", "", &kept.method, &METHODS),
                    field("address", "Address", FieldKind::Text, &kept.address, "http://localhost:8080/"),
                    field("", "", FieldKind::LineBreak, "", ""),
                    field(
                        "headers",
                        "Headers",
                        FieldKind::Multiline,
                        &kept.headers,
                        "Authorization: Bearer {{$processEnv MY_TOKEN}}",
                    ),
                    field("body", "Body", FieldKind::Multiline, &l.body, ""),
                ],
                &["Use these"],
            )),
        }
        match &host {
            Err(e) if chosen.is_some() => b.push(Block::Spans(vec![span(e, Some(RED))])),
            Err(_) => b.push(Block::Spans(vec![span(
                "Type an address and press Use these, or press Load test above a request of a .http file.",
                Some(DIM),
            )])),
            Ok(host) => {
                let mut tools = vec![ANY];
                tools.extend(TOOLS.iter().map(|t| t.name()));
                b.push(form(
                    "load-run",
                    vec![
                        field("requests", "Requests", FieldKind::Text, &kept.requests, "200"),
                        field("at_once", "at once", FieldKind::Text, &kept.at_once, "10"),
                        choice("tool", "Tool", &kept.tool, &tools),
                        field("seconds", "Seconds (wrk)", FieldKind::Text, &kept.seconds, "10"),
                    ],
                    &[&format!("Load test {host}"), "Write a k6 script", "Copy the command"],
                ));
                b.push(form(
                    "load-stress",
                    vec![
                        field("from", "Stress: from", FieldKind::Text, &kept.from, "5"),
                        field("to", "to (at once)", FieldKind::Text, &kept.to, "50"),
                        field("steps", "steps", FieldKind::Text, &kept.steps, "5"),
                        field("each", "requests a step", FieldKind::Text, &kept.each, "200"),
                        field("limit", "stop over (% errors)", FieldKind::Text, &kept.limit, "5"),
                    ],
                    &[&format!("Stress test {host}")],
                ));
            }
        }
        if let Some(plan) = &l.ask {
            question(plan, b);
        }
        if let Some(r) = &l.running {
            let step =
                if r.of > 1 { format!("Step {} of {}: ", r.of - r.plan.steps.len(), r.of) } else { String::new() };
            let what = if r.tool == Tool::Wrk {
                format!("{} seconds", r.plan.seconds)
            } else {
                net::count(r.step.requests, "request", "requests")
            };
            b.push(Block::Rows(vec![Row {
                cells: vec![span(
                    format!(
                        "{step}{what} to {}, {} at once, through {}…",
                        r.plan.request.target.name(),
                        r.step.at_once,
                        r.tool.name()
                    ),
                    Some(AMBER),
                )],
                buttons: vec![button("Stop", "load-stop", "")],
            }]));
            if !r.passed.is_empty() {
                b.push(Block::Spans(vec![span(format!("Passed over: {}", r.passed.join("; ")), Some(DIM))]));
            }
        }
        if let Some(e) = &l.error {
            b.push(Block::Spans(vec![span(e, Some(RED))]));
        }
        if let Some(n) = &l.note {
            b.push(Block::Spans(vec![span(n, Some(AMBER))]));
        }
        let Some(last) = kept.runs.first() else { return };
        b.push(Block::Separator);
        details(last, b);
        if last.stress > 0 {
            let mut steps: Vec<&Run> = kept.runs.iter().filter(|r| r.stress == last.stress).collect();
            steps.reverse();
            if steps.len() > 1 {
                let series = |name: &str, f: &dyn Fn(&Run) -> f64| PlotSeries {
                    name: name.to_owned(),
                    values: steps.iter().map(|r| f(r)).collect(),
                };
                b.push(Block::Plot(vec![series("requests/s", &|r| r.outcome.rps)]));
                b.push(Block::Plot(vec![
                    series("95% (ms)", &|r| r.outcome.p95.or(r.outcome.p90).unwrap_or(0.0)),
                    series("errors (%)", &|r| r.outcome.error_rate()),
                ]));
            }
        }
        let get = |p: Option<usize>| p.and_then(|i| kept.runs.get(i));
        if let (Some(x), Some(y)) = (get(l.pick.0), get(l.pick.1)) {
            compare(x, y, b);
        }
        b.push(Block::Spans(vec![
            bold("Runs"),
            span("   when, tool, load, requests/s, half within, 95% within, 99% within, errors; A and B choose two to compare", Some(DIM)),
        ]));
        b.push(Block::Rows(kept.runs.iter().enumerate().map(|(i, r)| run_row(i, r, l.pick)).collect()));
        b.push(bar(vec![button("Forget the runs", "load-forget", "")]));
    });
}
