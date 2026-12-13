//! Settings files side by side (`.env` files, .NET's `appsettings.json`): which key is in which,
//! which value wins, and secrets never shown.

use std::collections::BTreeMap;

use crate::{Found, Level};

/// One settings file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct File {
    /// Relative to the open folder.
    pub path: String,
    /// Each key with its value and its 1-based line, in order; the last one set wins.
    pub keys: Vec<(String, String, usize)>,
}

impl File {
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
    pub fn get(&self, key: &str) -> Option<(&str, usize)> {
        self.keys.iter().rev().find(|(k, _, _)| k == key).map(|(_, v, l)| (v.as_str(), *l))
    }
    /// Only says which keys there are: nothing reads it.
    pub fn example(&self) -> bool {
        [".example", ".sample", ".template", ".dist", ".defaults"].iter().any(|e| self.name().ends_with(e))
    }
}

/// How the files of a folder are put together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    /// Most `dotenv` libraries: `.env` and nothing else.
    Plain,
    Next,
    Vite,
    /// .NET's `appsettings.json`, then `appsettings.<environment>.json` over it.
    DotNet,
}

impl Reader {
    pub fn says(self) -> &'static str {
        match self {
            Reader::Plain => "Read as most libraries do: only .env, under what the environment has",
            Reader::Next => {
                "Read as Next.js does, from package.json: the environment, .env.<mode>.local, .env.local, .env.<mode>, .env"
            }
            Reader::Vite => {
                "Read as Vite does, from package.json: the environment, .env.<mode>.local, .env.<mode>, .env.local, .env"
            }
            Reader::DotNet => "Read as .NET does: the environment, appsettings.<environment>.json, appsettings.json",
        }
    }

    /// The files read in a mode, the one that wins first.
    fn order(self, mode: &str) -> Vec<String> {
        let (local, base) = (".env.local".to_owned(), ".env".to_owned());
        let (own, own_local) = (format!(".env.{mode}"), format!(".env.{mode}.local"));
        match self {
            Reader::Plain => vec![base],
            // Next.js leaves .env.local out of tests, so that they are the same for everyone.
            Reader::Next if mode == "test" => vec![own_local, own, base],
            Reader::Next => vec![own_local, local, own, base],
            Reader::Vite => vec![own_local, own, local, base],
            Reader::DotNet => vec![format!("appsettings.{mode}.json"), "appsettings.json".to_owned()],
        }
    }
}

/// What reads a folder's `.env` files, by its `package.json`.
pub fn reader(package: Option<&str>) -> Reader {
    let Some(v) = package.and_then(|p| serde_json::from_str::<serde_json::Value>(p).ok()) else {
        return Reader::Plain;
    };
    let has = |name: &str| ["dependencies", "devDependencies"].iter().any(|d| v[d].get(name).is_some());
    if has("next") {
        Reader::Next
    } else if has("vite") || has("astro") || has("@sveltejs/kit") {
        Reader::Vite
    } else {
        Reader::Plain
    }
}

pub fn is_env(name: &str) -> bool {
    name == ".env" || name.starts_with(".env.")
}

pub fn is_app(name: &str) -> bool {
    name.starts_with("appsettings") && name.ends_with(".json")
}

/// Reads a `.env` file, and what is wrong in it. Places count characters.
pub fn env(path: &str, text: &str) -> (File, Vec<Found>) {
    let mut file = File { path: path.to_owned(), keys: Vec::new() };
    let mut found = Vec::new();
    let mut start = 0usize;
    // The quote a value of several lines is in.
    let mut open: Option<char> = None;
    for (i, raw) in text.split('\n').enumerate() {
        let here = start;
        start += raw.chars().count() + 1;
        let line = raw.trim_end_matches('\r');
        if let Some(q) = open {
            if let Some(v) = file.keys.last_mut() {
                v.1.push('\n');
                v.1.push_str(line.trim_end().trim_end_matches(q));
            }
            if line.trim_end().ends_with(q) {
                open = None;
            }
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.chars().take_while(|c| c.is_whitespace()).count();
        let mut say = |from: usize, len: usize, level: Level, message: String| {
            found.push(Found { start: here + from, end: here + from + len.max(1), level, message });
        };
        let body = trimmed.strip_prefix("export ").map_or(trimmed, str::trim_start);
        let skipped = trimmed.chars().count() - body.chars().count();
        let Some((key, value)) = body.split_once('=') else {
            say(indent, trimmed.chars().count(), Level::Warning, "No = here: this line is passed over".into());
            continue;
        };
        let name = key.trim_end();
        if name.is_empty() || name.chars().any(|c| c.is_whitespace() || matches!(c, '"' | '\'')) {
            say(
                indent + skipped,
                name.chars().count(),
                Level::Warning,
                format!("\"{name}\" can't be a variable's name"),
            );
            continue;
        }
        if name.len() != key.len() || value.starts_with(' ') {
            let message = "Spaces around =: Docker and the shell don't read this as most libraries do".into();
            say(indent + skipped, body.chars().take_while(|c| *c != '=').count() + 1, Level::Warning, message);
        }
        if let Some((_, _, before)) = file.keys.iter().rev().find(|(k, _, _)| k == name) {
            let message = format!("{name} is set on line {before} too: the last one wins");
            say(indent + skipped, name.chars().count(), Level::Warning, message);
        }
        let value = value.trim();
        let value = match value.chars().next().filter(|c| matches!(c, '"' | '\'' | '`')) {
            Some(q) => match value[1..].split_once(q) {
                Some((inside, _)) => inside.to_owned(),
                None => {
                    open = Some(q);
                    value[1..].to_owned()
                }
            },
            None => value.split(" #").next().unwrap_or("").trim_end().to_owned(),
        };
        file.keys.push((name.to_owned(), value, i + 1));
    }
    (file, found)
}

/// Reads an `appsettings.json`, as .NET names its settings: `Logging:LogLevel:Default`.
pub fn app(path: &str, text: &str) -> File {
    fn walk(v: &serde_json::Value, at: String, out: &mut Vec<(String, String)>) {
        let under = |k: &str| if at.is_empty() { k.to_owned() } else { format!("{at}:{k}") };
        match v {
            serde_json::Value::Object(m) => m.iter().for_each(|(k, v)| walk(v, under(k), out)),
            serde_json::Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| walk(v, under(&i.to_string()), out)),
            serde_json::Value::String(s) => out.push((at, s.clone())),
            v => out.push((at, v.to_string())),
        }
    }
    let mut flat = Vec::new();
    // .NET takes // comments: whole lines of them are left out here.
    let clean: String =
        text.lines().map(|l| if l.trim_start().starts_with("//") { "" } else { l }).collect::<Vec<_>>().join("\n");
    if let Ok(v) = serde_json::from_str(clean.trim_start_matches('\u{feff}')) {
        walk(&v, String::new(), &mut flat);
    }
    let mut from = 0;
    let lines: Vec<&str> = text.lines().collect();
    let keys = flat
        .into_iter()
        .map(|(k, v)| {
            let last = format!("\"{}\"", k.rsplit(':').next().unwrap_or(&k));
            // The keys come in the file's order, so each is looked for after the one before.
            let line = lines[from..].iter().position(|l| l.contains(&last)).map_or(from, |n| from + n);
            from = line;
            (k, v, line + 1)
        })
        .collect();
    File { path: path.to_owned(), keys }
}

/// Whether a value is to be kept off the screen: by its name, or by how it looks.
pub fn secret(key: &str, value: &str) -> bool {
    let key = key.to_ascii_uppercase();
    let named = [
        "SECRET",
        "PASSW",
        "PWD",
        "PASS",
        "TOKEN",
        "KEY",
        "PRIVATE",
        "CREDENTIAL",
        "AUTH",
        "DSN",
        "CONNECTIONSTRING",
        "SALT",
        "CERT",
    ]
    .iter()
    .any(|w| key.contains(w));
    // `scheme://user:password@host`.
    let address = value.split_once("://").is_some_and(|(_, r)| {
        r.split('/').next().is_some_and(|host| host.rsplit_once('@').is_some_and(|(who, _)| who.contains(':')))
    });
    let mixed = value.len() >= 20
        && !value.contains([' ', '/', '.', ':'])
        && value.chars().any(|c| c.is_ascii_digit())
        && value.chars().any(|c| c.is_ascii_alphabetic());
    named || address || mixed || value.to_ascii_lowercase().contains("password=")
}

/// What a cell of the comparison shows.
pub fn shown(key: &str, value: &str) -> String {
    if value.is_empty() {
        return "empty".into();
    }
    if secret(key, value) {
        return "hidden".into();
    }
    let line = value.lines().next().unwrap_or("");
    let short: String = line.chars().take(40).collect();
    if short.len() < value.len() { format!("{short}…") } else { short }
}

/// The files of one folder that belong together.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub folder: String,
    pub reader: Reader,
    pub files: Vec<File>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub key: String,
    /// The file and line it's first in.
    pub path: String,
    pub line: usize,
    /// What each file has, in the group's order.
    pub cells: Vec<Option<String>>,
    /// The files that have it don't agree.
    pub differs: bool,
    /// For each mode, the file whose value wins.
    pub wins: Vec<(String, Option<String>)>,
}

impl Group {
    /// The modes there are files for (`production`, `Development`).
    pub fn modes(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for f in self.files.iter().filter(|f| !f.example()) {
            let mode = match self.reader {
                Reader::Plain => None,
                Reader::DotNet => f.name().strip_prefix("appsettings.").and_then(|r| r.strip_suffix(".json")),
                _ => f
                    .name()
                    .strip_prefix(".env.")
                    .map(|r| r.strip_suffix(".local").unwrap_or(r))
                    .filter(|m| *m != "local"),
            };
            if let Some(m) = mode.filter(|m| !m.is_empty() && *m != "json" && !out.iter().any(|o| o == m)) {
                out.push(m.to_owned());
            }
        }
        if out.is_empty() {
            out.push(String::new());
        }
        out
    }

    pub fn rows(&self) -> Vec<Row> {
        let modes = self.modes();
        let mut keys: BTreeMap<&str, (&str, usize)> = BTreeMap::new();
        for f in &self.files {
            for (k, _, line) in &f.keys {
                keys.entry(k).or_insert((&f.path, *line));
            }
        }
        keys.into_iter()
            .map(|(key, (path, line))| {
                let real: Vec<&str> =
                    self.files.iter().filter(|f| !f.example()).filter_map(|f| f.get(key)).map(|v| v.0).collect();
                let wins = modes
                    .iter()
                    .map(|mode| {
                        let file = self
                            .reader
                            .order(mode)
                            .into_iter()
                            .find(|n| self.files.iter().any(|f| f.name() == n && f.get(key).is_some()));
                        (mode.clone(), file)
                    })
                    .collect();
                Row {
                    key: key.to_owned(),
                    path: path.to_owned(),
                    line,
                    cells: self.files.iter().map(|f| f.get(key).map(|(v, _)| shown(key, v))).collect(),
                    differs: real.windows(2).any(|w| w[0] != w[1]),
                    wins,
                }
            })
            .collect()
    }

    /// Keys the example names that a real file should have and hasn't, by file.
    pub fn missing(&self) -> Vec<(String, Vec<String>)> {
        let Some(example) = self.files.iter().find(|f| f.example()) else { return Vec::new() };
        let modes = self.modes();
        let Some(base) = self.files.iter().find(|f| matches!(f.name(), ".env" | ".env.local")) else {
            return Vec::new();
        };
        let have = |key: &str| {
            modes.iter().any(|m| {
                self.reader.order(m).iter().any(|n| self.files.iter().any(|f| f.name() == n && f.get(key).is_some()))
            })
        };
        let gone: Vec<String> = example.keys.iter().filter(|(k, _, _)| !have(k)).map(|(k, _, _)| k.clone()).collect();
        if gone.is_empty() { Vec::new() } else { vec![(base.path.clone(), gone)] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(reader: Reader, files: &[(&str, &str)]) -> Group {
        let files = files.iter().map(|(n, t)| if is_app(n) { app(n, t) } else { env(n, t).0 }).collect();
        Group { folder: String::new(), reader, files }
    }

    #[test]
    fn env_files_are_read() {
        let text =
            "# c\nA=1 # one\nexport B=\"x # y\"\nC='a=b'\nK=\"-----BEGIN\nabc\n-----END\"\nA=2\nnope\nD = 3\nE=\n";
        let (f, found) = env(".env", text);
        assert_eq!(f.get("A"), Some(("2", 8)));
        assert_eq!(f.get("B"), Some(("x # y", 3)));
        assert_eq!(f.get("C"), Some(("a=b", 4)));
        assert_eq!(f.get("K"), Some(("-----BEGIN\nabc\n-----END", 5)));
        assert_eq!((f.get("D"), f.get("E")), (Some(("3", 10)), Some(("", 11))));
        let m: Vec<&str> = found.iter().map(|f| f.message.as_str()).collect();
        assert_eq!(m.len(), 3, "{m:?}");
        assert!(m[0].contains("line 2 too") && m[1].starts_with("No =") && m[2].starts_with("Spaces"), "{m:?}");
        let c: Vec<char> = text.chars().collect();
        assert_eq!(c[found[1].start..found[1].end].iter().collect::<String>(), "nope");
    }

    #[test]
    fn the_value_that_wins_depends_on_who_reads() {
        let files = [(".env", "A=1\nB=1"), (".env.local", "A=2"), (".env.production", "A=3\nC=9")];
        let wins = |r: Reader, key: &str| {
            group(r, &files).rows().into_iter().find(|x| x.key == key).unwrap().wins.remove(0).1.unwrap_or_default()
        };
        assert_eq!(wins(Reader::Next, "A"), ".env.local");
        assert_eq!(wins(Reader::Vite, "A"), ".env.production");
        assert_eq!(wins(Reader::Plain, "A"), ".env");
        assert_eq!(wins(Reader::Plain, "C"), "", "never read");
        assert!(group(Reader::Next, &files).rows()[0].differs);
        assert_eq!(reader(Some(r#"{"dependencies":{"next":"15"}}"#)), Reader::Next);
        assert_eq!(reader(Some(r#"{"devDependencies":{"vite":"7"}}"#)), Reader::Vite);
        assert_eq!((reader(None), reader(Some("{"))), (Reader::Plain, Reader::Plain));
    }

    #[test]
    fn dot_net_settings() {
        let g = group(
            Reader::DotNet,
            &[
                ("appsettings.json", "{\n  // x\n  \"Log\": {\n    \"Level\": \"Info\"\n  },\n  \"Port\": 80\n}"),
                ("appsettings.Production.json", "{\"Log\": {\"Level\": \"Error\"}}"),
            ],
        );
        let rows = g.rows();
        assert_eq!((rows[0].key.as_str(), rows[0].line), ("Log:Level", 4));
        assert_eq!(rows[0].wins, [("Production".to_owned(), Some("appsettings.Production.json".to_owned()))]);
        assert_eq!(rows[1].wins[0].1.as_deref(), Some("appsettings.json"));
        assert_eq!(rows[1].cells, [Some("80".to_owned()), None]);
    }

    #[test]
    fn secrets_are_never_shown() {
        for (k, v) in [
            ("API_KEY", "x"),
            ("DB_PASSWORD", "x"),
            ("DATABASE_URL", "postgres://me:pw@host/db"),
            ("THING", "ab12cd34ef56ab12cd34ef56"),
            ("ConnectionStrings:Main", "Server=x;Password=y"),
        ] {
            assert_eq!(shown(k, v), "hidden", "{k}");
        }
        assert_eq!(shown("PORT", "3000"), "3000");
        assert_eq!(shown("API_URL", "https://example.com/a"), "https://example.com/a");
        assert_eq!(shown("DB_PASSWORD", ""), "empty");
    }

    #[test]
    fn what_the_example_has_and_the_file_lacks() {
        let g = group(Reader::Plain, &[(".env", "A=1"), (".env.example", "A=\nB=\nC=")]);
        assert_eq!(g.missing(), [(".env".to_owned(), vec!["B".to_owned(), "C".to_owned()])]);
        assert!(group(Reader::Plain, &[(".env.example", "A=")]).missing().is_empty(), "no .env: nothing to say");
        assert!(!g.rows()[0].differs, "an example's value isn't a value");
    }
}
