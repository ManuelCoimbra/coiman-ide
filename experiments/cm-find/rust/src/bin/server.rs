//! `src/main.cm` in Rust, on `find.rs`: what of the cost is the process and its messages, and what is the language.
//! `CM_FIND` can name it, so that the tests of the CM program run with it too.

use cm_find_client::PROTOCOL;
use cm_find_client::find::{FindOptions, find_all, replace_in_text, replacements};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, Write};

const MAX_REQUEST: usize = 268_435_456;

type Failure = (&'static str, String);

fn wrong(name: &str) -> Failure {
    ("invalid_request", format!("`{name}` is missing or of another type"))
}

fn text<'a>(from: &'a Value, name: &str) -> Result<&'a str, Failure> {
    from[name].as_str().ok_or_else(|| wrong(name))
}

fn flag(from: &Value, name: &str) -> Result<bool, Failure> {
    from[name].as_bool().ok_or_else(|| wrong(name))
}

fn options(from: &Value) -> Result<FindOptions, Failure> {
    Ok(FindOptions {
        query: text(from, "query")?.to_owned(),
        match_case: flag(from, "match_case")?,
        whole_word: flag(from, "whole_word")?,
        regex: flag(from, "regex")?,
    })
}

fn searched<'a>(from: &'a Value, kept: &'a HashMap<String, String>) -> Result<&'a str, Failure> {
    if from.get("document").is_none() {
        return text(from, "text");
    }
    if from.get("text").is_some() {
        return Err(("invalid_request", "`text` and `document` exclude each other".to_owned()));
    }
    let name = text(from, "document")?;
    kept.get(name).map(String::as_str).ok_or_else(|| unknown(name))
}

fn unknown(name: &str) -> Failure {
    ("unknown_document", format!("no document `{name}` is open"))
}

fn answer(request: &Value, kept: &mut HashMap<String, String>) -> Result<Value, Failure> {
    let version = request["protocol_version"].as_i64().ok_or_else(|| wrong("protocol_version"))?;
    if version != PROTOCOL as i64 {
        return Err(("unsupported_version", format!("this process speaks version {PROTOCOL}, not {version}")));
    }
    text(request, "request_id")?;
    let operation = text(request, "operation")?;
    let payload = &request["payload"];
    if !payload.is_object() {
        return Err(wrong("payload"));
    }
    let bad = |why| ("invalid_pattern", why);
    match operation {
        "hello" => Ok(json!({"component": "cm-find", "version": "rust"})),
        "open" => {
            kept.insert(text(payload, "document")?.to_owned(), text(payload, "text")?.to_owned());
            Ok(json!({}))
        }
        "close" => {
            let name = text(payload, "document")?;
            kept.remove(name).ok_or_else(|| unknown(name)).map(|_| json!({}))
        }
        "find_all" => {
            let limit = payload["limit"].as_u64().ok_or_else(|| wrong("limit"))?;
            let found = find_all(searched(payload, kept)?, &options(payload)?, limit as usize).map_err(bad)?;
            let all: Vec<Value> = found.iter().map(|(start, end)| json!({"start": start, "end": end})).collect();
            Ok(json!({"matches": all}))
        }
        "replacements" => {
            let found =
                replacements(searched(payload, kept)?, &options(payload)?, text(payload, "with")?).map_err(bad)?;
            let all: Vec<Value> =
                found.iter().map(|r| json!({"start": r.start, "end": r.end, "text": r.text})).collect();
            Ok(json!({"replacements": all}))
        }
        "replace_in_text" => {
            let (new, count) =
                replace_in_text(searched(payload, kept)?, &options(payload)?, text(payload, "with")?).map_err(bad)?;
            Ok(json!({"text": new, "count": count}))
        }
        _ => Err(("unknown_operation", format!("there is no operation `{operation}`"))),
    }
}

fn respond(line: &str, kept: &mut HashMap<String, String>) -> Value {
    let mut id = Value::Null;
    let result = if line.len() > MAX_REQUEST {
        Err(("too_large", format!("a request can have {MAX_REQUEST} bytes at most")))
    } else {
        match serde_json::from_str::<Value>(line) {
            Ok(request) if request.is_object() => {
                id = request["request_id"].as_str().map_or(Value::Null, Value::from);
                answer(&request, kept)
            }
            Ok(_) => Err(("invalid_message", "the request must be an object".to_owned())),
            Err(why) => Err(("invalid_message", why.to_string())),
        }
    };
    match result {
        Ok(value) => json!({"protocol_version": PROTOCOL, "request_id": id, "ok": true, "result": value}),
        Err((code, message)) => json!({"protocol_version": PROTOCOL, "request_id": id, "ok": false,
            "error": {"code": code, "message": message}}),
    }
}

fn main() -> std::io::Result<()> {
    let mut kept = HashMap::new();
    let mut output = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let mut answer = respond(&line?, &mut kept).to_string();
        answer.push('\n');
        output.write_all(answer.as_bytes())?;
        output.flush()?;
    }
    Ok(())
}
