//! Addresses, headers and secrets: whose host an address names, whether it's this computer, the
//! headers typed line by line, and what is never kept or shown.

use serde_json::Value;

/// Shown in place of a secret.
pub const HIDDEN: &str = "•••";

/// An address, read strictly: what is asked about is what is connected to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub scheme: String,
    /// In small letters; an IPv6 address keeps its brackets.
    pub host: String,
    pub port: Option<u16>,
    /// From the `/` on, the query too ("" when there's none).
    pub path: String,
}

impl Target {
    pub fn read(url: &str, schemes: &[&str]) -> Result<Target, String> {
        let url = url.trim();
        if url.is_empty() {
            return Err(format!("Type an address: {}://…", schemes[0]));
        }
        // What a browser and a program may read differently is refused: the host asked about
        // must be the one connected to.
        let odd = |c: &char| c.is_whitespace() || c.is_control() || "\\\"<>^`".contains(*c);
        if let Some(c) = url.chars().find(odd) {
            return Err(format!("{c:?} can't be in an address"));
        }
        if url.contains(HIDDEN) {
            return Err(format!("The secret in the address wasn't kept: type it where {HIDDEN} is"));
        }
        if url.contains("{{") {
            return Err("Fill in the {{…}} in the address".to_owned());
        }
        let starts = || format!("The address starts with {}://", schemes.join(":// or "));
        let (scheme, rest) = url.split_once("://").ok_or_else(starts)?;
        let scheme = scheme.to_ascii_lowercase();
        if !schemes.contains(&scheme.as_str()) {
            return Err(starts());
        }
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, path) = rest.split_at(end);
        // What follows `#` is never sent.
        let path = path.split('#').next().unwrap_or_default();
        if authority.contains('@') {
            return Err("Put the user and password in a header, not in the address".to_owned());
        }
        let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
            let (inside, after) = v6.split_once(']').ok_or("The address's [ has no ]")?;
            if inside.parse::<std::net::Ipv6Addr>().is_err() {
                return Err(format!("[{inside}] isn't an IPv6 address"));
            }
            let port = if after.is_empty() { "" } else { after.strip_prefix(':').ok_or("After ] comes :port")? };
            (format!("[{inside}]"), port)
        } else {
            let (h, p) = authority.split_once(':').unwrap_or((authority, ""));
            (h.to_owned(), p)
        };
        if host.is_empty() {
            return Err("The address names no host".to_owned());
        }
        if !host.starts_with('[') && !host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) {
            return Err(format!("{host} isn't a host's name (one with other letters is written as xn--…)"));
        }
        let port = match port {
            "" => None,
            p => Some(p.parse().ok().filter(|p| *p > 0).ok_or_else(|| format!("{p} isn't a port"))?),
        };
        Ok(Target { scheme, host: host.to_ascii_lowercase(), port, path: path.to_owned() })
    }

    /// The host, with its port when one is written.
    pub fn name(&self) -> String {
        match self.port {
            Some(p) => format!("{}:{p}", self.host),
            None => self.host.clone(),
        }
    }

    /// The whole address, put together again from what was read.
    pub fn url(&self) -> String {
        let path = match self.path.as_str() {
            "" => "/".to_owned(),
            p if p.starts_with('?') => format!("/{p}"),
            p => p.to_owned(),
        };
        format!("{}://{}{path}", self.scheme, self.name())
    }

    /// The address to show and keep: values of the query that look secret left out.
    pub fn shown(&self) -> String {
        let url = self.url();
        let Some((before, query)) = url.split_once('?') else { return url };
        let parts: Vec<String> = query
            .split('&')
            .map(|p| match p.split_once('=') {
                Some((k, _)) if is_secret(k) => format!("{k}={HIDDEN}"),
                _ => p.to_owned(),
            })
            .collect();
        format!("{before}?{}", parts.join("&"))
    }

    /// This computer, by a name or address that can be no other.
    pub fn is_local(&self) -> bool {
        self.host == "localhost"
            || self.host.ends_with(".localhost")
            || self.host.parse::<std::net::Ipv4Addr>().is_ok_and(|a| a.is_loopback())
            || self.host == "[::1]"
    }
}

/// A name whose value is a secret: a header's, a variable's, an argument's.
pub fn is_secret(name: &str) -> bool {
    const PARTS: [&str; 11] = [
        "auth",
        "cookie",
        "token",
        "secret",
        "password",
        "passwd",
        "passphrase",
        "apikey",
        "accesskey",
        "credential",
        "privatekey",
    ];
    let n: String = name.to_ascii_lowercase().chars().filter(char::is_ascii_alphanumeric).collect();
    // "author" is a name in many schemas and no secret.
    let n = n.replace("authoriz", "auth-").replace("author", "");
    PARTS.iter().any(|p| n.contains(p)) || matches!(n.as_str(), "pwd" | "pin" | "otp" | "sessionid")
}

/// Headers as typed, `Name: value` on each line. One that holds a secret must name an
/// environment variable, so the secret itself is never typed, kept or shown.
pub fn headers(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (name, value) =
            line.split_once(':').ok_or_else(|| format!("Write each header as Name: value, not {line}"))?;
        let (name, value) = (name.trim(), value.trim());
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c)) {
            return Err(format!("{name:?} isn't a header's name"));
        }
        if is_secret(name) && !value.contains("{{$processEnv ") {
            let bearer = if name.eq_ignore_ascii_case("authorization") { "Bearer " } else { "" };
            return Err(format!(
                "{name} holds a secret, so write the name of an environment variable: \
                 {name}: {bearer}{{{{$processEnv MY_TOKEN}}}}"
            ));
        }
        out.push((name.to_owned(), value.to_owned()));
    }
    Ok(out)
}

/// `text` with each `{{$processEnv NAME}}` filled in, and what was filled in (to hide it from
/// what is shown). `get` reads an environment variable of the editor.
pub fn fill(text: &str, get: &dyn Fn(&str) -> Result<Option<String>, String>) -> Result<(String, Vec<String>), String> {
    const MARK: &str = "{{$processEnv ";
    let (mut out, mut secrets) = (String::with_capacity(text.len()), Vec::new());
    let mut rest = text;
    while let Some(at) = rest.find(MARK) {
        out.push_str(&rest[..at]);
        let after = &rest[at + MARK.len()..];
        let end = after.find("}}").ok_or("{{$processEnv NAME}} has no }}")?;
        let name = after[..end].trim().trim_start_matches('%');
        let value =
            get(name)?.filter(|v| !v.is_empty()).ok_or_else(|| format!("{name} isn't set where Coiman was started"))?;
        if value.contains(['\r', '\n']) {
            return Err(format!("{name} holds more than one line"));
        }
        out.push_str(&value);
        secrets.push(value);
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok((out, secrets))
}

/// `text` with the secrets hidden. Very short ones would hide half the text.
pub fn hide(text: &str, secrets: &[String]) -> String {
    let mut out = text.to_owned();
    for s in secrets.iter().filter(|s| s.len() >= 4) {
        out = out.replace(s.as_str(), HIDDEN);
        // As JSON writes it.
        if let Ok(json) = serde_json::to_string(s) {
            out = out.replace(json.trim_matches('"'), HIDDEN);
        }
    }
    out
}

/// JSON with the values of names that look secret left out, to be kept.
pub fn redact(v: &mut Value) {
    match v {
        Value::Object(map) => {
            for (k, v) in map.iter_mut() {
                if is_secret(k) && !v.is_null() && !v.as_str().is_some_and(|s| s.starts_with("{{$processEnv ")) {
                    *v = Value::String(HIDDEN.to_owned());
                } else {
                    redact(v);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(redact),
        _ => {}
    }
}

/// What curl reads on its standard input (`curl -K -`): nothing of the request is on its
/// command line, which other programs can see and the log keeps.
pub fn curl_config(url: &str, headers: &[(String, String)], body: &str) -> String {
    let mut out = String::new();
    let mut add = |option: &str, value: &str| {
        out.push_str(&format!("{option} = \"{}\"\n", curl_escape(value)));
    };
    add("url", url);
    add("request", "POST");
    for (k, v) in headers {
        // An empty header is sent as `Name;`.
        add("header", &if v.is_empty() { format!("{k};") } else { format!("{k}: {v}") });
    }
    add("data-raw", body);
    add("write-out", "%{stderr}@@coiman-curl@@%{json}");
    // A redirect would go to a host nobody was asked about.
    out.push_str("silent\nshow-error\ninclude\ncompressed\ngloboff\nno-location\nmax-time = 60\n");
    out
}

fn curl_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

/// "1 request", "1,200 requests".
pub fn count(n: u64, one: &str, many: &str) -> String {
    format!("{} {}", thousands(n), if n == 1 { one } else { many })
}

pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// At most `max` bytes of `text`, whole characters.
pub fn cut(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut at = max;
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    &text[..at]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http(url: &str) -> Result<Target, String> {
        Target::read(url, &["http", "https"])
    }

    #[test]
    fn addresses() {
        let t = http("HTTPS://Api.Example.com:8443/graphql?api_key=abc&x=1#part").unwrap();
        assert_eq!((t.name().as_str(), t.is_local()), ("api.example.com:8443", false));
        assert_eq!(t.url(), "https://api.example.com:8443/graphql?api_key=abc&x=1");
        assert_eq!(t.shown(), "https://api.example.com:8443/graphql?api_key=•••&x=1");
        assert_eq!(http("http://localhost").unwrap().url(), "http://localhost/");
        assert_eq!(http("http://localhost?a=1").unwrap().url(), "http://localhost/?a=1");
        for local in [
            "http://localhost:80",
            "http://127.0.0.1",
            "http://127.9.9.9:1/x",
            "http://[::1]:3000/",
            "http://a.localhost/",
        ] {
            assert!(http(local).unwrap().is_local(), "{local}");
        }
        for far in [
            "http://127.0.0.1.evil.com",
            "http://localhost.evil.com",
            "http://0x7f.1",
            "http://127.1",
            "http://10.0.0.1",
            "http://0.0.0.0",
            "http://notlocalhost",
            "http://[::2]/",
            "http://127.0.0.1.",
        ] {
            assert!(!http(far).unwrap().is_local(), "{far}");
        }
        for bad in [
            "",
            "localhost",
            "ftp://localhost",
            "http://",
            "http://user:pw@localhost/",
            "http://localhost@evil.com/",
            "http://evil.com\\@localhost/",
            "http://local host/",
            "http://localhost\n.evil.com",
            "http://[::1",
            "http://[x]/",
            "http://[::1]x/",
            "http://localhost:99999/",
            "http://localhost:0/",
            "http://{{host}}/",
            "http://exämple.com/",
        ] {
            assert!(http(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn secrets() {
        for s in ["Authorization", "X-Api-Key", "Cookie", "access_token", "password", "clientSecret", "pin", "X-Auth"] {
            assert!(is_secret(s), "{s}");
        }
        for s in ["Accept", "author", "authors", "authorName", "Content-Type", "X-Request-Id", "first"] {
            assert!(!is_secret(s), "{s}");
        }
        assert!(headers("Authorization: Bearer abc").unwrap_err().contains("Bearer {{$processEnv MY_TOKEN}}"));
        assert_eq!(
            headers("# a note\nAuthorization: Bearer {{$processEnv T}}\n\nX-A:1").unwrap(),
            [("Authorization".into(), "Bearer {{$processEnv T}}".into()), ("X-A".into(), "1".into())]
        );
        assert!(headers("nothing").is_err() && headers("@file: x").is_err());
        let get = |n: &str| Ok((n == "T").then(|| "s3cret-value".to_owned()));
        let (text, found) = fill("Bearer {{$processEnv T}}!", &get).unwrap();
        assert_eq!(text, "Bearer s3cret-value!");
        assert_eq!(hide("it said s3cret-value", &found), "it said •••");
        assert!(fill("{{$processEnv OTHER}}", &get).unwrap_err().contains("OTHER isn't set"));
        let mut v = serde_json::json!({"user": "ann", "password": "x", "in": [{"apiToken": 5, "author": "b"}]});
        redact(&mut v);
        assert_eq!(
            v,
            serde_json::json!({"user": "ann", "password": "•••", "in": [{"apiToken": "•••", "author": "b"}]})
        );
    }

    #[test]
    fn curl() {
        let c = curl_config("http://localhost/", &[("X-A".into(), "a \"b\" \\".into())], "{\"q\":\"a\\nb\"}");
        assert!(c.contains("header = \"X-A: a \\\"b\\\" \\\\\"\n"), "{c}");
        assert!(c.contains("data-raw = \"{\\\"q\\\":\\\"a\\\\nb\\\"}\"\n"), "{c}");
        assert!(c.contains("no-location"));
        assert_eq!(count(1, "request", "requests"), "1 request");
        assert_eq!(count(1_234_567, "request", "requests"), "1,234,567 requests");
        assert_eq!(cut("aé", 2), "a");
    }
}
