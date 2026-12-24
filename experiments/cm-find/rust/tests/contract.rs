//! What happens when a request, an answer or the process is not as it should be.

use cm_find_client::find::FindOptions;
use cm_find_client::{Client, Failure, program};
use serde_json::{Value, json};
use std::time::Duration;

fn start() -> Client {
    Client::start(program(), Duration::from_secs(20)).unwrap()
}

fn find(query: &str) -> FindOptions {
    FindOptions { query: query.to_owned(), ..Default::default() }
}

#[test]
fn wrong_requests_get_an_error_and_the_process_goes_on() {
    let mut cm = start();
    let good = json!({"protocol_version": 1, "request_id": "x", "operation": "find_all", "payload": {
        "text": "a", "query": "a", "match_case": true, "whole_word": false, "regex": false, "limit": 1}});
    let without = |path: &str, name: &str| {
        let mut request = good.clone();
        request.pointer_mut(path).unwrap().as_object_mut().unwrap().remove(name).unwrap();
        request.to_string()
    };
    let with = |path: &str, value: Value| {
        let mut request = good.clone();
        *request.pointer_mut(path).unwrap() = value;
        request.to_string()
    };
    let whole = good.to_string();
    let mut cases = vec![
        (String::new(), "invalid_message"),
        ("null".to_owned(), "invalid_message"),
        ("[]".to_owned(), "invalid_message"),
        (whole[..whole.len() - 1].to_owned(), "invalid_message"),
        (format!("{whole} {whole}"), "invalid_message"),
        ("[".repeat(100_000), "invalid_message"),
        (with("/protocol_version", json!(2)), "unsupported_version"),
        (with("/protocol_version", json!("1")), "invalid_request"),
        (with("/request_id", json!(5)), "invalid_request"),
        (with("/operation", json!("nothing")), "unknown_operation"),
        (with("/payload", json!([])), "invalid_request"),
        (with("/payload/text", json!(null)), "invalid_request"),
        (with("/payload/query", json!(1)), "invalid_request"),
        (with("/payload/match_case", json!("true")), "invalid_request"),
        (with("/payload/limit", json!(-1)), "invalid_request"),
        (with("/payload/limit", json!(1.5)), "invalid_request"),
    ];
    for name in ["protocol_version", "request_id", "operation", "payload"] {
        cases.push((without("", name), "invalid_request"));
    }
    for name in ["text", "query", "match_case", "whole_word", "regex", "limit"] {
        cases.push((without("/payload", name), "invalid_request"));
    }
    for (request, code) in cases {
        let answer: Value = serde_json::from_str(&cm.ask_line(&format!("{request}\n")).unwrap()).unwrap();
        let start = &request[..request.len().min(200)];
        assert_eq!((&answer["ok"], &answer["error"]["code"]), (&json!(false), &json!(code)), "{start}");
        assert!(answer["error"]["message"].as_str().is_some_and(|m| !m.is_empty()), "{start}");
    }
    assert_eq!(cm.find_all("b a", &find("a"), 9), Ok(vec![(2, 3)]));
    assert!(cm.close());
}

#[test]
fn documents_that_the_process_keeps() {
    let mut cm = start();
    let unknown = |f: Result<Vec<(usize, usize)>, Failure>| {
        assert!(matches!(&f, Err(Failure::Refused { code, .. }) if code == "unknown_document"), "{f:?}");
    };
    unknown(cm.find_all_in("a", &find("x"), 9));
    cm.open("a", "é x").unwrap();
    cm.open("b", "x").unwrap();
    assert_eq!(cm.find_all_in("a", &find("x"), 9), Ok(vec![(2, 3)]));
    assert_eq!(cm.find_all_in("b", &find("x"), 9), Ok(vec![(0, 1)]));
    cm.open("a", "x x").unwrap();
    assert_eq!(cm.find_all_in("a", &find("x"), 9), Ok(vec![(0, 1), (2, 3)]));
    // Another text does not change what is kept.
    assert_eq!(cm.find_all("   x", &find("x"), 9), Ok(vec![(3, 4)]));
    cm.close_document("a").unwrap();
    unknown(cm.find_all_in("a", &find("x"), 9));
    assert!(cm.close_document("a").is_err());
    assert_eq!(cm.find_all_in("b", &find("x"), 9), Ok(vec![(0, 1)]));
    assert!(cm.close());
}

#[test]
fn a_program_that_is_missing() {
    let started = Client::start(std::process::Command::new("./there-is-no-such-program"), Duration::from_secs(5));
    assert!(matches!(started.err(), Some(Failure::NotStarted(_))));
}

#[cfg(unix)]
mod processes {
    use super::*;
    use std::process::Command;
    use std::time::Instant;

    fn shell(script: &str, timeout: u64) -> Result<Client, Failure> {
        let mut sh = Command::new("sh");
        sh.args(["-c", script]);
        Client::start(sh, Duration::from_millis(timeout))
    }

    #[test]
    fn a_process_that_does_not_answer_is_stopped() {
        let before = Instant::now();
        assert_eq!(shell("exec sleep 60", 300).err(), Some(Failure::Timeout));
        assert!(before.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_process_that_ends() {
        assert_eq!(shell("exit 3", 5_000).err(), Some(Failure::Ended));
        assert_eq!(shell("read line; printf '{\"protocol'", 5_000).err(), Some(Failure::Ended));
        // It is killed between two requests.
        let mut cm = start();
        assert!(Command::new("kill").args(["-9", &cm.id().to_string()]).status().unwrap().success());
        assert_eq!(cm.find_all("a", &find("a"), 9), Err(Failure::Ended));
        assert_eq!(cm.find_all("a", &find("a"), 9), Err(Failure::Ended));
    }

    #[test]
    fn answers_that_break_the_protocol() {
        let hello = r#"{"protocol_version":1,"request_id":"1","ok":true,"result":{"component":"cm-find"}}"#;
        for answer in [
            "hello",
            "{}",
            &hello.replace("\"1\"", "\"2\""),
            &hello.replace(":1,", ":2,"),
            &hello.replace("cm-find", "other"),
            &hello.replace("true", "false"),
            &hello.replace("true", "1"),
        ] {
            let started = shell(&format!("read line; echo '{answer}'; read line"), 5_000);
            assert!(matches!(started.err(), Some(Failure::BadAnswer(_))), "{answer}");
        }
        // Places that are not in the text, out of order or too many.
        let one = |start: i32, end: i32| json!({"start": start, "end": end});
        for list in [
            json!([one(0, 9)]),
            json!([one(1, 1)]),
            json!([one(1, 2), one(0, 1)]),
            json!([one(0, 1), one(1, 2), one(2, 3)]),
            json!([one(-1, 1)]),
            json!([{"start": 0}]),
            json!(5),
        ] {
            let second =
                format!(r#"{{"protocol_version":1,"request_id":"2","ok":true,"result":{{"matches":{list}}}}}"#);
            assert!(serde_json::from_str::<Value>(&second).is_ok(), "{second}");
            let mut cm =
                shell(&format!("read line; echo '{hello}'; read line; echo '{second}'; read line"), 5_000).unwrap();
            assert!(matches!(cm.find_all("abc", &find("a"), 2), Err(Failure::BadAnswer(_))), "{second}");
        }
    }
}
