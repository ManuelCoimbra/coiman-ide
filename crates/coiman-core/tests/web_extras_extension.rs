//! The Web Extras extension (`plugins/extensions/web-extras`, rebuilt with
//! `scripts/build-plugins.ps1`) in the real plugin host: a GraphQL schema from a file and asked of
//! a server made here through the real curl, queries with a secret that's never shown or kept; the
//! WebSocket client through the real Node and Python (those that are here) against a server made
//! here; load and stress tests with stand-ins for oha and hey on PATH that print what the real ones
//! do, and the question before any host but this computer.

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use coiman_core::extensions::plugin::{
    Block, Document, Event, EventKind, FormValues, Permission, PluginHost, Update, registry,
};

const ID: &str = "coiman.web-extras";
const KEY: &str = "very-secret-key-1234";

/// What the extension has said so far.
#[derive(Default)]
struct Seen {
    panel: String,
    log: String,
    copied: String,
    opened: String,
    lenses: Vec<(u32, String, String)>,
}

fn text(blocks: &[Block]) -> String {
    let mut out = String::new();
    for b in blocks {
        match b {
            Block::Heading(t) | Block::Text(t) | Block::Code(t) => out.push_str(&format!("{t}\n")),
            Block::Spans(s) => {
                out.push_str(&s.iter().map(|s| s.text.as_str()).collect::<String>());
                out.push('\n');
            }
            Block::Rows(rows) => {
                for r in rows {
                    let cells: Vec<&str> = r.cells.iter().map(|c| c.text.as_str()).collect();
                    let buttons: Vec<&str> = r.buttons.iter().map(|b| b.label.as_str()).collect();
                    out.push_str(&format!("{} [{}]\n", cells.join(" | "), buttons.join(", ")));
                }
            }
            Block::Form(f) => {
                let fields: Vec<String> = f.fields.iter().map(|f| format!("{}={}", f.id, f.value)).collect();
                out.push_str(&format!("form {} ({}) [{}]\n", f.id, fields.join(", "), f.buttons.join(", ")));
            }
            Block::Plot(lines) => {
                for l in lines {
                    out.push_str(&format!("plot {} {:?}\n", l.name, l.values));
                }
            }
            _ => {}
        }
    }
    out
}

fn wait(host: &PluginHost, seen: &mut Seen, what: &str, until: impl Fn(&Seen) -> bool) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(60) {
        for u in host.poll() {
            match u {
                Update::Stopped { error, .. } => panic!("the extension stopped: {error}"),
                Update::Panel { blocks, .. } => seen.panel = text(&blocks),
                Update::Log { line, .. } => seen.log.push_str(&format!("{line}\n")),
                Update::CopyText(t) => seen.copied = t,
                Update::OpenText(t) => seen.opened = t,
                Update::CodeLenses { lenses, .. } => {
                    seen.lenses = lenses.into_iter().map(|l| (l.line, l.title, l.argument)).collect();
                }
                _ => {}
            }
        }
        if until(seen) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("never saw {what}; panel:\n{}\nlog:\n{}", seen.panel, seen.log);
}

fn panel(host: &PluginHost, seen: &mut Seen, part: &str) {
    wait(host, seen, part, |s| s.panel.contains(part));
}

fn submit(host: &PluginHost, form: &str, button: &str, values: &[(&str, &str)]) {
    host.deliver(
        ID,
        Event::FormSubmitted(FormValues {
            form: form.into(),
            button: button.into(),
            values: values.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect(),
        }),
    );
}

fn write(dir: &Path, path: &str, text: &str) {
    let p = dir.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn load(ws: &Path, programs: &[&str]) -> PluginHost {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/extensions/web-extras");
    let pkg = registry::read_folder(&dir).expect("the extension is built");
    let host = PluginHost::start(|| {}).unwrap();
    host.set_workspace(Some(ws.to_owned()));
    let granted: BTreeSet<Permission> =
        [Permission::WorkspaceRead, Permission::EditorRead, Permission::Environment].into();
    host.load_with_programs(pkg.manifest, pkg.wasm, granted, programs.iter().map(|p| (*p).to_owned()).collect());
    host
}

// ----- servers ------------------------------------------------------------------------------

/// A GraphQL server: what came is sent back on the channel.
fn graphql() -> (u16, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let Ok(mut s) = s else { return };
            let mut got = Vec::new();
            let mut buf = vec![0u8; 8192];
            let asked = loop {
                let k = s.read(&mut buf).unwrap_or(0);
                got.extend_from_slice(&buf[..k]);
                let text = String::from_utf8_lossy(&got).into_owned();
                let whole = text.find("\r\n\r\n").is_some_and(|at| {
                    let head = text[..at].to_ascii_lowercase();
                    let n = head.lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse::<usize>().ok());
                    got.len() >= at + 4 + n.unwrap_or(0)
                });
                if whole || k == 0 {
                    break text;
                }
            };
            let json = |b: String| ("200 OK\r\nContent-Type: application/json".to_owned(), b);
            let (status, body) = if asked.starts_with("POST /moved") {
                ("302 Found\r\nLocation: http://elsewhere.example/".to_owned(), String::new())
            } else if asked.contains("IntrospectionQuery") {
                json(INTROSPECTED.to_owned())
            } else if asked.contains("query Broken") {
                json(
                    r#"{"data":null,"errors":[{"message":"No such user","path":["user"],"locations":[{"line":1,"column":16}]}]}"#
                        .to_owned(),
                )
            } else {
                // It says the secret back.
                let auth = asked.lines().find(|l| l.starts_with("Authorization:")).unwrap_or("none").to_owned();
                json(format!(r#"{{"data":{{"user":{{"name":"Ann","auth":"{auth}"}}}}}}"#))
            };
            let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = s.write_all(head.as_bytes());
            let _ = s.write_all(body.as_bytes());
            let _ = tx.send(asked);
        }
    });
    (port, rx)
}

const INTROSPECTED: &str = r#"{"data":{"__schema":{"queryType":{"name":"Query"},"types":[
{"kind":"OBJECT","name":"Query","fields":[{"name":"asked","args":[],"type":{"kind":"SCALAR","name":"Int"}}]}]}}}"#;

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
    let mut m = data.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend((data.len() as u64 * 8).to_be_bytes());
    for chunk in m.chunks(64) {
        let mut w = [0u32; 80];
        for (i, b) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes(b.try_into().unwrap());
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, w) in w.iter().enumerate() {
            let (f, k) = match i {
                0..20 => ((b & c) | (!b & d), 0x5A82_7999),
                20..40 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..60 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6u32),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*w);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0; 20];
    for (o, x) in out.chunks_mut(4).zip(h) {
        o.copy_from_slice(&x.to_be_bytes());
    }
    out
}

fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n =
            (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(char::from(A[(n >> (18 - 6 * i)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// A frame from the server: not masked.
fn frame(first: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![first];
    match data.len() {
        n @ 0..126 => out.push(n as u8),
        n @ 126..65536 => {
            out.push(126);
            out.extend((n as u16).to_be_bytes());
        }
        n => {
            out.push(127);
            out.extend((n as u64).to_be_bytes());
        }
    }
    out.extend(data);
    out
}

fn read_frame(s: &mut TcpStream) -> Option<(u8, Vec<u8>)> {
    let mut head = [0; 2];
    s.read_exact(&mut head).ok()?;
    assert!(head[1] & 0x80 != 0, "a client masks what it sends");
    let mut n = u64::from(head[1] & 0x7f);
    if n == 126 {
        let mut b = [0; 2];
        s.read_exact(&mut b).ok()?;
        n = u64::from(u16::from_be_bytes(b));
    } else if n == 127 {
        let mut b = [0; 8];
        s.read_exact(&mut b).ok()?;
        n = u64::from_be_bytes(b);
    }
    let mut mask = [0; 4];
    s.read_exact(&mut mask).ok()?;
    let mut data = vec![0; n as usize];
    s.read_exact(&mut data).ok()?;
    data.iter_mut().enumerate().for_each(|(i, b)| *b ^= mask[i % 4]);
    Some((head[0] & 15, data))
}

/// A WebSocket server: the heads of the requests and the pongs come on the channel.
fn websocket() -> (u16, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let Ok(mut s) = s else { return };
            let tx = tx.clone();
            std::thread::spawn(move || {
                let mut head = Vec::new();
                let mut b = [0];
                while !head.ends_with(b"\r\n\r\n") {
                    if s.read(&mut b).unwrap_or(0) == 0 {
                        return;
                    }
                    head.push(b[0]);
                }
                let head = String::from_utf8(head).unwrap();
                let header = |name: &str| {
                    head.lines()
                        .filter_map(|l| l.split_once(':'))
                        .find(|(k, _)| k.eq_ignore_ascii_case(name))
                        .map(|(_, v)| v.trim().to_owned())
                };
                let _ = tx.send(head.clone());
                if head.starts_with("GET /no") {
                    let _ = s.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    return;
                }
                let key = header("Sec-WebSocket-Key").unwrap() + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
                let accept = base64(&sha1(key.as_bytes()));
                let chosen = header("Sec-WebSocket-Protocol").map(|p| {
                    let last = p.split(',').next_back().unwrap_or_default().trim();
                    format!("Sec-WebSocket-Protocol: {last}\r\n")
                });
                let answer = format!(
                    "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n{}\r\n",
                    chosen.unwrap_or_default()
                );
                s.write_all(answer.as_bytes()).unwrap();
                while let Some((op, data)) = read_frame(&mut s) {
                    let out = match (op, data.as_slice()) {
                        (8, d) => {
                            let _ = s.write_all(&frame(0x88, d));
                            return;
                        }
                        (10, d) => {
                            let _ = tx.send(format!("pong {}", String::from_utf8_lossy(d)));
                            continue;
                        }
                        (2, d) => frame(0x82, d),
                        (1, b"ping") => frame(0x89, b"are you there"),
                        // In three pieces, with a ping between.
                        (1, b"pieces") => {
                            [frame(0x01, b"one "), frame(0x89, b"between"), frame(0x00, b"two "), frame(0x80, b"three")]
                                .concat()
                        }
                        (1, b"flood") => (0..400).flat_map(|i| frame(0x81, format!("n{i}").as_bytes())).collect(),
                        (1, b"long") => frame(0x81, "é".repeat(70_000).as_bytes()),
                        (1, b"bye") => frame(0x88, &[&4001u16.to_be_bytes()[..], b"enough"].concat()),
                        (_, d) => frame(0x81, format!("echo: {}", String::from_utf8_lossy(d)).as_bytes()),
                    };
                    if s.write_all(&out).is_err() {
                        return;
                    }
                }
            });
        }
    });
    (port, rx)
}

// ----- stand-ins ----------------------------------------------------------------------------

/// A program on PATH that adds how it was run, and the body it was given, to `<name>-log.txt` and
/// prints `<name>-<at once>.txt` if there is one, else `<name>.txt`; `<name>-code.txt` is how it
/// exits. `at` is the number of the argument that says how many at once.
fn stand_in(bin: &Path, name: &str, at: usize) {
    if cfg!(windows) {
        let script = format!(
            "@echo off\r\necho %* >> \"%~dp0{name}-log.txt\"\r\nif exist load-body type load-body >> \"%~dp0{name}-log.txt\"\r\n\
             if exist \"%~dp0{name}-%~{at}.txt\" (type \"%~dp0{name}-%~{at}.txt\") else (type \"%~dp0{name}.txt\")\r\n\
             set /p code=<\"%~dp0{name}-code.txt\"\r\nexit /b %code%\r\n"
        );
        std::fs::write(bin.join(format!("{name}.cmd")), script).unwrap();
    } else {
        let script = format!(
            "#!/bin/sh\nd=$(dirname \"$0\")\necho \"$@\" >> \"$d/{name}-log.txt\"\n\
             if [ -f load-body ]; then cat load-body >> \"$d/{name}-log.txt\"; fi\n\
             if [ -f \"$d/{name}-${at}.txt\" ]; then cat \"$d/{name}-${at}.txt\"; else cat \"$d/{name}.txt\"; fi\n\
             exit $(cat \"$d/{name}-code.txt\")\n"
        );
        std::fs::write(bin.join(name), script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(bin.join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    std::fs::write(bin.join(format!("{name}-code.txt")), "0\n").unwrap();
}

fn oha(good: u32, bad: u32, rps: f64) -> String {
    format!(
        r#"{{"summary":{{"successRate":1.0,"total":0.5,"slowest":0.02,"fastest":0.001,"average":0.004,"requestsPerSec":{rps}}},
"latencyPercentiles":{{"p50":0.003,"p90":0.005,"p95":0.006,"p99":0.01}},"statusCodeDistribution":{{"200":{good}}},"errorDistribution":{{"connection refused":{bad}}}}}"#
    )
}

const HEY: &str = "\nSummary:\n  Total:\t0.5000 secs\n  Slowest:\t0.0200 secs\n  Fastest:\t0.0010 secs\n  Average:\t0.0040 secs\n  Requests/sec:\t400.0000\n\nLatency distribution:\n  50% in 0.0060 secs\n  90% in 0.0070 secs\n  99% in 0.0100 secs\n\nStatus code distribution:\n  [200]\t200 responses\n";

const SCHEMA: &str = "type Query {\n  \"Someone\"\n  user(id: ID!, deep: Boolean): User\n  old: Int @deprecated(reason: \"use new\")\n}\ntype Mutation { login(password: String!): String }\ntype User { id: ID!, name: String!, friends: [User!]! }\n";

fn document(path: &str, text: &str, line: u32) -> Document {
    Document {
        path: path.into(),
        language: String::new(),
        text: text.into(),
        line,
        column: 1,
        dirty: false,
        selection: String::new(),
    }
}

#[test]
fn web_extras_extension() {
    alone!();
    let tmp = std::env::temp_dir().join(format!("coiman-web-extras-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let bin = tmp.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let ws = tmp.join("project");
    std::fs::create_dir_all(&ws).unwrap();
    // SAFETY: this test binary has this one test, so nothing reads the environment meanwhile.
    unsafe {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let mut dirs = vec![bin.clone()];
        dirs.extend(std::env::split_paths(&path));
        std::env::set_var("PATH", std::env::join_paths(dirs).unwrap());
        std::env::set_var("APPDATA", tmp.join("config"));
        std::env::set_var("XDG_CONFIG_HOME", tmp.join("config"));
        std::env::set_var("COIMAN_WX_KEY", KEY);
        std::env::remove_var("COIMAN_WX_MISSING");
        for proxy in ["http_proxy", "HTTP_PROXY", "all_proxy", "ALL_PROXY"] {
            std::env::remove_var(proxy);
        }
    }
    write(&ws, "api/shop.graphql", SCHEMA);
    write(&ws, "api/broken.graphqls", "type A {\n  x: \n}\n");
    // Files of the project never stand in for what the WebSocket script imports.
    write(&ws, "socket.py", "raise SystemExit('the project\\'s file ran')\n");
    write(&ws, "fs.js", "throw new Error('the project file ran');\n");
    let host = load(&ws, &["curl", "oha", "hey", "wrk"]);
    let mut seen = Seen::default();
    let s = &mut seen;
    let stored = || std::fs::read_to_string(tmp.join("config/coiman-ide/plugins/data/coiman.web-extras.txt")).unwrap();

    // ----- GraphQL -----
    let (port, asked) = graphql();
    host.run_command(ID, "graphql", "");
    panel(&host, s, "Read api/shop.graphql");
    assert!(s.panel.contains("[Read api/broken.graphqls, Read api/shop.graphql]"), "{}", s.panel);
    assert!(!s.panel.contains("Ask "), "no server to ask yet: {}", s.panel);
    host.run_command(ID, "gql-read", "api/broken.graphqls");
    panel(&host, s, "api/broken.graphqls: Line 3: a name should be here, not }");
    host.run_command(ID, "gql-read", "api/shop.graphql");
    panel(&host, s, "Schema   api/shop.graphql, 3 types");
    assert!(
        s.panel.contains("user(id: ID!, deep: Boolean): User | Someone [Write, User]")
            && s.panel.contains("old: Int | deprecated: use new [Write]")
            && s.panel.contains("[▸ Queries  2, Mutations  1, Subscriptions  0, Types  3, History  0]"),
        "{}",
        s.panel
    );
    host.run_command(ID, "gql-view", "type User");
    panel(&host, s, "friends: [User!]! |  [User]");
    submit(&host, "gql-find", "Search", &[("find", "friend")]);
    panel(&host, s, "1 place for friend");
    assert!(s.panel.contains("User.friends | type [Show]"), "{}", s.panel);

    // The server: a secret typed is refused; one named is taken.
    let url = format!("http://127.0.0.1:{port}/graphql");
    submit(
        &host,
        "gql-server",
        "Use these",
        &[("address", &url), ("headers", &format!("Authorization: Bearer {KEY}"))],
    );
    panel(&host, s, "Authorization holds a secret, so write the name of an environment variable");
    assert!(!s.panel.contains(KEY), "{}", s.panel);
    let headers = "Authorization: Bearer {{$processEnv COIMAN_WX_KEY}}";
    submit(&host, "gql-server", "Use these", &[("address", "https://ann:pw@x.example/"), ("headers", headers)]);
    panel(&host, s, "Put the user and password in a header");
    submit(&host, "gql-server", "Use these", &[("address", &url), ("headers", headers)]);
    panel(&host, s, &format!("[Ask 127.0.0.1:{port} for its schema"));
    assert!(s.panel.contains(&format!("[Send to 127.0.0.1:{port}, Check]")), "{}", s.panel);
    assert!(asked.try_recv().is_err(), "nothing is sent until a button names the host");

    // A skeleton, checked, then sent.
    host.run_command(ID, "gql-write", "query user");
    panel(&host, s, "query User($id: ID!) {\n  # It also takes deep: Boolean\n  user(id: $id) {");
    let query = "query User($id: ID!) { user(id: $id, password: \"hunter2\") { name } }";
    let values = |q: &str, v: &str| -> Vec<(String, String)> {
        vec![("query".into(), q.into()), ("variables".into(), v.into()), ("operation".into(), String::new())]
    };
    let ask = |button: &str, q: &str, v: &str| {
        let list = values(q, v);
        let list: Vec<(&str, &str)> = list.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        submit(&host, "gql-query", button, &list);
    };
    ask("Check", query, "{");
    panel(&host, s, "The variables aren't JSON");
    ask("Check", "query A { a } query B { b }", "");
    panel(&host, s, "There's more than one operation: name the one to run (A, B)");
    ask("Send to x", "subscription { a }", "");
    panel(&host, s, "A subscription goes on over a WebSocket");
    ask("Send to x", query, "{\"id\": \"{{$processEnv COIMAN_WX_MISSING}}\"}");
    panel(&host, s, "COIMAN_WX_MISSING isn't set where Coiman was started");
    assert!(asked.try_recv().is_err());
    ask("Send to x", query, "{\"id\": \"é\\\"1\", \"token\": \"abc\", \"k\": \"{{$processEnv COIMAN_WX_KEY}}\"}");
    panel(&host, s, "\"name\": \"Ann\"");
    let got = asked.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(
        got.starts_with("POST /graphql HTTP/1.1\r\n") && got.contains("Content-Type: application/json\r\n"),
        "{got}"
    );
    assert!(got.contains(&format!("Authorization: Bearer {KEY}\r\n")), "{got}");
    let body: serde_json::Value = serde_json::from_str(got.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(body["query"], query);
    assert_eq!(body["operationName"], "User");
    assert_eq!(body["variables"], serde_json::json!({"id": "é\"1", "token": "abc", "k": KEY}));
    assert!(s.panel.contains("200 OK") && s.panel.contains("Authorization: Bearer •••"), "{}", s.panel);
    assert!(s.log.contains("-K -"), "{}", s.log);
    ask("Send to x", "query Broken { a }", "");
    panel(&host, s, "✗ No such user (user; line 1, column 16)");

    // The history has no secret in it.
    host.run_command(ID, "gql-view", "history");
    panel(&host, s, "[Forget the history]");
    assert!(s.panel.contains("password: \"•••\"") && s.panel.contains("1 error"), "{}", s.panel);
    host.run_command(ID, "gql-again", "1");
    panel(&host, s, "What was secret wasn't kept: type it where ••• is");
    let kept = stored();
    for secret in [KEY, "hunter2", "abc\\\""] {
        assert!(!kept.contains(secret) && !s.log.contains(secret), "{secret}: {kept}");
    }
    assert!(kept.contains("{{$processEnv COIMAN_WX_KEY}}"), "{kept}");

    // The schema, asked of the server; a redirect isn't followed.
    host.run_command(ID, "gql-ask", "");
    panel(&host, s, &format!("Schema   127.0.0.1:{port}, 1 type\n"));
    assert!(s.panel.contains("asked: Int"), "{}", s.panel);
    host.run_command(ID, "gql-raw", "");
    wait(&host, s, "the schema's JSON", |s| s.opened.contains("\"__schema\""));
    let moved = format!("http://127.0.0.1:{port}/moved?api_key=topsecret");
    submit(&host, "gql-server", "Use these", &[("address", &moved), ("headers", "")]);
    panel(&host, s, "The address holds a secret, so it's forgotten when Coiman closes");
    host.run_command(ID, "gql-ask", "");
    panel(&host, s, "with a redirect to http://elsewhere.example/. It isn't followed");
    assert!(!stored().contains("topsecret") && !s.log.contains("topsecret"));
    host.run_command(ID, "gql-forget", "");
    panel(&host, s, "History  0");
    // The schema in the editor, not yet saved.
    host.set_document(Some(document("api/new.graphql", "type Query { fresh: Int }", 1)));
    host.run_command(ID, "graphql-file", "");
    panel(&host, s, "Schema   api/new.graphql, 1 type\n");

    // ----- load tests -----
    write(&bin, "oha.txt", &oha(200, 0, 400.0));
    host.run_command(ID, "load", "");
    panel(&host, s, "Type an address and press Use these");
    let what = |address: &str, method: &str, headers: &str, body: &str| {
        let values = [("address", address), ("method", method), ("headers", headers), ("body", body)];
        submit(&host, "load-what", "Use these", &values);
    };
    let run = |button: &str, values: &[(&str, &str)]| {
        let form = if button.starts_with("Stress") { "load-stress" } else { "load-run" };
        submit(&host, form, button, values);
    };
    what("http://localhost:8080/a", "POST", "X-A: 1", "{\"a\": 1}");
    panel(&host, s, "[Load test localhost:8080, Write a k6 script, Copy the command]");
    // None of them here.
    run("Load test localhost:8080", &[("requests", "200"), ("at_once", "10"), ("tool", "wrk")]);
    panel(&host, s, "wrk isn't on PATH");
    run("Load test localhost:8080", &[("requests", "999999"), ("tool", "The first that's here")]);
    panel(&host, s, "999,999 requests is too many for this computer: 100,000 at most");
    stand_in(&bin, "oha", 7);
    run("Load test localhost:8080", &[("requests", "200"), ("at_once", "10")]);
    panel(&host, s, "400 requests/s");
    assert!(
        s.panel.contains("200 requests in 0.5 s, 10 at once, through oha")
            && s.panel
                .contains("average 4.0 ms | 50% 3.0 ms | 90% 5.0 ms | 95% 6.0 ms | 99% 10.0 ms | slowest 20.0 ms")
            && s.panel.contains("no errors | POST http://localhost:8080/a [A, B]"),
        "{}",
        s.panel
    );
    let log = |name: &str| std::fs::read_to_string(bin.join(format!("{name}-log.txt"))).unwrap_or_default();
    assert!(log("oha").contains("-n 200 -c 10 --redirect 0"), "{}", log("oha"));
    assert!(log("oha").contains("-m POST") && log("oha").contains("{\"a\": 1}"), "{}", log("oha"));
    let data = tmp.join("config/coiman-ide/plugins/data/coiman.web-extras");
    assert!(!data.join("load-body").exists(), "the body doesn't stay");

    // Another host: asked, with the host and the number, and nothing sent until the yes.
    what("https://api.example.com/x", "GET", "", "");
    panel(&host, s, "[Load test api.example.com");
    let before = log("oha");
    run("Load test api.example.com", &[("requests", "1000"), ("at_once", "20")]);
    panel(&host, s, "Send 1,000 requests (GET) to api.example.com, 20 at once?");
    assert!(s.panel.contains("Test only servers you may test"), "{}", s.panel);
    assert!(s.panel.contains("[I may test it: send 1,000 requests to api.example.com, Cancel]"), "{}", s.panel);
    host.run_command(ID, "load-no", "");
    wait(&host, s, "the question gone", |s| !s.panel.contains("Test only servers"));
    host.run_command(ID, "load-yes", "");
    assert_eq!(log("oha"), before);
    for (values, why) in [
        ([("requests", "10001"), ("at_once", "20")], "10,001 requests is too many for api.example.com: 10,000 at most"),
        ([("requests", "1000"), ("at_once", "51")], "51 at once is too many for api.example.com: 50 at most"),
        ([("requests", "5"), ("at_once", "20")], "There are fewer requests than go at once"),
        ([("requests", "some"), ("at_once", "20")], "Type the requests as a whole number, not some"),
    ] {
        run("Load test api.example.com", &values);
        panel(&host, s, why);
    }
    run("Load test api.example.com", &[("requests", "1000"), ("at_once", "20"), ("tool", "wrk")]);
    panel(&host, s, "wrk can't be told a number of requests");
    run("Load test api.example.com", &[("tool", "The first that's here")]);
    panel(&host, s, "I may test it");
    // What's asked about is what's sent: another address takes the question away.
    what("https://other.example.com/x", "GET", "", "");
    wait(&host, s, "the question gone", |s| {
        !s.panel.contains("I may test it") && s.panel.contains("Load test other.example.com")
    });
    assert_eq!(log("oha"), before);
    run("Load test other.example.com", &[]);
    panel(&host, s, "I may test it: send 1,000 requests to other.example.com");
    host.run_command(ID, "load-yes", "");
    panel(&host, s, "GET https://other.example.com/x [A, B]");
    assert!(
        log("oha").contains("-n 1000 -c 20 --redirect 0 -t 10s -m GET https://other.example.com/x"),
        "{}",
        log("oha")
    );

    // A secret goes on no command line.
    what("http://localhost:8080/a", "GET", headers, "");
    panel(&host, s, "[Load test localhost:8080");
    run("Load test localhost:8080", &[("requests", "200"), ("at_once", "10"), ("tool", "oha")]);
    panel(&host, s, "Authorization holds a secret, and oha takes it on its command line");
    assert!(!log("oha").contains(KEY));
    run("Copy the command", &[]);
    wait(&host, s, "the command", |s| s.copied.starts_with("oha "));
    assert_eq!(
        s.copied,
        "oha --no-tui -n 200 -c 10 --redirect 0 -t 10s -m GET -H \"Authorization: Bearer ${COIMAN_WX_KEY}\" http://localhost:8080/a"
    );
    run("Write a k6 script", &[]);
    wait(&host, s, "the script", |s| s.opened.contains("k6/http"));
    assert!(
        s.opened.contains("\"Authorization\": \"Bearer \" + __ENV.COIMAN_WX_KEY")
            && s.opened.contains("vus: 10")
            && !s.opened.contains(KEY),
        "{}",
        s.opened
    );

    // hey's output, and two runs compared.
    stand_in(&bin, "hey", 4);
    write(&bin, "hey.txt", HEY);
    what("http://localhost:8080/a", "GET", "", "");
    run("Load test localhost:8080", &[("tool", "hey")]);
    panel(
        &host,
        s,
        "10 at once, through hey
",
    );
    host.run_command(ID, "load-a", "2");
    host.run_command(ID, "load-b", "0");
    panel(&host, s, "A and B compared");
    assert!(s.panel.contains("50% | 3.0 ms | 6.0 ms | +100% []"), "{}", s.panel);
    assert!(s.panel.contains("requests/s | 400 | 400 | +0% []"), "{}", s.panel);
    assert!(s.panel.contains("Two tools measure a little differently."), "{}", s.panel);

    // A tool that fails says why.
    write(&bin, "hey.txt", "flag provided but not defined: -disable-redirects\nerror: no\n");
    std::fs::write(bin.join("hey-code.txt"), "2\n").unwrap();
    run("Load test localhost:8080", &[]);
    panel(&host, s, "hey (exit code 2): error: no");

    // A stress test stops when errors pass the limit.
    write(&bin, "oha-10.txt", &oha(200, 0, 500.0));
    write(&bin, "oha-20.txt", &oha(196, 4, 900.0));
    write(&bin, "oha-30.txt", &oha(150, 50, 700.0));
    write(&bin, "oha-40.txt", "never");
    let steps = [("from", "10"), ("to", "50"), ("steps", "5"), ("each", "200"), ("limit", "5")];
    run("Load test localhost:8080", &[("tool", "oha"), ("requests", "0")]);
    panel(&host, s, "Type how many requests, and how many at once");
    run("Stress test localhost:8080", &steps);
    panel(
        &host,
        s,
        "Stopped: 25% of the requests failed at 30 at once, over the limit of 5%. 20 at once was the most it took within it.",
    );
    assert!(s.panel.contains("plot requests/s [500.0, 900.0, 700.0]"), "{}", s.panel);
    assert!(s.panel.contains("plot errors (%) [0.0, 2.0, 25.0]"), "{}", s.panel);
    assert!(!log("oha").contains("-c 40"), "{}", log("oha"));
    write(&bin, "oha-30.txt", &oha(200, 0, 1000.0));
    run("Stress test localhost:8080", &[("to", "30"), ("steps", "3")]);
    panel(&host, s, "It held up to the end: 30 at once, with 0% failing");
    what("https://api.example.com/x", "GET", "", "");
    run("Stress test api.example.com", &[]);
    panel(&host, s, "Send 600 requests (GET) to api.example.com, in 3 steps, up to 30 at once?");
    host.run_command(ID, "load-no", "");

    // A request of a .http file, with its environment; one that uses another's response can't.
    let http = "@host = http://localhost:{{port}}\n\n### Orders\nGET {{host}}/orders?k={{$processEnv COIMAN_WX_KEY}}\nX-B: {{user}}\n\n### Later\nGET {{host}}/x\nX-C: {{login.response.body.$.t}}\n";
    write(&ws, "api/demo.http", http);
    write(&ws, "http-client.env.json", r#"{"dev": {"port": "8080"}}"#);
    write(&ws, "http-client.private.env.json", r#"{"dev": {"user": "private-ann"}}"#);
    host.set_document(Some(document("api/demo.http", http, 1)));
    host.event(EventKind::Opened, Event::Opened("api/demo.http".into()));
    wait(&host, s, "the lenses", |s| s.lenses.len() == 2);
    assert_eq!(s.lenses[0], (4, "Load test".to_owned(), "3".to_owned()));
    host.run_command(ID, "load-request", "3");
    panel(&host, s, "{{port}} isn't defined");
    host.run_command(ID, "load-env", "dev");
    panel(&host, s, "[Load test localhost:8080");
    assert!(s.panel.contains("Orders   api/demo.http"), "{}", s.panel);
    run("Load test localhost:8080", &[("requests", "200"), ("at_once", "10")]);
    panel(&host, s, "The address holds a secret, and oha takes it on its command line");
    run("Write a k6 script", &[]);
    wait(&host, s, "the script", |s| s.opened.starts_with("// Orders\n"));
    assert!(s.opened.contains("-e port=… -e COIMAN_WX_KEY=… -e user=…"), "{}", s.opened);
    assert!(!s.opened.contains("private-ann"), "{}", s.opened);
    host.run_command(ID, "load-request", "7");
    panel(&host, s, "This request uses another one's response");
    assert!(!s.panel.contains(KEY) && !s.panel.contains("private-ann"), "{}", s.panel);
    host.run_command(ID, "load-drop", "");
    panel(&host, s, "form load-what");

    // ----- WebSocket -----
    host.run_command(ID, "websocket", "");
    panel(&host, s, "Type an address and press Use these: nothing connects yet.");
    submit(&host, "ws-server", "Use these", &[("address", "http://localhost/"), ("protocols", ""), ("headers", "")]);
    panel(&host, s, "The address starts with ws:// or wss://");
    submit(&host, "ws-server", "Use these", &[("address", "ws://localhost:9/"), ("protocols", ""), ("headers", "")]);
    panel(&host, s, "[Connect to localhost:9]");
    // None of its programs is approved here.
    host.run_command(ID, "ws-connect", "");
    panel(&host, s, "No program here can: it takes Node 22 or later, or Python 3");
    drop(host);

    let (port, heard) = websocket();
    let mut tried = 0;
    for program in ["node", "python", "python3"] {
        if !fit(program) {
            eprintln!("{program} isn't here (or is too old): not tested with it");
            continue;
        }
        tried += 1;
        let host = load(&ws, &[program]);
        let s = &mut Seen::default();
        let address = format!("ws://127.0.0.1:{port}/chat?x=1");
        let use_it = |address: &str| {
            submit(
                &host,
                "ws-server",
                "Use these",
                &[
                    ("address", address),
                    ("protocols", "one, two"),
                    ("headers", "X-Token: {{$processEnv COIMAN_WX_KEY}}"),
                ],
            );
        };
        host.run_command(ID, "websocket", "");
        use_it(&address);
        panel(&host, s, &format!("[Connect to 127.0.0.1:{port}]"));
        assert!(heard.try_recv().is_err(), "nothing connects until the button");
        host.run_command(ID, "ws-connect", "");
        panel(&host, s, &format!("Connected to 127.0.0.1:{port} through {program}, with the subprotocol two"));
        let head = heard.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(head.starts_with("GET /chat?x=1 HTTP/1.1\r\n"), "{head}");
        assert!(head.to_ascii_lowercase().contains(&format!("x-token: {KEY}\r\n")), "{head}");
        let send = |text: &str, kind: &str| {
            submit(&host, "ws-message", "Send to x", &[("text", text), ("kind", kind)]);
        };
        send("hé {\"a\": 1}", "Text");
        panel(&host, s, "← | echo: hé {\"a\": 1} | 18 bytes [Open]");
        assert!(s.panel.contains("→ | hé {\"a\": 1} | 12 bytes [Open, Use again]"), "{}", s.panel);
        // A secret is filled in by the program, and hidden when it comes back.
        send("auth {{$processEnv COIMAN_WX_KEY}}", "Text");
        panel(&host, s, "← | echo: auth ••• |");
        assert!(s.panel.contains("→ | auth {{$processEnv COIMAN_WX_KEY}} |"), "{}", s.panel);
        send("00 ff 1", "Bytes (hex)");
        panel(&host, s, "Bytes are written as pairs");
        send("00ff 10", "Bytes (hex)");
        panel(&host, s, "← | 00 ff 10 | 3 bytes");
        send("pieces", "Text");
        panel(&host, s, "← | one two three | 13 bytes");
        assert_eq!(heard.recv_timeout(Duration::from_secs(10)).unwrap(), "pong between");
        send("ping", "Text");
        assert_eq!(heard.recv_timeout(Duration::from_secs(10)).unwrap(), "pong are you there");
        send("long", "Text");
        panel(&host, s, "140,000 bytes");
        let large = "x".repeat(100_000);
        send(&large, "Text");
        panel(&host, s, "100,006 bytes");
        // More than can be read goes by uncounted but said.
        std::thread::sleep(Duration::from_millis(1100));
        send("flood", "Text");
        panel(&host, s, "more came in that second, not shown");
        host.run_command(ID, "ws-clear", "");
        send("bye", "Text");
        panel(&host, s, "Closed (4001): enough");
        panel(&host, s, &format!("[Connect to 127.0.0.1:{port}]"));

        // Closed from here.
        host.run_command(ID, "ws-clear", "");
        host.run_command(ID, "ws-connect", "");
        panel(&host, s, "[Close]");
        panel(&host, s, "Connected to");
        host.run_command(ID, "ws-close", "");
        panel(&host, s, "Closed (1000, as it should)");
        panel(&host, s, &format!("[Connect to 127.0.0.1:{port}]"));
        while heard.try_recv().is_ok() {}

        // A server that refuses, and none at all.
        use_it(&format!("ws://127.0.0.1:{port}/no"));
        panel(&host, s, "/no");
        host.run_command(ID, "ws-clear", "");
        host.run_command(ID, "ws-connect", "");
        panel(&host, s, &format!("· | 127.0.0.1:{port}: "));
        panel(&host, s, &format!("[Connect to 127.0.0.1:{port}]"));
        while heard.try_recv().is_ok() {}
        let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        use_it(&format!("ws://127.0.0.1:{free}/"));
        panel(&host, s, &format!("[Connect to 127.0.0.1:{free}]"));
        host.run_command(ID, "ws-connect", "");
        panel(&host, s, &format!("· | 127.0.0.1:{free}: "));
        panel(&host, s, &format!("[Connect to 127.0.0.1:{free}]"));
        assert!(!s.panel.contains(KEY) && !s.log.contains(KEY) && !stored().contains(KEY));
        let left = std::fs::read_dir(data.join("ws")).map(|d| d.count()).unwrap_or(0);
        assert_eq!(left, 0, "no outbox stays");
        while heard.try_recv().is_ok() {}
        drop(host);
    }
    eprintln!("WebSocket client tested with {tried} programs");
    let _ = std::fs::remove_dir_all(&tmp);
}

/// Whether a program is here and can: Windows has stand-ins for Python that only open the Store.
fn fit(program: &str) -> bool {
    let args: &[&str] = if program == "node" {
        &["-e", "process.exit(typeof WebSocket === 'undefined' ? 1 : 0)"]
    } else {
        &["-c", "import sys; sys.exit(sys.version_info < (3, 6))"]
    };
    std::process::Command::new(program).args(args).output().is_ok_and(|o| o.status.success())
}
