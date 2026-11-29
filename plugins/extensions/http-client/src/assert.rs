//! What a response must be, written as comments of its request:
//!
//! ```text
//! # @assert status == 200
//! # @assert header Content-Type contains json
//! # @assert json $.items.length > 0
//! # @assert json $.user.name == "{{user}}"
//! # @assert body not contains error
//! # @assert time < 500
//! # @assert header X-Debug missing
//! ```

use serde::{Deserialize, Serialize};

use crate::request::Response;

/// What an assertion came to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    /// The line (0-based) it's on.
    pub line: usize,
    /// As written.
    pub text: String,
    /// What's wrong; None when it holds.
    pub error: Option<String>,
}

impl Check {
    pub fn passed(&self) -> bool {
        self.error.is_none()
    }
}

const HELP: &str = "write status, time, body, header NAME or json PATH, then ==, !=, <, <=, >, >=, contains, \
                    not contains, starts with, ends with, exists or missing";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op {
    Equal,
    Differs,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Contains,
    Lacks,
    Starts,
    Ends,
    Exists,
    Missing,
}

/// How each is written; the longer ones first.
const OPS: [(&str, Op); 14] = [
    ("not contains", Op::Lacks),
    ("!contains", Op::Lacks),
    ("starts with", Op::Starts),
    ("ends with", Op::Ends),
    ("contains", Op::Contains),
    ("exists", Op::Exists),
    ("missing", Op::Missing),
    ("==", Op::Equal),
    ("!=", Op::Differs),
    ("<=", Op::LessEqual),
    (">=", Op::GreaterEqual),
    ("<", Op::Less),
    (">", Op::Greater),
    ("=", Op::Equal),
];

/// The operator text starts with, and what follows it.
fn op(text: &str) -> Option<(Op, &str)> {
    OPS.iter().find_map(|(word, op)| {
        let rest = text.strip_prefix(word)?;
        // `containsx` isn't `contains`.
        let whole = !word.ends_with(char::is_alphabetic) || rest.is_empty() || rest.starts_with(char::is_whitespace);
        whole.then(|| (*op, rest.trim()))
    })
}

/// A word and what follows it.
fn word(text: &str) -> (&str, &str) {
    let text = text.trim_start();
    text.split_once(char::is_whitespace).map_or((text, ""), |(a, b)| (a, b.trim_start()))
}

fn unquoted(text: &str) -> &str {
    ['"', '\''].iter().find_map(|q| text.strip_prefix(*q)?.strip_suffix(*q)).unwrap_or(text)
}

/// A value as it's said in an error.
fn short(value: &str) -> String {
    let line: String = value.chars().take(120).map(|c| if c.is_control() { ' ' } else { c }).collect();
    if value.chars().count() > 120 { format!("{line}…") } else { line }
}

/// Checks one assertion, its `{{variables}}` filled in already. Err says what's wrong.
pub fn check(text: &str, r: &Response) -> Result<(), String> {
    let text = text.trim();
    let (what, rest) = word(text);
    // `status==200` is one word: cut where the operator starts.
    let (what, rest) = match what.find(['=', '!', '<', '>']).filter(|at| *at > 0) {
        Some(at) => (&text[..at], &text[at..]),
        None => (what, rest),
    };
    let what = what.to_ascii_lowercase();
    let (found, rest): (Option<String>, &str) = match what.as_str() {
        "status" => (Some(r.status.to_string()), rest),
        "time" | "duration" => (Some(format!("{:.0}", r.millis)), rest),
        "body" => (Some(r.body.clone()), rest),
        "header" | "json" | "jsonpath" => {
            let (name, rest) = word(rest);
            if name.is_empty() || (op(name).is_some() && rest.is_empty()) {
                return Err(format!("{what} needs a name: {HELP}"));
            }
            let found = if what == "header" {
                r.header(name).map(str::to_owned)
            } else {
                if serde_json::from_str::<serde_json::Value>(&r.body).is_err() {
                    return Err("the body isn't JSON".into());
                }
                r.json_path(name)
            };
            (found, rest)
        }
        _ => return Err(format!("can't read it: {HELP}")),
    };
    let Some((op, want)) = op(rest) else { return Err(format!("can't read it: {HELP}")) };
    let want = unquoted(want);
    match (op, &found) {
        (Op::Exists | Op::Missing, _) if !want.is_empty() => return Err(format!("nothing can follow it: {HELP}")),
        (Op::Exists, Some(_)) | (Op::Missing | Op::Lacks, None) => return Ok(()),
        (Op::Missing, Some(v)) => return Err(format!("it is there: {}", short(v))),
        (_, None) => return Err("it isn't there".into()),
        _ => {}
    }
    let found = found.unwrap_or_default();
    // Numbers are compared as numbers: 1.0 is 1.
    let numbers = found.trim().parse::<f64>().ok().zip(want.trim().parse::<f64>().ok());
    let unordered = || format!("only numbers have an order, and it is {}", short(&found));
    let holds = match op {
        Op::Equal => numbers.map_or(found == want, |(a, b)| a == b),
        Op::Differs => numbers.map_or(found != want, |(a, b)| a != b),
        Op::Less => numbers.map(|(a, b)| a < b).ok_or_else(unordered)?,
        Op::LessEqual => numbers.map(|(a, b)| a <= b).ok_or_else(unordered)?,
        Op::Greater => numbers.map(|(a, b)| a > b).ok_or_else(unordered)?,
        Op::GreaterEqual => numbers.map(|(a, b)| a >= b).ok_or_else(unordered)?,
        _ if want.is_empty() => return Err(format!("say what to look for: {HELP}")),
        Op::Contains => found.contains(want),
        Op::Lacks => !found.contains(want),
        Op::Starts => found.starts_with(want),
        Op::Ends => found.ends_with(want),
        Op::Exists | Op::Missing => true,
    };
    if holds { Ok(()) } else { Err(format!("it is {}", short(&found))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response() -> Response {
        Response {
            status: 200,
            reason: "OK".into(),
            version: "HTTP/1.1".into(),
            headers: vec![("Content-Type".into(), "application/json; charset=utf-8".into())],
            body: r#"{"name": "Ann", "n": 1.0, "none": null, "items": [{"id": 7}, {"id": 8}], "length": 3}"#.into(),
            millis: 120.4,
            url: String::new(),
        }
    }

    #[test]
    fn assertions() {
        let r = response();
        for yes in [
            "status == 200",
            "status==200",
            "status < 300",
            "status != 404",
            "STATUS >= 200",
            "time < 500",
            "time <= 120",
            "header content-type contains json",
            "header Content-Type starts with application/",
            "header Content-Type ends with utf-8",
            "header X-Debug missing",
            "header X-Debug not contains x",
            "header Content-Type exists",
            "json $.name == \"Ann\"",
            "json $.name == Ann",
            "json $.n == 1",
            "json $.none == null",
            "json $.items[1].id > 7",
            "json $.items.length == 2",
            "json $.length == 3",
            "json $.nope missing",
            "body contains \"Ann\"",
            "body not contains error",
            "body !contains error",
        ] {
            assert_eq!(check(yes, &r), Ok(()), "{yes}");
        }
        for (no, why) in [
            ("status == 404", "it is 200"),
            ("header X-Debug == 1", "it isn't there"),
            ("header Content-Type missing", "it is there: application/json"),
            ("json $.nope exists", "it isn't there"),
            ("json $.items[9].id == 1", "it isn't there"),
            ("json $.name > 3", "only numbers have an order, and it is Ann"),
            ("json $.name == Bob", "it is Ann"),
            ("body contains", "say what to look for"),
            ("status", "can't read it"),
            ("status is 200", "can't read it"),
            ("status containsx 2", "can't read it"),
            ("", "can't read it"),
            ("size == 3", "can't read it"),
            ("header ==", "needs a name"),
            ("json $.name exists really", "nothing can follow"),
        ] {
            let e = check(no, &r).unwrap_err();
            assert!(e.contains(why), "{no}: {e}");
        }
        let plain = Response { body: "hello".into(), ..r };
        assert!(check("json $.a == 1", &plain).unwrap_err().contains("isn't JSON"));
    }
}
