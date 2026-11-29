//! The GraphQL explorer: a schema read from a file or asked of the server, looked through and
//! searched; queries written, sent through curl, and kept without their secrets.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::coiman::plugin::host;
use crate::coiman::plugin::types::{Block, FieldKind, FormValues, JobResult, JobSpec, Row};
use crate::net::{self, Target};
use crate::request;
use crate::schema::{self, Kind, Schema, Type};
use crate::ui::{
    AMBER, DIM, GREEN, RED, bar, bold, button, environment, field, form, mono, save, span, time_of_day, value, with,
};

/// Rows of a list shown at most.
const ROWS: usize = 150;
/// Operations kept.
const KEEP: usize = 30;
/// An operation larger than this isn't kept.
const KEEP_BYTES: usize = 64 * 1024;
/// How much of an answer the panel shows.
const SHOWN: usize = 200 * 1024;
const HTTP: [&str; 2] = ["https", "http"];

/// An operation sent, as it's kept: no secret in it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Asked {
    when: i64,
    address: String,
    query: String,
    variables: String,
    operation: String,
    status: u16,
    millis: f64,
    errors: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    address: String,
    headers: String,
    history: Vec<Asked>,
}

struct Sending {
    job: u64,
    secrets: Vec<String>,
    /// None when the schema is what was asked.
    asked: Option<Asked>,
    host: String,
}

struct Answer {
    status: u16,
    reason: String,
    millis: f64,
    errors: Vec<String>,
    /// Indented, when it's JSON.
    text: String,
}

#[derive(Default)]
pub struct State {
    pub kept: Kept,
    schema: Option<(Schema, String)>,
    /// What the server said of its schema, to keep as a file.
    raw: Option<String>,
    query: String,
    variables: String,
    operation: String,
    /// "query", "mutation", "subscription", "types", "history", or a type's name after "type ".
    view: String,
    find: String,
    sending: Option<Sending>,
    answer: Option<Answer>,
    error: Option<String>,
    note: Option<String>,
    files: Vec<String>,
    looked: bool,
}

/// The schema files of the open folder.
pub fn look() {
    let mut files = Vec::new();
    for suffix in [".graphqls", ".graphql", ".gql", "schema.json", "introspection.json"] {
        files.extend(host::list_files(suffix, 20).unwrap_or_default());
    }
    with(|s| {
        s.graphql.files = files;
        s.graphql.looked = true;
    });
}

pub fn read_schema(path: &str) {
    let result = host::read_file(path).and_then(|t| Schema::read(&t));
    with(|s| {
        let g = &mut s.graphql;
        match result {
            Ok(schema) => {
                g.schema = Some((schema, path.to_owned()));
                g.raw = None;
                g.error = None;
                g.note = None;
                g.view = "query".to_owned();
            }
            Err(e) => g.error = Some(format!("{path}: {e}")),
        }
    });
}

/// The schema in the file in front, as it is in the editor.
pub fn read_active() -> Result<(), String> {
    let doc = host::active_document()?.ok_or("Open a .graphql or .graphqls file, or introspection's JSON, first")?;
    let result = Schema::read(&doc.text);
    with(|s| {
        let g = &mut s.graphql;
        match result {
            Ok(schema) => {
                g.schema = Some((schema, if doc.path.is_empty() { "the file in front".into() } else { doc.path }));
                g.raw = None;
                g.error = None;
                g.view = "query".to_owned();
            }
            Err(e) => g.error = Some(format!("{}: {e}", doc.path)),
        }
    });
    Ok(())
}

// ----- sending ------------------------------------------------------------------------------

/// Headers with their secrets filled in, and those secrets.
type Filled = (Vec<(String, String)>, Vec<String>);

fn filled_headers(text: &str) -> Result<Filled, String> {
    let (mut out, mut secrets) = (Vec::new(), Vec::new());
    for (k, v) in net::headers(text)? {
        let (v, s) = net::fill(&v, &environment)?;
        out.push((k, v));
        secrets.extend(s);
    }
    Ok((out, secrets))
}

/// The strings of a value with `{{$processEnv NAME}}` filled in.
fn fill_json(v: &mut Value, secrets: &mut Vec<String>) -> Result<(), String> {
    match v {
        Value::String(s) => {
            let (text, found) = net::fill(s, &environment)?;
            *s = text;
            secrets.extend(found);
        }
        Value::Array(items) => {
            for i in items {
                fill_json(i, secrets)?;
            }
        }
        Value::Object(map) => {
            for (_, i) in map.iter_mut() {
                fill_json(i, secrets)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// What's written, read: the variables, and the operation to run.
fn checked(query: &str, variables: &str, operation: &str) -> Result<(Value, String, String), String> {
    let ops = schema::operations(query)?;
    let (kind, name) = match (operation.trim(), &ops[..]) {
        (_, []) => return Err("Write a query first, or press Write beside a field".to_owned()),
        ("", [one]) => one.clone(),
        ("", many) => {
            let names: Vec<&str> = many.iter().map(|(_, n)| n.as_str()).collect();
            return Err(format!("There's more than one operation: name the one to run ({})", names.join(", ")));
        }
        (name, many) => many.iter().find(|(_, n)| n == name).cloned().ok_or(format!("There's no operation {name}"))?,
    };
    let vars = match variables.trim() {
        "" => Value::Null,
        text => serde_json::from_str(text).map_err(|e| format!("The variables aren't JSON: {e}"))?,
    };
    if !vars.is_null() && !vars.is_object() {
        return Err("The variables are a JSON object: { \"name\": value }".to_owned());
    }
    Ok((vars, kind, name))
}

fn start(
    target: &Target,
    headers: &str,
    body: &Value,
    mut secrets: Vec<String>,
    asked: Option<Asked>,
) -> Result<(), String> {
    let (mut all, found) = filled_headers(headers)?;
    secrets.extend(found);
    let has = |all: &[(String, String)], n: &str| all.iter().any(|(k, _)| k.eq_ignore_ascii_case(n));
    if !has(&all, "content-type") {
        all.push(("Content-Type".into(), "application/json".into()));
    }
    if !has(&all, "accept") {
        all.push(("Accept".into(), "application/graphql-response+json, application/json;q=0.9".into()));
    }
    let spec = JobSpec {
        program: "curl".into(),
        args: vec!["-K".into(), "-".into()],
        stdin: net::curl_config(&target.url(), &all, &body.to_string()),
        env: vec![],
        in_own_folder: false,
    };
    let job = host::start_job_with(&spec)?;
    with(|s| {
        let g = &mut s.graphql;
        g.error = None;
        g.note = None;
        g.answer = None;
        g.sending = Some(Sending { job, secrets, asked, host: target.name() });
    });
    Ok(())
}

fn address() -> Result<(Target, String), String> {
    let (address, headers) = with(|s| (s.graphql.kept.address.clone(), s.graphql.kept.headers.clone()));
    Ok((Target::read(&address, &HTTP)?, headers))
}

fn idle() -> Result<(), String> {
    if with(|s| s.graphql.sending.is_some()) {
        Err("One is on its way: wait for it, or stop it".into())
    } else {
        Ok(())
    }
}

fn introspect() -> Result<(), String> {
    idle()?;
    let (target, headers) = address()?;
    let body = serde_json::json!({"query": schema::INTROSPECTION, "operationName": "IntrospectionQuery"});
    start(&target, &headers, &body, vec![], None)
}

fn send() -> Result<(), String> {
    idle()?;
    let (target, headers) = address()?;
    let (query, variables, operation) =
        with(|s| (s.graphql.query.clone(), s.graphql.variables.clone(), s.graphql.operation.clone()));
    let (vars, kind, name) = checked(&query, &variables, &operation)?;
    if kind == "subscription" {
        return Err("A subscription goes on over a WebSocket: use the WebSocket tab".to_owned());
    }
    let mut kept = vars.clone();
    net::redact(&mut kept);
    let asked = Asked {
        when: host::now().unix_millis,
        address: target.shown(),
        query: schema::redact_query(&query),
        variables: if kept.is_null() { String::new() } else { serde_json::to_string_pretty(&kept).unwrap_or_default() },
        operation: operation.trim().to_owned(),
        status: 0,
        millis: 0.0,
        errors: 0,
    };
    let (mut filled, mut secrets) = (vars, Vec::new());
    fill_json(&mut filled, &mut secrets)?;
    let mut body = Map::new();
    body.insert("query".into(), query.into());
    if !filled.is_null() {
        body.insert("variables".into(), filled);
    }
    if !name.is_empty() {
        body.insert("operationName".into(), name.into());
    }
    start(&target, &headers, &Value::Object(body), secrets, Some(asked))
}

/// Whether the job was this view's.
pub fn finished(job: &JobResult) -> bool {
    let Some(sent) = with(|s| s.graphql.sending.take_if(|x| x.job == job.id)) else { return false };
    let hidden = |t: &str| net::hide(t, &sent.secrets);
    let response = if job.exit_code.is_none() {
        Err("Stopped".to_owned())
    } else {
        request::read_curl(job.exit_code, &job.stdout, &job.stderr, "")
    };
    let r = match response {
        Ok(r) => r,
        Err(e) => {
            with(|s| s.graphql.error = Some(hidden(&e)));
            return true;
        }
    };
    if (300..400).contains(&r.status) {
        let to = r.header("location").unwrap_or("somewhere else").to_owned();
        with(|s| {
            s.graphql.error = Some(format!(
                "The server answers {} {}, with a redirect to {}. It isn't followed: type that address if it's right.",
                r.status,
                r.reason,
                hidden(&to)
            ))
        });
        return true;
    }
    let json: Option<Value> = serde_json::from_str(&r.body).ok();
    let Some(mut asked) = sent.asked else {
        let read = match &json {
            Some(v) => Schema::from_json(v),
            None => Err(format!("{} {}: the answer isn't JSON", r.status, r.reason)),
        };
        with(|s| {
            let g = &mut s.graphql;
            match read {
                Ok(schema) => {
                    g.schema = Some((schema, sent.host.clone()));
                    g.raw = json.as_ref().and_then(|v| serde_json::to_string_pretty(v).ok());
                    g.view = "query".to_owned();
                }
                Err(e) => g.error = Some(hidden(&e)),
            }
        });
        return true;
    };
    let errors: Vec<String> = json.as_ref().map(schema::errors).unwrap_or_default().iter().map(|e| hidden(e)).collect();
    asked.status = r.status;
    asked.millis = r.millis;
    asked.errors = errors.len();
    let text = json.as_ref().and_then(|v| serde_json::to_string_pretty(v).ok()).unwrap_or(r.body);
    with(|s| {
        let g = &mut s.graphql;
        g.answer = Some(Answer { status: r.status, reason: r.reason, millis: r.millis, errors, text: hidden(&text) });
        if asked.query.len() + asked.variables.len() <= KEEP_BYTES {
            g.kept.history.insert(0, asked);
            g.kept.history.truncate(KEEP);
        }
    });
    save();
    true
}

// ----- commands -----------------------------------------------------------------------------

/// Sets a form's text; the same text again would be left as the user changed it.
fn set(old: &mut String, new: String) {
    *old = if *old == new { new + "\n" } else { new };
}

/// None when the command isn't this view's.
pub fn command(id: &str, arg: &str) -> Option<Result<(), String>> {
    let result = match id {
        "gql-read" => {
            read_schema(arg);
            Ok(())
        }
        "gql-ask" => introspect(),
        "gql-stop" => {
            if let Some(job) = with(|s| s.graphql.sending.as_ref().map(|x| x.job)) {
                host::cancel_job(job);
            }
            Ok(())
        }
        "gql-view" => {
            with(|s| s.graphql.view = arg.to_owned());
            Ok(())
        }
        "gql-write" => {
            with(|s| {
                let g = &mut s.graphql;
                let (op, name) = arg.split_once(' ').unwrap_or(("query", arg));
                if let Some((q, v)) = g.schema.as_ref().and_then(|(s, _)| s.skeleton(op, name)) {
                    set(&mut g.query, q);
                    set(&mut g.variables, v);
                    g.operation.clear();
                    g.note = Some(format!("Wrote {name}: fill in its variables, and send it"));
                }
            });
            Ok(())
        }
        "gql-again" => {
            with(|s| {
                let g = &mut s.graphql;
                if let Some(a) = arg.parse::<usize>().ok().and_then(|i| g.kept.history.get(i)).cloned() {
                    set(&mut g.query, a.query);
                    set(&mut g.variables, a.variables);
                    g.operation = a.operation;
                    let hidden = g.query.contains(net::HIDDEN) || g.variables.contains(net::HIDDEN);
                    g.note = hidden.then(|| format!("What was secret wasn't kept: type it where {} is", net::HIDDEN));
                }
            });
            Ok(())
        }
        "gql-forget" => {
            with(|s| s.graphql.kept.history.clear());
            save();
            Ok(())
        }
        "gql-copy" => {
            if let Some(t) = with(|s| s.graphql.answer.as_ref().map(|a| a.text.clone())) {
                host::copy_text(&t);
            }
            Ok(())
        }
        "gql-open" => {
            if let Some(t) = with(|s| s.graphql.answer.as_ref().map(|a| a.text.clone())) {
                host::open_text(&t);
            }
            Ok(())
        }
        "gql-raw" => {
            if let Some(t) = with(|s| s.graphql.raw.clone()) {
                host::open_text(&t);
            }
            Ok(())
        }
        _ => return None,
    };
    Some(result.or_else(|e| {
        with(|s| s.graphql.error = Some(e));
        Ok(())
    }))
}

/// Whether the form was this view's.
pub fn submitted(f: &FormValues) -> bool {
    let result = match f.form.as_str() {
        "gql-server" => {
            let (address, headers) = (value(f, "address"), value(f, "headers"));
            let read = Target::read(&address, &HTTP).and_then(|t| net::headers(&headers).map(|_| t));
            match read {
                Ok(t) => {
                    with(|s| {
                        let g = &mut s.graphql;
                        // A secret in the query isn't kept.
                        g.kept.address = t.url();
                        g.kept.headers = headers;
                        g.error = None;
                        g.note = None;
                    });
                    if t.shown() != t.url() {
                        with(|s| {
                            s.graphql.note =
                                Some("The address holds a secret, so it's forgotten when Coiman closes".into())
                        });
                    }
                    save();
                    Ok(())
                }
                Err(e) => Err(e),
            }
        }
        "gql-query" => {
            let (query, variables, operation) = (value(f, "query"), value(f, "variables"), value(f, "operation"));
            with(|s| {
                let g = &mut s.graphql;
                g.query = query.clone();
                g.variables = variables.clone();
                g.operation = operation.clone();
                g.note = None;
            });
            if f.button == "Check" {
                checked(&query, &variables, &operation).map(|(_, kind, name)| {
                    with(|s| {
                        s.graphql.error = None;
                        s.graphql.note = Some(format!("{kind} {name}: its brackets and variables are in order"));
                    })
                })
            } else {
                send()
            }
        }
        "gql-find" => {
            let find = value(f, "find");
            with(|s| s.graphql.find = find);
            Ok(())
        }
        _ => return false,
    };
    if let Err(e) = result {
        with(|s| s.graphql.error = Some(e));
    }
    true
}

impl Kept {
    /// As it's saved: without an address's secrets.
    pub fn to_save(&self) -> Kept {
        let mut k = self.clone();
        if let Ok(t) = Target::read(&k.address, &HTTP) {
            k.address = t.shown();
        }
        k
    }
}

// ----- the panel ----------------------------------------------------------------------------

fn field_row(schema: &Schema, f: &schema::Field, operation: &str) -> Row {
    let mut cells = vec![mono(f.signature(), None)];
    let mut notes = f.about.lines().next().unwrap_or_default().to_owned();
    if let Some(why) = &f.deprecated {
        cells[0].color = Some(DIM);
        notes = format!("deprecated: {why}");
    }
    cells.push(span(net::cut(&notes, 160), Some(if f.deprecated.is_some() { AMBER } else { DIM })));
    let mut buttons = Vec::new();
    if !operation.is_empty() {
        buttons.push(button("Write", "gql-write", &format!("{operation} {}", f.name)));
    }
    buttons.extend(schema::own_types(schema, f).iter().take(4).map(|t| button(t, "gql-view", &format!("type {t}"))));
    Row { cells, buttons }
}

fn type_blocks(s: &Schema, t: &Type, b: &mut Vec<Block>) {
    let root = ["query", "mutation", "subscription"].into_iter().find(|o| s.root(o).is_some_and(|r| r.name == t.name));
    b.push(Block::Spans(vec![span(format!("{} ", t.kind.word()), Some(DIM)), bold(&t.name)]));
    if !t.about.is_empty() {
        b.push(Block::Text(net::cut(&t.about, 2000).to_owned()));
    }
    let names = |label: &str, list: &[String]| {
        let buttons = list.iter().take(30).map(|n| button(n, "gql-view", &format!("type {n}"))).collect();
        Block::Rows(vec![Row { cells: vec![span(label, Some(DIM))], buttons }])
    };
    if !t.interfaces.is_empty() {
        b.push(names("implements", &t.interfaces));
    }
    if !t.members.is_empty() {
        b.push(names(if t.kind == Kind::Union { "one of" } else { "implemented by" }, &t.members));
    }
    if !t.fields.is_empty() {
        b.push(Block::Rows(t.fields.iter().take(ROWS).map(|f| field_row(s, f, root.unwrap_or_default())).collect()));
        more(b, t.fields.len());
    }
    if !t.values.is_empty() {
        let rows = t.values.iter().take(ROWS).map(|(v, why)| {
            let why = why.as_ref().map(|w| format!("deprecated: {w}")).unwrap_or_default();
            Row { cells: vec![mono(v, None), span(why, Some(AMBER))], buttons: vec![] }
        });
        b.push(Block::Rows(rows.collect()));
        more(b, t.values.len());
    }
    // Where it's used: the way back up.
    let mut used: Vec<&str> = s
        .types
        .values()
        .filter(|o| o.fields.iter().any(|f| f.ty.base() == t.name || f.args.iter().any(|a| a.ty.base() == t.name)))
        .map(|o| o.name.as_str())
        .collect();
    used.truncate(30);
    if !used.is_empty() && root.is_none() {
        let used: Vec<String> = used.into_iter().map(str::to_owned).collect();
        b.push(names("used by", &used));
    }
}

fn more(b: &mut Vec<Block>, n: usize) {
    if n > ROWS {
        b.push(Block::Spans(vec![span(format!("…and {} more: search for them", n - ROWS), Some(DIM))]));
    }
}

fn browse(g: &State, b: &mut Vec<Block>) {
    let Some((s, source)) = &g.schema else {
        if g.view != "history" {
            b.push(Block::Spans(vec![span(
                "Read a schema from a file above, or ask the server for it, to look through its types.",
                Some(DIM),
            )]));
        }
        return;
    };
    let own = |op: &str| s.root(op).map_or(0, |t| t.fields.len());
    b.push(Block::Spans(vec![
        bold("Schema"),
        span(format!("   {source}, {}", net::count(s.types.len() as u64, "type", "types")), Some(DIM)),
    ]));
    if g.raw.is_some() {
        b.push(bar(vec![button("Open it in a tab, to keep", "gql-raw", "")]));
    }
    b.push(form(
        "gql-find",
        vec![field("find", "", FieldKind::Text, &g.find, "a type, a field, an argument")],
        &["Search"],
    ));
    if !g.find.trim().is_empty() {
        let found = s.search(&g.find);
        b.push(Block::Spans(vec![span(
            format!("{} for {}", net::count(found.len() as u64, "place", "places"), g.find.trim()),
            Some(DIM),
        )]));
        let rows = found.iter().take(ROWS).map(|(t, f)| {
            let name = if f.is_empty() { t.name.clone() } else { format!("{}.{f}", t.name) };
            let mut buttons = vec![button("Show", "gql-view", &format!("type {}", t.name))];
            let op =
                ["query", "mutation", "subscription"].into_iter().find(|o| s.root(o).is_some_and(|r| r.name == t.name));
            if let Some(op) = op
                && !f.is_empty()
            {
                buttons.push(button("Write", "gql-write", &format!("{op} {f}")));
            }
            Row { cells: vec![mono(name, None), span(t.kind.word(), Some(DIM))], buttons }
        });
        b.push(Block::Rows(rows.collect()));
        more(b, found.len());
    }
    if let Some(t) = g.view.strip_prefix("type ").and_then(|n| s.types.get(n)) {
        b.push(bar(vec![button("All types", "gql-view", "types")]));
        type_blocks(s, t, b);
        return;
    }
    match g.view.as_str() {
        "types" => {
            let rows = s.types.values().take(ROWS).map(|t| Row {
                cells: vec![
                    span(t.kind.word(), Some(DIM)),
                    mono(&t.name, None),
                    span(net::cut(t.about.lines().next().unwrap_or_default(), 120), Some(DIM)),
                ],
                buttons: vec![button("Show", "gql-view", &format!("type {}", t.name))],
            });
            b.push(Block::Rows(rows.collect()));
            more(b, s.types.len());
        }
        "history" => {}
        op => match s.root(op) {
            Some(t) => {
                b.push(Block::Rows(t.fields.iter().take(ROWS).map(|f| field_row(s, f, op)).collect()));
                more(b, own(op));
            }
            None => b.push(Block::Spans(vec![span(format!("The schema has no {op} type"), Some(DIM))])),
        },
    }
}

pub fn panel(b: &mut Vec<Block>) {
    if !with(|s| s.graphql.looked) {
        look();
    }
    with(|s| {
        let g = &mut s.graphql;
        if g.view.is_empty() {
            g.view = "query".to_owned();
        }
        let target = Target::read(&g.kept.address, &HTTP).ok();
        // The server.
        b.push(form(
            "gql-server",
            vec![
                field("address", "Address", FieldKind::Text, &g.kept.address, "https://example.com/graphql"),
                field("", "", FieldKind::LineBreak, "", ""),
                field(
                    "headers",
                    "Headers",
                    FieldKind::Multiline,
                    &g.kept.headers,
                    "Authorization: Bearer {{$processEnv MY_TOKEN}}",
                ),
            ],
            &["Use these"],
        ));
        let mut buttons: Vec<_> = g.files.iter().take(8).map(|f| button(&format!("Read {f}"), "gql-read", f)).collect();
        if let Some(t) = &target {
            buttons.insert(0, button(&format!("Ask {} for its schema", t.name()), "gql-ask", ""));
        }
        if !buttons.is_empty() {
            b.push(bar(buttons));
        }
        // The operation.
        let send = target.as_ref().map(|t| format!("Send to {}", t.name()));
        let mut labels: Vec<&str> = send.iter().map(String::as_str).collect();
        labels.push("Check");
        b.push(form(
            "gql-query",
            vec![
                field("query", "", FieldKind::Multiline, &g.query, "{ __typename }"),
                field("variables", "Variables", FieldKind::Multiline, &g.variables, "{ \"id\": 1 }"),
                field("operation", "Operation", FieldKind::Text, &g.operation, "its name, when there's more than one"),
            ],
            &labels,
        ));
        if let Some(x) = &g.sending {
            b.push(Block::Rows(vec![Row {
                cells: vec![span(format!("Waiting for {}…", x.host), Some(DIM))],
                buttons: vec![button("Stop", "gql-stop", "")],
            }]));
        }
        if let Some(e) = &g.error {
            b.push(Block::Spans(vec![span(e, Some(RED))]));
        }
        if let Some(n) = &g.note {
            b.push(Block::Spans(vec![span(n, Some(AMBER))]));
        }
        if let Some(a) = &g.answer {
            let color = if a.status >= 400 || !a.errors.is_empty() { RED } else { GREEN };
            b.push(Block::Spans(vec![
                span(format!("{} {}", a.status, a.reason), Some(color)),
                span(format!("   {:.0} ms", a.millis), Some(DIM)),
            ]));
            for e in a.errors.iter().take(20) {
                b.push(Block::Spans(vec![span(format!("✗ {e}"), Some(RED))]));
            }
            b.push(bar(vec![button("Copy", "gql-copy", ""), button("Open in a tab", "gql-open", "")]));
            let shown = net::cut(&a.text, SHOWN);
            b.push(Block::Code(if shown.is_empty() { "(no body)".to_owned() } else { shown.to_owned() }));
            if shown.len() < a.text.len() {
                b.push(Block::Spans(vec![span("The rest is in the tab Open in a tab makes.", Some(DIM))]));
            }
        }
        b.push(Block::Separator);
        let own = |op: &str| g.schema.as_ref().and_then(|(s, _)| s.root(op)).map_or(0, |t| t.fields.len());
        let tabs = [
            ("query", format!("Queries  {}", own("query"))),
            ("mutation", format!("Mutations  {}", own("mutation"))),
            ("subscription", format!("Subscriptions  {}", own("subscription"))),
            ("types", format!("Types  {}", g.schema.as_ref().map_or(0, |(s, _)| s.types.len()))),
            ("history", format!("History  {}", g.kept.history.len())),
        ];
        b.push(bar(tabs
            .iter()
            .map(|(id, label)| {
                let label = if g.view == *id { format!("▸ {label}") } else { label.clone() };
                button(&label, "gql-view", id)
            })
            .collect()));
        browse(g, b);
        if g.view == "history" {
            if g.kept.history.is_empty() {
                b.push(Block::Spans(vec![span(
                    "What you send is kept here (the last 30), without secrets.",
                    Some(DIM),
                )]));
            } else {
                let rows = g.kept.history.iter().enumerate().map(|(i, a)| {
                    let bad = a.status >= 400 || a.errors > 0;
                    let first = a.query.split_whitespace().collect::<Vec<_>>().join(" ");
                    let mut cells = vec![
                        span(time_of_day(a.when), Some(DIM)),
                        span(a.status.to_string(), Some(if bad { RED } else { GREEN })),
                        mono(net::cut(&first, 100), None),
                        span(format!("{} · {:.0} ms", a.address, a.millis), Some(DIM)),
                    ];
                    if a.errors > 0 {
                        cells.push(span(net::count(a.errors as u64, "error", "errors"), Some(RED)));
                    }
                    Row { cells, buttons: vec![button("Use again", "gql-again", &i.to_string())] }
                });
                b.push(Block::Rows(rows.collect()));
                b.push(bar(vec![button("Forget the history", "gql-forget", "")]));
            }
        }
    });
}
