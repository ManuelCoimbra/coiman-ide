//! Test environments: named sets of environment variables in `.coiman/test-environments.toml`.
//!
//! ```toml
//! [local]
//! DATABASE_URL = "postgres://localhost/test"
//! API_KEY = { env = "MY_API_KEY" }   # read from that variable when the tests run
//! ```
//!
//! The file is the project's, so a secret has no place in it: `{ env = "NAME" }` names the
//! variable that holds one.

pub const FILE: &str = ".coiman/test-environments.toml";

pub const TEMPLATE: &str = "\
# Environment variables for test runs, one table per environment (Testing Extras).
# A secret doesn't belong here: name the variable that holds it, and it's read when the
# tests run.
#
# [local]
# DATABASE_URL = \"postgres://localhost/test\"
# API_KEY = { env = \"MY_API_KEY\" }
";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
    /// Read from this variable of the editor's process when a run starts.
    From(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Environment {
    pub name: String,
    pub vars: Vec<(String, Value)>,
}

pub fn parse(text: &str) -> Result<Vec<Environment>, String> {
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| format!("{FILE}: {}", e.message()))?;
    let mut out = Vec::new();
    for (name, value) in table {
        let toml::Value::Table(vars) = value else {
            return Err(format!("{FILE}: {name} isn't a table: write [{name}], then its variables"));
        };
        let mut list = Vec::new();
        for (var, v) in vars {
            let v = match v {
                toml::Value::String(s) => Value::Text(s),
                toml::Value::Integer(n) => Value::Text(n.to_string()),
                toml::Value::Boolean(b) => Value::Text(b.to_string()),
                toml::Value::Float(f) => Value::Text(f.to_string()),
                toml::Value::Table(t) => match t.get("env").and_then(toml::Value::as_str) {
                    Some(from) if t.len() == 1 => Value::From(from.to_owned()),
                    _ => return Err(format!("{FILE}: {name}.{var} can only be text or {{ env = \"NAME\" }}")),
                },
                _ => return Err(format!("{FILE}: {name}.{var} can only be text or {{ env = \"NAME\" }}")),
            };
            list.push((var, v));
        }
        out.push(Environment { name, vars: list });
    }
    Ok(out)
}

/// Whether a value looks like a secret, by its variable's name or by itself.
pub fn secret(name: &str, value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    let upper = name.to_ascii_uppercase();
    let named =
        ["TOKEN", "SECRET", "PASSWORD", "PASSWD", "API_KEY", "APIKEY", "ACCESS_KEY", "PRIVATE_KEY", "CREDENTIAL"]
            .iter()
            .any(|w| upper.contains(w))
            || upper.ends_with("_PASS")
            || upper.ends_with("_PWD");
    // `true` in `SECRETS_ENABLED`, a number: not one.
    let plain = matches!(value.to_ascii_lowercase().as_str(), "true" | "false" | "yes" | "no")
        || value.chars().all(|c| c.is_ascii_digit() || c == '.');
    let shaped = ["ghp_", "github_pat_", "sk-", "AKIA", "xoxb-", "xoxp-", "glpat-", "-----BEGIN"]
        .iter()
        .any(|p| value.starts_with(p));
    // `postgres://user:password@host`
    let in_url = value
        .split_once("://")
        .and_then(|(_, rest)| rest.split(['/', '?']).next()?.rsplit_once('@'))
        .and_then(|(user, _)| user.split_once(':'))
        .is_some_and(|(_, password)| !password.is_empty());
    (named && !plain) || shaped || in_url
}

/// Variables and their values, and the values never to be shown.
pub type Resolved = (Vec<(String, String)>, Vec<String>);

/// The variables of an environment, with those it names read; `read` gives one of the
/// editor's process. The second list is what was read that way: never to be shown.
pub fn resolve(env: &Environment, read: &dyn Fn(&str) -> Result<Option<String>, String>) -> Result<Resolved, String> {
    let mut vars = Vec::new();
    let mut hidden = Vec::new();
    for (name, value) in &env.vars {
        let text = match value {
            Value::Text(t) => {
                if secret(name, t) {
                    hidden.push(t.clone());
                }
                t.clone()
            }
            Value::From(from) => {
                let t = read(from)?.ok_or_else(|| {
                    format!("{}: {name} reads {from}, which isn't set where Coiman was started", env.name)
                })?;
                hidden.push(t.clone());
                t
            }
        };
        vars.push((name.clone(), text));
    }
    // The longest first, so one that holds another is hidden whole.
    hidden.retain(|h| h.len() >= 4);
    hidden.sort_by_key(|h| std::cmp::Reverse(h.len()));
    Ok((vars, hidden))
}

/// Text with what mustn't be shown blotted out.
pub fn mask(text: &str, hidden: &[String]) -> String {
    hidden.iter().fold(text.to_owned(), |t, h| if t.contains(h) { t.replace(h, "•••") } else { t })
}

fn quoted(s: &str) -> String {
    toml::Value::String(s.to_owned()).to_string()
}

/// The file with a variable set in an environment, the rest of it as it was. A secret is
/// refused: only the name of a variable that holds it can be written.
pub fn set(text: &str, env: &str, var: &str, value: &Value) -> Result<String, String> {
    let name_ok = |s: &str, dash: bool| {
        !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || (dash && c == '-'))
    };
    if !name_ok(env, true) {
        return Err("Name the environment with letters, digits, - and _".into());
    }
    if !name_ok(var, false) || var.starts_with(|c: char| c.is_ascii_digit()) {
        return Err("Name the variable with letters, digits and _".into());
    }
    let written = match value {
        Value::Text(t) if secret(var, t) => {
            return Err(format!(
                "{var} looks like a secret, so it isn't written to the project: keep it in an environment variable \
                 and name that one instead"
            ));
        }
        Value::Text(t) => quoted(t),
        Value::From(f) if !name_ok(f, false) => {
            return Err("Name the variable to read with letters, digits and _".into());
        }
        Value::From(f) => format!("{{ env = {} }}", quoted(f)),
    };
    let before = parse(text)?;
    let line = format!("{var} = {written}");
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let header = |l: &str| {
        let l = l.split('#').next().unwrap_or("").trim();
        l.strip_prefix('[').and_then(|l| l.strip_suffix(']')).map(|n| n.trim().trim_matches(['"', '\'']).to_owned())
    };
    match lines.iter().position(|l| header(l).as_deref() == Some(env)) {
        None => {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.extend([format!("[{env}]"), line]);
        }
        Some(at) => {
            let end = (at + 1..lines.len()).find(|i| header(&lines[*i]).is_some()).unwrap_or(lines.len());
            let same = (at + 1..end)
                .find(|i| lines[*i].trim_start().strip_prefix(var).is_some_and(|r| r.trim_start().starts_with('=')));
            match same {
                Some(i) => lines[i] = line,
                None => {
                    let last = (at..end).rev().find(|i| !lines[*i].trim().is_empty()).unwrap_or(at);
                    lines.insert(last + 1, line);
                }
            }
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    // Only what was asked changed; anything else (a value over several lines) is left to hand.
    let mut want = before;
    let entry = match want.iter_mut().find(|e| e.name == env) {
        Some(e) => e,
        None => {
            want.push(Environment { name: env.to_owned(), vars: Vec::new() });
            want.last_mut().expect("just pushed")
        }
    };
    entry.vars.retain(|(n, _)| n != var);
    entry.vars.push((var.to_owned(), value.clone()));
    let sorted = |mut l: Vec<Environment>| {
        l.iter_mut().for_each(|e| e.vars.sort_by(|a, b| a.0.cmp(&b.0)));
        l.sort_by(|a, b| a.name.cmp(&b.name));
        l
    };
    match parse(&out) {
        Ok(got) if sorted(got.clone()) == sorted(want) => Ok(out),
        _ => Err(format!("Couldn't change {FILE} safely: edit it by hand")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# ours\n[local]\nDATABASE_URL = \"postgres://localhost/test\" # here\nPORT = 8080\nAPI_KEY = { env = \"MY_KEY\" }\n\n[ci]\nDEBUG = true\n";

    #[test]
    fn reads_and_resolves() {
        let envs = parse(SAMPLE).unwrap();
        let local = envs.iter().find(|e| e.name == "local").unwrap();
        assert_eq!(local.vars.len(), 3);
        let read = |n: &str| Ok((n == "MY_KEY").then(|| "hunter22".to_owned()));
        let (vars, hidden) = resolve(local, &read).unwrap();
        assert!(
            vars.contains(&("PORT".into(), "8080".into())) && vars.contains(&("API_KEY".into(), "hunter22".into()))
        );
        assert_eq!(mask("key hunter22 sent", &hidden), "key ••• sent");
        let e = resolve(local, &|_| Ok(None)).unwrap_err();
        assert!(e.contains("API_KEY reads MY_KEY, which isn't set"), "{e}");
        assert!(resolve(local, &|_| Err("permission denied: environment".into())).is_err());
        assert!(parse("x = 1").unwrap_err().contains("[x]"));
        assert!(parse("[a]\nb = [1]\n").unwrap_err().contains("a.b"));
        assert!(parse("[a\n").is_err());
        assert_eq!(parse(TEMPLATE).unwrap(), []);
    }

    #[test]
    fn secrets_are_told_apart() {
        assert!(secret("API_TOKEN", "abc") && secret("db_password", "x") && secret("X", "ghp_abc"));
        assert!(secret("DATABASE_URL", "postgres://ann:pw@localhost/x"));
        assert!(
            !secret("DATABASE_URL", "postgres://ann@localhost/x") && !secret("DATABASE_URL", "postgres://h:5432/x")
        );
        assert!(!secret("TOKEN_LIMIT", "100") && !secret("API_TOKEN", "") && !secret("KEYBOARD", "qwerty"));
    }

    #[test]
    fn sets_in_place() {
        let text = |t: &str| Value::Text(t.to_owned());
        let out = set(SAMPLE, "local", "PORT", &text("9")).unwrap();
        assert!(
            out.contains("PORT = \"9\"\n") && out.starts_with("# ours\n[local]\n") && !out.contains("8080"),
            "{out}"
        );
        let out = set(&out, "local", "NAME", &text("a \"b\"")).unwrap();
        assert!(out.contains("API_KEY = { env = \"MY_KEY\" }\nNAME = "), "{out}");
        let out = set(&out, "new", "TOKEN", &Value::From("MY_TOKEN".into())).unwrap();
        assert!(out.ends_with("\n[new]\nTOKEN = { env = \"MY_TOKEN\" }\n"), "{out}");
        assert_eq!(parse(&out).unwrap().len(), 3);
        let e = set(SAMPLE, "local", "API_TOKEN", &text("abcdef")).unwrap_err();
        assert!(e.contains("isn't written"), "{e}");
        assert!(set(SAMPLE, "a b", "X", &text("1")).is_err() && set(SAMPLE, "a", "1X", &text("1")).is_err());
        // A value over several lines isn't cut in half.
        let long = "[a]\nX = '''\nY = 1\n'''\n";
        assert!(set(long, "a", "Y", &text("2")).is_err());
        assert!(set(TEMPLATE, "local", "X", &text("1")).unwrap().ends_with("\n\n[local]\nX = \"1\"\n"));
    }
}
