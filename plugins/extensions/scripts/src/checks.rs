//! What a script deletes or overwrites, what it would delete if a variable were empty, and what
//! only bash or only Linux has.

use crate::shell::{self, Cmd, Join, Part, Redirect, Script, Word};
use crate::{Found, Level};

/// What runs a script, from its first line or its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    Sh,
    Bash,
    /// A `.sh` file with no first line that says.
    Unknown,
}

pub fn dialect(path: &str, text: &str) -> Option<Dialect> {
    let first = text.lines().next().unwrap_or("");
    if let Some(line) = first.strip_prefix("#!") {
        let mut words = line.split_whitespace().map(|w| w.rsplit('/').next().unwrap_or(w));
        let mut name = words.next()?;
        if name == "env" {
            name = words.find(|w| !w.starts_with('-') && !w.contains('='))?;
        }
        return match name {
            "sh" | "dash" | "ash" => Some(Dialect::Sh),
            "bash" => Some(Dialect::Bash),
            _ => None,
        };
    }
    if path.ends_with(".bash") {
        return Some(Dialect::Bash);
    }
    path.ends_with(".sh").then_some(Dialect::Unknown)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Deletes,
    Overwrites,
}

/// Something the script deletes or overwrites: where, and the words that say what.
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    pub at: usize,
    pub act: Act,
    pub what: String,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub found: Vec<Found>,
    pub effects: Vec<Effect>,
    /// What a Mac lacks or does otherwise: for the list, not problems.
    pub elsewhere: Vec<(usize, String)>,
}

/// Variables that always hold something.
const ALWAYS: &[&str] =
    &["HOME", "PWD", "RANDOM", "UID", "PPID", "HOSTNAME", "BASH_SOURCE", "LINENO", "0", "#", "?", "$", "@", "*"];
/// Programs whose `$(…)` is never empty in practice.
const SURE_SUBS: &[&str] = &["((", "<(", "mktemp", "pwd", "date", "uname", "dirname", "basename", "whoami", "nproc"];
/// Stands for text that is there but isn't known.
const SOME: char = '\u{1}';

struct Ctx<'a> {
    cmds: &'a [Cmd],
    /// `set -e` and `set -u`.
    errexit: bool,
    nounset: bool,
}

/// A command without what only starts it (`sudo`, `env`…).
fn bare(cmd: &Cmd) -> (String, &[Word]) {
    let mut words = &cmd.words[..];
    loop {
        let Some(name) = words.first().and_then(Word::literal) else { return (String::new(), words) };
        let name = name.rsplit('/').next().unwrap_or("").to_owned();
        words = &words[1..];
        if !matches!(name.as_str(), "sudo" | "doas" | "command" | "exec" | "env" | "nohup" | "busybox" | "builtin") {
            return (name, words);
        }
        while let Some(w) = words.first().and_then(Word::literal).filter(|w| w.starts_with('-') || w.contains('=')) {
            let with_value = matches!(w.as_str(), "-u" | "-g");
            words = &words[(1 + usize::from(with_value)).min(words.len())..];
        }
    }
}

fn flags(args: &[Word]) -> impl Iterator<Item = String> {
    args.iter().filter_map(Word::literal).take_while(|w| w != "--").filter(|w| w.starts_with('-') && w.len() > 1)
}

fn has_flag(args: &[Word], short: char, long: &str) -> bool {
    flags(args).any(|f| if f.starts_with("--") { f == long } else { f.contains(short) })
}

/// The arguments that aren't flags.
fn operands(args: &[Word]) -> impl Iterator<Item = &Word> {
    let mut all = false;
    args.iter().filter(move |w| {
        let text = w.literal().unwrap_or_default();
        if !all && text == "--" {
            all = true;
            return false;
        }
        all || !text.starts_with('-')
    })
}

impl Ctx<'_> {
    /// Its text with what may be empty left out and named, and [`SOME`] for the rest.
    fn value(&self, word: &Word, at: usize, deep: usize) -> (String, Vec<String>) {
        let (mut out, mut empty) = (String::new(), Vec::new());
        for p in &word.parts {
            match p {
                Part::Text { text, .. } => out.push_str(text),
                Part::Sub { text, .. } => {
                    if SURE_SUBS.contains(&text.as_str()) {
                        out.push(SOME);
                    } else {
                        empty.push(format!("$({text} …)"));
                    }
                }
                Part::Var { name, rest, .. } => {
                    let default = rest.strip_prefix(":-").or_else(|| rest.strip_prefix(":="));
                    let sure = rest.starts_with(":?")
                        || rest.starts_with('?')
                        || default.is_some_and(|d| !d.is_empty() && d != "\"\"" && d != "''")
                        || self.holds(name, at, deep);
                    if sure {
                        out.push(SOME);
                    } else {
                        empty.push(format!("${name}"));
                    }
                }
            }
        }
        (out, empty)
    }

    /// Whether a variable surely holds something at a place: by what was last put in it before, or
    /// a test of it since.
    fn holds(&self, name: &str, at: usize, deep: usize) -> bool {
        if ALWAYS.contains(&name) || deep > 8 {
            return true;
        }
        let positional = name.chars().all(|c| c.is_ascii_digit());
        for cmd in self.cmds.iter().rev().filter(|c| c.start() < at) {
            let (what, args) = bare(cmd);
            let test = matches!(what.as_str(), "[" | "[[" | "test");
            let tested = |w: &Word| w.vars().any(|v| v == name || (positional && v == "#"));
            let demanded = |w: &Word| {
                w.parts.iter().any(|p| {
                    matches!(p, Part::Var { name: n, rest, .. } if n == name && (rest.starts_with(":?") || rest.starts_with('?')))
                })
            };
            if (test && args.iter().any(tested)) || (cmd.end() < at && cmd.words.iter().any(demanded)) {
                return true;
            }
            if cmd.loop_var.as_deref() == Some(name) {
                return true;
            }
            // A `name=value program` sets it for that program only.
            let own = if cmd.words.is_empty() { &cmd.sets[..] } else { &[] };
            let declared = matches!(what.as_str(), "export" | "local" | "readonly" | "declare" | "typeset")
                .then(|| args.iter().filter_map(shell::assignment))
                .into_iter()
                .flatten();
            if let Some((_, value)) = own.iter().cloned().chain(declared).find(|(n, _)| n == name) {
                let from_program = value.parts.iter().any(|p| matches!(p, Part::Sub { .. }));
                if from_program && self.errexit && what.is_empty() {
                    return true;
                }
                return !self.value(&value, cmd.start(), deep + 1).0.is_empty();
            }
            if what == "read" && args.iter().any(|w| w.literal().as_deref() == Some(name)) {
                return false;
            }
        }
        // Never given a value here: `set -u` stops at it.
        self.nounset
    }

    /// What goes wrong when `word` names what is deleted, if anything.
    fn danger(&self, word: &Word, at: usize, verb: &str) -> Option<(Level, String)> {
        let home = matches!(&word.parts[..], [Part::Var { name, .. }] if name == "HOME")
            || matches!(&word.parts[..], [Part::Var { name, .. }, rest @ ..] if name == "HOME"
                && rest.iter().all(|p| matches!(p, Part::Text { text, .. } if text.chars().all(|c| matches!(c, '/' | '*')))));
        let (text, empty) = self.value(word, at, 0);
        let star = word.parts.iter().any(|p| matches!(p, Part::Text { text, quoted: false } if text.contains('*')));
        let shown = text.replace(SOME, "…");
        if empty.is_empty() {
            let tilde = matches!(word.literal().as_deref(), Some("~" | "~/" | "~/*"));
            if home || tilde {
                return Some((Level::Error, format!("This {verb} your whole home folder")));
            }
            if matches!(text.as_str(), "/" | "/*") {
                return Some((Level::Error, format!("This {verb} everything on the disk")));
            }
            return None;
        }
        let names = empty.join(" and ");
        let are = if empty.len() == 1 { "is" } else { "are" };
        let fix = match empty.first().and_then(|n| n.strip_prefix('$')).filter(|n| !n.starts_with('(')) {
            Some(n) => format!("write ${{{n}:?}} to stop there instead"),
            None => "keep it in a variable, and check it first".to_owned(),
        };
        let only = |allowed: &str| !text.is_empty() && text.chars().all(|c| allowed.contains(c));
        let first_empty = !matches!(word.parts.first(), Some(Part::Text { text, .. }) if !text.is_empty());
        let (level, what) = if text.starts_with('/') && only("/*.") {
            (Level::Error, "everything on the disk".to_owned())
        } else if star && only("*./") {
            (Level::Error, "everything in the folder it runs in".to_owned())
        } else if first_empty && text.starts_with('/') {
            (Level::Warning, shown)
        } else if text.ends_with('/') || text.ends_with("/*") {
            (Level::Warning, format!("everything in {}", shown.trim_end_matches(['*', '/'])))
        } else {
            return None;
        };
        Some((level, format!("If {names} {are} empty, this {verb} {what}: {fix}")))
    }
}

fn options(script: &Script, text: &str) -> (bool, bool) {
    let first = text.lines().next().filter(|l| l.starts_with("#!")).unwrap_or("");
    let (mut e, mut u) = (false, false);
    let mut take = |words: &[String]| {
        for (i, w) in words.iter().enumerate() {
            if w.starts_with('-') && !w.starts_with("--") {
                e |= w.contains('e');
                u |= w.contains('u');
            }
            if i > 0 && words[i - 1].ends_with('o') {
                e |= w == "errexit";
                u |= w == "nounset";
            }
        }
    };
    take(&first.split_whitespace().skip(1).map(str::to_owned).collect::<Vec<_>>());
    for cmd in script.cmds.iter().filter(|c| c.name().as_deref() == Some("set")) {
        take(&cmd.words[1..].iter().filter_map(Word::literal).collect::<Vec<_>>());
    }
    (e, u)
}

fn source(text: &[char], start: usize, end: usize) -> String {
    text[start.min(text.len())..end.min(text.len())].iter().collect()
}

/// A file a `>` really writes: not a device or another output.
fn is_file(r: &Redirect) -> bool {
    matches!(r.op.as_str(), ">" | ">|" | "<>") && !r.to.literal().is_some_and(|t| t.starts_with("/dev/"))
}

pub fn check(text: &str, dialect: Dialect) -> Report {
    let chars: Vec<char> = text.chars().collect();
    let script = shell::read(&chars);
    let (errexit, nounset) = options(&script, text);
    let ctx = Ctx { cmds: &script.cmds, errexit, nounset };
    let mut out = Report::default();
    let found = |out: &mut Report, start: usize, end: usize, level: Level, message: String| {
        out.found.push(Found { start, end, level, message });
    };
    for (i, cmd) in script.cmds.iter().enumerate() {
        let (name, args) = bare(cmd);
        let words = |from: &[Word]| match (from.first(), from.last()) {
            (Some(a), Some(b)) => source(&chars, a.start, b.end),
            _ => String::new(),
        };
        let mut effect = |act: Act, what: String| out.effects.push(Effect { at: cmd.start(), act, what });
        match name.as_str() {
            "rm" | "rmdir" | "unlink" | "shred" => effect(
                Act::Deletes,
                operands(args).map(|w| source(&chars, w.start, w.end)).collect::<Vec<_>>().join(" "),
            ),
            "find" if deletes(args) => effect(Act::Deletes, format!("what find finds: {}", words(args))),
            "git" if args.first().and_then(Word::literal).as_deref() == Some("clean") => {
                effect(Act::Deletes, "files Git doesn't follow".into())
            }
            "git" if words(args).starts_with("reset --hard") => effect(Act::Overwrites, "changes not committed".into()),
            "rsync" if flags(args).any(|f| f.starts_with("--delete")) => {
                effect(Act::Deletes, format!("what the source doesn't have: {}", words(args)))
            }
            "mv" | "cp" | "install" | "tee" if !(name == "tee" && has_flag(args, 'a', "--append")) => {
                if let Some(to) = operands(args).last() {
                    effect(Act::Overwrites, source(&chars, to.start, to.end));
                }
            }
            "truncate" | "mkfs" | "wipefs" => effect(Act::Overwrites, words(args)),
            "dd" => {
                if let Some(to) = args.iter().find(|w| source(&chars, w.start, w.end).starts_with("of=")) {
                    effect(Act::Overwrites, source(&chars, to.start + 3, to.end));
                }
            }
            "sed" if flags(args).any(|f| f.starts_with("-i") || f == "--in-place") => {
                if let Some(to) = operands(args).last() {
                    effect(Act::Overwrites, source(&chars, to.start, to.end));
                }
            }
            _ => {}
        }
        for r in cmd.redirects.iter().filter(|r| is_file(r)) {
            let what = source(&chars, r.to.start, r.to.end);
            out.effects.push(Effect { at: cmd.start(), act: Act::Overwrites, what });
        }

        // What is deleted when a variable is empty, or as it is written.
        let recursive = has_flag(args, 'r', "--recursive") || has_flag(args, 'R', "--recursive");
        let verb = match name.as_str() {
            "rm" => Some("deletes"),
            "chmod" | "chown" | "chgrp" if recursive => Some("changes the rights of"),
            _ => None,
        };
        if let Some(verb) = verb {
            for w in operands(args) {
                let star = matches!(w.parts.last(), Some(Part::Text { text, quoted: false }) if text.ends_with('*'));
                if (recursive || star)
                    && let Some((level, message)) = ctx.danger(w, cmd.start(), verb)
                {
                    found(&mut out, w.start, w.end, level, message);
                }
            }
        }
        if name == "find" && deletes(args) {
            for w in args.iter().take_while(|w| !w.literal().is_some_and(|t| t.starts_with(['-', '(', '!']))) {
                let (value, empty) = ctx.value(w, cmd.start(), 0);
                let bare = w.parts.iter().all(|p| matches!(p, Part::Var { quoted: false, .. }));
                if value.is_empty() && !empty.is_empty() && bare {
                    let message = format!(
                        "If {} is empty, find looks in the folder it runs in and deletes there: put it in quotes",
                        empty.join(" and ")
                    );
                    found(&mut out, w.start, w.end, Level::Warning, message);
                } else if let Some((level, message)) = ctx.danger(w, cmd.start(), "deletes files in") {
                    found(&mut out, w.start, w.end, level, message);
                }
            }
        }

        // A `cd` that may fail, then a delete that counts on it.
        if name == "cd" && !errexit && !cmd.condition && cmd.join == Join::End && cmd.depth == 0 && !args.is_empty() {
            for next in script.cmds[i + 1..].iter().filter(|c| c.depth == 0) {
                let (then, args) = bare(next);
                if matches!(then.as_str(), "cd" | "pushd" | "popd") {
                    break;
                }
                let here = |w: &Word| match w.parts.first() {
                    Some(Part::Text { text, quoted }) => !text.starts_with('/') && (*quoted || !text.starts_with('~')),
                    _ => false,
                };
                let wide = has_flag(args, 'r', "--recursive")
                    || args.iter().any(|w| w.literal().is_some_and(|t| t.contains('*')));
                if then == "rm" && wide && operands(args).any(here) {
                    let line = text.chars().take(next.start()).filter(|c| *c == '\n').count() + 1;
                    let message =
                        format!("If this cd fails, line {line} deletes in the folder before it: write cd … || exit 1");
                    found(&mut out, cmd.start(), cmd.end(), Level::Warning, message);
                    break;
                }
            }
        }

        // `sort f > f`: the shell empties f first.
        for r in cmd.redirects.iter().filter(|r| is_file(r) && r.op != "<>") {
            let reads = script.cmds[..=i].iter().rev().take_while(|c| c.pipeline == cmd.pipeline).any(|c| {
                let says = matches!(c.name().as_deref(), Some("echo" | "printf" | "for" | "[" | "[[" | "test" | ":"));
                !says && c.words.iter().skip(1).any(|w| w.parts == r.to.parts)
                    || c.redirects.iter().any(|o| o.op == "<" && o.to.parts == r.to.parts)
            });
            if reads {
                let file = source(&chars, r.to.start, r.to.end);
                let message =
                    format!("The shell empties {file} before it is read: write to another file, then mv it here");
                found(&mut out, r.to.start, r.to.end, Level::Error, message);
            }
        }

        if dialect == Dialect::Sh
            && let Some(message) = only_bash(&name, args, &cmd.words)
        {
            found(&mut out, cmd.start(), cmd.end(), Level::Warning, message);
        }
        if let Some(note) = not_on_a_mac(&name, args) {
            out.elsewhere.push((cmd.start(), note));
        }
    }
    if dialect == Dialect::Sh {
        for b in &script.bashisms {
            found(&mut out, b.start, b.end, Level::Warning, format!("This script runs in sh. {}", b.what));
        }
    } else {
        for b in script.bashisms.iter().filter(|b| b.what.contains("^^")) {
            out.elsewhere
                .push((b.start, "${name^^} and ${name,,}: the Mac's own bash is 3.2, from before them".into()));
        }
    }
    // As for ShellCheck, a comment above a line keeps it as it is.
    let lines: Vec<&str> = text.lines().collect();
    out.found.retain(|f| {
        let line = chars[..f.start.min(chars.len())].iter().filter(|c| **c == '\n').count();
        let above = line.checked_sub(1).and_then(|l| lines.get(l)).map_or("", |l| l.trim_start());
        !(above.starts_with('#') && above.contains("shellcheck disable="))
    });
    out.found.sort_by_key(|f| (f.start, f.end));
    out.elsewhere.sort();
    out
}

fn deletes(args: &[Word]) -> bool {
    let words: Vec<String> = args.iter().map(|w| w.literal().unwrap_or_default()).collect();
    words.iter().any(|w| w == "-delete")
        || words.windows(2).any(|w| matches!(w[0].as_str(), "-exec" | "-execdir" | "-ok") && w[1].ends_with("rm"))
}

/// A command only bash has, or a way of using one.
fn only_bash(name: &str, args: &[Word], words: &[Word]) -> Option<String> {
    let says = |s: &str| Some(format!("This script runs in sh. {s}"));
    match name {
        "source" => return says("source is bash's: write . file"),
        "pushd" | "popd" | "shopt" | "mapfile" | "readarray" | "declare" | "let" | "select" | "compgen"
        | "complete" => {
            return says(&format!("{name} is bash's"));
        }
        "[" if args.iter().any(|w| w.parts == [Part::Text { text: "==".into(), quoted: false }]) => {
            return says("== in [ … ] is bash's: write =");
        }
        "echo" if flags(args).next().is_some_and(|f| f.starts_with("-e")) => {
            return says("echo -e is bash's, and sh may print the -e: write printf");
        }
        "read" if flags(args).any(|f| f.starts_with("-p") || f.starts_with("-a") || f.starts_with("-t")) => {
            return says("read takes only -r there: write printf before it for the question");
        }
        _ => {}
    }
    let braces = |w: &Word| {
        w.parts.iter().any(|p| match p {
            Part::Text { text, quoted: false } => text
                .split_once('{')
                .and_then(|(_, rest)| rest.split_once('}'))
                .is_some_and(|(inside, _)| inside.contains(',') || inside.contains("..")),
            _ => false,
        })
    };
    if words.iter().any(braces) {
        return says("{a,b} and {1..9} are bash's: write the words, or seq");
    }
    None
}

/// What a Mac's own programs lack, or do otherwise.
fn not_on_a_mac(name: &str, args: &[Word]) -> Option<String> {
    let any = |starts: &[&str]| flags(args).any(|f| starts.iter().any(|s| f.starts_with(s)));
    let note = match name {
        "sed" if flags(args).any(|f| f == "-i") => "sed -i needs a suffix on a Mac: sed -i.bak works on both",
        "grep" if flags(args).any(|f| !f.starts_with("--") && f.contains('P')) => "grep -P isn't on a Mac",
        "date" if any(&["-d", "--date"]) => "date -d isn't on a Mac: there it is date -j -f",
        "stat" if any(&["-c", "--format"]) => "stat -c is stat -f on a Mac",
        "find" if args.iter().filter_map(Word::literal).any(|w| w == "-printf") => "find -printf isn't on a Mac",
        "base64" if any(&["-w"]) => "base64 -w isn't on a Mac",
        "xargs" if any(&["-d"]) => "xargs -d isn't on a Mac",
        "timeout" | "nproc" | "tac" | "setsid" | "flock" | "md5sum" => {
            return Some(format!("{name} isn't on a Mac by itself"));
        }
        "mapfile" | "readarray" => return Some(format!("{name}: the Mac's own bash is 3.2, from before it")),
        "declare" | "local" | "typeset" if any(&["-A", "-n"]) => {
            return Some(format!("{name} -A and -n: the Mac's own bash is 3.2, from before them"));
        }
        _ => return None,
    };
    Some(note.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<String> {
        check(text, Dialect::Bash).found.into_iter().map(|f| f.message).collect()
    }

    fn one(text: &str, part: &str) {
        let f = found(text);
        assert!(f.len() == 1 && f[0].contains(part), "{text}: {f:?}");
    }

    fn none(text: &str) {
        assert_eq!(found(text), Vec::<String>::new(), "{text}");
    }

    #[test]
    fn an_empty_variable_is_followed_to_what_it_deletes() {
        one("rm -rf \"$DIR/\"*", "If $DIR is empty, this deletes everything on the disk");
        one("rm -rf $DIR/lib", "this deletes /lib: write ${DIR:?}");
        one("rm -rf build/$NAME", "everything in build");
        one("rm -rf $A/$B", "If $A and $B are empty, this deletes everything on the disk");
        one("rm -rf $DIR*", "everything in the folder it runs in");
        one("sudo rm -r -f -- \"$1/x\"", "/x");
        // The bug that emptied home folders of Steam's users.
        one("ROOT=\"$(cd \"${0%/*}\" && echo $PWD)\"\nrm -rf \"$ROOT/\"*", "everything on the disk");
        one("read DIR\nrm -rf $DIR/x", "/x");
        one("X=\nrm -rf $X/y", "/y");
        one("chown -R me \"$DIR/\"", "changes the rights of everything on the disk");
    }

    #[test]
    fn one_that_surely_holds_something_is_left_alone() {
        none("DIR=out\nrm -rf $DIR/lib");
        none("rm -rf \"${DIR:?}/\"* \"${X:-/tmp/x}/\"*");
        none("DIR=$(mktemp -d)\nrm -rf \"$DIR/\"*");
        none("[ -n \"$DIR\" ] && rm -rf $DIR/lib");
        none("if [[ -z $1 ]]; then exit; fi\nrm -rf $1/x");
        none("if [ $# -lt 1 ]; then exit 1; fi\nD=$1\nrm -rf $D/x");
        none("set -eu\nrm -rf $DIR/lib");
        none("set -euo pipefail\nD=$(git rev-parse --show-toplevel)\nrm -rf $D/x");
        none("for d in a b; do rm -rf $d/x; done");
        none("export D=/opt/x\nrm -rf $D/lib");
        none("rm -rf \"$DIR\"");
        none("rm -f $DIR/file");
        none("echo rm -rf $DIR/lib");
        none("# shellcheck disable=SC2115\nrm -rf $DIR/lib");
    }

    #[test]
    fn what_is_dangerous_as_written() {
        one("rm -rf /", "everything on the disk");
        one("rm -rf ~/", "home folder");
        one("rm -rf \"$HOME\"/*", "home folder");
        none("rm -rf \"$HOME/.cache/x\" ~/x /tmp/x");
    }

    #[test]
    fn a_cd_that_fails_and_a_file_emptied() {
        one("cd build\nrm -rf *", "line 2 deletes in the folder before it");
        none("cd build || exit 1\nrm -rf *");
        none("cd build && rm -rf *");
        none("set -e\ncd build\nrm -rf *");
        none("cd build\nrm -rf /tmp/x");
        one("sort a.txt > a.txt", "empties a.txt");
        one("cat \"$f\" | sort > \"$f\"", "empties \"$f\"");
        none("sort a.txt > b.txt; echo a > a");
        one("find $DIR -name '*.o' -delete", "put it in quotes");
        none("find . -name '*.o' -delete");
    }

    #[test]
    fn what_it_does_is_listed() {
        let r = check("rm -f a \"$b\"\nmv x y\ncurl u > out.txt 2>/dev/null\nls >> log\ngit clean -fd", Dialect::Bash);
        let e: Vec<(Act, &str)> = r.effects.iter().map(|e| (e.act, e.what.as_str())).collect();
        assert_eq!(
            e,
            [
                (Act::Deletes, "a \"$b\""),
                (Act::Overwrites, "y"),
                (Act::Overwrites, "out.txt"),
                (Act::Deletes, "files Git doesn't follow")
            ]
        );
    }

    #[test]
    fn bash_only_things_count_only_in_sh() {
        let text = "#!/bin/sh\n[[ $a == b ]]\nsource x\n[ a == b ]\necho {1..3}\necho -e x\n";
        assert_eq!(dialect("x", text), Some(Dialect::Sh));
        assert_eq!(check(text, Dialect::Sh).found.len(), 5);
        assert_eq!(check(text, Dialect::Bash).found.len(), 0);
        assert_eq!(dialect("x", "#!/usr/bin/env -S bash -e\n"), Some(Dialect::Bash));
        assert_eq!(dialect("x.sh", "ls\n"), Some(Dialect::Unknown));
        assert_eq!(dialect("x.sh", "#!/usr/bin/env python3\n"), None);
        let mac = check("sed -i s/a/b/ f\nsed -i.bak s/a/b/ f\ndeclare -A m\necho ${a^^}", Dialect::Bash).elsewhere;
        assert_eq!(mac.len(), 3, "{mac:?}");
    }
}
