//! Fuzz targets (cargo-fuzz, Atheris) and the inputs that made them fail.

/// How much of an input is shown.
pub const SHOWN: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    CargoFuzz,
    Atheris,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub name: String,
    pub kind: Kind,
    /// cargo-fuzz: the folder of the fuzz crate. Atheris: the script's folder. "" at the top.
    pub dir: String,
    /// The file with the target, relative to the open folder.
    pub source: String,
}

impl Target {
    /// Where its failing inputs are kept.
    pub fn artifacts(&self) -> String {
        match self.kind {
            Kind::CargoFuzz => join(&self.dir, &format!("artifacts/{}", self.name)),
            Kind::Atheris => join(&self.dir, &format!("fuzz-artifacts/{}", self.name)),
        }
    }

    /// The program and arguments that run it: for `seconds`, or on one input. `nightly` asks
    /// rustup for the nightly toolchain, which cargo-fuzz needs.
    pub fn command(&self, input: Option<&str>, seconds: u32, nightly: bool) -> (&'static str, Vec<String>) {
        let mut a: Vec<String> = Vec::new();
        match self.kind {
            Kind::CargoFuzz => {
                if nightly {
                    a.push("+nightly".into());
                }
                a.extend(["fuzz".into(), "run".into(), "--fuzz-dir".into(), self.dir.clone(), self.name.clone()]);
                match input {
                    Some(i) => a.push(i.to_owned()),
                    None => a.extend(["--".into(), format!("-max_total_time={seconds}")]),
                }
                ("cargo", a)
            }
            Kind::Atheris => {
                a.push(self.source.clone());
                match input {
                    Some(i) => a.push(i.to_owned()),
                    None => a.extend([
                        format!("-max_total_time={seconds}"),
                        format!("-artifact_prefix={}/", self.artifacts()),
                    ]),
                }
                ("python", a)
            }
        }
    }
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() { name.to_owned() } else { format!("{dir}/{name}") }
}

pub fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

/// The targets of a fuzz crate's `Cargo.toml` (it has `cargo-fuzz = true`).
pub fn cargo_targets(path: &str, text: &str) -> Vec<Target> {
    let Ok(t) = text.parse::<toml::Table>() else { return Vec::new() };
    let marked = t
        .get("package")
        .and_then(|p| p.get("metadata"))
        .and_then(|m| m.get("cargo-fuzz"))
        .and_then(toml::Value::as_bool)
        .unwrap_or(false);
    if !marked {
        return Vec::new();
    }
    let dir = folder_of(path);
    t.get("bin")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|b| {
            let name = b.get("name")?.as_str()?;
            let source = b.get("path").and_then(toml::Value::as_str).map(|p| p.trim_start_matches("./").to_owned());
            let source = source.unwrap_or_else(|| format!("src/bin/{name}.rs"));
            Some(Target {
                name: name.to_owned(),
                kind: Kind::CargoFuzz,
                dir: dir.to_owned(),
                source: join(dir, &source),
            })
        })
        .collect()
}

/// The target a Python script is, when it starts Atheris.
pub fn atheris_target(path: &str, text: &str) -> Option<Target> {
    let code = |want: &str| text.lines().any(|l| !l.trim_start().starts_with('#') && l.contains(want));
    let starts = code("atheris.Fuzz(") || (code("from atheris import") && code("Fuzz("));
    let name = path.rsplit('/').next()?.strip_suffix(".py")?;
    starts.then(|| Target {
        name: name.to_owned(),
        kind: Kind::Atheris,
        dir: folder_of(path).to_owned(),
        source: path.to_owned(),
    })
}

/// What a failing input's file name says it did: libFuzzer names them so.
pub fn what(file: &str) -> Option<&'static str> {
    [
        ("crash-", "crash"),
        ("leak-", "memory leak"),
        ("timeout-", "too slow"),
        ("oom-", "out of memory"),
        ("slow-unit-", "slow"),
    ]
    .iter()
    .find(|(p, _)| file.starts_with(p))
    .map(|(_, w)| *w)
}

/// Bytes as a hex dump, 16 to a line, with their text beside.
pub fn hex(bytes: &[u8]) -> String {
    let mut out = String::new();
    for (i, row) in bytes.chunks(16).enumerate() {
        let mut cells = String::new();
        for n in 0..16 {
            match row.get(n) {
                Some(b) => cells.push_str(&format!("{b:02x} ")),
                None => cells.push_str("   "),
            }
            if n == 7 {
                cells.push(' ');
            }
        }
        let text: String = row.iter().map(|b| if (0x20..0x7f).contains(b) { *b as char } else { '.' }).collect();
        out.push_str(&format!("{:08x}  {cells} {text}\n", i * 16));
    }
    out
}

/// Bytes as text: what can't be shown is escaped, line breaks are kept.
pub fn text(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.utf8_chunks() {
        for c in chunk.valid().chars() {
            if c == '\n' || c == '\t' || !c.is_control() {
                out.push(c);
            } else {
                out.extend(c.escape_unicode());
            }
        }
        for b in chunk.invalid() {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_and_commands() {
        let toml = "[package]\nname = \"demo-fuzz\"\n[package.metadata]\ncargo-fuzz = true\n\n[[bin]]\nname = \"parse\"\npath = \"fuzz_targets/parse.rs\"\ntest = false\n\n[[bin]]\nname = \"other\"\n";
        let t = cargo_targets("sub/fuzz/Cargo.toml", toml);
        assert_eq!(t.len(), 2);
        assert_eq!((t[0].dir.as_str(), t[0].source.as_str()), ("sub/fuzz", "sub/fuzz/fuzz_targets/parse.rs"));
        assert_eq!(t[0].artifacts(), "sub/fuzz/artifacts/parse");
        assert!(cargo_targets("Cargo.toml", "[package]\nname = \"x\"\n[[bin]]\nname = \"y\"\n").is_empty());
        assert!(cargo_targets("Cargo.toml", "not toml [").is_empty());
        let (program, args) = t[0].command(None, 60, true);
        assert_eq!(program, "cargo");
        assert_eq!(args.join(" "), "+nightly fuzz run --fuzz-dir sub/fuzz parse -- -max_total_time=60");
        let (_, args) = t[0].command(Some("sub/fuzz/artifacts/parse/crash-1"), 60, false);
        assert_eq!(args.join(" "), "fuzz run --fuzz-dir sub/fuzz parse sub/fuzz/artifacts/parse/crash-1");

        let p = atheris_target("fuzz/f.py", "import atheris\natheris.Setup(sys.argv, t)\natheris.Fuzz()\n").unwrap();
        assert_eq!((p.name.as_str(), p.artifacts().as_str()), ("f", "fuzz/fuzz-artifacts/f"));
        let (program, args) = p.command(None, 5, true);
        assert_eq!(
            (program, args.join(" ").as_str()),
            ("python", "fuzz/f.py -max_total_time=5 -artifact_prefix=fuzz/fuzz-artifacts/f/")
        );
        assert!(atheris_target("a.py", "# atheris.Fuzz()\n").is_none());
    }

    #[test]
    fn inputs_shown() {
        assert_eq!(what("crash-da39"), Some("crash"));
        assert_eq!(what("slow-unit-1"), Some("slow"));
        assert_eq!(what("README"), None);
        let h = hex(b"Hello\x00\xff, world. More");
        assert!(h.starts_with("00000000  48 65 6c 6c 6f 00 ff 2c  20 77 6f 72 6c 64 2e 20  Hello.., world. \n"), "{h}");
        assert!(h.contains("\n00000010  4d 6f 72 65 "), "{h}");
        assert_eq!(text(b"a\n\x00\xffz"), "a\n\\u{0}\\xffz");
    }
}
