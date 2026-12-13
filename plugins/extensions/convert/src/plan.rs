//! Which conversions a file has, and the command line of each.

use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Language {
    C,
    Cpp,
    Rust,
    Java,
    Python,
    TypeScript,
}

pub fn language(path: &str) -> Option<Language> {
    let (_, ext) = path.rsplit_once('.')?;
    Some(match ext {
        "c" => Language::C,
        "cpp" | "cc" | "cxx" | "c++" | "C" => Language::Cpp,
        "rs" => Language::Rust,
        "java" => Language::Java,
        "py" => Language::Python,
        "ts" | "mts" | "cts" | "tsx" => Language::TypeScript,
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum To {
    Assembly,
    LlvmIr,
    Preprocessed,
    Mir,
    Bytecode,
    JavaScript,
}

impl To {
    pub fn name(self) -> &'static str {
        match self {
            To::Assembly => "Assembly",
            To::LlvmIr => "LLVM IR",
            To::Preprocessed => "Without includes and macros",
            To::Mir => "Rust MIR",
            To::Bytecode => "Bytecode",
            To::JavaScript => "JavaScript",
        }
    }

    /// What a file of it is called.
    pub fn extension(self, language: Language) -> &'static str {
        match self {
            To::Assembly => "s",
            To::LlvmIr => "ll",
            To::Preprocessed if language == Language::Cpp => "ii",
            To::Preprocessed => "i",
            To::Mir => "mir",
            To::Bytecode => "bytecode.txt",
            To::JavaScript => "js",
        }
    }
}

pub fn conversions(language: Language) -> &'static [To] {
    match language {
        Language::C | Language::Cpp => &[To::Assembly, To::LlvmIr, To::Preprocessed],
        Language::Rust => &[To::Assembly, To::LlvmIr, To::Mir],
        Language::Java | Language::Python => &[To::Bytecode],
        Language::TypeScript => &[To::JavaScript],
    }
}

pub const HERE: &str = "This computer";
/// Processors, by what Clang and rustc call them.
pub const PROCESSORS: [(&str, &str, &str); 4] = [
    (HERE, "", ""),
    ("ARM64", "aarch64-linux-gnu", "aarch64-unknown-linux-gnu"),
    ("RISC-V 64", "riscv64-linux-gnu", "riscv64gc-unknown-linux-gnu"),
    ("WebAssembly", "wasm32-unknown-unknown", "wasm32-unknown-unknown"),
];
pub const OPTIMIZE: [(&str, &str); 5] =
    [("None", "0"), ("A little", "1"), ("Usual", "2"), ("Most", "3"), ("Smallest", "s")];

/// What the form holds.
#[derive(Clone, PartialEq, Debug)]
pub struct Options {
    pub to: String,
    pub compiler: String,
    pub optimize: String,
    pub processor: String,
    pub syntax: String,
    /// More for the compiler, as typed.
    pub flags: String,
    pub on_save: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            to: String::new(),
            compiler: "GCC".into(),
            optimize: "A little".into(),
            processor: HERE.into(),
            syntax: "Intel".into(),
            flags: String::new(),
            on_save: false,
        }
    }
}

impl Options {
    pub fn target(&self, language: Language) -> To {
        let all = conversions(language);
        all.iter().copied().find(|t| t.name() == self.to).unwrap_or(all[0])
    }

    fn level(&self) -> &'static str {
        OPTIMIZE.iter().find(|(n, _)| *n == self.optimize).map_or("1", |(_, l)| l)
    }

    /// The processor's name for Clang and for rustc, `None` for this computer's.
    fn processor(&self) -> Option<(&'static str, &'static str)> {
        PROCESSORS.iter().skip(1).find(|p| p.0 == self.processor).map(|p| (p.1, p.2))
    }

    /// Only Clang has the other processors and LLVM IR.
    pub fn c_compiler(&self, language: Language, to: To) -> &'static str {
        let clang = self.compiler == "Clang" || to == To::LlvmIr || (to == To::Assembly && self.processor().is_some());
        match (clang, language) {
            (true, Language::Cpp) => "clang++",
            (true, _) => "clang",
            (false, Language::Cpp) => "g++",
            (false, _) => "gcc",
        }
    }

    /// Whether the result is a program for this computer, which can be built and run.
    pub fn runs_here(&self, language: Language, to: To) -> bool {
        matches!(language, Language::C | Language::Cpp)
            && matches!(to, To::Assembly | To::LlvmIr)
            && self.processor().is_none()
    }
}

/// A command line split as a shell does: at spaces, with quotes around what has them.
pub fn split(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut word, mut open, mut quote) = (String::new(), false, None);
    for c in text.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                open = true;
            }
            None if c.is_whitespace() => {
                if open || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                open = false;
            }
            None => word.push(c),
        }
    }
    if open || !word.is_empty() {
        out.push(word);
    }
    out
}

/// The flags a project builds `file` with (`compile_commands.json`) that change what it means:
/// folders of headers, macros and the language's version.
pub fn project_flags(database: &str, file: &str) -> Vec<String> {
    let Ok(Value::Array(entries)) = serde_json::from_str::<Value>(database) else { return Vec::new() };
    let lean = |p: &str| p.replace('\\', "/");
    let file = lean(file);
    let Some(entry) = entries.iter().find(|e| {
        let f = lean(e["file"].as_str().unwrap_or_default());
        f == file || f.ends_with(&format!("/{file}"))
    }) else {
        return Vec::new();
    };
    let folder = entry["directory"].as_str().unwrap_or_default();
    let args: Vec<String> = match &entry["arguments"] {
        Value::Array(a) => a.iter().filter_map(|a| a.as_str().map(str::to_owned)).collect(),
        _ => split(entry["command"].as_str().unwrap_or_default()),
    };
    let full = |p: &str| {
        let absolute = p.starts_with(['/', '\\']) || p.chars().nth(1) == Some(':');
        if absolute || folder.is_empty() { p.to_owned() } else { format!("{folder}/{p}") }
    };
    let mut out = Vec::new();
    let mut args = args.into_iter().skip(1);
    while let Some(a) = args.next() {
        if ["-I", "-isystem", "-iquote", "-include"].contains(&a.as_str()) {
            if let Some(p) = args.next() {
                out.extend([a, full(&p)]);
            }
        } else if ["-D", "-U"].contains(&a.as_str()) {
            out.extend([Some(a), args.next()].into_iter().flatten());
        } else if let Some(p) = a.strip_prefix("-I") {
            out.push(format!("-I{}", full(p)));
        } else if ["-D", "-U", "-std=", "-fsigned-char", "-funsigned-char"].iter().any(|k| a.starts_with(k)) {
            out.push(a);
        }
    }
    out
}

/// The arguments that print the result. `path` is the file, in the open folder; `intel` asks for
/// Intel's way of writing x86 instructions.
pub fn c_command(to: To, options: &Options, project: &[String], path: &str, intel: bool) -> Vec<String> {
    let mut args: Vec<String> = project.to_vec();
    if to == To::Preprocessed {
        args.push("-E".into());
    } else {
        // `-g1`: which line each instruction is from, and nothing more.
        args.extend(["-S".to_owned(), "-g1".to_owned(), format!("-O{}", options.level())]);
        if to == To::LlvmIr {
            args.push("-emit-llvm".into());
        } else {
            args.push("-fno-asynchronous-unwind-tables".into());
        }
        match options.processor() {
            // Without that system's headers, only the compiler's own can be included.
            Some((target, _)) => args.extend([format!("--target={target}"), "-ffreestanding".into()]),
            None if intel && to == To::Assembly => args.push("-masm=intel".into()),
            None => {}
        }
    }
    args.extend(split(&options.flags));
    args.extend(["-o".into(), "-".into(), path.to_owned()]);
    args
}

/// The arguments that build a program from `source` (the file itself, or the result) into `exe`.
/// The file itself isn't optimized: that is the plainest reading of it.
pub fn c_build(options: &Options, project: &[String], source: &str, exe: &str) -> Vec<String> {
    let mut args: Vec<String> = project.to_vec();
    args.push("-O0".into());
    args.extend(split(&options.flags));
    args.extend([source.to_owned(), "-o".into(), exe.to_owned()]);
    args
}

pub fn rust_command(to: To, options: &Options, edition: &str, has_main: bool, path: &str) -> Vec<String> {
    let emit = match to {
        To::LlvmIr => "llvm-ir",
        To::Mir => "mir",
        _ => "asm",
    };
    let kind = if has_main && options.processor().is_none() { "bin" } else { "lib" };
    let level = format!("opt-level={}", options.level());
    let emit = format!("--emit={emit}=-");
    let mut args: Vec<String> = [&emit, "--edition", edition, "--crate-type", kind, "-C", "debuginfo=1", "-C", &level]
        .map(str::to_owned)
        .into();
    if let Some((_, target)) = options.processor() {
        args.extend(["--target".into(), target.into()]);
    } else if to == To::Assembly && options.syntax == "Intel" {
        args.extend(["-C".into(), "llvm-args=--x86-asm-syntax=intel".into()]);
    }
    args.extend(split(&options.flags));
    args.push(path.to_owned());
    args
}

/// The edition in a `Cargo.toml`, or 2021 where none is named.
pub fn edition(cargo_toml: &str) -> &str {
    let found = cargo_toml.lines().find_map(|l| l.trim().strip_prefix("edition")?.trim_start().strip_prefix('='));
    found.map_or("2021", |v| v.split('#').next().unwrap_or(v).trim().trim_matches('"'))
}

/// The folder a Java file's packages start in: its own, without the package's parts.
pub fn java_root(path: &str, text: &str) -> String {
    let folder = path.rsplit_once(['/', '\\']).map_or(String::new(), |(f, _)| f.replace('\\', "/"));
    let package = text.lines().find_map(|l| l.trim().strip_prefix("package ")).unwrap_or_default();
    let package = package.split(';').next().unwrap_or_default().trim().replace('.', "/");
    let root = folder.strip_suffix(&package).unwrap_or(&folder).trim_end_matches('/');
    if root.is_empty() { ".".to_owned() } else { root.to_owned() }
}

/// What a program did.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// How two runs differ, as the first thing that does; `None` when they behave the same.
pub fn difference(source: &Outcome, result: &Outcome) -> Option<String> {
    for (what, a, b) in [("output", &source.stdout, &result.stdout), ("errors", &source.stderr, &result.stderr)] {
        let (mut a, mut b) = (a.lines(), b.lines());
        for n in 1.. {
            match (a.next(), b.next()) {
                (None, None) => break,
                (a, b) if a == b => {}
                (a, b) => {
                    let said = |l: Option<&str>| l.map_or("nothing more".to_owned(), |l| format!("\"{}\"", cut(l, 80)));
                    return Some(format!("{what}, line {n}: the source prints {}, the result {}", said(a), said(b)));
                }
            }
        }
    }
    let code = |c: Option<i32>| c.map_or("a crash".to_owned(), |c| c.to_string());
    (source.exit_code != result.exit_code).then(|| {
        format!("exit code: the source's is {}, the result's {}", code(source.exit_code), code(result.exit_code))
    })
}

pub fn cut(text: &str, most: usize) -> String {
    let mut out: String = text.chars().take(most).collect();
    if out.len() < text.len() {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_lines_are_split() {
        assert_eq!(split("-DA=1  \"-DB=a b\" '' x"), ["-DA=1", "-DB=a b", "", "x"]);
        assert!(split("  ").is_empty());
    }

    #[test]
    fn a_projects_flags_are_taken_without_what_builds_it() {
        let db = r#"[{"directory":"C:/p/build","file":"C:\\p\\src\\a.c",
            "command":"gcc -I../inc -isystem C:/lib -DX=1 -std=c11 -O3 -Wall -c C:\\p\\src\\a.c -o a.o"}]"#;
        let flags = project_flags(db, "src/a.c");
        assert_eq!(flags, ["-IC:/p/build/../inc", "-isystem", "C:/lib", "-DX=1", "-std=c11"]);
        assert!(project_flags(db, "src/b.c").is_empty() && project_flags("x", "a.c").is_empty());
    }

    #[test]
    fn other_processors_are_clangs() {
        let options = Options { processor: "ARM64".into(), ..Options::default() };
        assert_eq!(options.c_compiler(Language::C, To::Assembly), "clang");
        assert!(!options.runs_here(Language::C, To::Assembly));
        let args = c_command(To::Assembly, &options, &[], "a.c", true);
        assert!(args.contains(&"--target=aarch64-linux-gnu".to_owned()) && !args.iter().any(|a| a.contains("intel")));
        assert_eq!(Options::default().c_compiler(Language::Cpp, To::Assembly), "g++");
        assert!(Options::default().runs_here(Language::Cpp, To::Assembly));
    }

    #[test]
    fn java_packages_start_above_their_folders() {
        assert_eq!(java_root("src/main/java/org/x/A.java", "package org.x;\nclass A {}"), "src/main/java");
        assert_eq!(java_root("A.java", "class A {}"), ".");
        assert_eq!(edition("[package]\nedition = \"2024\" # new\n"), "2024");
        assert_eq!(edition("[workspace]"), "2021");
    }

    #[test]
    fn the_first_difference_is_told() {
        let run = |out: &str, code| Outcome { exit_code: Some(code), stdout: out.into(), stderr: String::new() };
        assert_eq!(difference(&run("1\r\n2\n", 0), &run("1\n2\n", 0)), None);
        let said = difference(&run("1\n2\n", 0), &run("1\n3\n", 0)).unwrap();
        assert_eq!(said, "output, line 2: the source prints \"2\", the result \"3\"");
        assert!(difference(&run("1\n", 0), &run("", 0)).unwrap().contains("the result nothing more"));
        assert_eq!(difference(&run("", 0), &run("", 3)).unwrap(), "exit code: the source's is 0, the result's 3");
    }
}
