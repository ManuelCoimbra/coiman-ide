//! The WebSocket client: connects through Node or Python (whichever is there), sends, and shows
//! messages with their time and direction. The program gets a script on its standard input; what
//! is sent is put in an outbox folder it watches.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::coiman::plugin::host;
use crate::coiman::plugin::types::{Block, FieldKind, FormValues, JobResult, JobSpec, Row};
use crate::net::{self, Target};
use crate::ui::{
    AMBER, DIM, GREEN, RED, bar, bold, button, choice, environment, field, form, mono, redraw_soon, save, span,
    time_of_day, value, with,
};

/// The programs that can, in the order tried: Node has a WebSocket of its own from 22 on; the
/// Python script needs nothing but Python 3.
const PROGRAMS: [&str; 3] = ["node", "python", "python3"];
const NODE: &str = include_str!("ws.js");
const PYTHON: &str = include_str!("ws.py");
const SCHEMES: [&str; 2] = ["ws", "wss"];
/// Messages kept, and shown.
const KEEP: usize = 500;
const SHOWN: usize = 100;
const LARGEST: usize = 1 << 20;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    address: String,
    protocols: String,
    headers: String,
}

impl Kept {
    /// As it's saved: without an address's secrets.
    pub fn to_save(&self) -> Kept {
        let mut k = self.clone();
        if let Ok(t) = Target::read(&k.address, &SCHEMES) {
            k.address = t.shown();
        }
        k
    }
}

struct Connection {
    job: u64,
    /// Which of `PROGRAMS`.
    program: usize,
    outbox: String,
    host: String,
    secrets: Vec<String>,
    open: bool,
    closing: bool,
    /// It has said how it ended (or why it couldn't).
    ended: bool,
    /// Programs that couldn't, and why.
    passed: Vec<String>,
    /// The last line that isn't the script's: an error of the program itself.
    said: String,
    sent: u64,
    /// Sent and not yet said to be, by number.
    waiting: Vec<(u64, String)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    In,
    Out,
    Note,
}

struct Message {
    at: i64,
    way: Way,
    size: Option<u64>,
    /// Bytes are shown in hex.
    text: String,
    bad: bool,
}

#[derive(Default)]
pub struct State {
    pub kept: Kept,
    connection: Option<Connection>,
    log: VecDeque<Message>,
    text: String,
    hex: bool,
    error: Option<String>,
    count: u64,
}

fn note(s: &mut State, at: i64, text: impl Into<String>, bad: bool) {
    push(s, Message { at, way: Way::Note, size: None, text: text.into(), bad });
}

fn push(s: &mut State, m: Message) {
    s.log.push_back(m);
    if s.log.len() > KEEP {
        s.log.pop_front();
    }
}

/// Connects with the first program from `first` on that starts.
fn connect(first: usize, mut passed: Vec<String>) -> Result<(), String> {
    let kept = with(|s| s.ws.kept.clone());
    let target = Target::read(&kept.address, &SCHEMES)?;
    let (mut headers, mut secrets) = (Vec::new(), Vec::new());
    for (k, v) in net::headers(&kept.headers)? {
        let (v, found) = net::fill(&v, &environment)?;
        headers.push((k, v));
        secrets.extend(found);
    }
    let protocols = protocols(&kept.protocols)?;
    let n = with(|s| {
        s.ws.count += 1;
        s.ws.count
    });
    // The time makes it another than one a program left by an earlier window may watch.
    let outbox = format!("ws/{}-{n}", host::now().unix_millis);
    let folder = host::data_folder(&outbox)?;
    let given = json!({"url": target.url(), "headers": headers, "protocols": protocols, "outbox": folder}).to_string();
    for (i, program) in PROGRAMS.iter().enumerate().skip(first) {
        let (args, script): (&[&str], _) = if *program == "node" {
            (&["--input-type=commonjs", "-"], NODE)
        } else {
            (&["-I", "-X", "utf8", "-"], PYTHON)
        };
        let spec = JobSpec {
            program: (*program).to_owned(),
            args: args.iter().map(|a| (*a).to_owned()).collect(),
            stdin: script.to_owned(),
            env: vec![("COIMAN_WS".into(), given.clone())],
            in_own_folder: false,
        };
        match host::start_job_lines_with(&spec) {
            Ok(job) => {
                with(|s| {
                    s.ws.error = None;
                    s.ws.connection = Some(Connection {
                        job,
                        program: i,
                        outbox,
                        host: target.name(),
                        secrets,
                        open: false,
                        closing: false,
                        ended: false,
                        passed,
                        said: String::new(),
                        sent: 0,
                        waiting: Vec::new(),
                    });
                });
                return Ok(());
            }
            Err(e) => passed.push(e),
        }
    }
    let _ = host::data_remove(&outbox);
    Err(format!(
        "No program here can: it takes Node 22 or later, or Python 3, approved for this extension. {}",
        passed.join("; ")
    ))
}

fn protocols(text: &str) -> Result<Vec<String>, String> {
    let list: Vec<String> = text.split([',', ' ']).filter(|p| !p.is_empty()).map(str::to_owned).collect();
    match list.iter().find(|p| !p.chars().all(|c| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c))) {
        Some(p) => Err(format!("{p} isn't a subprotocol's name")),
        None => Ok(list),
    }
}

/// Puts a file in the outbox, whole: written under another name first.
fn put(outbox: &str, n: u64, message: &Value) -> Result<(), String> {
    let name = format!("{outbox}/{n:08}");
    host::data_write(&format!("{name}.new"), &message.to_string())?;
    host::data_rename(&format!("{name}.new"), &format!("{name}.json"))
}

fn send(text: &str, hex: bool) -> Result<(), String> {
    let (outbox, n) = with(|s| {
        let c = s.ws.connection.as_mut().filter(|c| c.open && !c.closing).ok_or("Connect first")?;
        c.sent += 1;
        Ok::<_, String>((c.outbox.clone(), c.sent))
    })?;
    if text.len() > LARGEST {
        return Err("A message is 1 MB at most here".to_owned());
    }
    let (message, shown) = if hex {
        let digits: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        if !digits.len().is_multiple_of(2) || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("Bytes are written as pairs of hexadecimal digits: 48 65 6c".to_owned());
        }
        let shown = spaced(&digits);
        (json!({"id": n, "hex": digits}), shown)
    } else {
        // Only to say what's missing, and to hide it when the server says it back.
        let (_, secrets) = net::fill(text, &environment)?;
        with(|s| {
            if let Some(c) = &mut s.ws.connection {
                c.secrets.extend(secrets);
            }
        });
        (json!({"id": n, "text": text}), text.to_owned())
    };
    with(|s| {
        if let Some(c) = &mut s.ws.connection {
            c.waiting.push((n, shown));
        }
    });
    put(&outbox, n, &message)
}

fn spaced(hex: &str) -> String {
    hex.as_bytes().chunks(2).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(" ")
}

/// Whether the line came from this view's program.
pub fn line(job: u64, text: &str) -> bool {
    let now = host::now().unix_millis;
    let ours = with(|s| {
        let w = &mut s.ws;
        let Some(c) = w.connection.as_mut().filter(|c| c.job == job) else { return false };
        let Ok(v) = serde_json::from_str::<Value>(text) else {
            if !text.trim().is_empty() {
                c.said = net::hide(net::cut(text.trim(), 400), &c.secrets);
            }
            return true;
        };
        let at = v["at"].as_i64().unwrap_or(now);
        let word = |k: &str| net::hide(v[k].as_str().unwrap_or_default(), &c.secrets);
        let size = v["size"].as_u64();
        match v["t"].as_str().unwrap_or_default() {
            "open" => {
                c.open = true;
                let with_protocol = match word("protocol") {
                    p if p.is_empty() => String::new(),
                    p => format!(", with the subprotocol {p}"),
                };
                let text = format!("Connected to {} through {}{with_protocol}", c.host, PROGRAMS[c.program]);
                note(w, at, text, false);
            }
            "in" => {
                let hex = v["hex"].as_str();
                let mut text = hex.map_or_else(|| word("data"), spaced);
                let whole = hex.map_or(v["data"].as_str().unwrap_or_default().len() as u64, |h| h.len() as u64 / 2);
                if size.is_some_and(|s| s > whole) {
                    text.push('…');
                }
                push(w, Message { at, way: Way::In, size, text, bad: false });
            }
            "out" | "unsent" => {
                let id = v["id"].as_u64().unwrap_or_default();
                let bad = v["t"] == "unsent";
                if let Some(i) = c.waiting.iter().position(|(n, _)| *n == id) {
                    let (_, mut text) = c.waiting.remove(i);
                    if bad {
                        text = format!("Not sent: {text}");
                    }
                    push(w, Message { at, way: Way::Out, size, text, bad });
                }
            }
            "skipped" => {
                let n = v["n"].as_u64().unwrap_or(0);
                note(
                    w,
                    at,
                    format!("{} more came in that second, not shown", net::count(n, "message", "messages")),
                    false,
                );
            }
            "close" => {
                c.ended = true;
                c.open = false;
                let code = v["code"].as_u64().unwrap_or(1006);
                let why = match word("reason") {
                    r if r.is_empty() => String::new(),
                    r => format!(": {r}"),
                };
                note(w, at, format!("Closed ({code}{}){why}", meaning(code)), !matches!(code, 1000 | 1001 | 1005));
            }
            "error" => {
                c.ended = true;
                let text = format!("{}: {}", c.host, word("why"));
                note(w, at, text, true);
            }
            "unfit" => c.said = word("why"),
            _ => {}
        }
        true
    });
    if ours {
        redraw_soon();
    }
    ours
}

fn meaning(code: u64) -> &'static str {
    match code {
        1000 => ", as it should",
        1001 => ", the server is going away",
        1002 => ", a protocol error",
        1003 => ", a kind of message it doesn't take",
        1005 => ", no code given",
        1006 => ", without a close message",
        1007 => ", a text that isn't UTF-8",
        1008 => ", against its policy",
        1009 => ", a message too large",
        1011 => ", an error in the server",
        _ => "",
    }
}

/// Whether the job was this view's.
pub fn finished(job: &JobResult) -> bool {
    let Some(c) = with(|s| s.ws.connection.take_if(|c| c.job == job.id)) else { return false };
    let _ = host::data_remove(&c.outbox);
    let now = host::now().unix_millis;
    if c.ended {
        return true;
    }
    let why = match (job.exit_code, c.said.is_empty()) {
        (_, false) => c.said.clone(),
        (Some(code), true) => format!("exit code {code}"),
        (None, true) => "stopped".to_owned(),
    };
    if c.open || c.closing {
        with(|s| note(&mut s.ws, now, format!("The connection ended: {why}"), true));
    } else {
        // This program couldn't (too old, or not really there): the next one.
        let mut passed = c.passed;
        passed.push(format!("{}: {why}", PROGRAMS[c.program]));
        if let Err(e) = connect(c.program + 1, passed) {
            with(|s| s.ws.error = Some(e));
        }
    }
    true
}

/// None when the command isn't this view's.
pub fn command(id: &str, arg: &str) -> Option<Result<(), String>> {
    let text_of = |i: &str| with(|s| i.parse::<usize>().ok().and_then(|i| s.ws.log.get(i)).map(|m| m.text.clone()));
    let result = match id {
        "ws-connect" => {
            if with(|s| s.ws.connection.is_some()) {
                Err("It's connected already: close it first".to_owned())
            } else {
                connect(0, vec![])
            }
        }
        "ws-close" => {
            let c = with(|s| {
                s.ws.connection.as_mut().map(|c| {
                    let first = !c.closing && c.open;
                    c.closing = true;
                    c.sent += 1;
                    (c.job, c.outbox.clone(), c.sent, first)
                })
            });
            match c {
                // Asked nicely once; pressed again, or not yet open, the program is stopped.
                Some((_, outbox, n, true)) => put(&outbox, n, &json!({"close": true})),
                Some((job, ..)) => {
                    host::cancel_job(job);
                    Ok(())
                }
                None => Ok(()),
            }
        }
        "ws-open" => {
            if let Some(t) = text_of(arg) {
                let json = serde_json::from_str::<Value>(&t).ok().filter(|v| v.is_object() || v.is_array());
                host::open_text(&json.and_then(|v| serde_json::to_string_pretty(&v).ok()).unwrap_or(t));
            }
            Ok(())
        }
        "ws-again" => {
            if let Some(t) = text_of(arg) {
                with(|s| s.ws.text = t);
            }
            Ok(())
        }
        "ws-copy" => {
            let text = with(|s| {
                let lines = s.ws.log.iter().map(|m| format!("{} {} {}", time_of_day(m.at), mark(m.way), m.text));
                lines.collect::<Vec<_>>().join("\n")
            });
            host::copy_text(&text);
            Ok(())
        }
        "ws-clear" => {
            with(|s| s.ws.log.clear());
            Ok(())
        }
        _ => return None,
    };
    Some(result.or_else(|e| {
        with(|s| s.ws.error = Some(e));
        Ok(())
    }))
}

/// Whether the form was this view's.
pub fn submitted(f: &FormValues) -> bool {
    let result = match f.form.as_str() {
        "ws-server" => {
            let new =
                Kept { address: value(f, "address"), protocols: value(f, "protocols"), headers: value(f, "headers") };
            let read = Target::read(&new.address, &SCHEMES)
                .and_then(|t| net::headers(&new.headers).map(|_| t))
                .and_then(|t| protocols(&new.protocols).map(|_| t));
            read.map(|t| {
                with(|s| {
                    s.ws.kept = Kept { address: t.url(), ..new };
                    s.ws.error = None;
                });
                save();
            })
        }
        "ws-message" => {
            let (text, hex) = (value(f, "text"), value(f, "kind") == "Bytes (hex)");
            with(|s| {
                s.ws.text = text.clone();
                s.ws.hex = hex;
                s.ws.error = None;
            });
            send(&text, hex)
        }
        _ => return false,
    };
    if let Err(e) = result {
        with(|s| s.ws.error = Some(e));
    }
    true
}

fn mark(way: Way) -> &'static str {
    match way {
        Way::In => "←",
        Way::Out => "→",
        Way::Note => "·",
    }
}

pub fn panel(b: &mut Vec<Block>) {
    with(|s| {
        let w = &s.ws;
        b.push(form(
            "ws-server",
            vec![
                field("address", "Address", FieldKind::Text, &w.kept.address, "ws://localhost:8080/"),
                field("protocols", "Subprotocols", FieldKind::Text, &w.kept.protocols, "graphql-transport-ws"),
                field("", "", FieldKind::LineBreak, "", ""),
                field(
                    "headers",
                    "Headers",
                    FieldKind::Multiline,
                    &w.kept.headers,
                    "Authorization: Bearer {{$processEnv MY_TOKEN}}",
                ),
            ],
            &["Use these"],
        ));
        match &w.connection {
            None => match Target::read(&w.kept.address, &SCHEMES) {
                Ok(t) => b.push(bar(vec![button(&format!("Connect to {}", t.name()), "ws-connect", "")])),
                Err(_) => b.push(Block::Spans(vec![span(
                    "Type an address and press Use these: nothing connects yet.",
                    Some(DIM),
                )])),
            },
            Some(c) => {
                let (text, color) = match (c.closing, c.open) {
                    (true, _) => (format!("Closing the connection to {}…", c.host), AMBER),
                    (_, true) => (format!("Connected to {}", c.host), GREEN),
                    _ => (format!("Connecting to {} through {}…", c.host, PROGRAMS[c.program]), DIM),
                };
                let label = if c.closing { "Stop it" } else { "Close" };
                b.push(Block::Rows(vec![Row {
                    cells: vec![span(text, Some(color))],
                    buttons: vec![button(label, "ws-close", "")],
                }]));
                if c.open && !c.closing {
                    b.push(form(
                        "ws-message",
                        vec![
                            field("text", "", FieldKind::Multiline, &w.text, "a message"),
                            choice("kind", "", if w.hex { "Bytes (hex)" } else { "Text" }, &["Text", "Bytes (hex)"]),
                        ],
                        &[&format!("Send to {}", c.host)],
                    ));
                }
            }
        }
        if let Some(e) = &w.error {
            b.push(Block::Spans(vec![span(e, Some(RED))]));
        }
        if w.log.is_empty() {
            return;
        }
        let messages = w.log.iter().filter(|m| m.way != Way::Note).count() as u64;
        b.push(Block::Spans(vec![
            bold(&net::count(messages, "message", "messages")),
            span("   newest first; → sent, ← received", Some(DIM)),
        ]));
        b.push(bar(vec![button("Copy all", "ws-copy", ""), button("Clear", "ws-clear", "")]));
        let rows = w.log.iter().enumerate().rev().take(SHOWN).map(|(i, m)| {
            let color = match m.way {
                _ if m.bad => RED,
                Way::In => GREEN,
                Way::Out => AMBER,
                Way::Note => DIM,
            };
            let one_line = m.text.replace(['\r', '\n'], " ");
            let shown = net::cut(&one_line, 200);
            let text = if shown.len() < one_line.len() { format!("{shown}…") } else { shown.to_owned() };
            let mut cells = vec![
                span(format!("{}.{:03}", time_of_day(m.at), m.at.rem_euclid(1000)), Some(DIM)),
                span(mark(m.way), Some(color)),
            ];
            if m.way == Way::Note {
                cells.push(span(text, Some(color)));
                return Row { cells, buttons: vec![] };
            }
            cells.push(mono(text, m.bad.then_some(RED)));
            if let Some(size) = m.size {
                cells.push(span(net::count(size, "byte", "bytes"), Some(DIM)));
            }
            let i = i.to_string();
            let mut buttons = vec![button("Open", "ws-open", &i)];
            if m.way == Way::Out {
                buttons.push(button("Use again", "ws-again", &i));
            }
            Row { cells, buttons }
        });
        b.push(Block::Rows(rows.collect()));
        if w.log.len() > SHOWN {
            b.push(Block::Spans(vec![span(
                format!("The last {SHOWN} are shown; Copy all takes the last {KEEP}.",),
                Some(DIM),
            )]));
        }
    });
}
