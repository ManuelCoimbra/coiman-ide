//! Reads a shell script (sh, bash) into its commands, far enough to say what they delete or
//! overwrite. It runs nothing and never fails: what it can't read, it passes over.

/// A piece of a word.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text {
        text: String,
        quoted: bool,
    },
    /// `$name` or `${name<rest>}`.
    Var {
        name: String,
        rest: String,
        quoted: bool,
    },
    /// `$(…)`, `` `…` `` or `$((…))`; `text` is the first word of what runs.
    Sub {
        text: String,
        quoted: bool,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Word {
    pub parts: Vec<Part>,
    pub start: usize,
    pub end: usize,
}

impl Word {
    /// Its text, when nothing in it has to be worked out.
    pub fn literal(&self) -> Option<String> {
        let mut out = String::new();
        for p in &self.parts {
            match p {
                Part::Text { text, .. } => out.push_str(text),
                _ => return None,
            }
        }
        Some(out)
    }

    pub fn vars(&self) -> impl Iterator<Item = &str> {
        self.parts.iter().filter_map(|p| match p {
            Part::Var { name, .. } => Some(name.as_str()),
            _ => None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Redirect {
    pub op: String,
    pub to: Word,
}

/// What joins a command to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Join {
    #[default]
    End,
    And,
    Or,
    Pipe,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cmd {
    /// `name=value` before the command's name.
    pub sets: Vec<(String, Word)>,
    pub words: Vec<Word>,
    pub redirects: Vec<Redirect>,
    pub join: Join,
    /// The condition of an `if`, `while` or `until`, or after `!`.
    pub condition: bool,
    /// The commands joined by `|` share a number.
    pub pipeline: usize,
    /// 0 outside `(…)` and `$(…)`.
    pub depth: usize,
    /// `for name in …`: the words are what `name` becomes.
    pub loop_var: Option<String>,
}

impl Cmd {
    pub fn name(&self) -> Option<String> {
        self.words.first().and_then(Word::literal)
    }
    pub fn start(&self) -> usize {
        let set = self.sets.first().map(|s| s.1.start);
        let word = self.words.first().map(|w| w.start);
        let to = self.redirects.first().map(|r| r.to.start);
        [set, word, to].into_iter().flatten().min().unwrap_or(0)
    }
    pub fn end(&self) -> usize {
        let word = self.words.last().map(|w| w.end);
        let to = self.redirects.last().map(|r| r.to.end);
        let set = self.sets.last().map(|s| s.1.end);
        [set, word, to].into_iter().flatten().max().unwrap_or(0)
    }
    fn is_empty(&self) -> bool {
        self.sets.is_empty() && self.words.is_empty() && self.redirects.is_empty()
    }
}

/// Something of bash's that a plain `sh` may not know.
#[derive(Clone, Debug, PartialEq)]
pub struct Bashism {
    pub start: usize,
    pub end: usize,
    pub what: &'static str,
}

#[derive(Clone, Debug, Default)]
pub struct Script {
    pub cmds: Vec<Cmd>,
    pub bashisms: Vec<Bashism>,
}

struct Reader<'a> {
    c: &'a [char],
    at: usize,
    out: Script,
    heredocs: Vec<(String, bool)>,
    pipelines: usize,
    nested: usize,
}

/// Places count characters from the start of `text`.
pub fn read(text: &[char]) -> Script {
    let mut r = Reader { c: text, at: 0, out: Script::default(), heredocs: Vec::new(), pipelines: 0, nested: 0 };
    while r.at < r.c.len() {
        r.commands(None, 0);
        // A `)` that opens nothing: pass over it.
        r.at += 1;
    }
    r.out.cmds.sort_by_key(Cmd::start);
    r.out
}

pub fn is_name(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with(|c: char| c.is_ascii_digit())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

impl Reader<'_> {
    fn peek(&self, n: usize) -> char {
        self.c.get(self.at + n).copied().unwrap_or('\0')
    }

    fn looking_at(&self, s: &str) -> bool {
        s.chars().enumerate().all(|(i, c)| self.peek(i) == c)
    }

    fn bash(&mut self, start: usize, end: usize, what: &'static str) {
        self.out.bashisms.push(Bashism { start, end, what });
    }

    fn finish(&mut self, cmd: &mut Cmd, join: Join, depth: usize) {
        let mut done = std::mem::take(cmd);
        let piped = join == Join::Pipe;
        done.pipeline = self.pipelines;
        if !piped {
            self.pipelines += 1;
        }
        if done.is_empty() {
            return;
        }
        done.join = join;
        done.depth = depth;
        self.out.cmds.push(done);
    }

    /// Commands up to `stop` (passed over) or the end.
    fn commands(&mut self, stop: Option<char>, depth: usize) {
        // Deeper than any real script: what is left is passed over, not read.
        if self.nested > 60 {
            self.at = self.c.len();
            return;
        }
        self.nested += 1;
        self.read_commands(stop, depth);
        self.nested -= 1;
    }

    fn read_commands(&mut self, stop: Option<char>, depth: usize) {
        let mut cmd = Cmd::default();
        let (mut cases, mut parens, mut in_test) = (0usize, 0usize, false);
        // Between `case x in` or `;;` and the `)` that ends the patterns.
        let mut patterns = false;
        while self.at < self.c.len() {
            let c = self.peek(0);
            if patterns && !c.is_whitespace() && c != '#' {
                patterns = false;
                if !self.looking_at("esac") {
                    self.patterns();
                    continue;
                }
            }
            if Some(c) == stop && !(c == ')' && parens > 0) {
                self.at += 1;
                break;
            }
            match c {
                ' ' | '\t' | '\r' => self.at += 1,
                '\\' if self.peek(1) == '\n' => self.at += 2,
                '\\' if self.looking_at("\\\r\n") => self.at += 3,
                '#' => {
                    while self.at < self.c.len() && self.peek(0) != '\n' {
                        self.at += 1;
                    }
                }
                '\n' => {
                    self.at += 1;
                    if !in_test {
                        self.finish(&mut cmd, Join::End, depth + parens);
                    }
                    self.skip_heredocs();
                }
                '&' | '|' | '(' | ')' | '<' | '>' if in_test => {
                    // Inside `[[ … ]]` these compare or join.
                    self.at += 1;
                }
                ';' => {
                    self.at += 1;
                    if matches!(self.peek(0), ';' | '&') {
                        patterns = cases > 0;
                        while matches!(self.peek(0), ';' | '&') {
                            self.at += 1;
                        }
                    }
                    self.finish(&mut cmd, Join::End, depth + parens);
                }
                '&' if self.looking_at("&&") => {
                    self.at += 2;
                    self.finish(&mut cmd, Join::And, depth + parens);
                }
                '&' if self.peek(1) == '>' => {
                    let start = self.at;
                    let op = if self.peek(2) == '>' { "&>>" } else { "&>" };
                    self.at += op.len();
                    self.bash(
                        start,
                        self.at,
                        "&> sends both outputs only in bash; sh runs the command in the background",
                    );
                    self.redirect(&mut cmd, if op == "&>" { ">" } else { ">>" });
                }
                '&' => {
                    self.at += 1;
                    self.finish(&mut cmd, Join::End, depth + parens);
                }
                '|' if self.looking_at("||") => {
                    self.at += 2;
                    self.finish(&mut cmd, Join::Or, depth + parens);
                }
                '|' => {
                    self.at += 1;
                    if self.peek(0) == '&' {
                        self.bash(self.at - 1, self.at + 1, "|& is bash's: write 2>&1 |");
                        self.at += 1;
                    }
                    self.finish(&mut cmd, Join::Pipe, depth + parens);
                }
                '(' if cmd.is_empty() && self.peek(1) == '(' => {
                    let start = self.at;
                    self.at += 2;
                    self.arithmetic();
                    self.bash(start, self.at, "((…)) is bash's: write [ … ] or $((…))");
                }
                '(' if cmd.is_empty() => {
                    self.at += 1;
                    parens += 1;
                }
                // `name()`: a function starts.
                '(' => {
                    self.at += 1;
                    while matches!(self.peek(0), ' ' | ')') {
                        self.at += 1;
                    }
                    cmd = Cmd::default();
                }
                ')' => {
                    self.at += 1;
                    if parens > 0 {
                        self.finish(&mut cmd, Join::End, depth + parens);
                        parens -= 1;
                    } else if stop.is_none() && depth == 0 {
                        self.finish(&mut cmd, Join::End, depth);
                    }
                }
                '<' | '>' if self.peek(1) == '(' => {
                    patterns = self.word_into(&mut cmd, depth, &mut in_test, &mut cases)
                }
                '<' | '>' => {
                    let op = self.operator();
                    self.redirect(&mut cmd, &op);
                }
                _ => patterns = self.word_into(&mut cmd, depth, &mut in_test, &mut cases),
            }
        }
        self.finish(&mut cmd, Join::End, depth + parens);
    }

    /// Past `a | "b c")`.
    fn patterns(&mut self) {
        if self.peek(0) == '(' {
            self.at += 1;
        }
        while self.at < self.c.len() && self.peek(0) != ')' {
            match self.peek(0) {
                q @ ('"' | '\'') => {
                    self.at += 1;
                    while self.at < self.c.len() && self.peek(0) != q {
                        self.at += 1;
                    }
                }
                '\\' => self.at += 1,
                _ => {}
            }
            self.at += 1;
        }
        self.at = (self.at + 1).min(self.c.len());
    }

    /// Reads a word and puts it where it belongs in the command. True after `case x in`.
    fn word_into(&mut self, cmd: &mut Cmd, depth: usize, in_test: &mut bool, cases: &mut usize) -> bool {
        // `2>`: the number is the redirection's.
        let mut digits = 0;
        while self.peek(digits).is_ascii_digit() {
            digits += 1;
        }
        if digits > 0 && matches!(self.peek(digits), '<' | '>') && self.peek(digits + 1) != '(' {
            self.at += digits;
            return false;
        }
        let before = self.at;
        let word = self.word(depth, *in_test);
        if self.at == before {
            self.at += 1;
            return false;
        }
        let literal = word.literal();
        let plain = match &word.parts[..] {
            [Part::Text { text, quoted: false }] => text.as_str(),
            _ => "",
        };
        if *in_test {
            if plain == "]]" {
                *in_test = false;
            }
            cmd.words.push(word);
            return false;
        }
        if cmd.words.is_empty() && cmd.redirects.is_empty() {
            match plain {
                "if" | "elif" | "while" | "until" | "!" => {
                    cmd.condition = true;
                    return false;
                }
                "then" | "else" | "do" | "{" | "}" | "fi" | "done" | "time" => return false,
                "esac" => {
                    *cases = cases.saturating_sub(1);
                    return false;
                }
                "case" => *cases += 1,
                "function" => {
                    self.bash(word.start, word.end, "function is bash's: write name() { … }");
                    while matches!(self.peek(0), ' ' | '\t') {
                        self.at += 1;
                    }
                    self.word(depth, false);
                    return false;
                }
                "[[" => {
                    self.bash(word.start, word.end, "[[ … ]] is bash's: write [ … ]");
                    *in_test = true;
                }
                _ => {}
            }
            if let Some((name, value)) = assignment(&word) {
                cmd.sets.push((name, value));
                return false;
            }
        }
        // `for x in …` and `case x in`.
        if cmd.words.len() == 2 && literal.as_deref() == Some("in") {
            match cmd.name().as_deref() {
                Some("for" | "select") => {
                    cmd.loop_var = cmd.words[1].literal();
                    cmd.words.clear();
                    // Its words are values, not a command.
                    cmd.words.push(Word {
                        parts: vec![Part::Text { text: "for".into(), quoted: false }],
                        start: word.start,
                        end: word.end,
                    });
                    return false;
                }
                Some("case") => {
                    *cmd = Cmd::default();
                    return true;
                }
                _ => {}
            }
        }
        cmd.words.push(word);
        false
    }

    fn operator(&mut self) -> String {
        for op in ["<<<", "<<-", "<<", "<&", "<>", ">>", ">&", ">|", "<", ">"] {
            if self.looking_at(op) {
                if op == "<<<" {
                    self.bash(self.at, self.at + 3, "<<< is bash's: write printf '%s\\n' … |");
                }
                self.at += op.len();
                return op.to_owned();
            }
        }
        self.at += 1;
        String::new()
    }

    fn redirect(&mut self, cmd: &mut Cmd, op: &str) {
        while matches!(self.peek(0), ' ' | '\t') {
            self.at += 1;
        }
        let to = self.word(0, false);
        if op == "<<" || op == "<<-" {
            if let Some(end) = to.literal() {
                self.heredocs.push((end, op == "<<-"));
            }
            return;
        }
        if to.end > to.start {
            cmd.redirects.push(Redirect { op: op.to_owned(), to });
        }
    }

    /// Past the texts of `<<END`, which start after the line.
    fn skip_heredocs(&mut self) {
        for (end, tabs) in std::mem::take(&mut self.heredocs) {
            while self.at < self.c.len() {
                let from = self.at;
                while self.at < self.c.len() && self.peek(0) != '\n' {
                    self.at += 1;
                }
                let line: String = self.c[from..self.at].iter().collect();
                self.at += 1;
                let line = line.trim_end_matches('\r');
                if (if tabs { line.trim_start_matches('\t') } else { line }) == end {
                    break;
                }
            }
            self.at = self.at.min(self.c.len());
        }
    }

    /// Past `… ))`.
    fn arithmetic(&mut self) {
        let mut open = 0usize;
        while self.at < self.c.len() {
            match self.peek(0) {
                '(' => open += 1,
                ')' if open == 0 => {
                    self.at += if self.peek(1) == ')' { 2 } else { 1 };
                    return;
                }
                ')' => open -= 1,
                _ => {}
            }
            self.at += 1;
        }
    }

    fn word(&mut self, depth: usize, in_test: bool) -> Word {
        let start = self.at;
        let mut parts: Vec<Part> = Vec::new();
        let mut text = String::new();
        let flush = |text: &mut String, parts: &mut Vec<Part>, quoted: bool| {
            if !text.is_empty() {
                parts.push(Part::Text { text: std::mem::take(text), quoted });
            }
        };
        while self.at < self.c.len() {
            let c = self.peek(0);
            match c {
                ' ' | '\t' | '\n' | '\r' | ';' | '&' | '|' | ')' => break,
                '<' | '>' if self.peek(1) == '(' && text.is_empty() && parts.is_empty() && !in_test => {
                    self.bash(self.at, self.at + 2, "<(…) is bash's: write to a temporary file or a pipe");
                    self.at += 2;
                    self.commands(Some(')'), depth + 1);
                    parts.push(Part::Sub { text: "<(".into(), quoted: true });
                }
                '<' | '>' => break,
                '(' => {
                    // `name=(a b)`: an array.
                    if text.ends_with('=') && parts.is_empty() {
                        self.bash(start, self.at + 1, "arrays are bash's: sh has none but \"$@\"");
                        self.at += 1;
                        while self.at < self.c.len() && self.peek(0) != ')' {
                            let before = self.at;
                            match self.peek(0) {
                                ' ' | '\t' | '\n' | '\r' => self.at += 1,
                                '#' => {
                                    while self.at < self.c.len() && self.peek(0) != '\n' {
                                        self.at += 1;
                                    }
                                }
                                _ => {
                                    let w = self.word(depth, false);
                                    flush(&mut text, &mut parts, false);
                                    parts.extend(w.parts);
                                }
                            }
                            if self.at == before {
                                self.at += 1;
                            }
                        }
                        self.at += 1;
                    } else if in_test {
                        // A group, or part of a pattern.
                        self.at += 1;
                    } else {
                        break;
                    }
                }
                '\\' => {
                    self.at += 1;
                    if self.peek(0) == '\n' {
                        self.at += 1;
                    } else if self.at < self.c.len() {
                        flush(&mut text, &mut parts, false);
                        parts.push(Part::Text { text: self.peek(0).to_string(), quoted: true });
                        self.at += 1;
                    }
                }
                '\'' => {
                    flush(&mut text, &mut parts, false);
                    self.at += 1;
                    let from = self.at;
                    while self.at < self.c.len() && self.peek(0) != '\'' {
                        self.at += 1;
                    }
                    parts.push(Part::Text { text: self.c[from..self.at].iter().collect(), quoted: true });
                    self.at += 1;
                }
                '$' if self.peek(1) == '\'' => {
                    flush(&mut text, &mut parts, false);
                    let from = self.at;
                    self.at += 2;
                    while self.at < self.c.len() && self.peek(0) != '\'' {
                        self.at += if self.peek(0) == '\\' { 2 } else { 1 };
                    }
                    self.at = (self.at + 1).min(self.c.len());
                    self.bash(from, self.at, "$'…' is bash's: write \"$(printf '…')\"");
                    parts.push(Part::Text { text: "\u{1}".into(), quoted: true });
                }
                '"' => {
                    flush(&mut text, &mut parts, false);
                    self.at += 1;
                    let had = parts.len();
                    while self.at < self.c.len() && self.peek(0) != '"' {
                        match self.peek(0) {
                            '\\' => {
                                let next = self.peek(1);
                                if !matches!(next, '$' | '`' | '"' | '\\' | '\n') {
                                    text.push('\\');
                                }
                                if next != '\n' && next != '\0' {
                                    text.push(next);
                                }
                                self.at += 2;
                            }
                            '$' | '`' => match self.expansion(depth, true) {
                                Some(p) => {
                                    flush(&mut text, &mut parts, true);
                                    parts.push(p);
                                }
                                None => {
                                    text.push(self.peek(0));
                                    self.at += 1;
                                }
                            },
                            c => {
                                text.push(c);
                                self.at += 1;
                            }
                        }
                    }
                    self.at = (self.at + 1).min(self.c.len());
                    flush(&mut text, &mut parts, true);
                    if parts.len() == had {
                        parts.push(Part::Text { text: String::new(), quoted: true });
                    }
                }
                '$' | '`' => match self.expansion(depth, false) {
                    Some(p) => {
                        flush(&mut text, &mut parts, false);
                        parts.push(p);
                    }
                    None => {
                        text.push(c);
                        self.at += 1;
                    }
                },
                c => {
                    text.push(c);
                    self.at += 1;
                }
            }
            self.at = self.at.min(self.c.len());
        }
        flush(&mut text, &mut parts, false);
        Word { parts, start, end: self.at.min(self.c.len()) }
    }

    /// `$…` or `` `…` ``; none when the `$` is only a `$`.
    fn expansion(&mut self, depth: usize, quoted: bool) -> Option<Part> {
        let start = self.at;
        if self.peek(0) == '`' {
            self.at += 1;
            let first = self.first_word('`');
            self.commands(Some('`'), depth + 1);
            return Some(Part::Sub { text: first, quoted });
        }
        match self.peek(1) {
            '(' if self.peek(2) == '(' => {
                self.at += 3;
                self.arithmetic();
                Some(Part::Sub { text: "((".into(), quoted })
            }
            '(' => {
                self.at += 2;
                let first = self.first_word(')');
                self.commands(Some(')'), depth + 1);
                Some(Part::Sub { text: first, quoted })
            }
            '{' => {
                self.at += 2;
                let from = self.at;
                let mut open = 0usize;
                while self.at < self.c.len() {
                    match self.peek(0) {
                        '\\' => self.at += 1,
                        '\'' if !quoted => {
                            self.at += 1;
                            while self.at < self.c.len() && self.peek(0) != '\'' {
                                self.at += 1;
                            }
                        }
                        '{' => open += 1,
                        '}' if open == 0 => break,
                        '}' => open -= 1,
                        _ => {}
                    }
                    self.at += 1;
                }
                self.at = self.at.min(self.c.len());
                let inner: String = self.c[from..self.at].iter().collect();
                self.at = (self.at + 1).min(self.c.len());
                // `${#x}` is a length, `${!x}` another variable's value.
                let (inner, kind) = match inner.strip_prefix('#').filter(|r| !r.is_empty()) {
                    Some(r) => (r.to_owned(), '#'),
                    None => match inner.strip_prefix('!') {
                        Some(r) => (r.to_owned(), '!'),
                        None => (inner, ' '),
                    },
                };
                let named = inner.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').count().max(1);
                let name: String = inner.chars().take(named).collect();
                let rest: String = inner.chars().skip(named).collect();
                let what = match rest.as_str() {
                    _ if kind == '!' => Some("${!name} is bash's: sh can't follow a name"),
                    r if r.starts_with('[') => Some("arrays are bash's: sh has none but \"$@\""),
                    r if r.starts_with('/') => Some("${name/a/b} is bash's: use sed"),
                    r if r.starts_with('^') || r.starts_with(',') => Some("${name^^} and ${name,,} are bash's: use tr"),
                    r if r.starts_with(':') && !r[1..].starts_with(['-', '=', '?', '+']) => {
                        Some("${name:1:2} is bash's: use cut or ${name#…}")
                    }
                    _ => None,
                };
                if let Some(what) = what {
                    self.bash(start, self.at, what);
                }
                if kind == '#' {
                    return Some(Part::Sub { text: "((".into(), quoted });
                }
                Some(Part::Var { name, rest, quoted })
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                self.at += 1;
                let from = self.at;
                while self.peek(0).is_ascii_alphanumeric() || self.peek(0) == '_' {
                    self.at += 1;
                }
                Some(Part::Var { name: self.c[from..self.at].iter().collect(), rest: String::new(), quoted })
            }
            c if c.is_ascii_digit() || matches!(c, '@' | '*' | '#' | '?' | '$' | '!' | '-') => {
                self.at += 2;
                Some(Part::Var { name: c.to_string(), rest: String::new(), quoted })
            }
            _ => None,
        }
    }

    fn first_word(&self, stop: char) -> String {
        self.c[self.at..]
            .iter()
            .skip_while(|c| c.is_whitespace())
            .take_while(|c| !c.is_whitespace() && **c != stop && **c != ';' && **c != '|')
            .collect()
    }
}

/// `name=value` and `name+=value`.
pub fn assignment(word: &Word) -> Option<(String, Word)> {
    let Part::Text { text, quoted: false } = word.parts.first()? else { return None };
    let (name, rest) = text.split_once('=')?;
    let name = name.strip_suffix('+').unwrap_or(name);
    if !is_name(name) {
        return None;
    }
    let mut value = word.clone();
    if rest.is_empty() {
        value.parts.remove(0);
    } else {
        value.parts[0] = Part::Text { text: rest.to_owned(), quoted: false };
    }
    Some((name.to_owned(), value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmds(text: &str) -> Vec<String> {
        let c: Vec<char> = text.chars().collect();
        read(&c).cmds.iter().map(|x| c[x.start()..x.end()].iter().collect()).collect()
    }

    #[test]
    fn commands_are_split() {
        assert_eq!(cmds("a b; c && d || e | f &\ng"), ["a b", "c", "d", "e", "f", "g"]);
        assert_eq!(cmds("if [ -f x ]; then rm x; else\n echo 'a;b' # rm y\nfi"), ["[ -f x ]", "rm x", "echo 'a;b'"]);
        assert_eq!(cmds("cat <<END > f\nrm -rf /\nEND\nls"), ["cat <<END > f", "ls"]);
        assert_eq!(cmds("f() {\n  rm a\n}\nf"), ["rm a", "f"]);
        assert_eq!(cmds("(cd x; rm y)\nz"), ["cd x", "rm y", "z"]);
        assert_eq!(cmds("rm \\\n  a"), ["rm \\\n  a"]);
        assert_eq!(cmds("[[ $a == b && -f c ]] && rm d"), ["[[ $a == b && -f c ]]", "rm d"]);
    }

    #[test]
    fn a_case_and_what_is_inside_substitutions() {
        assert_eq!(cmds("case $1 in\n a|b) rm x ;;\n *) ls ;;\nesac\nrm y"), ["rm x", "ls", "rm y"]);
        assert_eq!(
            cmds("x=$(case a in a) pwd;; esac; ls)\nrm z"),
            ["x=$(case a in a) pwd;; esac; ls)", "pwd", "ls", "rm z"]
        );
        let c: Vec<char> = "x=$(cd \"$(dirname \"$0\")\" && pwd)".chars().collect();
        let s = read(&c);
        assert_eq!(s.cmds.iter().filter_map(Cmd::name).collect::<Vec<_>>(), ["cd", "dirname", "pwd"]);
        assert_eq!(s.cmds[0].sets[0].0, "x");
    }

    #[test]
    fn words_keep_their_parts() {
        let c: Vec<char> = "rm -rf \"${A:-x}/b\"/*".chars().collect();
        let w = &read(&c).cmds[0].words[2];
        assert_eq!(
            w.parts,
            [
                Part::Var { name: "A".into(), rest: ":-x".into(), quoted: true },
                Part::Text { text: "/b".into(), quoted: true },
                Part::Text { text: "/*".into(), quoted: false },
            ]
        );
    }

    #[test]
    fn what_is_bashs_is_found() {
        let what = |t: &str| read(&t.chars().collect::<Vec<_>>()).bashisms.len();
        for t in ["[[ a ]]", "a=(1 2)", "echo ${a[0]}", "echo ${a//x/y}", "echo ${a,,}", "echo ${a:1:2}", "x <<< y"] {
            assert_eq!(what(t), 1, "{t}");
        }
        for t in ["function f { :; }", "x &> y", "x |& y", "diff <(a) b", "((a++))", "echo $'\\n'", "echo ${!a}"] {
            assert_eq!(what(t), 1, "{t}");
        }
        for t in
            ["[ a = b ]", "echo ${a:-1} ${a#x} ${#a} $((1 + (2)))", "x > y 2>&1", "echo '[[ a=(1) ]]'", "# [[ x ]]"]
        {
            assert_eq!(what(t), 0, "{t}");
        }
    }

    #[test]
    fn anything_is_read_to_its_end() {
        for t in
            ["\"", "'", "$(", "${", "`", "a=(", "<<X", "$((", "[[", "case x in", ")", ");rm a", "\\", "$'\\", "a <("]
        {
            read(&t.chars().collect::<Vec<_>>());
        }
        read(&"$(".repeat(5000).chars().collect::<Vec<_>>());
        assert_eq!(cmds(")\nrm a"), ["rm a"]);
    }
}
