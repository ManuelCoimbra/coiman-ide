//! Asks the CM process to find and replace. Nothing that it answers is trusted before it is checked.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

/// The engine of the editor, from its own file: what the process is compared with.
#[allow(dead_code)]
#[path = "../../../../crates/coiman-core/src/editor/find.rs"]
pub mod find;

use find::{FindOptions, Replacement};

pub const PROTOCOL: u64 = 1;
/// The longest line that is taken from the process, in bytes.
const MAX_ANSWER: u64 = 1 << 30;

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// The program could not be started.
    NotStarted(String),
    /// No answer in time. The process was stopped.
    Timeout,
    /// The process ended, or closed its output, without an answer.
    Ended,
    /// The answer breaks the protocol. The process was stopped.
    BadAnswer(String),
    /// The process answered with an error.
    Refused { code: String, message: String },
}

/// A running process. It ends when this is dropped.
pub struct Client {
    child: Child,
    requests: Option<Sender<String>>,
    answers: Receiver<Option<String>>,
    timeout: Duration,
    next_id: u64,
    /// How many characters each open document has.
    open: HashMap<String, usize>,
    /// After a failure of the process there is nobody left to ask.
    gone: bool,
}

impl Client {
    /// Starts the program and waits until it says that it is ready.
    pub fn start(mut command: Command, timeout: Duration) -> Result<Client, Failure> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| Failure::NotStarted(e.to_string()))?;
        let mut input = child.stdin.take().expect("piped above");
        let mut output = BufReader::new(child.stdout.take().expect("piped above"));
        let (requests, to_write) = channel::<String>();
        let (to_answer, answers) = channel();
        // Reading and writing can both wait for ever, so they are done apart from who asks.
        std::thread::spawn(move || {
            for request in to_write {
                let mut line = Vec::new();
                let sent = input.write_all(request.as_bytes()).and_then(|()| input.flush()).is_ok();
                let whole = sent
                    && (&mut output).take(MAX_ANSWER).read_until(b'\n', &mut line).is_ok()
                    && line.last() == Some(&b'\n');
                let answer = if whole { Some(String::from_utf8_lossy(&line).into_owned()) } else { None };
                if to_answer.send(answer).is_err() || !whole {
                    break;
                }
            }
        });
        let mut client =
            Client { child, requests: Some(requests), answers, timeout, next_id: 1, open: HashMap::new(), gone: false };
        let hello = client.ask("hello", json!({}))?;
        if hello["component"] != "cm-find" {
            return Err(client.broken("this is another component"));
        }
        Ok(client)
    }

    pub fn find_all(&mut self, text: &str, opts: &FindOptions, limit: usize) -> Result<Vec<(usize, usize)>, Failure> {
        let mut payload = payload(text, opts);
        payload["limit"] = json!(limit);
        let result = self.ask("find_all", payload)?;
        self.matches(result, text.chars().count(), limit)
    }

    /// Has the process keep a text, to search it without sending it again.
    pub fn open(&mut self, document: &str, text: &str) -> Result<(), Failure> {
        self.ask("open", json!({"document": document, "text": text}))?;
        self.open.insert(document.to_owned(), text.chars().count());
        Ok(())
    }

    pub fn close_document(&mut self, document: &str) -> Result<(), Failure> {
        self.open.remove(document);
        self.ask("close", json!({"document": document})).map(drop)
    }

    pub fn find_all_in(
        &mut self,
        document: &str,
        opts: &FindOptions,
        limit: usize,
    ) -> Result<Vec<(usize, usize)>, Failure> {
        let size = self.open.get(document).copied().unwrap_or(0);
        let payload = json!({"document": document, "query": opts.query, "match_case": opts.match_case,
            "whole_word": opts.whole_word, "regex": opts.regex, "limit": limit});
        let result = self.ask("find_all", payload)?;
        self.matches(result, size, limit)
    }

    fn matches(&mut self, result: Value, size: usize, limit: usize) -> Result<Vec<(usize, usize)>, Failure> {
        let Some(all) = result["matches"].as_array().filter(|a| a.len() <= limit) else {
            return Err(self.broken("no list of matches, or too many"));
        };
        self.ranges(size, all)
    }

    pub fn replacements(&mut self, text: &str, opts: &FindOptions, with: &str) -> Result<Vec<Replacement>, Failure> {
        let mut payload = payload(text, opts);
        payload["with"] = json!(with);
        let result = self.ask("replacements", payload)?;
        let Some(all) = result["replacements"].as_array() else { return Err(self.broken("no list of replacements")) };
        let ranges = self.ranges(text.chars().count(), all)?;
        let texts: Option<Vec<&str>> = all.iter().map(|r| r["text"].as_str()).collect();
        let Some(texts) = texts else { return Err(self.broken("a replacement without a text")) };
        Ok(ranges
            .into_iter()
            .zip(texts)
            .map(|((start, end), t)| Replacement { start, end, text: t.to_owned() })
            .collect())
    }

    pub fn replace_in_text(&mut self, text: &str, opts: &FindOptions, with: &str) -> Result<(String, usize), Failure> {
        let mut payload = payload(text, opts);
        payload["with"] = json!(with);
        let result = self.ask("replace_in_text", payload)?;
        match (result["text"].as_str(), result["count"].as_u64()) {
            (Some(new), Some(count)) => Ok((new.to_owned(), count as usize)),
            _ => Err(self.broken("no text or no count")),
        }
    }

    /// Ranges in order, apart from each other, with characters and inside the text.
    fn ranges(&mut self, size: usize, all: &[Value]) -> Result<Vec<(usize, usize)>, Failure> {
        let size = size as u64;
        let mut last = 0;
        let mut out = Vec::with_capacity(all.len());
        for r in all {
            match (r["start"].as_u64(), r["end"].as_u64()) {
                (Some(start), Some(end)) if last <= start && start < end && end <= size => {
                    out.push((start as usize, end as usize));
                    last = end;
                }
                _ => return Err(self.broken("a match that is not a place in the text")),
            }
        }
        Ok(out)
    }

    /// Sends one request and gives the `result` of its answer.
    pub fn ask(&mut self, operation: &str, payload: Value) -> Result<Value, Failure> {
        let id = self.next_id.to_string();
        self.next_id += 1;
        let request =
            json!({"protocol_version": PROTOCOL, "request_id": id, "operation": operation, "payload": payload});
        let line = self.ask_line(&format!("{request}\n"))?;
        let Ok(mut answer) = serde_json::from_str::<Value>(&line) else { return Err(self.broken("not JSON")) };
        if answer["protocol_version"] != PROTOCOL || answer["request_id"] != id.as_str() {
            return Err(self.broken("another version, or the answer to another request"));
        }
        match answer["ok"].as_bool() {
            Some(true) if answer["result"].is_object() => Ok(answer["result"].take()),
            Some(false) => match (answer["error"]["code"].as_str(), answer["error"]["message"].as_str()) {
                (Some(code), Some(message)) => {
                    Err(Failure::Refused { code: code.to_owned(), message: message.to_owned() })
                }
                _ => Err(self.broken("an error without a code or a message")),
            },
            _ => Err(self.broken("neither a result nor an error")),
        }
    }

    /// Sends a line as it is, and gives the line that comes back.
    pub fn ask_line(&mut self, line: &str) -> Result<String, Failure> {
        let sent = !self.gone && self.requests.as_ref().is_some_and(|r| r.send(line.to_owned()).is_ok());
        let answer = if sent { self.answers.recv_timeout(self.timeout) } else { Ok(None) };
        match answer {
            Ok(Some(line)) => Ok(line),
            Ok(None) | Err(RecvTimeoutError::Disconnected) => {
                self.stop();
                Err(Failure::Ended)
            }
            Err(RecvTimeoutError::Timeout) => {
                self.stop();
                Err(Failure::Timeout)
            }
        }
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// Closes the input and waits for the process to end by itself. Whether it ended well, in time.
    pub fn close(mut self) -> bool {
        self.requests = None;
        let until = std::time::Instant::now() + self.timeout;
        while std::time::Instant::now() < until {
            match self.child.try_wait() {
                Ok(Some(status)) => return status.success(),
                Ok(None) => std::thread::sleep(Duration::from_millis(1)),
                Err(_) => return false,
            }
        }
        false
    }

    fn broken(&mut self, why: &str) -> Failure {
        self.stop();
        Failure::BadAnswer(why.to_owned())
    }

    fn stop(&mut self) {
        self.gone = true;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.stop();
    }
}

fn payload(text: &str, opts: &FindOptions) -> Value {
    json!({"text": text, "query": opts.query, "match_case": opts.match_case, "whole_word": opts.whole_word,
        "regex": opts.regex})
}

/// The program to test: `CM_FIND`, or where `test.sh` builds it.
pub fn program() -> Command {
    Command::new(std::env::var_os("CM_FIND").unwrap_or_else(|| "../build/cm-find".into()))
}
