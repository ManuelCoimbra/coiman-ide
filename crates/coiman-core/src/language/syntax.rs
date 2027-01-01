//! Tree-sitter syntax highlighting.
//!
//! Parsing runs on a background thread: the UI sends each buffer version with
//! the exact edits since the last one, and the worker reparses incrementally.
//! Highlight queries run on the UI thread, only over the visible lines, against
//! the latest tree (adjusted for edits it hasn't seen yet). Brackets get rainbow
//! colors by nesting depth in the syntax tree, like VS Code.
//!
//! HTML's own tree has the contents of `<script>` and `<style>` as one piece of text, so
//! each block is parsed again in its language. Those trees hold positions in the whole
//! document, so edits move them just as they move the document's.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::appearance::theme::Color;
use ropey::Rope;
use streaming_iterator::StreamingIterator;
use tree_sitter::{InputEdit, Language, Node, Parser, Query, QueryCursor, Range, Tree};

use crate::editor::buffer::{Buffer, SyntaxEdit};
use crate::language::highlight::Span;

/// Trees with more levels than this aren't read by functions that call themselves for each
/// level: they'd use up the stack, which ends the program.
const MAX_LEVELS: u32 = 500;

/// Whether a syntax tree has too many levels to be read by a function that calls itself.
pub(crate) fn too_deep(tree: &Tree) -> bool {
    let mut at = tree.walk();
    loop {
        if at.goto_first_child() {
            if at.depth() > MAX_LEVELS {
                return true;
            }
            continue;
        }
        while !at.goto_next_sibling() {
            if !at.goto_parent() {
                return false;
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Lang {
    Rust,
    Json,
    Toml,
    Yaml,
    Markdown,
    Python,
    JavaScript,
    Jsx,
    TypeScript,
    Tsx,
    Java,
    C,
    Cpp,
    CSharp,
    Html,
    Css,
    Go,
    Bash,
}

const LANG_COUNT: usize = 18;

impl Lang {
    pub const ALL: [Lang; LANG_COUNT] = [
        Lang::Rust,
        Lang::Json,
        Lang::Toml,
        Lang::Yaml,
        Lang::Markdown,
        Lang::Python,
        Lang::JavaScript,
        Lang::Jsx,
        Lang::TypeScript,
        Lang::Tsx,
        Lang::Java,
        Lang::C,
        Lang::Cpp,
        Lang::CSharp,
        Lang::Html,
        Lang::Css,
        Lang::Go,
        Lang::Bash,
    ];

    pub fn from_extension(ext: &str) -> Option<Self> {
        Some(match ext {
            "rs" => Self::Rust,
            "json" | "jsonc" => Self::Json,
            "toml" => Self::Toml,
            "yaml" | "yml" => Self::Yaml,
            "md" | "markdown" => Self::Markdown,
            "py" | "pyw" | "pyi" => Self::Python,
            "js" | "mjs" | "cjs" => Self::JavaScript,
            "jsx" => Self::Jsx,
            "ts" | "mts" | "cts" => Self::TypeScript,
            "tsx" => Self::Tsx,
            "java" => Self::Java,
            "c" | "h" => Self::C,
            "cpp" | "cc" | "cxx" | "c++" | "hpp" | "hh" | "hxx" | "inl" => Self::Cpp,
            "cs" => Self::CSharp,
            "html" | "htm" | "xhtml" => Self::Html,
            "css" => Self::Css,
            "go" => Self::Go,
            "sh" | "bash" | "zsh" => Self::Bash,
            _ => return None,
        })
    }

    pub fn language(self) -> Language {
        match self {
            Self::Rust => tree_sitter_rust::LANGUAGE.into(),
            Self::Json => tree_sitter_json::LANGUAGE.into(),
            Self::Toml => tree_sitter_toml_ng::LANGUAGE.into(),
            Self::Yaml => tree_sitter_yaml::LANGUAGE.into(),
            Self::Markdown => tree_sitter_md::LANGUAGE.into(),
            Self::Python => tree_sitter_python::LANGUAGE.into(),
            Self::JavaScript | Self::Jsx => tree_sitter_javascript::LANGUAGE.into(),
            Self::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Self::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Self::Java => tree_sitter_java::LANGUAGE.into(),
            Self::C => tree_sitter_c::LANGUAGE.into(),
            Self::Cpp => tree_sitter_cpp::LANGUAGE.into(),
            Self::CSharp => tree_sitter_c_sharp::LANGUAGE.into(),
            Self::Html => tree_sitter_html::LANGUAGE.into(),
            Self::Css => tree_sitter_css::LANGUAGE.into(),
            Self::Go => tree_sitter_go::LANGUAGE.into(),
            Self::Bash => tree_sitter_bash::LANGUAGE.into(),
        }
    }

    /// The highlights query. Grammars that extend another (C++ on C,
    /// TypeScript on JavaScript) list their own patterns first, since the
    /// earlier pattern wins.
    fn highlights(self) -> Cow<'static, str> {
        use tree_sitter_javascript as js;
        let join = |parts: &[&str]| Cow::Owned(parts.join("\n"));
        match self {
            Self::Rust => tree_sitter_rust::HIGHLIGHTS_QUERY.into(),
            Self::Json => tree_sitter_json::HIGHLIGHTS_QUERY.into(),
            Self::Toml => tree_sitter_toml_ng::HIGHLIGHTS_QUERY.into(),
            Self::Yaml => tree_sitter_yaml::HIGHLIGHTS_QUERY.into(),
            Self::Markdown => tree_sitter_md::HIGHLIGHT_QUERY_BLOCK.into(),
            Self::Python => tree_sitter_python::HIGHLIGHTS_QUERY.into(),
            Self::JavaScript => js::HIGHLIGHT_QUERY.into(),
            Self::Jsx => join(&[js::JSX_HIGHLIGHT_QUERY, js::HIGHLIGHT_QUERY]),
            Self::TypeScript => join(&[tree_sitter_typescript::HIGHLIGHTS_QUERY, js::HIGHLIGHT_QUERY]),
            Self::Tsx => {
                join(&[tree_sitter_typescript::HIGHLIGHTS_QUERY, js::JSX_HIGHLIGHT_QUERY, js::HIGHLIGHT_QUERY])
            }
            Self::Java => tree_sitter_java::HIGHLIGHTS_QUERY.into(),
            Self::C => tree_sitter_c::HIGHLIGHT_QUERY.into(),
            Self::Cpp => join(&[tree_sitter_cpp::HIGHLIGHT_QUERY, tree_sitter_c::HIGHLIGHT_QUERY]),
            Self::CSharp => tree_sitter_c_sharp::HIGHLIGHTS_QUERY.into(),
            Self::Html => tree_sitter_html::HIGHLIGHTS_QUERY.into(),
            Self::Css => tree_sitter_css::HIGHLIGHTS_QUERY.into(),
            Self::Go => tree_sitter_go::HIGHLIGHTS_QUERY.into(),
            Self::Bash => tree_sitter_bash::HIGHLIGHT_QUERY.into(),
        }
    }

    /// The tags query (definitions of classes, functions…) for the outline,
    /// for grammars that ship one.
    pub fn tags(self) -> Option<Cow<'static, str>> {
        use tree_sitter_javascript as js;
        let join = |parts: &[&str]| Some(Cow::Owned(parts.join("\n")));
        match self {
            Self::Python => Some(tree_sitter_python::TAGS_QUERY.into()),
            Self::JavaScript | Self::Jsx => Some(js::TAGS_QUERY.into()),
            Self::TypeScript | Self::Tsx => join(&[tree_sitter_typescript::TAGS_QUERY, js::TAGS_QUERY]),
            Self::Java => Some(tree_sitter_java::TAGS_QUERY.into()),
            Self::C => Some(tree_sitter_c::TAGS_QUERY.into()),
            Self::Cpp => join(&[tree_sitter_cpp::TAGS_QUERY, tree_sitter_c::TAGS_QUERY]),
            Self::CSharp => Some(tree_sitter_c_sharp::TAGS_QUERY.into()),
            Self::Go => Some(tree_sitter_go::TAGS_QUERY.into()),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Style {
    color: Color,
    italic: bool,
}

struct LangConfig {
    query: Query,
    /// Captures whose text is a string or comment: brackets inside stay uncolored.
    literal: Vec<bool>,
}

fn config(lang: Lang) -> Option<&'static LangConfig> {
    static CONFIGS: [OnceLock<Option<LangConfig>>; LANG_COUNT] = [const { OnceLock::new() }; LANG_COUNT];
    CONFIGS[lang as usize]
        .get_or_init(|| {
            let query = Query::new(&lang.language(), &lang.highlights()).ok()?;
            let names = query.capture_names();
            let literal = names.iter().map(|n| n.starts_with("string") || n.starts_with("comment")).collect();
            Some(LangConfig { query, literal })
        })
        .as_ref()
}

// ----- trees ----------------------------------------------------------------------

/// A document's tree, and those of the blocks in other languages inside it.
#[derive(Clone)]
struct Trees {
    main: Tree,
    blocks: Vec<Block>,
}

/// A script or style in an HTML document.
#[derive(Clone)]
struct Block {
    lang: Lang,
    tree: Tree,
}

impl Block {
    /// The bytes of the document it covers.
    fn bytes(&self) -> std::ops::Range<usize> {
        self.tree.included_ranges().first().map_or(0..0, |r| r.start_byte..r.end_byte)
    }
}

impl Trees {
    /// Parses `rope`, reusing what `old` (with its edits applied) still has right.
    /// `parser` is set to `lang`.
    fn parse(parser: &mut Parser, lang: Lang, rope: &Rope, old: Option<&Self>) -> Option<Self> {
        let main = parse_rope(parser, rope, old.map(|o| &o.main))?;
        let blocks = if lang == Lang::Html {
            parse_blocks(&main, rope, old.map_or(&[], |o| o.blocks.as_slice()))
        } else {
            Vec::new()
        };
        Some(Self { main, blocks })
    }

    fn edit(&mut self, edit: &InputEdit) {
        self.main.edit(edit);
        for block in &mut self.blocks {
            block.tree.edit(edit);
        }
    }
}

/// What a piece of text in code is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Literal {
    /// Made to be read: a comment, documentation, or the text of a page.
    Written,
    /// A string: a message, or a key or name.
    String,
}

/// The byte ranges of comments, strings and a page's own text, in order. Code
/// interpolated into a string isn't part of it.
pub fn literals(lang: Lang, text: &str) -> Vec<(std::ops::Range<usize>, Literal)> {
    let mut parser = Parser::new();
    if parser.set_language(&lang.language()).is_err() {
        return Vec::new();
    }
    let Some(trees) = Trees::parse(&mut parser, lang, &Rope::from_str(text), None) else { return Vec::new() };
    let mut out = Vec::new();
    collect_literals(lang, &trees.main, &mut out);
    for block in &trees.blocks {
        collect_literals(block.lang, &block.tree, &mut out);
    }
    out.sort_by_key(|(r, _)| r.start);
    out
}

fn collect_literals(lang: Lang, tree: &Tree, out: &mut Vec<(std::ops::Range<usize>, Literal)>) {
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        let kind = node.kind();
        let mut inside = true;
        if kind.contains("comment") && node.is_named() {
            out.push((node.byte_range(), Literal::Written));
            inside = false;
        } else if kind == "jsx_text" || (kind == "text" && lang == Lang::Html) {
            out.push((node.byte_range(), Literal::Written));
        } else if kind.contains("string") && kind != "concatenated_string" && node.is_named() {
            // Python keeps its documentation in strings that stand alone.
            let alone = lang == Lang::Python && node.parent().is_some_and(|p| p.kind() == "expression_statement");
            let what = if alone { Literal::Written } else { Literal::String };
            let mut from = node.start_byte();
            let mut walk = node.walk();
            for child in node.children(&mut walk) {
                let k = child.kind();
                if k.contains("interpolation") || k.contains("substitution") || k.contains("expansion") {
                    out.push((from..child.start_byte(), what));
                    from = child.end_byte();
                }
            }
            out.push((from..node.end_byte(), what));
            inside = false;
        }
        if inside && cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}

fn parse_rope(parser: &mut Parser, rope: &Rope, old: Option<&Tree>) -> Option<Tree> {
    parser.parse_with_options(&mut |byte, _| chunk_at(rope, byte), old, None)
}

/// Parses each script and style of an HTML document whose language has colors.
fn parse_blocks(html: &Tree, rope: &Rope, old: &[Block]) -> Vec<Block> {
    static RAW_TEXT: OnceLock<Option<Query>> = OnceLock::new();
    // Not the grammar's own injections query: it passes over a script that isn't closed yet.
    let Some(query) = RAW_TEXT.get_or_init(|| Query::new(&Lang::Html.language(), "(raw_text) @text").ok()) else {
        return Vec::new();
    };
    let mut found: Vec<(Lang, Range)> = Vec::new();
    let mut cursor = QueryCursor::new();
    let text = |node: Node| rope.byte_slice(node.byte_range()).chunks().map(str::as_bytes);
    let mut matches = cursor.matches(query, html.root_node(), text);
    while let Some(m) = matches.next() {
        for c in m.captures() {
            if let Some(lang) = c.node.prev_named_sibling().and_then(|tag| block_lang(tag, rope)) {
                found.push((lang, without_cdata(c.node.range(), rope)));
            }
        }
    }

    let mut parser = Parser::new();
    let parse = |(lang, range): (Lang, Range)| {
        // Compiles the language's query here, so the first paint doesn't wait for it.
        config(lang)?;
        parser.set_language(&lang.language()).ok()?;
        parser.set_included_ranges(&[range]).ok()?;
        let before = old.iter().find(|b| {
            let bytes = b.bytes();
            b.lang == lang && bytes.start <= range.end_byte && range.start_byte <= bytes.end
        });
        let tree = parse_rope(&mut parser, rope, before.map(|b| &b.tree))?;
        Some(Block { lang, tree })
    };
    found.into_iter().filter_map(parse).collect()
}

/// `range` without the `<![CDATA[` and `]]>` that XHTML may have around a script or style.
fn without_cdata(range: Range, rope: &Rope) -> Range {
    let text = rope.byte_slice(range.start_byte..range.end_byte);
    let space = |chars: ropey::iter::Chars| chars.take_while(|c| c.is_whitespace()).map(char::len_utf8).sum::<usize>();
    let (open, close) = ("<![CDATA[", "]]>");
    let start = space(text.chars());
    if !text.byte_slice(start..).chars().take(open.len()).eq(open.chars()) {
        return range;
    }
    let start_byte = range.start_byte + start + open.len();
    let mut end_byte = range.end_byte - space(text.chars_at(text.len_chars()).reversed());
    let before = rope.byte_slice(start_byte..end_byte.max(start_byte));
    if before.chars_at(before.len_chars()).reversed().take(close.len()).eq(close.chars().rev()) {
        end_byte -= close.len();
    }
    let point = |byte: usize| {
        let row = rope.byte_to_line(byte);
        tree_sitter::Point::new(row, byte - rope.line_to_byte(row))
    };
    let end_byte = end_byte.max(start_byte);
    Range { start_byte, end_byte, start_point: point(start_byte), end_point: point(end_byte) }
}

/// The language of what follows `tag`, the opening tag of a script or style. `None` for
/// one without colors, such as a template kept in a script.
fn block_lang(tag: Node, rope: &Rope) -> Option<Lang> {
    let text = |node: Node| rope.byte_slice(node.byte_range()).to_string().trim().to_ascii_lowercase();
    let mut cursor = tag.walk();
    let (mut name, mut kind, mut lang) = (String::new(), String::new(), String::new());
    for child in tag.named_children(&mut cursor) {
        match child.kind() {
            "tag_name" => name = text(child),
            "attribute" => {
                let Some(attribute) = child.named_child(0) else { continue };
                let target = match text(attribute).as_str() {
                    "type" => &mut kind,
                    "lang" => &mut lang,
                    _ => continue,
                };
                let value = child.named_child(1).map(text).unwrap_or_default();
                *target = value.trim_matches(['"', '\'']).trim().to_owned();
            }
            _ => {}
        }
    }
    // `text/javascript; charset=utf-8` and `application/x-javascript` are both JavaScript.
    let kind = if lang.is_empty() { kind } else { lang };
    let kind = kind.split(';').next().unwrap_or_default().trim_end();
    let short = kind.rsplit('/').next().unwrap_or_default();
    let short = short.strip_prefix("x-").unwrap_or(short);
    match (name.as_str(), short) {
        ("style", "" | "css" | "postcss" | "tailwindcss" | "scss" | "less") => Some(Lang::Css),
        ("script", "" | "module" | "js" | "ecmascript" | "jscript" | "livescript") => Some(Lang::JavaScript),
        ("script", "jsx" | "babel") => Some(Lang::Jsx),
        ("script", "ts" | "typescript") => Some(Lang::TypeScript),
        ("script", "tsx") => Some(Lang::Tsx),
        ("script", "json" | "importmap" | "speculationrules") => Some(Lang::Json),
        ("script", s) if s.ends_with("+json") => Some(Lang::Json),
        // Old pages name a version: `text/javascript1.5`.
        ("script", s) if s.starts_with("javascript") => Some(Lang::JavaScript),
        _ => None,
    }
}

// ----- background parser ---------------------------------------------------------

enum Msg {
    Parse { uid: u64, version: u64, lang: Lang, rope: Rope, edits: Vec<SyntaxEdit> },
    Close(u64),
}

pub struct Parsed {
    pub uid: u64,
    version: u64,
    trees: Trees,
}

/// Handle to the background parsing thread.
pub struct SyntaxWorker {
    tx: Sender<Msg>,
    rx: Receiver<Parsed>,
}

impl SyntaxWorker {
    /// Spawns the worker; `notify` is called whenever a parse finishes.
    pub fn spawn(notify: impl Fn() + Send + 'static) -> Self {
        let (tx, jobs) = channel();
        let (done, rx) = channel();
        std::thread::Builder::new()
            .name("syntax".to_owned())
            .spawn(move || worker_loop(&jobs, &done, &notify))
            .expect("failed to start syntax thread");
        Self { tx, rx }
    }

    pub fn try_recv(&self) -> Option<Parsed> {
        self.rx.try_recv().ok()
    }

    /// Drops the worker's parser state for a closed document.
    pub fn close(&self, uid: u64) {
        let _ = self.tx.send(Msg::Close(uid));
    }
}

fn worker_loop(jobs: &Receiver<Msg>, done: &Sender<Parsed>, notify: &dyn Fn()) {
    let mut docs: HashMap<u64, (Parser, Option<Trees>, Lang)> = HashMap::new();
    while let Ok(first) = jobs.recv() {
        // Coalesce everything queued: per document, concatenate the edits and
        // keep only the newest text, so a slow parse never falls further behind.
        let mut batch: Vec<Msg> = vec![first];
        batch.extend(jobs.try_iter());
        let mut pending: Vec<(u64, u64, Lang, Rope, Vec<SyntaxEdit>)> = Vec::new();
        for msg in batch {
            match msg {
                Msg::Close(uid) => {
                    docs.remove(&uid);
                    pending.retain(|p| p.0 != uid);
                }
                Msg::Parse { uid, version, lang, rope, edits } => {
                    if let Some(p) = pending.iter_mut().find(|p| p.0 == uid) {
                        p.1 = version;
                        p.2 = lang;
                        p.3 = rope;
                        p.4.extend(edits);
                    } else {
                        pending.push((uid, version, lang, rope, edits));
                    }
                }
            }
        }

        for (uid, version, lang, rope, edits) in pending {
            let entry = docs.entry(uid).or_insert_with(|| (Parser::new(), None, lang));
            let (parser, trees, current_lang) = entry;
            if *current_lang != lang || parser.language().is_none() {
                if parser.set_language(&lang.language()).is_err() {
                    continue;
                }
                *current_lang = lang;
                *trees = None;
            }
            for edit in &edits {
                match edit {
                    SyntaxEdit::Reset => *trees = None,
                    SyntaxEdit::Edit(e) => {
                        if let Some(t) = trees.as_mut() {
                            t.edit(e);
                        }
                    }
                }
            }
            let Some(new_trees) = Trees::parse(parser, lang, &rope, trees.as_ref()) else { continue };
            *trees = Some(new_trees.clone());
            if done.send(Parsed { uid, version, trees: new_trees }).is_err() {
                return;
            }
            notify();
        }
    }
}

/// Frees trees on a thread of its own. Where little of a large file's tree was used again, that takes
/// 20 ms and more, which one would notice while typing.
fn free_later(trees: Trees) {
    static OLD: OnceLock<Option<Sender<Trees>>> = OnceLock::new();
    let old = OLD.get_or_init(|| {
        let (tx, rx) = channel::<Trees>();
        let thread = std::thread::Builder::new().name("old trees".to_owned());
        thread.spawn(move || rx.into_iter().for_each(drop)).ok().map(|_| tx)
    });
    // Without the thread they are freed here.
    if let Some(tx) = old {
        let _ = tx.send(trees);
    }
}

/// The rope's text from `byte` to the end of its chunk.
fn chunk_at(rope: &Rope, byte: usize) -> &[u8] {
    if byte >= rope.len_bytes() {
        return &[];
    }
    let (chunk, chunk_start, _, _) = rope.chunk_at_byte(byte);
    &chunk.as_bytes()[byte - chunk_start..]
}

// ----- per-document state ----------------------------------------------------------

/// Tree-sitter state for one document, owned by the UI thread.
pub struct TsState {
    pub lang: Lang,
    /// Last buffer version sent to the worker.
    sent_version: Option<u64>,
    /// Edits sent to the worker, tagged with the version they produce, that
    /// `trees` don't include yet.
    inflight: Vec<(u64, Vec<SyntaxEdit>)>,
    /// Latest parsed trees and the buffer version they match.
    trees: Option<(u64, Trees)>,
    /// (buffer version, tree version, first line, last line, theme generation,
    /// rainbow brackets) that `lines` was computed for.
    computed_for: Option<(u64, u64, usize, usize, u64, bool)>,
    /// Highlighted spans for the lines last prepared.
    pub lines: HashMap<usize, Vec<Span>>,
    /// The same for the minimap's lines, and what they were computed for.
    minimap_for: Option<(u64, u64, usize, usize, u64, bool)>,
    pub minimap_lines: HashMap<usize, Vec<Span>>,
}

impl TsState {
    /// Whether char `pos` is text rather than code: in a string, character literal or
    /// comment, but not in code interpolated into a string. `None` while the tree is
    /// behind the text, so positions in it can't be trusted.
    pub fn is_literal_at(&self, buf: &Buffer, pos: usize) -> Option<bool> {
        let (version, trees) = self.trees.as_ref()?;
        if *version != buf.version() || pos >= buf.len_chars() {
            return None;
        }
        let byte = buf.rope().char_to_byte(pos);
        let block = trees.blocks.iter().find(|b| b.bytes().contains(&byte));
        let tree = block.map_or(&trees.main, |b| &b.tree);
        let mut node = tree.root_node().descendant_for_byte_range(byte, byte + 1);
        while let Some(n) = node {
            let kind = n.kind();
            if kind.contains("interpolation") || kind.contains("substitution") {
                return Some(false);
            }
            if kind.contains("comment")
                || kind.contains("string")
                || kind.contains("char_literal")
                || kind.contains("character_literal")
                || kind == "rune_literal"
                || kind == "regex"
            {
                return Some(true);
            }
            node = n.parent();
        }
        Some(false)
    }
}

impl TsState {
    pub fn new(lang: Lang) -> Option<Self> {
        config(lang)?;
        Some(Self {
            lang,
            sent_version: None,
            inflight: Vec::new(),
            trees: None,
            computed_for: None,
            lines: HashMap::new(),
            minimap_for: None,
            minimap_lines: HashMap::new(),
        })
    }

    /// Sends the buffer to the worker if it changed since the last send.
    pub fn sync(&mut self, uid: u64, buf: &mut Buffer, worker: &SyntaxWorker) {
        if self.sent_version == Some(buf.version()) {
            return;
        }
        let edits = buf.take_syntax_edits();
        let version = buf.version();
        let msg = Msg::Parse { uid, version, lang: self.lang, rope: buf.rope().clone(), edits: edits.clone() };
        if worker.tx.send(msg).is_ok() {
            self.inflight.push((version, edits));
            self.sent_version = Some(version);
        }
    }

    /// Parses on the calling thread instead of the worker (benchmarks, tools).
    /// Applies the buffer's pending edits so the reparse is incremental.
    pub fn parse_sync(&mut self, buf: &mut Buffer) {
        let mut trees = self.trees.take().map(|(_, t)| t);
        for edit in self.inflight.drain(..).flat_map(|(_, e)| e).chain(buf.take_syntax_edits()) {
            match (edit, trees.as_mut()) {
                (SyntaxEdit::Reset, _) => trees = None,
                (SyntaxEdit::Edit(e), Some(t)) => t.edit(&e),
                (SyntaxEdit::Edit(_), None) => {}
            }
        }
        let mut parser = Parser::new();
        if parser.set_language(&self.lang.language()).is_err() {
            return;
        }
        if let Some(t) = Trees::parse(&mut parser, self.lang, buf.rope(), trees.as_ref()) {
            self.trees = Some((buf.version(), t));
            self.sent_version = Some(buf.version());
        }
    }

    pub fn accept(&mut self, parsed: Parsed) {
        // Versions only increase within a session except through undo, so match
        // by position in the in-flight list rather than by comparing numbers.
        let Some(idx) = self.inflight.iter().position(|(v, _)| *v == parsed.version) else {
            return free_later(parsed.trees);
        };
        self.inflight.drain(..=idx);
        if let Some((_, old)) = self.trees.replace((parsed.version, parsed.trees)) {
            free_later(old);
        }
    }

    /// Version of the latest parsed tree.
    pub fn tree_version(&self) -> Option<u64> {
        self.trees.as_ref().map(|(v, _)| *v)
    }

    /// The latest tree with edits it hasn't seen applied, so node positions
    /// match the buffer (new text may not be reflected in its structure yet).
    pub fn current_tree(&self, buf: &Buffer) -> Option<Tree> {
        let (_, trees) = self.trees.as_ref()?;
        let mut tree = trees.main.clone();
        for e in self.unseen_edits(buf) {
            match e {
                SyntaxEdit::Reset => return None,
                SyntaxEdit::Edit(e) => tree.edit(e),
            }
        }
        Some(tree)
    }

    /// The edits made since the latest trees were parsed.
    fn unseen_edits<'a>(&'a self, buf: &'a Buffer) -> impl Iterator<Item = &'a SyntaxEdit> {
        self.inflight.iter().flat_map(|(_, e)| e.iter()).chain(buf.peek_syntax_edits())
    }

    /// A tree exactly matching the buffer, reparsed incrementally on this
    /// thread without disturbing the background worker.
    pub fn fresh_tree(&self, buf: &Buffer) -> Option<Tree> {
        let old = self.current_tree(buf);
        let mut parser = Parser::new();
        parser.set_language(&self.lang.language()).ok()?;
        parse_rope(&mut parser, buf.rope(), old.as_ref())
    }

    /// Computes highlighted spans for `first..=last` (char-based, per line).
    pub fn prepare(&mut self, buf: &Buffer, first: usize, last: usize, rainbow: bool) {
        let Some((tree_version, _)) = &self.trees else {
            self.lines.clear();
            return;
        };
        let key = (buf.version(), *tree_version, first, last, crate::appearance::theme::generation(), rainbow);
        if self.computed_for == Some(key) {
            return;
        }
        self.computed_for = Some(key);
        self.lines = self.compute(buf, first, last, rainbow).unwrap_or_default();
    }

    /// Spans for `first..=last` kept apart from the view's, for the minimap.
    pub fn prepare_minimap(&mut self, buf: &Buffer, first: usize, last: usize) {
        let Some((tree_version, _)) = &self.trees else {
            self.minimap_lines.clear();
            return;
        };
        let key = (buf.version(), *tree_version, first, last, crate::appearance::theme::generation(), false);
        if self.minimap_for == Some(key) {
            return;
        }
        self.minimap_for = Some(key);
        self.minimap_lines = self.compute(buf, first, last, false).unwrap_or_default();
    }

    fn compute(&self, buf: &Buffer, first: usize, last: usize, rainbow: bool) -> Option<HashMap<usize, Vec<Span>>> {
        let (_, trees) = self.trees.as_ref()?;
        let mut out = HashMap::new();

        // Bring the trees up to date with edits they haven't seen, so unchanged
        // regions keep the right positions until the worker catches up.
        let mut trees = Cow::Borrowed(trees);
        for e in self.unseen_edits(buf) {
            match e {
                SyntaxEdit::Reset => return None,
                SyntaxEdit::Edit(e) => trees.to_mut().edit(e),
            }
        }

        let rope = buf.rope();
        let last = last.min(buf.len_lines() - 1);
        let start = rope.line_to_byte(first);
        let end = if last + 1 < rope.len_lines() { rope.line_to_byte(last + 1) } else { rope.len_bytes() };
        let plain = Style { color: crate::appearance::theme::current().palette.editor_fg, italic: false };
        let mut styles = vec![plain; end - start];
        highlight_bytes(config(self.lang)?, &trees.main, rope, start, &mut styles, rainbow);
        for block in &trees.blocks {
            let bytes = block.bytes();
            let (from, to) = (bytes.start.max(start), bytes.end.min(end));
            if from < to
                && let Some(cfg) = config(block.lang)
            {
                highlight_bytes(cfg, &block.tree, rope, from, &mut styles[from - start..to - start], rainbow);
            }
        }

        for line in first..=last {
            let line_start = rope.line_to_byte(line);
            let mut spans: Vec<Span> = Vec::new();
            let mut byte = line_start;
            for c in rope.slice(buf.line_start(line)..buf.line_end(line)).chars() {
                let style = styles[byte - start];
                match spans.last_mut() {
                    Some(s) if s.color == style.color && s.italic == style.italic => s.len += 1,
                    _ => spans.push(Span { len: 1, color: style.color, italic: style.italic }),
                }
                byte += c.len_utf8();
            }
            out.insert(line, spans);
        }
        Some(out)
    }
}

/// Paints `tree`'s colors over `styles`, one for each byte from `start`.
fn highlight_bytes(cfg: &LangConfig, tree: &Tree, rope: &Rope, start: usize, styles: &mut [Style], rainbow: bool) {
    let theme = crate::appearance::theme::current();
    let capture_styles: Vec<Option<Style>> = cfg
        .query
        .capture_names()
        .iter()
        .map(|n| crate::appearance::theme::capture_style(&theme, n).map(|(color, italic)| Style { color, italic }))
        .collect();
    let end = start + styles.len();
    let mut literal = vec![false; styles.len()];

    // Collect captures, then paint larger nodes first so inner nodes win;
    // for the same node the earlier pattern wins (tree-sitter convention).
    let mut caps: Vec<(usize, usize, usize, u32)> = Vec::new();
    let mut cursor = QueryCursor::new();
    cursor.set_byte_range(start..end);
    let text = |node: Node| rope.byte_slice(node.byte_range()).chunks().map(str::as_bytes);
    let mut matches = cursor.matches(&cfg.query, tree.root_node(), text);
    while let Some(m) = matches.next() {
        for c in m.captures() {
            let r = c.node.byte_range();
            caps.push((r.start, r.end, m.pattern_index, c.index));
        }
    }
    caps.sort_by(|a, b| (b.1 - b.0).cmp(&(a.1 - a.0)).then(b.2.cmp(&a.2)));
    for (s, e, _, idx) in caps {
        let (s, e) = (s.max(start) - start, e.min(end).saturating_sub(start));
        if s >= e {
            continue;
        }
        if let Some(style) = capture_styles[idx as usize] {
            styles[s..e].fill(style);
        }
        if cfg.literal[idx as usize] {
            literal[s..e].fill(true);
        }
    }

    if rainbow {
        let palette = &theme.palette;
        paint_brackets(
            tree.root_node(),
            0,
            start,
            end,
            styles,
            &literal,
            (palette.rainbow, palette.bracket_unexpected),
        );
    }
}

/// Rainbow brackets in one walk over the nodes overlapping `[start, end)`.
/// A bracket's depth is the number of enclosing nodes that open with a bracket.
fn paint_brackets(
    node: Node,
    depth: usize,
    start: usize,
    end: usize,
    styles: &mut [Style],
    literal: &[bool],
    (colors, unexpected): ([Color; 3], Color),
) {
    let opens = node.child(0).is_some_and(|c| matches!(c.kind(), "(" | "[" | "{"));
    let depth = depth + usize::from(opens);
    let mut cursor = node.walk();
    if cursor.goto_first_child_for_byte(start).is_none() {
        return;
    }
    loop {
        let child = cursor.node();
        if child.start_byte() >= end {
            break;
        }
        if child.child_count() > 0 {
            paint_brackets(child, depth, start, end, styles, literal, (colors, unexpected));
        } else if !child.is_named() && !child.is_missing() && matches!(child.kind(), "(" | ")" | "[" | "]" | "{" | "}")
        {
            let i = child.start_byte();
            if (start..end).contains(&i) && !literal[i - start] {
                // A closing bracket needs its opener before it among its siblings.
                let opener = match child.kind() {
                    ")" => Some("("),
                    "]" => Some("["),
                    "}" => Some("{"),
                    _ => None,
                };
                let stray = opener.is_some_and(|o| {
                    let mut prev = child.prev_sibling();
                    while let Some(p) = prev {
                        if p.kind() == o && !p.is_missing() {
                            return false;
                        }
                        prev = p.prev_sibling();
                    }
                    true
                });
                let color =
                    if stray { Some(unexpected) } else { (depth > 0).then(|| colors[(depth - 1) % colors.len()]) };
                if let Some(color) = color {
                    styles[i - start] = Style { color, italic: false };
                }
            }
        }
        if !cursor.goto_next_sibling() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colors(lang: Lang, src: &str, line: usize) -> Vec<(String, Color)> {
        let (buf, mut ts) = parsed(lang, src);
        ts.prepare(&buf, 0, buf.len_lines() - 1, true);
        let text: Vec<char> = buf.line_text(line).chars().collect();
        let mut out = Vec::new();
        let mut i = 0;
        for s in &ts.lines[&line] {
            out.push((text[i..i + s.len].iter().collect(), s.color));
            i += s.len;
        }
        out
    }

    /// A tree for `src`, as the worker would have parsed it.
    fn parsed(lang: Lang, src: &str) -> (Buffer, TsState) {
        let mut buf = Buffer::new(src);
        let mut ts = TsState::new(lang).expect("query compiles");
        ts.parse_sync(&mut buf);
        (buf, ts)
    }

    #[test]
    fn brackets_in_strings_are_text() {
        let (buf, ts) = parsed(Lang::Rust, "fn a() { let s = \"}\"; b(s) }");
        assert_eq!(ts.is_literal_at(&buf, 18), Some(true), "the brace in the string");
        assert_eq!(ts.is_literal_at(&buf, 7), Some(false));
        let code = &mut |p| !ts.is_literal_at(&buf, p).unwrap_or(false);
        assert_eq!(buf.matching_bracket_where(7, 1000, code), Some((7, 27)));
        assert_eq!(buf.matching_bracket(7, 1000), Some((7, 18)), "text alone is fooled");
        assert_eq!(buf.enclosing_brackets_where(21, 1000, code), Some((7, 27)));
        // Code interpolated into a string is code; a comment's brackets are text.
        let (buf, ts) = parsed(Lang::JavaScript, "x = `a${(b)}`; // (");
        assert_eq!(ts.is_literal_at(&buf, 8), Some(false));
        assert_eq!(ts.is_literal_at(&buf, 5), Some(true));
        assert_eq!(ts.is_literal_at(&buf, 18), Some(true));
    }

    #[test]
    fn stray_closing_brackets_stand_out() {
        let palette = crate::appearance::theme::current().palette;
        let line = colors(Lang::Rust, "fn a() { b()); }", 0);
        let of = |s: &str| line.iter().filter(|(t, _)| t.contains(s)).map(|(_, c)| *c).collect::<Vec<_>>();
        // The second `)` after `b(` closes nothing.
        assert!(of(")").contains(&palette.bracket_unexpected), "{line:?}");
        let good = colors(Lang::Rust, "fn a() { b(); }", 0);
        assert!(good.iter().all(|(_, c)| *c != palette.bracket_unexpected), "{good:?}");
    }

    #[test]
    fn all_queries_compile() {
        for lang in Lang::ALL {
            if let Err(e) = Query::new(&lang.language(), &lang.highlights()) {
                panic!("{lang:?} highlights query: {e}");
            }
            if let Some(tags) = lang.tags()
                && let Err(e) = Query::new(&lang.language(), &tags)
            {
                panic!("{lang:?} tags query: {e}");
            }
        }
    }

    #[test]
    fn rust_keywords_functions_and_strings() {
        let spans = colors(Lang::Rust, "fn main() { let s = \"hi\"; }", 0);
        let color_of = |t: &str| spans.iter().find(|(s, _)| s.contains(t)).map(|(_, c)| *c);
        assert_eq!(color_of("fn"), Some(Color::from_rgb(0x56, 0x9c, 0xd6)));
        assert_eq!(color_of("main"), Some(Color::from_rgb(0xdc, 0xdc, 0xaa)));
        assert_eq!(color_of("\"hi\""), Some(Color::from_rgb(0xce, 0x91, 0x78)));
    }

    #[test]
    fn rainbow_brackets_by_depth_and_not_in_strings() {
        let src = "fn f() { g((1), \"(\"); }";
        // Expand spans to one color per char.
        let per_char: Vec<Color> =
            colors(Lang::Rust, src, 0).iter().flat_map(|(s, c)| std::iter::repeat_n(*c, s.chars().count())).collect();
        let at = |i: usize| per_char[i];
        let rainbow = crate::appearance::theme::current().palette.rainbow;
        // f( ) at 4,5 and { } at 7,22: depth 1. g( ) at 10,19: depth 2. ( ) at 11,13: depth 3.
        assert_eq!((at(4), at(5), at(7), at(22)), (rainbow[0], rainbow[0], rainbow[0], rainbow[0]));
        assert_eq!((at(10), at(19)), (rainbow[1], rainbow[1]));
        assert_eq!((at(11), at(13)), (rainbow[2], rainbow[2]));
        // The "(" inside the string literal keeps the string color.
        assert_eq!(at(17), Color::from_rgb(0xce, 0x91, 0x78));
    }

    #[test]
    fn json_keys_and_values_differ() {
        let spans = colors(Lang::Json, "{\"a\": 1}", 0);
        let key = spans.iter().find(|(s, _)| s.contains("\"a\"")).unwrap().1;
        let num = spans.iter().find(|(s, _)| s.contains('1')).unwrap().1;
        assert_eq!(key, Color::from_rgb(0x9c, 0xdc, 0xfe));
        assert_eq!(num, Color::from_rgb(0xb5, 0xce, 0xa8));
    }

    #[test]
    fn stale_tree_is_adjusted_for_unparsed_edits() {
        let src = "fn a() {}\nfn b() {}\n";
        let mut buf = Buffer::new(src);
        buf.track_syntax_edits();
        let mut ts = TsState::new(Lang::Rust).unwrap();
        ts.parse_sync(&mut buf);
        // Insert at the top; the tree is now stale but `prepare` applies the edit.
        buf.set_single(crate::editor::buffer::Selection::cursor(0));
        buf.insert("// x\n");
        ts.prepare(&buf, 0, buf.len_lines() - 1, true);
        let line2: usize = ts.lines[&2].iter().map(|s| s.len).sum();
        assert_eq!(line2, buf.line_text(2).chars().count());
        // "fn" on the shifted line is still a keyword.
        assert_eq!(ts.lines[&2][0].color, Color::from_rgb(0x56, 0x9c, 0xd6));
    }

    /// The color where `needle` first appears.
    fn color_at(ts: &TsState, buf: &Buffer, needle: &str) -> Color {
        let text = buf.rope().to_string();
        let byte = text.find(needle).unwrap_or_else(|| panic!("no {needle} in {text}"));
        let at = text[..byte].chars().count();
        let line = buf.rope().char_to_line(at);
        let mut col = at - buf.line_start(line);
        for s in &ts.lines[&line] {
            if col < s.len {
                return s.color;
            }
            col -= s.len;
        }
        panic!("no color at {needle}");
    }

    const KEYWORD: Color = Color::from_rgb(0x56, 0x9c, 0xd6);
    const STRING: Color = Color::from_rgb(0xce, 0x91, 0x78);
    const NUMBER: Color = Color::from_rgb(0xb5, 0xce, 0xa8);

    fn html(src: &str) -> (Buffer, TsState) {
        let (buf, mut ts) = parsed(Lang::Html, src);
        ts.prepare(&buf, 0, buf.len_lines() - 1, true);
        (buf, ts)
    }

    #[test]
    fn scripts_and_styles_in_html_are_colored() {
        let src = "<p title=\"t\">const é</p>\n<style>\n.a { width: 12px; }\n</style>\n\
                   <script>\nconst é = 'hi';\n</script>\n<b>let 34</b>\n";
        let (buf, ts) = html(src);
        let fg = crate::appearance::theme::current().palette.editor_fg;
        let of = |needle: &str| color_at(&ts, &buf, needle);
        assert_eq!(of("const é</p>"), fg, "text in the page");
        assert_eq!(of("let 34"), fg, "text after the script");
        assert_eq!(of("const é ="), KEYWORD);
        assert_eq!(of("'hi'"), STRING);
        assert_eq!(of("12px"), NUMBER);
        assert_eq!(of("style>"), of("p title"), "tags keep their color");
        assert_eq!(of("/script>"), of("/p>"));
        // Only part of a block in view.
        let (buf, mut ts) = parsed(Lang::Html, src);
        ts.prepare(&buf, 5, 5, true);
        assert_eq!(ts.lines[&5][0].color, KEYWORD);
        ts.prepare_minimap(&buf, 2, 5);
        assert_eq!(ts.minimap_lines[&5][0].color, KEYWORD);
        // A script not closed yet.
        let (buf, ts) = html("<p>a</p>\n<script>\nlet a = 'hi';\n");
        assert_eq!(color_at(&ts, &buf, "let a"), KEYWORD);
        // XHTML's way of keeping `<` in a script.
        let (buf, ts) = html("<script>//<![CDATA[\nlet a = 'hi';\n//]]></script>");
        assert_eq!(color_at(&ts, &buf, "'hi'"), STRING);
        let (buf, ts) = html("<script><![CDATA[\nlet a = 'hi';\n]]></script>");
        assert_eq!(color_at(&ts, &buf, "let a"), KEYWORD);
        assert_eq!(color_at(&ts, &buf, "'hi'"), STRING);
        for text in ["<![CDATA[", " \n<![CDATA[]]>\n", "<![CDATA[é]]", "<![CDATA[ ]]> x", "]]>"] {
            html(&format!("<script>{text}</script>"));
        }
    }

    #[test]
    fn a_script_says_its_language() {
        let lang = |tag: &str| {
            let name = tag.split(' ').next().unwrap();
            let (_, ts) = parsed(Lang::Html, &format!("<{tag}>\nx\n</{name}>"));
            ts.trees.unwrap().1.blocks.first().map(|b| b.lang)
        };
        for tag in [
            "script",
            "SCRIPT",
            "script src=a.js defer",
            "script type",
            "script type=\"\"",
            "script type=\"module\"",
            "script type='text/javascript'",
            "script type=text/javascript",
            "script TYPE=\"Text/JavaScript; charset=utf-8\"",
            "script type=\"application/x-javascript\"",
            "script type=\"text/javascript1.5\"",
        ] {
            assert_eq!(lang(tag), Some(Lang::JavaScript), "{tag}");
        }
        for (tag, expected) in [
            ("script lang=\"ts\"", Some(Lang::TypeScript)),
            ("script type=\"module\" lang=\"ts\"", Some(Lang::TypeScript)),
            ("script type=\"text/typescript\"", Some(Lang::TypeScript)),
            ("script lang=\"tsx\"", Some(Lang::Tsx)),
            ("script type=\"text/babel\"", Some(Lang::Jsx)),
            ("script type=\"application/json\"", Some(Lang::Json)),
            ("script type=\"application/ld+json\"", Some(Lang::Json)),
            ("script type=\"importmap\"", Some(Lang::Json)),
            ("script type=\"text/x-template\"", None),
            ("script type=\"x-shader/x-vertex\"", None),
            ("style", Some(Lang::Css)),
            ("style type=\"text/css\" media=\"print\"", Some(Lang::Css)),
            ("style lang=\"stylus\"", None),
        ] {
            assert_eq!(lang(tag), expected, "{tag}");
        }
        // TypeScript's own words, JSON, and a template left plain.
        let (buf, ts) = html(
            "<script lang=\"ts\">interface A { b: string }</script>\n\
             <script type=\"application/json\">{\"k\": 12}</script>\n\
             <script type=\"text/x-template\">let q = 5</script>",
        );
        assert_eq!(color_at(&ts, &buf, "interface"), KEYWORD);
        assert_eq!(color_at(&ts, &buf, "12}"), NUMBER);
        assert_eq!(color_at(&ts, &buf, "let q"), crate::appearance::theme::current().palette.editor_fg);
    }

    #[test]
    fn brackets_in_html_scripts() {
        let src = "<p>(</p><script>f({a: \"(\"}); // )\n</script><style>/* { */ a { b: url(\"(\") }</style>";
        let (buf, ts) = html(src);
        let literal = |needle: &str, skip: usize| ts.is_literal_at(&buf, src.find(needle).unwrap() + skip);
        assert_eq!(literal("f({", 1), Some(false));
        assert_eq!(literal("\"(\"})", 1), Some(true), "in a script's string");
        assert_eq!(literal("// )", 3), Some(true), "in a script's comment");
        assert_eq!(literal("/* {", 3), Some(true), "in a style's comment");
        assert_eq!(literal("a { b", 2), Some(false));
        assert_eq!(literal("(</p>", 0), Some(false));
        let open = src.find("f({").unwrap() + 1;
        let close = src.find("); //").unwrap();
        let code = &mut |p| !ts.is_literal_at(&buf, p).unwrap_or(false);
        assert_eq!(buf.matching_bracket_where(open, 1000, code), Some((open, close)));

        let rainbow = crate::appearance::theme::current().palette.rainbow;
        assert_eq!(color_at(&ts, &buf, "({a"), rainbow[0]);
        assert_eq!(color_at(&ts, &buf, "{a"), rainbow[1]);
        assert_eq!(color_at(&ts, &buf, "}); //"), rainbow[1]);
        assert_eq!(color_at(&ts, &buf, "); //"), rainbow[0]);
        assert_eq!(color_at(&ts, &buf, "(\"})"), STRING);
        assert_eq!(color_at(&ts, &buf, "{ b"), rainbow[0], "each block starts from depth one");
    }

    #[test]
    fn stale_script_trees_are_adjusted_for_unparsed_edits() {
        let mut buf = Buffer::new("<p>a</p>\n<script>\nlet a = 1;\nlet b = 'x';\n</script>\n");
        buf.track_syntax_edits();
        let mut ts = TsState::new(Lang::Html).unwrap();
        ts.parse_sync(&mut buf);
        // At the top, then right where the script's text starts.
        for (before, new) in [("<p>", "<i>é</i>\n"), ("\nlet a", "let c = 2;")] {
            let text = buf.rope().to_string();
            let at = text[..text.find(before).unwrap()].chars().count();
            buf.set_single(crate::editor::buffer::Selection::cursor(at));
            buf.insert(new);
            ts.prepare(&buf, 0, buf.len_lines() - 1, true);
            assert_eq!(color_at(&ts, &buf, "let b"), KEYWORD, "after {new:?}");
            assert_eq!(color_at(&ts, &buf, "'x'"), STRING, "after {new:?}");
        }
    }

    /// Typing reuses the trees from before each edit: they must come out as a first parse would.
    #[test]
    fn reparsed_scripts_match_a_first_parse() {
        let start = "<script>\nlet a = `x${1}`;\nf(a);\n</script>\n<p>b</p>\n<style>\n.a { b: c }\n</style>\n\
                     <script lang=\"ts\">let d: number = 1</script>\n";
        let open = |text: &str| {
            let mut buf = Buffer::new(text);
            buf.track_syntax_edits();
            let mut ts = TsState::new(Lang::Html).unwrap();
            ts.parse_sync(&mut buf);
            (buf, ts)
        };
        let shape = |ts: &TsState| {
            let blocks = &ts.trees.as_ref().unwrap().1.blocks;
            blocks.iter().map(|b| (b.lang, b.bytes(), b.tree.root_node().to_sexp())).collect::<Vec<_>>()
        };
        let pieces = [
            "(",
            "}",
            "`",
            "</script>",
            "<script>",
            "<style>",
            "<![CDATA[",
            "]]>",
            "\n",
            "x",
            "/*",
            "'",
            " = 1;",
            "é",
            "",
        ];
        let mut seed = 7u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let (mut buf, mut ts) = open(start);
        for step in 0..600 {
            if step % 20 == 0 {
                (buf, ts) = open(start);
            }
            // Sometimes two edits before the parse, as when typing is faster than it.
            for _ in 0..=next(2) {
                match next(8) {
                    0 | 1 => drop(buf.undo()),
                    2 => drop(buf.redo()),
                    _ => {}
                }
                let at = next(buf.len_chars() + 1);
                let to = (at + next(4)).min(buf.len_chars());
                buf.set_single(crate::editor::buffer::Selection::new(at, to));
                buf.insert(pieces[next(pieces.len())]);
            }
            ts.parse_sync(&mut buf);
            let text = buf.rope().to_string();
            assert_eq!(shape(&ts), shape(&open(&text).1), "step {step}: {text}");
        }
    }

    /// Reads files nested as deeply as they're still read, and more deeply, with half the stack
    /// that Windows gives a program's first thread. Without optimization a level takes four times
    /// as much.
    #[test]
    fn deep_files_do_not_use_up_the_stack() {
        fn read(extension: &str, text: &str) {
            let lang = Lang::from_extension(extension).unwrap();
            crate::analysis::complexity::functions_in(lang, "a", text);
            crate::analysis::flow::function_flow(lang, text, text.len() / 2);
            crate::analysis::flow::function_activity(lang, text, text.len() / 2);
            crate::analysis::diagrams::data_flow(lang, text, text.len() / 2);
            crate::build::cargo::discover_tests(text, &[]);
            crate::data::data_tree::parse(extension, text);
            let style = crate::editor::generate::Style { unit: "  ", nl: "\n", nullable: false };
            crate::editor::generate::actions(extension, text, text.len() / 2, style);
            crate::language::likely::check(extension, text);
            crate::language::markup::check(extension, text);
            crate::launch::run::program_lines(std::path::Path::new(&format!("a.{extension}")), text);
            let mut parser = Parser::new();
            parser.set_language(&lang.language()).unwrap();
            crate::editor::structure::symbols(&parser.parse(text, None).unwrap(), text, lang);
        }
        let all = || {
            for levels in [60, 120, 240, 480, 5000] {
                let nest = |open: &str, middle: &str, close: &str| {
                    format!("{}{middle}{}", open.repeat(levels), close.repeat(levels))
                };
                for extension in ["rs", "c", "cpp", "java", "cs", "go", "js", "tsx", "py"] {
                    let (head, tail) = match extension {
                        "rs" => ("fn a() {", "}"),
                        "java" | "cs" => ("class A { void a() {", "}}"),
                        "go" => ("package a\nfunc a() {", "}"),
                        "js" | "tsx" => ("function a() {", "}"),
                        "py" => ("def a():\n  ", ""),
                        _ => ("void a() {", "}"),
                    };
                    for (open, middle, close) in
                        [("(", "1", ")"), ("f(", "x", ")"), ("if (x) {", "", "}"), ("x + ", "1", "")]
                    {
                        read(extension, &format!("{head}{}{tail}", nest(open, middle, close)));
                    }
                }
                read("json", &nest("[", "1", "]"));
                read("json", &nest("{\"a\":", "1", "}"));
                read("yaml", &nest("- ", "a", ""));
                read("toml", &format!("a = {}", nest("[", "1", "]")));
                read("html", &nest("<b>", "a", "</b>"));
                read("md", &nest("> ", "a", ""));
                read("c", &nest("#if A\n", "int main() {}\n", "#endif\n"));
            }
        };
        let stack = if cfg!(debug_assertions) { 2048 } else { 512 };
        std::thread::Builder::new().stack_size(stack * 1024).spawn(all).unwrap().join().unwrap();
    }

    /// Some grammars wrote past the end of the buffer that their state is kept in
    /// (patches/README.md), which ended the program.
    #[test]
    fn very_deep_files_parse() {
        let indented = |line: &str| (0..700).map(|n| format!("{}{line}\n", " ".repeat(n))).collect::<String>();
        for (lang, text) in [
            (Lang::Yaml, "- ".repeat(700)),
            (Lang::Yaml, "[".repeat(700)),
            (Lang::Yaml, indented("a:")),
            (Lang::Python, indented("if a:")),
            // An odd number of texts in texts, so the levels start at an odd byte.
            (Lang::Python, indented("if a:") + &" ".repeat(700) + "f\"{x}\""),
            (Lang::Html, "<b>".repeat(3000)),
            (Lang::Html, "<my-own>".repeat(3000)),
            (Lang::Markdown, "> ".repeat(700)),
            (Lang::Markdown, "- ".repeat(700)),
            (Lang::CSharp, "$\"{".repeat(700)),
            (Lang::Bash, (0..700).map(|n| format!("cat <<A{n}\n")).collect()),
            (Lang::Bash, "$((".repeat(700)),
        ] {
            let mut parser = Parser::new();
            parser.set_language(&lang.language()).unwrap();
            assert!(parser.parse(&text, None).is_some(), "{lang:?}");
        }
    }
}
