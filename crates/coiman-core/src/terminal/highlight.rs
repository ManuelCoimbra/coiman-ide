//! Colors for a command line in a terminal, for shells that leave it plain (bash, cmd): its
//! parts by how each kind of shell reads them. Nothing is run or looked up.

use super::history::strip_prompt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    PowerShell,
    Cmd,
    Posix,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Command,
    Keyword,
    Option,
    Text,
    Variable,
    Number,
    Operator,
    Comment,
}

impl Part {
    /// The syntax capture whose color it takes from the theme.
    pub fn capture(self) -> &'static str {
        match self {
            Part::Command => "function",
            Part::Keyword => "keyword",
            Part::Option => "property",
            Part::Text => "string",
            Part::Variable => "variable",
            Part::Number => "number",
            Part::Operator => "operator",
            Part::Comment => "comment",
        }
    }
}

/// A part of a line, in characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub part: Part,
}

/// Longer lines than this stay plain.
const MAX_CHARS: usize = 4000;

const POSIX_WORDS: &[&str] = &[
    "if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case", "esac", "in", "function",
    "select", "time", "!", "{", "}", "[[", "]]",
];
const POWERSHELL_WORDS: &[&str] = &[
    "if", "else", "elseif", "foreach", "for", "while", "do", "until", "switch", "function", "filter", "param",
    "return", "try", "catch", "finally", "throw", "break", "continue", "in", "begin", "process", "end",
];
const CMD_WORDS: &[&str] = &["if", "else", "for", "in", "do", "not", "exist", "defined", "call", "goto", "rem"];
/// Commands that run the command after them.
const RUNNERS: &[&str] = &["sudo", "doas", "env", "nohup", "exec", "command", "builtin", "xargs", "winpty", "nice"];

/// Where the command starts in a terminal line (in characters), and the kind of shell its
/// prompt is of. `None` when it isn't plainly a shell's prompt: the questions and prompts of
/// other programs (`>>>`, `mysql>`, `45% `) aren't.
pub fn command_at(line: &str) -> Option<(usize, Shell)> {
    let (prompt, _) = strip_prompt(line)?;
    let start = prompt.chars().count();
    let bare = prompt.trim_end();
    if bare.starts_with("PS ") && bare.ends_with('>') {
        return Some((start, Shell::PowerShell));
    }
    let b = bare.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && bare.ends_with('>') {
        return Some((start, Shell::Cmd));
    }
    let end = bare.chars().last()?;
    let before = bare[..bare.len() - end.len_utf8()].trim_end();
    // Alone on its line, as in Git Bash and many themes. "#" and ">" alone begin other things
    // too: a comment or a heading, a quotation.
    if before.is_empty() {
        return matches!(end, '$' | '%' | '❯' | '➜' | 'λ').then_some((start, Shell::Posix));
    }
    // "45% done", "Price in $ 5", "dev=# " (psql).
    if before.ends_with(|c: char| c.is_ascii_digit() && end == '%') || before.ends_with(['=', '-', '>', '.']) {
        return None;
    }
    let names_a_place = before.contains(['@', '/', '~', '\\']);
    let names_a_shell = ["bash", "zsh", "sh", "fish", "dash", "ksh"]
        .iter()
        .any(|s| before == *s || before.strip_prefix(s).is_some_and(|rest| rest.starts_with('-')));
    // Read as one word or a few ("(venv) user@host:~/code", "user@host ~/code (main)"), not a
    // sentence of output.
    let words = before.split_whitespace().count();
    ((names_a_place || names_a_shell) && words <= 6 && !before.contains("://")).then_some((start, Shell::Posix))
}

/// The parts of a command that get a color, in order.
pub fn spans(command: &str, shell: Shell) -> Vec<Span> {
    let chars: Vec<char> = command.chars().take(MAX_CHARS + 1).collect();
    if chars.len() > MAX_CHARS {
        return Vec::new();
    }
    let mut lexer = Lexer { chars: &chars, shell, spans: Vec::new(), command_next: true };
    lexer.run();
    lexer.spans
}

struct Lexer<'a> {
    chars: &'a [char],
    shell: Shell,
    spans: Vec<Span>,
    /// The next word is a command's name.
    command_next: bool,
}

impl Lexer<'_> {
    fn add(&mut self, start: usize, end: usize, part: Part) {
        if start < end {
            self.spans.push(Span { start, end, part });
        }
    }

    fn at(&self, i: usize) -> char {
        self.chars.get(i).copied().unwrap_or('\0')
    }

    fn run(&mut self) {
        let mut i = 0;
        while i < self.chars.len() {
            let c = self.chars[i];
            if c.is_whitespace() {
                i += 1;
            } else if c == '#' && self.shell != Shell::Cmd {
                // At the start of a word only, where the loop is now.
                self.add(i, self.chars.len(), Part::Comment);
                return;
            } else if let Some(n) = self.operator(i) {
                self.add(i, i + n, Part::Operator);
                // A redirection's file isn't a command, nor is an assignment's value.
                let c0 = self.chars[i];
                let redirects = self.chars[i..i + n].iter().any(|c| matches!(c, '<' | '>'));
                if redirects {
                    i += n;
                    while self.at(i) == ' ' {
                        i += 1;
                    }
                    if i < self.chars.len() && self.operator(i).is_none() {
                        i = self.word(i, false);
                    }
                    continue;
                }
                if c0 != ')' {
                    self.command_next = true;
                }
                i += n;
            } else {
                let named = std::mem::take(&mut self.command_next);
                i = self.word(i, named);
            }
        }
    }

    /// The length of the operator at `i`, if one is there.
    fn operator(&self, i: usize) -> Option<usize> {
        let (c, next) = (self.at(i), self.at(i + 1));
        match (self.shell, c) {
            (Shell::Cmd, ';') => None,
            (_, '&' | '|' | '>' | '<') => {
                let mut n = 1;
                while n < 3 && matches!(self.at(i + n), '&' | '|' | '>' | '<') {
                    n += 1;
                }
                // "2>&1": the 1 belongs to it.
                if matches!(c, '>' | '<') && self.at(i + n - 1) == '&' && self.at(i + n).is_ascii_digit() {
                    n += 1;
                }
                Some(n)
            }
            // "2>": a stream's number, at the start of a word.
            (_, '0'..='9') if next == '>' || next == '<' => Some(self.operator(i + 1)? + 1),
            (_, ';' | '(' | ')') => Some(1),
            _ => None,
        }
    }

    /// Whether `c` ends a word when it isn't quoted.
    fn ends_word(&self, c: char) -> bool {
        c.is_whitespace()
            || matches!(c, '&' | '|' | '<' | '>' | '(' | ')')
            || (c == ';' && self.shell != Shell::Cmd)
            || (c == '\0')
    }

    /// Reads the word at `start`, colors it and the strings and variables in it, and returns
    /// where it ends.
    fn word(&mut self, start: usize, named: bool) -> usize {
        let mut i = start;
        let mut inner: Vec<Span> = Vec::new();
        let mut plain = true;
        while i < self.chars.len() && !self.ends_word(self.chars[i]) {
            let c = self.chars[i];
            let quotes = c == '"' || (c == '\'' && self.shell != Shell::Cmd);
            let escape = match self.shell {
                Shell::PowerShell => '`',
                Shell::Cmd => '^',
                Shell::Posix => '\\',
            };
            if c == escape {
                i = (i + 2).min(self.chars.len());
            } else if quotes {
                plain = false;
                i = self.quoted(i, &mut inner);
            } else if let Some(end) = self.variable(i) {
                plain = false;
                inner.push(Span { start: i, end, part: Part::Variable });
                i = end;
            } else {
                i += 1;
            }
        }
        // Always forward, whatever the line holds.
        let end = i.max(start + 1);
        let text: String = self.chars[start..end].iter().collect();
        let lower = text.to_lowercase();
        let words = match self.shell {
            Shell::PowerShell => POWERSHELL_WORDS,
            Shell::Cmd => CMD_WORDS,
            Shell::Posix => POSIX_WORDS,
        };
        let is_word = if self.shell == Shell::Posix { text.as_str() } else { lower.as_str() };
        let assigns = self.shell == Shell::Posix && named && assigned_name(&text).is_some();
        let part = if assigns {
            // "NAME=value command": the name, and the command is still to come.
            self.command_next = true;
            let n = assigned_name(&text).unwrap_or(0);
            self.add(start, start + n, Part::Variable);
            self.add(start + n, start + n + 1, Part::Operator);
            None
        } else if named && words.contains(&is_word) {
            // What follows "then", "do" and the like is a command; "for" and "case" name something.
            self.command_next = !matches!(is_word, "for" | "foreach" | "case" | "in" | "function" | "select" | "rem");
            if self.shell == Shell::Cmd && is_word == "rem" {
                self.add(start, self.chars.len(), Part::Comment);
                return self.chars.len();
            }
            Some(Part::Keyword)
        } else if named && plain && !text.starts_with('-') {
            self.command_next = RUNNERS.contains(&lower.as_str());
            Some(Part::Command)
        } else if plain && matches!(is_word, "in" | "do" | "then") && words.contains(&is_word) {
            self.command_next = is_word != "in";
            Some(Part::Keyword)
        } else if text.starts_with('-') && text.len() > 1 || (self.shell == Shell::Cmd && is_switch(&text)) {
            // An option after a runner ("sudo -u me"): its command is still to come.
            Some(Part::Option)
        } else if plain && is_number(&text) {
            Some(Part::Number)
        } else {
            None
        };
        if named && text.starts_with('-') && text.len() > 1 {
            self.command_next = true;
        }
        // Around the strings and variables in it.
        let mut from = start;
        for s in inner {
            if let (Some(part), true) = (part, from >= start) {
                self.add(from, s.start, part);
            }
            self.add(s.start, s.end, s.part);
            from = s.end;
        }
        if let Some(part) = part {
            self.add(from, end, part);
        }
        end
    }

    /// Where the quoted text at `i` ends, with its pieces: the string, and the variables in it
    /// where this kind of quote reads them.
    fn quoted(&self, i: usize, out: &mut Vec<Span>) -> usize {
        let quote = self.chars[i];
        let reads = quote == '"';
        let mut from = i;
        let mut at = i + 1;
        while at < self.chars.len() {
            let c = self.chars[at];
            let escaped = reads
                && match self.shell {
                    Shell::PowerShell => c == '`',
                    Shell::Posix => c == '\\',
                    Shell::Cmd => false,
                };
            if escaped {
                at += 2;
            } else if c == quote {
                at += 1;
                break;
            } else if reads && let Some(end) = self.variable(at) {
                if from < at {
                    out.push(Span { start: from, end: at, part: Part::Text });
                }
                out.push(Span { start: at, end, part: Part::Variable });
                (at, from) = (end, end);
            } else {
                at += 1;
            }
        }
        let end = at.min(self.chars.len());
        if from < end {
            out.push(Span { start: from, end, part: Part::Text });
        }
        end
    }

    /// Where the variable at `i` ends, if one is there.
    fn variable(&self, i: usize) -> Option<usize> {
        let name = |from: usize, also: fn(char) -> bool| {
            let mut end = from;
            while end < self.chars.len() && (self.chars[end].is_alphanumeric() || also(self.chars[end])) {
                end += 1;
            }
            (end > from).then_some(end)
        };
        if self.shell == Shell::Cmd {
            let close = match self.at(i) {
                '%' => '%',
                '!' => '!',
                _ => return None,
            };
            let end = name(i + 1, |c| matches!(c, '_' | '(' | ')' | '~' | ':' | '=' | ',' | '-'))?;
            return (self.at(end) == close).then_some(end + 1);
        }
        if self.at(i) != '$' {
            return None;
        }
        if self.at(i + 1) == '{' {
            let close = self.chars[i..].iter().position(|&c| c == '}')?;
            return Some(i + close + 1);
        }
        let colon = self.shell == Shell::PowerShell;
        if let Some(mut end) = name(i + 1, |c| c == '_') {
            // "$env:PATH".
            if colon
                && self.at(end) == ':'
                && let Some(more) = name(end + 1, |c| c == '_')
            {
                end = more;
            }
            return Some(end);
        }
        matches!(self.at(i + 1), '?' | '!' | '@' | '*' | '#' | '$' | '^' | '-').then_some(i + 2)
    }
}

/// The name's length in "NAME=value".
fn assigned_name(text: &str) -> Option<usize> {
    let (name, _) = text.split_once('=')?;
    let mut chars = name.chars();
    let first = chars.next()?;
    ((first.is_ascii_alphabetic() || first == '_') && chars.all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .then_some(name.len())
}

/// cmd's "/s", "/q:x": not a path, whose slashes come again.
fn is_switch(text: &str) -> bool {
    text.strip_prefix('/').is_some_and(|rest| !rest.is_empty() && rest.len() <= 12 && !rest.contains(['/', '.']))
}

fn is_number(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit())
        && text.chars().all(|c| c.is_ascii_digit() || c == '.')
        && text.matches('.').count() <= 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(command: &str, shell: Shell) -> Vec<(String, Part)> {
        let chars: Vec<char> = command.chars().collect();
        let found = spans(command, shell);
        // In order, inside the line, never over one another.
        let mut last = 0;
        for s in &found {
            assert!(s.start >= last && s.start < s.end && s.end <= chars.len(), "{command}: {found:?}");
            last = s.end;
        }
        found.iter().map(|s| (chars[s.start..s.end].iter().collect(), s.part)).collect()
    }

    fn check(command: &str, shell: Shell, want: &[(&str, Part)]) {
        let want: Vec<(String, Part)> = want.iter().map(|&(t, p)| (t.to_owned(), p)).collect();
        assert_eq!(read(command, shell), want, "{command}");
    }

    use Part::*;

    #[test]
    fn posix() {
        check(
            "git commit -m \"a $USER b\" && ls",
            Shell::Posix,
            &[
                ("git", Command),
                ("-m", Option),
                ("\"a ", Text),
                ("$USER", Variable),
                (" b\"", Text),
                ("&&", Operator),
                ("ls", Command),
            ],
        );
        check(
            "FOO=1 sudo -E make -j8 2>&1 | tee out.txt # log",
            Shell::Posix,
            &[
                ("FOO", Variable),
                ("=", Operator),
                ("sudo", Command),
                ("-E", Option),
                ("make", Command),
                ("-j8", Option),
                ("2>&1", Operator),
                ("|", Operator),
                ("tee", Command),
                ("# log", Comment),
            ],
        );
        check(
            "for f in *.c; do echo '$f' ${f}; done",
            Shell::Posix,
            &[
                ("for", Keyword),
                ("in", Keyword),
                (";", Operator),
                ("do", Keyword),
                ("echo", Command),
                ("'$f'", Text),
                ("${f}", Variable),
                (";", Operator),
                ("done", Keyword),
            ],
        );
        check("sleep 5 > a#b.txt", Shell::Posix, &[("sleep", Command), ("5", Number), (">", Operator)]);
        check("\"my prog\" x", Shell::Posix, &[("\"my prog\"", Text)]);
        check("X=\"a b\" run", Shell::Posix, &[("X", Variable), ("=", Operator), ("\"a b\"", Text), ("run", Command)]);
    }

    #[test]
    fn powershell_and_cmd() {
        check(
            "Get-ChildItem -Path $env:TEMP | Where-Object Name",
            Shell::PowerShell,
            &[
                ("Get-ChildItem", Command),
                ("-Path", Option),
                ("$env:TEMP", Variable),
                ("|", Operator),
                ("Where-Object", Command),
            ],
        );
        check(
            "dir /s %USERPROFILE%\\x & del \"a b\"",
            Shell::Cmd,
            &[
                ("dir", Command),
                ("/s", Option),
                ("%USERPROFILE%", Variable),
                ("&", Operator),
                ("del", Command),
                ("\"a b\"", Text),
            ],
        );
        check("rem a note", Shell::Cmd, &[("rem a note", Comment)]);
    }

    #[test]
    fn odd_lines_never_break() {
        for shell in [Shell::PowerShell, Shell::Cmd, Shell::Posix] {
            for line in [
                "",
                "   ",
                "\"",
                "'",
                "$",
                "${",
                "$(",
                "\\",
                "^",
                "`",
                "a\\",
                "\"\\",
                "%",
                "%a",
                "!x!",
                "|||||",
                "2>",
                ">",
                "2>&",
                "=",
                "A=",
                "A=$",
                "é=\"ñ $ã\" 🙂 -",
                "((((",
                "echo \"$(ls",
                "#",
                ";;;",
                "for",
                "in in do",
            ] {
                read(line, shell);
            }
            assert!(spans(&"x ".repeat(MAX_CHARS), shell).is_empty());
        }
    }

    #[test]
    fn only_a_shells_prompt() {
        let at = |line: &str| command_at(line).map(|(n, s)| (line.chars().skip(n).collect::<String>(), s));
        assert_eq!(at("PS C:\\a> ls"), Some(("ls".into(), Shell::PowerShell)));
        assert_eq!(at("C:\\a b>dir"), Some(("dir".into(), Shell::Cmd)));
        assert_eq!(at("$ git status"), Some(("git status".into(), Shell::Posix)));
        assert_eq!(at("me@host:~/code$ ls é"), Some(("ls é".into(), Shell::Posix)));
        assert_eq!(at("bash-5.1$ ls"), Some(("ls".into(), Shell::Posix)));
        assert_eq!(at("(venv) me@host ~/c % ls"), Some(("ls".into(), Shell::Posix)));
        assert_eq!(at("❯ ls"), Some(("ls".into(), Shell::Posix)));
        for no in [
            ">>> print(1)",
            "mysql> select 1",
            "sqlite> .tables",
            "dev=# select 1",
            "45% done",
            "Downloading /a/b 45% done",
            "# A heading",
            "> quoted",
            "Costs in $ 5",
            "plain output",
            "In [1]: x",
        ] {
            assert_eq!(at(no), None, "{no}");
        }
    }
}
