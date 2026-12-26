//! Coloring by reading words, for languages with no grammar here. It knows comments,
//! strings, numbers and keywords, which is most of what makes code easy to scan.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Comment,
    Text,
    Number,
    Keyword,
    Operator,
}

/// A colored part of a line: its line, and columns in chars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub line: usize,
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

struct Rules {
    line_comments: &'static [&'static str],
    block_comments: &'static [(&'static str, &'static str)],
    quotes: &'static [char],
    /// Whether a quote can be escaped with a backslash, rather than by doubling it.
    backslash: bool,
    keywords: &'static [&'static str],
    ignore_case: bool,
    /// Characters colored as operators wherever they appear.
    glyphs: &'static str,
    /// Characters that can continue a word beyond letters and digits.
    word_extra: &'static str,
}

const LEAN: Rules = Rules {
    line_comments: &["--"],
    block_comments: &[("/-", "-/")],
    quotes: &['"'],
    backslash: true,
    keywords: &[
        "theorem",
        "lemma",
        "def",
        "abbrev",
        "example",
        "instance",
        "structure",
        "class",
        "inductive",
        "namespace",
        "section",
        "end",
        "open",
        "import",
        "variable",
        "universe",
        "where",
        "with",
        "match",
        "fun",
        "let",
        "have",
        "show",
        "from",
        "by",
        "at",
        "if",
        "then",
        "else",
        "do",
        "return",
        "for",
        "in",
        "deriving",
        "extends",
        "mutual",
        "private",
        "protected",
        "noncomputable",
        "partial",
        "unsafe",
        "macro",
        "syntax",
        "notation",
        "attribute",
        "calc",
        "sorry",
        "Type",
        "Prop",
        "Sort",
    ],
    ignore_case: false,
    glyphs: "",
    word_extra: "_'!?",
};

const AGDA: Rules = Rules {
    line_comments: &["--"],
    block_comments: &[("{-", "-}")],
    quotes: &['"'],
    backslash: true,
    keywords: &[
        "module",
        "where",
        "open",
        "import",
        "data",
        "record",
        "field",
        "constructor",
        "let",
        "in",
        "with",
        "rewrite",
        "postulate",
        "abstract",
        "private",
        "instance",
        "mutual",
        "infix",
        "infixl",
        "infixr",
        "forall",
        "Set",
        "Prop",
        "public",
        "using",
        "hiding",
        "renaming",
        "to",
        "do",
        "syntax",
        "pattern",
        "primitive",
    ],
    ignore_case: false,
    glyphs: "",
    word_extra: "_'-",
};

const COQ: Rules = Rules {
    line_comments: &[],
    block_comments: &[("(*", "*)")],
    quotes: &['"'],
    backslash: false,
    keywords: &[
        "Theorem",
        "Lemma",
        "Definition",
        "Fixpoint",
        "Inductive",
        "Record",
        "Structure",
        "Class",
        "Instance",
        "Proof",
        "Qed",
        "Defined",
        "Admitted",
        "Require",
        "Import",
        "Export",
        "Module",
        "End",
        "Section",
        "Variable",
        "Hypothesis",
        "Notation",
        "Ltac",
        "Example",
        "Corollary",
        "Remark",
        "Fact",
        "forall",
        "exists",
        "fun",
        "match",
        "with",
        "end",
        "let",
        "in",
        "if",
        "then",
        "else",
        "Type",
        "Prop",
        "Set",
    ],
    ignore_case: false,
    glyphs: "",
    word_extra: "_'",
};

const APL: Rules = Rules {
    line_comments: &["⍝"],
    block_comments: &[],
    quotes: &['\''],
    backslash: false,
    keywords: &[
        ":If",
        ":Else",
        ":ElseIf",
        ":EndIf",
        ":For",
        ":In",
        ":EndFor",
        ":While",
        ":EndWhile",
        ":Repeat",
        ":Until",
        ":EndRepeat",
        ":Select",
        ":Case",
        ":EndSelect",
        ":Return",
        ":Namespace",
        ":EndNamespace",
        ":Class",
        ":EndClass",
        ":Trap",
        ":EndTrap",
    ],
    ignore_case: true,
    glyphs: "←→↑↓⍺⍵⍳⍴⍒⍋⌈⌊×÷⌽⍉⊖∊≢≡≠≤≥∧∨⍲⍱⊂⊃⊆∪∩⍎⍕⎕⍞¨⍣⍤∘⍨⌿⍀⋄⍬⌷⊢⊣⍪⍟○!?",
    word_extra: "_∆⍙:",
};

const COBOL: Rules = Rules {
    line_comments: &["*>"],
    block_comments: &[],
    quotes: &['"', '\''],
    backslash: false,
    keywords: &[
        "IDENTIFICATION",
        "ENVIRONMENT",
        "DATA",
        "PROCEDURE",
        "DIVISION",
        "SECTION",
        "PROGRAM-ID",
        "WORKING-STORAGE",
        "LINKAGE",
        "FILE",
        "PIC",
        "PICTURE",
        "VALUE",
        "MOVE",
        "TO",
        "ADD",
        "SUBTRACT",
        "MULTIPLY",
        "DIVIDE",
        "COMPUTE",
        "IF",
        "ELSE",
        "END-IF",
        "PERFORM",
        "END-PERFORM",
        "UNTIL",
        "VARYING",
        "FROM",
        "BY",
        "DISPLAY",
        "ACCEPT",
        "CALL",
        "USING",
        "STOP",
        "RUN",
        "GOBACK",
        "EVALUATE",
        "WHEN",
        "END-EVALUATE",
        "OPEN",
        "CLOSE",
        "READ",
        "WRITE",
        "COPY",
        "THEN",
        "NOT",
        "AND",
        "OR",
        "GIVING",
        "INTO",
        "OF",
    ],
    ignore_case: true,
    glyphs: "",
    word_extra: "-_",
};

/// HolyC, TempleOS's language: C with its own types (`U0`, `I64`, `F64`), `class`, and
/// `#exe` blocks; `.HC` files and `.HH` headers.
const HOLYC: Rules = Rules {
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    quotes: &['"', '\''],
    backslash: true,
    keywords: &[
        "U0",
        "I8",
        "U8",
        "I16",
        "U16",
        "I32",
        "U32",
        "I64",
        "U64",
        "F64",
        "Bool",
        "class",
        "union",
        "public",
        "extern",
        "_extern",
        "import",
        "_import",
        "if",
        "else",
        "for",
        "while",
        "do",
        "switch",
        "case",
        "default",
        "break",
        "return",
        "goto",
        "sizeof",
        "offset",
        "lastclass",
        "asm",
        "try",
        "catch",
        "throw",
        "no_warn",
        "reg",
        "noreg",
        "interrupt",
        "haserrcode",
        "argpop",
        "noargpop",
        "static",
        "lock",
        "start",
        "end",
        "TRUE",
        "FALSE",
        "NULL",
        "define",
        "include",
        "ifdef",
        "ifndef",
        "ifaot",
        "ifjit",
        "endif",
        "exe",
        "help_index",
    ],
    ignore_case: false,
    glyphs: "",
    word_extra: "_",
};

/// CM (github.com/ManuelCoimbra/cm-language), in `.cm` files. Its server, `cm lsp`, colors nothing, so this does, with
/// `cm_tokens` for its texts and comments.
const CM: Rules = Rules {
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    quotes: &['"', '\''],
    backslash: true,
    keywords: &[
        "let", "var", "const", "fn", "return", "if", "else", "match", "for", "in", "while", "loop", "break",
        "continue", "struct", "enum", "trait", "impl", "type", "import", "pub", "self", "true", "false", "defer", "as",
        "test",
    ],
    ignore_case: false,
    glyphs: "",
    word_extra: "_",
};

/// CURSED (github.com/ghuntley/cursed): Go with Gen Z slang for keywords, in `.💀` files.
const CURSED: Rules = Rules {
    line_comments: &["fr fr", "#"],
    block_comments: &[("no cap", "on god")],
    quotes: &['"', '\''],
    backslash: true,
    keywords: &[
        "vibe",
        "yeet",
        "slay",
        "damn",
        "yolo",
        "sus",
        "facts",
        "ready",
        "otherwise",
        "bestie",
        "periodt",
        "vibe_check",
        "mood",
        "basic",
        "ghosted",
        "simp",
        "be_like",
        "squad",
        "collab",
        "map",
        "dm",
        "stan",
        "flex",
        "later",
        "based",
        "cringe",
        "nah",
        "shook",
        "fam",
    ],
    ignore_case: false,
    glyphs: "ඞ",
    word_extra: "_",
};

fn rules_for(extension: &str) -> Option<&'static Rules> {
    Some(match extension {
        "lean" => &LEAN,
        "agda" => &AGDA,
        "v" => &COQ,
        "apl" | "dyalog" | "aplf" | "apln" => &APL,
        "cbl" | "cob" | "cpy" => &COBOL,
        "hc" | "hh" => &HOLYC,
        "cm" => &CM,
        "💀" => &CURSED,
        _ => return None,
    })
}

/// Whether this type of file is colored here.
pub fn colors(extension: &str) -> bool {
    rules_for(extension).is_some()
}

/// A text of CM that the reader is in. `braces` counts those open in an expression in it, so 0 is the text itself.
struct CmText {
    raw: bool,
    lines: bool,
    braces: usize,
}

/// CM has expressions in its texts, `"{names.join(", ")}"`, raw ones, `r"\d"`, and texts over several lines, `"""`. Its
/// comments don't nest.
fn cm_tokens(text: &str) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    // A text and its quotes are one part.
    let push_text = |out: &mut Vec<Token>, line: usize, start: usize, end: usize| match out.last_mut() {
        Some(last) if (last.line, last.end, last.kind) == (line, start, Kind::Text) => last.end = end,
        _ => out.push(Token { line, start, end, kind: Kind::Text }),
    };
    let mut texts: Vec<CmText> = Vec::new();
    let mut in_comment = false;
    let word_char = |c: char| c.is_alphanumeric() || c == '_';
    for (line, raw) in text.lines().enumerate() {
        let chars: Vec<char> = raw.chars().collect();
        let is = |at: usize, text: &str| starts(&chars, at, text);
        // Only a text with three quotes goes on, and an expression in it ends with its line.
        let goes_on = texts.first().is_some_and(|t| t.lines);
        texts.truncate(usize::from(goes_on));
        texts.iter_mut().for_each(|t| t.braces = 0);
        let mut at = 0;
        while at < chars.len() {
            let start = at;
            if in_comment {
                while at < chars.len() && !is(at, "*/") {
                    at += 1;
                }
                in_comment = at == chars.len();
                at = (at + 2).min(chars.len());
                out.push(Token { line, start, end: at, kind: Kind::Comment });
                continue;
            }
            if let Some(text) = texts.last_mut().filter(|t| t.braces == 0) {
                let mut ended = false;
                while at < chars.len() && !ended && text.braces == 0 {
                    let c = chars[at];
                    at += 1;
                    if c == '\\' && !text.raw {
                        at += 1;
                    } else if c == '{' && !text.raw {
                        text.braces = 1;
                    } else if c == '"' && !text.lines {
                        ended = true;
                    } else if c == '"' && is(at, "\"\"") {
                        // The last three end it.
                        at += 2;
                        while chars.get(at) == Some(&'"') {
                            at += 1;
                        }
                        ended = true;
                    }
                }
                at = at.min(chars.len());
                push_text(&mut out, line, start, at);
                if ended {
                    texts.pop();
                }
                continue;
            }
            let c = chars[at];
            let raw = c == 'r' && chars.get(at + 1) == Some(&'"');
            if c == '"' || raw {
                let quote = at + usize::from(raw);
                let lines = is(quote, "\"\"\"");
                at = quote + if lines { 3 } else { 1 };
                texts.push(CmText { raw, lines, braces: 0 });
                push_text(&mut out, line, start, at);
            } else if is(at, "b'") {
                at += 2;
                while at < chars.len() && chars[at] != '\'' {
                    at += if chars[at] == '\\' { 2 } else { 1 };
                }
                at = (at + 1).min(chars.len());
                push_text(&mut out, line, start, at);
            } else if texts.is_empty() && is(at, "//") {
                at = chars.len();
                out.push(Token { line, start, end: at, kind: Kind::Comment });
            } else if texts.is_empty() && is(at, "/*") {
                at += 2;
                in_comment = true;
                out.push(Token { line, start, end: at, kind: Kind::Comment });
            } else if word_char(c) {
                while at < chars.len() && word_char(chars[at]) {
                    at += 1;
                }
                let word: String = chars[start..at].iter().collect();
                if CM.keywords.contains(&word.as_str()) {
                    out.push(Token { line, start, end: at, kind: Kind::Keyword });
                } else if c.is_ascii_digit() {
                    out.push(Token { line, start, end: at, kind: Kind::Number });
                }
            } else {
                match (c, texts.last_mut()) {
                    ('{', Some(text)) => text.braces += 1,
                    ('}', Some(text)) => text.braces -= 1,
                    _ => {}
                }
                // The brace that ends an expression is a part of the text again.
                if texts.last().is_none_or(|t| t.braces > 0) {
                    at += 1;
                }
            }
        }
    }
    out
}

fn starts(chars: &[char], at: usize, text: &str) -> bool {
    text.chars().enumerate().all(|(k, c)| chars.get(at + k) == Some(&c))
}

/// A fixed-form COBOL line with a star or slash in column 7 is all comment.
fn cobol_comment_line(chars: &[char]) -> bool {
    matches!(chars.get(6), Some('*' | '/')) && chars.iter().take(6).all(|c| c.is_ascii_digit() || *c == ' ')
}

/// `tokens`, without CM.
pub fn tokens_in_rust(extension: &str, text: &str) -> Vec<Token> {
    let Some(rules) = rules_for(extension) else { return Vec::new() };
    if std::ptr::eq(rules, &CM) {
        return cm_tokens(text);
    }
    let is_cobol = std::ptr::eq(rules, &COBOL);
    let mut out = Vec::new();
    // The close of the comment still open, and how deep: Lean, Agda and Coq nest them.
    let mut open: Option<(&str, &str, usize)> = None;
    for (line, raw) in text.lines().enumerate() {
        let chars: Vec<char> = raw.chars().collect();
        let mut at = 0;
        if is_cobol && cobol_comment_line(&chars) {
            out.push(Token { line, start: 0, end: chars.len(), kind: Kind::Comment });
            continue;
        }
        while at < chars.len() {
            if let Some((opener, close, depth)) = open {
                let start = at;
                let mut depth = depth;
                while at < chars.len() && depth > 0 {
                    if starts(&chars, at, close) {
                        depth -= 1;
                        at += close.chars().count();
                    } else if starts(&chars, at, opener) {
                        depth += 1;
                        at += opener.chars().count();
                    } else {
                        at += 1;
                    }
                }
                out.push(Token { line, start, end: at, kind: Kind::Comment });
                open = (depth > 0).then_some((opener, close, depth));
                continue;
            }
            let c = chars[at];
            if rules.line_comments.iter().any(|m| starts(&chars, at, m)) {
                out.push(Token { line, start: at, end: chars.len(), kind: Kind::Comment });
                break;
            }
            if let Some((opener, close)) = rules.block_comments.iter().find(|(o, _)| starts(&chars, at, o)) {
                let start = at;
                at += opener.chars().count();
                out.push(Token { line, start, end: at, kind: Kind::Comment });
                open = Some((opener, close, 1));
                continue;
            }
            if rules.quotes.contains(&c) {
                let start = at;
                at += 1;
                while at < chars.len() {
                    if rules.backslash && chars[at] == '\\' {
                        at += 2;
                    } else if chars[at] == c {
                        at += 1;
                        // Doubled, it's the quote itself.
                        if rules.backslash || chars.get(at) != Some(&c) {
                            break;
                        }
                        at += 1;
                    } else {
                        at += 1;
                    }
                }
                let end = at.min(chars.len());
                at = end;
                out.push(Token { line, start, end, kind: Kind::Text });
                continue;
            }
            if rules.glyphs.contains(c) {
                out.push(Token { line, start: at, end: at + 1, kind: Kind::Operator });
                at += 1;
                continue;
            }
            let word_char = |ch: char| ch.is_alphanumeric() || rules.word_extra.contains(ch);
            if word_char(c) {
                let start = at;
                while at < chars.len() && word_char(chars[at]) {
                    at += 1;
                }
                let word: String = chars[start..at].iter().collect();
                let keyword = if rules.ignore_case {
                    rules.keywords.iter().any(|k| k.eq_ignore_ascii_case(&word))
                } else {
                    rules.keywords.contains(&word.as_str())
                };
                if keyword {
                    out.push(Token { line, start, end: at, kind: Kind::Keyword });
                } else if word.chars().next().is_some_and(|f| f.is_ascii_digit()) {
                    out.push(Token { line, start, end: at, kind: Kind::Number });
                }
                continue;
            }
            at += 1;
        }
    }
    out
}

// ----- in CM, or else in Rust -------------------------------------------------------
//
// With the feature `cm` it is the code in `crates/coiman-cm/cm/light_colors.cm`, and what is above stands in
// if that fails.

/// Colors `text`, a file of this type.
pub fn tokens(extension: &str, text: &str) -> Vec<Token> {
    let in_rust = || tokens_in_rust(extension, text);
    #[cfg(feature = "cm")]
    {
        let parts = coiman_cm::light_tokens(extension, text);
        let parts = parts.and_then(|parts| parts.into_iter().map(Token::try_from).collect());
        crate::in_cm::or_in_rust("Syntax colors", parts, in_rust)
    }
    #[cfg(not(feature = "cm"))]
    in_rust()
}

/// From the line, the columns and the place of the kind.
#[cfg(feature = "cm")]
impl TryFrom<[usize; 4]> for Token {
    type Error = String;

    fn try_from([line, start, end, kind]: [usize; 4]) -> Result<Self, String> {
        const KINDS: [Kind; 5] = [Kind::Comment, Kind::Text, Kind::Number, Kind::Keyword, Kind::Operator];
        let kind = *KINDS.get(kind).ok_or_else(|| format!("no kind is {kind}"))?;
        Ok(Self { line, start, end, kind })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(extension: &str, text: &str) -> Vec<(usize, String, Kind)> {
        tokens(extension, text)
            .into_iter()
            .map(|t| {
                let line = text.lines().nth(t.line).unwrap();
                (t.line, line.chars().skip(t.start).take(t.end - t.start).collect(), t.kind)
            })
            .collect()
    }

    #[test]
    fn colors_holyc() {
        let found = kinds("hc", "U0 Main() // entry\n{ I64 n = 42; \"Hi %d\\n\", n; /* x */ }");
        assert!(found.contains(&(0, "U0".into(), Kind::Keyword)));
        assert!(found.contains(&(0, "// entry".into(), Kind::Comment)));
        assert!(found.contains(&(1, "I64".into(), Kind::Keyword)));
        assert!(found.contains(&(1, "42".into(), Kind::Number)));
        assert!(found.contains(&(1, "\"Hi %d\\n\"".into(), Kind::Text)));
        assert!(found.contains(&(1, " x */".into(), Kind::Comment)), "{found:?}");
        assert!(!found.iter().any(|t| t.1 == "Main"));
    }

    #[test]
    fn colors_cursed() {
        let found = kinds("💀", "slay main() { fr fr hi\n  sus x = based # note\nno cap\nblock\non god yolo x }");
        assert!(found.contains(&(0, "slay".into(), Kind::Keyword)), "{found:?}");
        assert!(found.contains(&(0, "fr fr hi".into(), Kind::Comment)));
        assert!(found.contains(&(1, "based".into(), Kind::Keyword)));
        assert!(found.contains(&(1, "# note".into(), Kind::Comment)));
        assert!(found.contains(&(3, "block".into(), Kind::Comment)));
        assert!(found.contains(&(4, "yolo".into(), Kind::Keyword)));
    }

    #[test]
    fn colors_cm() {
        let found =
            kinds("cm", "let total = 0 // count\nfn add(var n: Int) { n += 1 }\nprint(\"a \\\"b\\\"\") /* end */");
        assert!(found.contains(&(0, "let".into(), Kind::Keyword)));
        assert!(found.contains(&(0, "0".into(), Kind::Number)));
        assert!(found.contains(&(0, "// count".into(), Kind::Comment)));
        assert!(found.contains(&(1, "var".into(), Kind::Keyword)));
        assert!(found.contains(&(2, "\"a \\\"b\\\"\"".into(), Kind::Text)));
        assert!(found.contains(&(2, "/*".into(), Kind::Comment)));
        assert!(!found.iter().any(|t| t.1 == "Int" || t.1 == "print"));
    }

    #[test]
    fn colors_the_texts_of_cm() {
        let texts = |text: &str| -> Vec<String> {
            kinds("cm", text).into_iter().filter(|t| t.2 == Kind::Text).map(|t| t.1).collect()
        };
        // An expression in a text is code, also with a text and braces of its own.
        assert_eq!(texts("print(\"a {b.join(\", \")} c\") // d"), ["\"a {", "\", \"", "} c\""]);
        assert_eq!(texts("\"{f({ 1 })}\" + 2"), ["\"{", "}\""]);
        assert_eq!(texts("\"\\{x \\\" y\" z"), ["\"\\{x \\\" y\""]);
        assert_eq!(texts("r\"\\d{3}\" + b'\"' + b'\\'' + c"), ["r\"\\d{3}\"", "b'\"'", "b'\\''"]);
        assert_eq!(
            texts("let p = \"\"\"\n  say \"hi\" {name}\n\n  \"\"\" + x"),
            ["\"\"\"", "  say \"hi\" {", "}", "  \"\"\""]
        );
        assert_eq!(texts("\"\"\"say \"hi\"\"\"\" + x"), ["\"\"\"say \"hi\"\"\"\""]);
        // One without its end stops with the line.
        assert_eq!(texts("\"a {b\nlet c = 1"), ["\"a {"]);
        // Comments don't nest.
        let found = kinds("cm", "/* a /* b */ let x = 1\n/*\n*/ var");
        assert!(found.contains(&(0, "let".into(), Kind::Keyword)), "{found:?}");
        assert!(found.contains(&(2, "var".into(), Kind::Keyword)), "{found:?}");
    }

    #[test]
    fn colors_lean() {
        let found = kinds("lean", "theorem t : 1 = 1 := by -- done\n/- a /- b -/\nc -/ rfl \"s\\\"x\"");
        assert!(found.contains(&(0, "theorem".into(), Kind::Keyword)));
        assert!(found.contains(&(0, "1".into(), Kind::Number)));
        assert!(found.contains(&(0, "-- done".into(), Kind::Comment)));
        assert!(found.contains(&(1, "/-".into(), Kind::Comment)));
        // Still inside: comments nest.
        assert!(found.contains(&(2, "c -/".into(), Kind::Comment)));
        assert!(found.contains(&(2, "\"s\\\"x\"".into(), Kind::Text)));
        assert!(!found.iter().any(|t| t.1 == "rfl"));
    }

    #[test]
    fn colors_agda_and_coq() {
        let found = kinds("agda", "module M where {- x -}\n-- y");
        assert!(found.contains(&(0, "module".into(), Kind::Keyword)));
        assert!(found.contains(&(1, "-- y".into(), Kind::Comment)));
        let found = kinds("v", "Theorem t : True. (* a *)\nQed.");
        assert!(found.contains(&(0, "Theorem".into(), Kind::Keyword)));
        assert!(found.contains(&(1, "Qed".into(), Kind::Keyword)));
    }

    #[test]
    fn colors_apl() {
        let found = kinds("apl", "x←⍳3 ⍝ note ⍳\n'it''s' ⍴ :If");
        assert!(found.contains(&(0, "←".into(), Kind::Operator)));
        assert!(found.contains(&(0, "3".into(), Kind::Number)));
        assert!(found.contains(&(0, "⍝ note ⍳".into(), Kind::Comment)));
        assert!(found.contains(&(1, "'it''s'".into(), Kind::Text)));
        assert!(found.contains(&(1, ":If".into(), Kind::Keyword)));
    }

    #[test]
    fn colors_cobol() {
        let found = kinds("cbl", "000100* a comment IF\n       move \"x\" to end-if *> note\n");
        assert!(found.contains(&(0, "000100* a comment IF".into(), Kind::Comment)));
        assert!(found.contains(&(1, "move".into(), Kind::Keyword)));
        assert!(found.contains(&(1, "end-if".into(), Kind::Keyword)));
        assert!(found.contains(&(1, "*> note".into(), Kind::Comment)));
    }

    #[test]
    fn leaves_other_files_and_odd_text_alone() {
        assert!(tokens("rs", "fn x").is_empty());
        assert!(colors("lean") && !colors("rs"));
        // Unclosed things end with the line or file, without panicking.
        assert_eq!(kinds("apl", "'abc").len(), 1);
        assert_eq!(kinds("lean", "\"abc\\").len(), 1);
        assert_eq!(kinds("lean", "/-").len(), 1);
    }
}
