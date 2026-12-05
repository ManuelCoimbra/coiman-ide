//! Markdown for the preview, read by pulldown-cmark: CommonMark with GitHub's tables,
//! strikethrough, task lists, footnotes, alerts and math. It never fetches anything: what
//! images and links name is left to whoever shows them. Nothing in it runs: raw HTML is
//! read for the few tags that change how text looks, and any other tag is text.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use pulldown_cmark::{Alignment, BlockQuoteKind, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

/// How a run of text looks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    /// Smaller and lower, or smaller and higher (`<sub>`, `<sup>`, a footnote's number).
    pub sub: bool,
    pub sup: bool,
    /// Where it leads, when it's (part of) a link.
    pub link: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inline {
    Text(String, Style),
    Image {
        alt: String,
        url: String,
        link: Option<String>,
    },
    /// TeX: `$…$`, or `$$…$$` on a line of its own.
    Math {
        tex: String,
        display: bool,
    },
    /// A place a link can lead to: takes no room.
    Anchor(String),
    /// A line break inside a paragraph.
    Break,
}

/// The kinds of GitHub's alerts (`> [!NOTE]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Callout {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl Callout {
    pub fn title(self) -> &'static str {
        match self {
            Callout::Note => "Note",
            Callout::Tip => "Tip",
            Callout::Important => "Important",
            Callout::Warning => "Warning",
            Callout::Caution => "Caution",
        }
    }
}

/// A footnote: its number, and what it says with links back to where it's referred to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub number: usize,
    pub blocks: Vec<Block>,
}

impl Note {
    /// What `#…` links to it with: a colon is never in a heading's anchor.
    pub fn anchor(&self) -> String {
        note_anchor(self.number)
    }
}

fn note_anchor(number: usize) -> String {
    format!("footnote:{number}")
}

fn reference_anchor(number: usize, nth: usize) -> String {
    format!("footnote-reference:{number}:{nth}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    None,
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// `Some(done)` for a task list item.
    pub task: Option<bool>,
    /// For a task, the byte in the text between its brackets: what [`toggle_task`] changes.
    pub mark: usize,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// `anchor` is what `#anchor` links to it with, as GitHub makes them; `line` is the line
    /// of the text it starts on, from 0.
    Heading {
        level: u8,
        line: usize,
        text: Vec<Inline>,
        anchor: String,
    },
    Paragraph(Vec<Inline>),
    Code {
        lang: String,
        text: String,
    },
    /// `start` is the first number of a numbered list.
    List {
        start: Option<u64>,
        items: Vec<Item>,
    },
    /// A ```math block's TeX.
    Math(String),
    Quote(Vec<Block>),
    Callout {
        kind: Callout,
        blocks: Vec<Block>,
    },
    /// `<details>`: `open` is how it starts.
    Details {
        open: bool,
        summary: Vec<Inline>,
        blocks: Vec<Block>,
    },
    /// The footnotes, after everything else.
    Footnotes(Vec<Note>),
    Rule,
    Table {
        align: Vec<Align>,
        header: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
}

enum Kind {
    Root,
    Quote(Option<Callout>),
    List(Option<u64>, Vec<Item>),
    /// Whether it's a done task, and where its mark is.
    Item(Option<bool>, usize),
    Details {
        open: bool,
        summary: Option<Vec<Inline>>,
    },
    /// A footnote's label.
    Note(String),
}

struct Container {
    kind: Kind,
    blocks: Vec<Block>,
}

#[derive(Default)]
struct Table {
    align: Vec<Align>,
    header: Vec<Vec<Inline>>,
    rows: Vec<Vec<Vec<Inline>>>,
    row: Vec<Vec<Inline>>,
}

struct Builder {
    containers: Vec<Container>,
    inlines: Vec<Inline>,
    bold: u32,
    italic: u32,
    strike: u32,
    code: u32,
    sub: u32,
    sup: u32,
    links: Vec<String>,
    /// An image being read: its address, and its alt text so far.
    image: Option<(String, String)>,
    /// A code block being read: its language and text.
    code_block: Option<(String, String)>,
    html: Option<String>,
    table: Option<Table>,
    anchors: HashMap<String, usize>,
    /// Inside a heading: only inline text fits.
    heading: bool,
    /// Inside an HTML heading (`<h1>`…`<h6>`, as many READMEs written for GitHub have): its
    /// level and the line it starts on.
    html_heading: Option<(u8, usize)>,
    /// The line the event being read starts on (counted at headings and HTML); in a block of
    /// HTML, the line of the tag being read.
    line: usize,
    /// The line a block of HTML starts on.
    html_line: usize,
    /// Labels of the footnotes the document has, in small letters.
    defined: HashSet<String>,
    /// Footnotes' labels, numbered in the order they're first referred to, and how often.
    noted: Vec<(String, usize)>,
    /// What footnotes say, by label.
    notes: Vec<(String, Vec<Block>)>,
}

impl Builder {
    fn style(&self) -> Style {
        Style {
            bold: self.bold > 0,
            italic: self.italic > 0,
            strike: self.strike > 0,
            code: self.code > 0,
            sub: self.sub > 0,
            sup: self.sup > 0,
            link: self.links.last().filter(|l| !l.is_empty()).cloned(),
        }
    }

    /// Whatever HTML left open ends with the block it's in.
    fn close_styles(&mut self) {
        (self.bold, self.italic, self.strike, self.code, self.sub, self.sup) = (0, 0, 0, 0, 0, 0);
        self.links.clear();
    }

    /// Ends `<details>` left open in what's ending.
    fn close_details(&mut self) {
        while matches!(self.containers.last(), Some(Container { kind: Kind::Details { .. }, .. })) {
            self.end_details();
        }
    }

    fn end_details(&mut self) {
        self.flush();
        if let Some(Container { kind: Kind::Details { open, summary }, blocks }) = self.containers.pop() {
            let summary = summary
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| vec![Inline::Text("Details".to_owned(), Style::default())]);
            self.block(Block::Details { open, summary, blocks });
        }
    }

    /// A reference to a footnote: its number, raised, leading to it.
    fn footnote_reference(&mut self, label: &str) {
        let key = label.to_lowercase();
        if !self.defined.contains(&key) {
            self.text(&format!("[^{label}]"));
            return;
        }
        let at = self.noted.iter().position(|(l, _)| *l == key).unwrap_or_else(|| {
            self.noted.push((key, 0));
            self.noted.len() - 1
        });
        self.noted[at].1 += 1;
        let (number, nth) = (at + 1, self.noted[at].1);
        self.inlines.push(Inline::Anchor(reference_anchor(number, nth)));
        let style = Style { sup: true, link: Some(format!("#{}", note_anchor(number))), ..Style::default() };
        self.inlines.push(Inline::Text(number.to_string(), style));
    }

    /// The footnotes in order, each ending with links back. One never referred to still
    /// shows, after the others.
    fn footnotes(&mut self) -> Vec<Note> {
        let mut notes = std::mem::take(&mut self.notes);
        let mut out = Vec::new();
        for (i, (label, times)) in self.noted.iter().enumerate() {
            let number = i + 1;
            let mut blocks = match notes.iter().position(|(l, _)| l == label) {
                Some(at) => notes.remove(at).1,
                None => Vec::new(),
            };
            let mut back = Vec::new();
            for nth in 1..=*times {
                back.push(Inline::Text(" ".to_owned(), Style::default()));
                let link = Some(format!("#{}", reference_anchor(number, nth)));
                back.push(Inline::Text("↩".to_owned(), Style { link, ..Style::default() }));
            }
            match blocks.last_mut() {
                Some(Block::Paragraph(text)) => text.extend(back),
                _ => blocks.push(Block::Paragraph(back)),
            }
            out.push(Note { number, blocks });
        }
        for (_, blocks) in notes {
            out.push(Note { number: out.len() + 1, blocks });
        }
        out
    }

    fn text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let style = self.style();
        if let Some(Inline::Text(last, last_style)) = self.inlines.last_mut()
            && *last_style == style
        {
            last.push_str(text);
            return;
        }
        self.inlines.push(Inline::Text(text.to_owned(), style));
    }

    fn line_break(&mut self) {
        if !self.inlines.is_empty() && !matches!(self.inlines.last(), Some(Inline::Break)) {
            self.inlines.push(Inline::Break);
        }
    }

    fn top(&mut self) -> &mut Container {
        self.containers.last_mut().expect("the root is never popped")
    }

    /// What's been read since the last block, as a paragraph.
    fn flush(&mut self) {
        while matches!(self.inlines.last(), Some(Inline::Break)) {
            self.inlines.pop();
        }
        if self.inlines.is_empty() {
            return;
        }
        let inlines = std::mem::take(&mut self.inlines);
        self.top().blocks.push(Block::Paragraph(inlines));
    }

    fn block(&mut self, block: Block) {
        self.flush();
        self.top().blocks.push(block);
    }

    fn anchor(&mut self, text: &[Inline]) -> String {
        let mut slug = String::new();
        for inline in text {
            if let Inline::Text(t, _) | Inline::Math { tex: t, .. } = inline {
                for c in t.chars().flat_map(char::to_lowercase) {
                    if c.is_alphanumeric() || c == '-' || c == '_' {
                        slug.push(c);
                    } else if c == ' ' {
                        slug.push('-');
                    }
                }
            }
        }
        let seen = self.anchors.entry(slug.clone()).or_insert(0);
        *seen += 1;
        if *seen == 1 { slug } else { format!("{slug}-{}", *seen - 1) }
    }

    /// A tag of HTML inside Markdown: the common ones that change how text looks. Tags that
    /// only arrange a page (`<div>`, `<table>`…) are left out around what they hold; any other
    /// tag (`<script>`, `<iframe>`, `<form>`…) is shown as the text it is.
    fn html_tag(&mut self, tag: &str) {
        let inner = tag.trim_start_matches('<').trim_end_matches('>').trim_end_matches('/');
        if inner.starts_with('!') || inner.starts_with('?') {
            return;
        }
        let closing = inner.starts_with('/');
        let inner = inner.trim_start_matches('/');
        let name_end = inner.find(|c: char| c.is_whitespace()).unwrap_or(inner.len());
        let name = inner[..name_end].to_ascii_lowercase();
        let attrs = &inner[name_end..];
        let count = |n: &mut u32| {
            if closing {
                *n = n.saturating_sub(1);
            } else {
                *n += 1;
            }
        };
        match name.as_str() {
            "details" if closing => {
                if matches!(self.top().kind, Kind::Details { .. }) {
                    self.end_details();
                }
            }
            "details" if !self.heading && self.table.is_none() => {
                self.flush();
                let open = attrs
                    .split_ascii_whitespace()
                    .any(|a| a.split('=').next().is_some_and(|a| a.eq_ignore_ascii_case("open")));
                self.containers.push(Container { kind: Kind::Details { open, summary: None }, blocks: Vec::new() });
            }
            "details" => {}
            "summary" => {
                if matches!(self.top().kind, Kind::Details { summary: None, .. }) && !self.heading {
                    if closing {
                        let text = std::mem::take(&mut self.inlines);
                        if let Kind::Details { summary, .. } = &mut self.top().kind {
                            *summary = Some(text);
                        }
                    } else {
                        self.flush();
                    }
                }
            }
            "b" | "strong" => count(&mut self.bold),
            "i" | "em" | "cite" => count(&mut self.italic),
            "s" | "del" | "strike" => count(&mut self.strike),
            "code" | "kbd" | "samp" | "tt" => count(&mut self.code),
            "sub" => count(&mut self.sub),
            "sup" => count(&mut self.sup),
            "a" if closing => {
                self.links.pop();
            }
            "a" => {
                for place in ["id", "name"].iter().filter_map(|n| attribute(attrs, n)) {
                    self.inlines.push(Inline::Anchor(place.to_lowercase()));
                }
                self.links.push(attribute(attrs, "href").unwrap_or_default());
            }
            "br" => self.line_break(),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" if !self.heading && self.table.is_none() => {
                if closing {
                    self.end_html_heading();
                } else if self.html_heading.is_none() {
                    self.flush();
                    self.html_heading = Some((name.as_bytes()[1] - b'0', self.line));
                }
            }
            // Blocks of their own, as the browser shows them, not lines run together.
            "p" | "div" | "center" | "section" | "article" | "header" | "footer" | "main" | "figure" | "blockquote"
            | "table" | "ul" | "ol" | "dl"
                if !self.heading && self.table.is_none() && self.html_heading.is_none() =>
            {
                self.flush();
            }
            "hr" if !self.heading && self.table.is_none() && self.html_heading.is_none() => self.block(Block::Rule),
            "img" => {
                let url = attribute(attrs, "src").unwrap_or_default();
                let alt = attribute(attrs, "alt").unwrap_or_default();
                let link = self.links.last().filter(|l| !l.is_empty()).cloned();
                self.inlines.push(Inline::Image { alt, url, link });
            }
            "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" | "pre" | "table"
            | "ul" | "ol" | "hr" | "center" | "section" | "article" | "header" | "footer" | "main" | "nav"
            | "figure" | "figcaption" | "caption" | "dl" | "dt" | "dd" => self.line_break(),
            "u" | "ins" | "mark" | "small" | "big" | "span" | "font" | "q" | "abbr" | "var" | "dfn" | "time"
            | "wbr" | "thead" | "tbody" | "tfoot" | "td" | "th" | "colgroup" | "col" | "picture" | "source" => {}
            _ => self.text(tag),
        }
    }

    /// Ends an HTML heading: what was read since it began is its text.
    fn end_html_heading(&mut self) {
        let Some((level, line)) = self.html_heading.take() else { return };
        while matches!(self.inlines.last(), Some(Inline::Break)) {
            self.inlines.pop();
        }
        let mut text = std::mem::take(&mut self.inlines);
        // The spaces HTML has around the words aren't part of the title.
        if let Some(Inline::Text(t, _)) = text.iter_mut().find(|i| matches!(i, Inline::Text(..))) {
            *t = t.trim_start().to_owned();
        }
        if let Some(Inline::Text(t, _)) = text.iter_mut().rev().find(|i| matches!(i, Inline::Text(..))) {
            *t = t.trim_end().to_owned();
        }
        if text.is_empty() {
            return;
        }
        let anchor = self.anchor(&text);
        self.top().blocks.push(Block::Heading { level, line, text, anchor });
    }

    /// A block of raw HTML, as text with the tags above applied.
    fn html_block(&mut self, html: &str) {
        let mut rest = html;
        let start = self.html_line;
        while !rest.is_empty() {
            self.line = start + html[..html.len() - rest.len()].matches('\n').count();
            if let Some(comment) = rest.strip_prefix("<!--") {
                rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            } else if rest.starts_with('<')
                && let Some(end) = rest.find('>')
            {
                self.html_tag(&rest[..=end]);
                rest = &rest[end + 1..];
            } else {
                // Skip the first *character*, not the first byte: an emoji or
                // other multibyte character there would make `rest[1..]` panic.
                let end = rest.char_indices().skip(1).find(|(_, ch)| *ch == '<').map_or(rest.len(), |(byte, _)| byte);
                let words: Vec<&str> = rest[..end].split_whitespace().collect();
                if !words.is_empty() {
                    let lead = rest[..end].starts_with(char::is_whitespace) && !self.inlines.is_empty();
                    let trail = rest[..end].ends_with(char::is_whitespace);
                    let text =
                        format!("{}{}{}", if lead { " " } else { "" }, words.join(" "), if trail { " " } else { "" });
                    self.text(&unescape(&text));
                }
                rest = &rest[end..];
            }
        }
        // Whatever the HTML left open ends with it.
        self.end_html_heading();
        self.close_styles();
        self.flush();
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph => self.flush(),
            Tag::Heading { .. } => {
                self.flush();
                self.heading = true;
            }
            Tag::BlockQuote(kind) => {
                self.flush();
                let kind = kind.map(|k| match k {
                    BlockQuoteKind::Note => Callout::Note,
                    BlockQuoteKind::Tip => Callout::Tip,
                    BlockQuoteKind::Important => Callout::Important,
                    BlockQuoteKind::Warning => Callout::Warning,
                    BlockQuoteKind::Caution => Callout::Caution,
                });
                self.containers.push(Container { kind: Kind::Quote(kind), blocks: Vec::new() });
            }
            Tag::FootnoteDefinition(label) => {
                self.flush();
                self.containers.push(Container { kind: Kind::Note(label.to_lowercase()), blocks: Vec::new() });
            }
            Tag::CodeBlock(kind) => {
                self.flush();
                let lang = match kind {
                    CodeBlockKind::Fenced(info) => info.split([' ', ',', '{']).next().unwrap_or("").to_owned(),
                    CodeBlockKind::Indented => String::new(),
                };
                self.code_block = Some((lang, String::new()));
            }
            Tag::HtmlBlock => {
                self.flush();
                self.html = Some(String::new());
                self.html_line = self.line;
            }
            Tag::List(start) => {
                self.flush();
                self.containers.push(Container { kind: Kind::List(start, Vec::new()), blocks: Vec::new() });
            }
            Tag::Item => self.containers.push(Container { kind: Kind::Item(None, 0), blocks: Vec::new() }),
            Tag::Table(align) => {
                self.flush();
                let align = align
                    .into_iter()
                    .map(|a| match a {
                        Alignment::None => Align::None,
                        Alignment::Left => Align::Left,
                        Alignment::Center => Align::Center,
                        Alignment::Right => Align::Right,
                    })
                    .collect();
                self.table = Some(Table { align, ..Default::default() });
            }
            Tag::Emphasis => self.italic += 1,
            Tag::Strong => self.bold += 1,
            Tag::Strikethrough => self.strike += 1,
            Tag::Link { dest_url, .. } => self.links.push(dest_url.into_string()),
            Tag::Image { dest_url, .. } => self.image = Some((dest_url.into_string(), String::new())),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd, line: usize) {
        match tag {
            TagEnd::Paragraph => {
                self.flush();
                self.close_styles();
            }
            TagEnd::Heading(level) => {
                let text = std::mem::take(&mut self.inlines);
                let anchor = self.anchor(&text);
                self.block(Block::Heading { level: level as u8, line, text, anchor });
                self.heading = false;
                self.close_styles();
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.close_details();
                if matches!(self.top().kind, Kind::Quote(_))
                    && let Some(Container { kind: Kind::Quote(kind), blocks }) = self.containers.pop()
                {
                    self.block(match kind {
                        Some(kind) => Block::Callout { kind, blocks },
                        None => Block::Quote(blocks),
                    });
                }
            }
            TagEnd::FootnoteDefinition => {
                self.flush();
                self.close_details();
                if matches!(self.top().kind, Kind::Note(_))
                    && let Some(Container { kind: Kind::Note(label), blocks }) = self.containers.pop()
                    && !self.notes.iter().any(|(l, _)| *l == label)
                {
                    self.notes.push((label, blocks));
                }
            }
            TagEnd::CodeBlock => {
                if let Some((lang, mut text)) = self.code_block.take() {
                    if text.ends_with('\n') {
                        text.pop();
                    }
                    let math = lang.eq_ignore_ascii_case("math");
                    self.block(if math { Block::Math(text) } else { Block::Code { lang, text } });
                }
            }
            TagEnd::HtmlBlock => {
                if let Some(html) = self.html.take() {
                    self.html_block(&html);
                }
            }
            TagEnd::Item => {
                self.flush();
                self.close_styles();
                self.close_details();
                if let Some(Container { kind: Kind::Item(task, mark), blocks }) = self.containers.pop()
                    && let Some(Container { kind: Kind::List(_, items), .. }) = self.containers.last_mut()
                {
                    items.push(Item { task, mark, blocks });
                }
            }
            TagEnd::List(_) => {
                self.flush();
                if let Some(Container { kind: Kind::List(start, items), .. }) = self.containers.pop() {
                    self.block(Block::List { start, items });
                }
            }
            TagEnd::TableCell => {
                let cell = std::mem::take(&mut self.inlines);
                self.close_styles();
                if let Some(table) = &mut self.table {
                    table.row.push(cell);
                }
            }
            TagEnd::TableHead => {
                if let Some(table) = &mut self.table {
                    table.header = std::mem::take(&mut table.row);
                }
            }
            TagEnd::TableRow => {
                if let Some(table) = &mut self.table {
                    let row = std::mem::take(&mut table.row);
                    table.rows.push(row);
                }
            }
            TagEnd::Table => {
                if let Some(Table { align, header, rows, .. }) = self.table.take() {
                    self.block(Block::Table { align, header, rows });
                }
            }
            TagEnd::Emphasis => self.italic = self.italic.saturating_sub(1),
            TagEnd::Strong => self.bold = self.bold.saturating_sub(1),
            TagEnd::Strikethrough => self.strike = self.strike.saturating_sub(1),
            TagEnd::Link => {
                self.links.pop();
            }
            TagEnd::Image => {
                if let Some((url, alt)) = self.image.take() {
                    let link = self.links.last().filter(|l| !l.is_empty()).cloned();
                    self.inlines.push(Inline::Image { alt, url, link });
                }
            }
            _ => {}
        }
    }

    fn math(&mut self, tex: &str, display: bool) {
        // GitHub also writes it $`…`$.
        let tex = tex.strip_prefix('`').and_then(|t| t.strip_suffix('`')).unwrap_or(tex);
        if let Some((_, alt)) = &mut self.image {
            alt.push_str(tex);
        } else {
            self.inlines.push(Inline::Math { tex: tex.trim().to_owned(), display });
        }
    }

    /// `at` is where in the text it is, and `line` the line it starts on.
    fn event(&mut self, event: Event, at: Range<usize>, line: usize) {
        self.line = line;
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag, line),
            Event::InlineMath(tex) => self.math(&tex, false),
            Event::DisplayMath(tex) => self.math(&tex, true),
            Event::Text(text) => {
                if let Some((_, code)) = &mut self.code_block {
                    code.push_str(&text);
                } else if let Some((_, alt)) = &mut self.image {
                    alt.push_str(&text);
                } else {
                    self.text(&text);
                }
            }
            Event::Code(text) => {
                if let Some((_, alt)) = &mut self.image {
                    alt.push_str(&text);
                } else {
                    self.code += 1;
                    self.text(&text);
                    self.code -= 1;
                }
            }
            Event::Html(html) => match &mut self.html {
                Some(block) => block.push_str(&html),
                None => {
                    self.html_line = self.line;
                    self.html_block(&html);
                }
            },
            Event::InlineHtml(html) => self.html_tag(&html),
            Event::SoftBreak => self.text(" "),
            Event::HardBreak => self.inlines.push(Inline::Break),
            Event::Rule => self.block(Block::Rule),
            Event::FootnoteReference(label) => self.footnote_reference(&label),
            Event::TaskListMarker(done) => {
                if let Some(Container { kind: Kind::Item(task, mark), .. }) = self.containers.last_mut() {
                    (*task, *mark) = (Some(done), at.start + 1);
                }
            }
        }
    }
}

/// An attribute's value in the inside of an HTML tag.
fn attribute(attrs: &str, name: &str) -> Option<String> {
    let lower = attrs.to_ascii_lowercase();
    let mut from = 0;
    while let Some(found) = lower[from..].find(name) {
        let at = from + found;
        from = at + name.len();
        let before_ok = at == 0 || lower.as_bytes()[at - 1].is_ascii_whitespace();
        let rest = attrs[from..].trim_start();
        if !before_ok || !rest.starts_with('=') {
            continue;
        }
        let value = rest[1..].trim_start();
        let text = match value.chars().next() {
            Some(q @ ('"' | '\'')) => value[1..].split(q).next().unwrap_or(""),
            _ => value.split(|c: char| c.is_whitespace() || c == '>').next().unwrap_or(""),
        };
        return Some(unescape(text));
    }
    None
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", "\u{a0}")
        .replace("&amp;", "&")
}

/// A Markdown document as blocks.
pub fn parse(text: &str) -> Vec<Block> {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_MATH
        | Options::ENABLE_GFM;
    // A reference may come before its footnote: which there are is known first.
    let defined = if text.contains("[^") {
        Parser::new_ext(text, options)
            .filter_map(|e| match e {
                Event::Start(Tag::FootnoteDefinition(label)) => Some(label.to_lowercase()),
                _ => None,
            })
            .collect()
    } else {
        HashSet::new()
    };
    let mut builder = Builder {
        containers: vec![Container { kind: Kind::Root, blocks: Vec::new() }],
        inlines: Vec::new(),
        bold: 0,
        italic: 0,
        strike: 0,
        code: 0,
        sub: 0,
        sup: 0,
        links: Vec::new(),
        image: None,
        code_block: None,
        html: None,
        table: None,
        anchors: HashMap::new(),
        heading: false,
        html_heading: None,
        line: 0,
        html_line: 0,
        defined,
        noted: Vec::new(),
        notes: Vec::new(),
    };
    let (mut counted, mut line) = (0, 0);
    for (event, at) in Parser::new_ext(text, options).into_offset_iter() {
        let counts = matches!(
            event,
            Event::End(TagEnd::Heading(_)) | Event::Html(_) | Event::InlineHtml(_) | Event::Start(Tag::HtmlBlock)
        );
        if counts && at.start >= counted {
            line += text.as_bytes()[counted..at.start].iter().filter(|b| **b == b'\n').count();
            counted = at.start;
        }
        builder.event(event, at, line);
    }
    builder.flush();
    builder.close_details();
    // Anything left open (it can't be, but a parser bug shouldn't lose text) joins the root.
    while builder.containers.len() > 1 {
        let blocks = builder.containers.pop().map(|c| c.blocks).unwrap_or_default();
        builder.top().blocks.extend(blocks);
    }
    let notes = builder.footnotes();
    if !notes.is_empty() {
        builder.top().blocks.push(Block::Footnotes(notes));
    }
    builder.containers.pop().map(|c| c.blocks).unwrap_or_default()
}

/// The edit that ticks the task at byte `mark`, or clears it: what to replace, and with what.
/// `None` when there is no task's box there (the text changed since).
pub fn toggle_task(text: &str, mark: usize) -> Option<(Range<usize>, &'static str)> {
    let bytes = text.as_bytes();
    let boxed = mark >= 1 && bytes.get(mark - 1) == Some(&b'[') && bytes.get(mark + 1) == Some(&b']');
    let new = match bytes.get(mark).filter(|_| boxed)? {
        b'x' | b'X' => " ",
        b if b.is_ascii_whitespace() => "x",
        _ => return None,
    };
    Some((mark..mark + 1, new))
}

/// Whether `#anchor` leads somewhere in these blocks.
pub fn has_anchor(blocks: &[Block], anchor: &str) -> bool {
    let inline = |all: &[Inline]| all.iter().any(|i| matches!(i, Inline::Anchor(a) if a == anchor));
    blocks.iter().any(|block| match block {
        Block::Heading { anchor: own, text, .. } => own == anchor || inline(text),
        Block::Paragraph(text) => inline(text),
        Block::List { items, .. } => items.iter().any(|i| has_anchor(&i.blocks, anchor)),
        Block::Quote(inner) | Block::Callout { blocks: inner, .. } => has_anchor(inner, anchor),
        Block::Details { summary, blocks, .. } => inline(summary) || has_anchor(blocks, anchor),
        Block::Footnotes(notes) => notes.iter().any(|n| n.anchor() == anchor || has_anchor(&n.blocks, anchor)),
        Block::Table { header, rows, .. } => header.iter().chain(rows.iter().flatten()).any(|cell| inline(cell)),
        Block::Code { .. } | Block::Math(_) | Block::Rule => false,
    })
}

/// The anchor of the heading that starts on `line`.
pub fn heading_at(blocks: &[Block], line: usize) -> Option<&str> {
    blocks.iter().find_map(|block| match block {
        Block::Heading { line: own, anchor, .. } => (*own == line).then_some(anchor.as_str()),
        Block::List { items, .. } => items.iter().find_map(|i| heading_at(&i.blocks, line)),
        Block::Quote(inner) | Block::Callout { blocks: inner, .. } | Block::Details { blocks: inner, .. } => {
            heading_at(inner, line)
        }
        _ => None,
    })
}

/// The plain text of some inlines, as a heading's or a cell's.
pub fn plain(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|i| match i {
            Inline::Text(t, _) => t.as_str(),
            Inline::Image { alt, .. } => alt.as_str(),
            Inline::Math { tex, .. } => tex.as_str(),
            Inline::Anchor(_) => "",
            Inline::Break => " ",
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Inline {
        Inline::Text(s.to_owned(), Style::default())
    }

    fn styled(s: &str, f: impl FnOnce(&mut Style)) -> Inline {
        let mut style = Style::default();
        f(&mut style);
        Inline::Text(s.to_owned(), style)
    }

    #[test]
    fn nested_spans_keep_every_style() {
        let blocks = parse("a **b `c` [d *e*](http://x)** f");
        let Block::Paragraph(spans) = &blocks[0] else { panic!("{blocks:?}") };
        assert_eq!(
            spans,
            &[
                text("a "),
                styled("b ", |s| s.bold = true),
                styled("c", |s| (s.bold, s.code) = (true, true)),
                styled(" ", |s| s.bold = true),
                styled("d ", |s| (s.bold, s.link) = (true, Some("http://x".into()))),
                styled("e", |s| (s.bold, s.italic, s.link) = (true, true, Some("http://x".into()))),
                text(" f"),
            ]
        );
    }

    #[test]
    fn the_commonmark_cases_the_old_reader_missed() {
        let doc = "Setext\n===\n\n    indented code\n\nhard  \nbreak\n\n[ref][r]\n\n[r]: https://r.example\n\n- item *a\n  lazy* line\n";
        let blocks = parse(doc);
        assert!(matches!(&blocks[0], Block::Heading { level: 1, anchor, .. } if anchor == "setext"));
        assert_eq!(blocks[1], Block::Code { lang: String::new(), text: "indented code".into() });
        assert_eq!(blocks[2], Block::Paragraph(vec![text("hard"), Inline::Break, text("break")]));
        assert_eq!(blocks[3], Block::Paragraph(vec![styled("ref", |s| s.link = Some("https://r.example".into()))]));
        let Block::List { items, .. } = &blocks[4] else { panic!("{:?}", blocks[4]) };
        assert_eq!(
            items[0].blocks,
            [Block::Paragraph(vec![text("item "), styled("a lazy", |s| s.italic = true), text(" line")])]
        );
    }

    #[test]
    fn lists_nest_and_quotes_hold_blocks() {
        let blocks = parse("1. one\n   - two\n     - [x] three\n3. four\n\n> quote\n> - in a list\n>\n> second\n");
        let Block::List { start: Some(1), items } = &blocks[0] else { panic!("{:?}", blocks[0]) };
        assert_eq!(items.len(), 2);
        let Block::List { start: None, items: inner } = &items[0].blocks[1] else { panic!() };
        let Block::List { items: innermost, .. } = &inner[0].blocks[1] else { panic!() };
        assert_eq!(innermost[0].task, Some(true));
        let Block::Quote(quote) = &blocks[1] else { panic!("{:?}", blocks[1]) };
        assert_eq!(quote.len(), 3);
        assert!(matches!(quote[1], Block::List { .. }));
    }

    #[test]
    fn tables_images_code_and_html() {
        // GitHub splits a cell at `|` even inside code, unless it's escaped.
        let doc = "| a | `x\\|y` |\n|:--|--:|\n| 1 | 2 |\n\n![logo](img/a.png)\n\n```json title\n{}\n```\n\n<details><summary>More</summary>Hidden <b>HTML</b> &amp; text</details>\n";
        let blocks = parse(doc);
        let Block::Table { align, header, rows } = &blocks[0] else { panic!("{:?}", blocks[0]) };
        assert_eq!(align, &[Align::Left, Align::Right]);
        assert_eq!(plain(&header[1]), "x|y");
        assert_eq!(rows.len(), 1);
        assert_eq!(
            blocks[1],
            Block::Paragraph(vec![Inline::Image { alt: "logo".into(), url: "img/a.png".into(), link: None }])
        );
        assert_eq!(blocks[2], Block::Code { lang: "json".into(), text: "{}".into() });
        let Block::Details { open: false, summary, blocks: inner } = &blocks[3] else { panic!("{:?}", blocks[3]) };
        assert_eq!(plain(summary), "More");
        let [Block::Paragraph(html)] = inner.as_slice() else { panic!("{inner:?}") };
        assert_eq!(plain(html), "Hidden HTML & text");
        assert!(html.contains(&styled("HTML", |s| s.bold = true)));
    }

    #[test]
    fn anchors_are_like_githubs() {
        let blocks = parse("# Hello, World!\n# Hello, World!\n## Café 🚀\n");
        let anchors: Vec<&str> = blocks
            .iter()
            .map(|b| match b {
                Block::Heading { anchor, .. } => anchor.as_str(),
                _ => "",
            })
            .collect();
        assert_eq!(anchors, ["hello-world", "hello-world-1", "café-"]);
    }

    #[test]
    fn html_text_starting_with_an_emoji_does_not_panic() {
        let blocks = parse("🐘<b>bold</b> tail");
        let all = format!("{blocks:?}");
        assert!(all.contains("🐘"), "{all}");
        assert!(all.contains("bold"), "{all}");
    }

    #[test]
    fn math_spans_and_blocks() {
        let math = |tex: &str, display| Inline::Math { tex: tex.to_owned(), display };
        let blocks = parse("Euler: $e^{i\\pi}+1=0$, or\n$$\n\\frac{a}{b}\n$$\n\n```math\n\\sqrt{2}\n```\n");
        let Block::Paragraph(spans) = &blocks[0] else { panic!("{blocks:?}") };
        assert!(spans.contains(&math("e^{i\\pi}+1=0", false)), "{spans:?}");
        assert!(spans.contains(&math("\\frac{a}{b}", true)), "{spans:?}");
        assert_eq!(blocks[1], Block::Math("\\sqrt{2}".into()));
        // Money isn't math, nor is what's in code; GitHub's $`…`$ is.
        assert_eq!(parse("$5 and $6"), [Block::Paragraph(vec![text("$5 and $6")])]);
        assert_eq!(parse("`$a$`"), [Block::Paragraph(vec![styled("$a$", |s| s.code = true)])]);
        assert_eq!(parse("$`a_b`$"), [Block::Paragraph(vec![math("a_b", false)])]);
    }

    #[test]
    fn callouts_are_not_plain_quotes() {
        for (word, kind) in [
            ("NOTE", Callout::Note),
            ("TIP", Callout::Tip),
            ("IMPORTANT", Callout::Important),
            ("WARNING", Callout::Warning),
            ("CAUTION", Callout::Caution),
        ] {
            let blocks = parse(&format!("> [!{word}]\n> Read *this*.\n"));
            let Block::Callout { kind: found, blocks: inner } = &blocks[0] else { panic!("{blocks:?}") };
            assert_eq!((*found, inner.len()), (kind, 1));
        }
        assert!(matches!(&parse("> [!OTHER]\n> text\n")[0], Block::Quote(_)));
        assert!(matches!(&parse("> text\n")[0], Block::Quote(_)));
    }

    #[test]
    fn footnotes_are_numbered_and_link_both_ways() {
        let doc =
            "One[^b], two[^a], one again[^B], none[^zzz].\n\n[^a]: Note a.\n\n[^b]: Note **b**.\n\n[^c]: Unused.\n";
        let blocks = parse(doc);
        let Block::Paragraph(spans) = &blocks[0] else { panic!("{blocks:?}") };
        let number = |n: &str, to: &str| styled(n, |s| (s.sup, s.link) = (true, Some(to.to_owned())));
        assert!(
            spans.contains(&number("1", "#footnote:1")) && spans.contains(&number("2", "#footnote:2")),
            "{spans:?}"
        );
        assert!(plain(spans).ends_with("one again1, none[^zzz]."), "{spans:?}");
        let Some(Block::Footnotes(notes)) = blocks.last() else { panic!("{blocks:?}") };
        assert_eq!(notes.iter().map(|n| n.number).collect::<Vec<_>>(), [1, 2, 3]);
        let Block::Paragraph(first) = &notes[0].blocks[0] else { panic!() };
        // Referred to twice: two ways back.
        assert_eq!(plain(first), "Note b. ↩ ↩");
        for to in ["footnote:1", "footnote:2", "footnote-reference:1:1", "footnote-reference:1:2"] {
            assert!(has_anchor(&blocks, to), "{to}");
        }
        assert!(!has_anchor(&blocks, "footnote-reference:3:1"));
    }

    #[test]
    fn ticking_a_task_changes_only_its_mark() {
        let doc = "# T\r\n\r\n- [ ] é one\r\n  - [x] two\r\n\r\n1. [X] three\r\n\r\n- [ ] loose\r\n\r\n  more\r\n";
        fn marks(blocks: &[Block], out: &mut Vec<(bool, usize)>) {
            for block in blocks {
                if let Block::List { items, .. } = block {
                    for item in items {
                        out.extend(item.task.map(|done| (done, item.mark)));
                        marks(&item.blocks, out);
                    }
                }
            }
        }
        let mut found = Vec::new();
        marks(&parse(doc), &mut found);
        assert_eq!(found.iter().map(|f| f.0).collect::<Vec<_>>(), [false, true, true, false]);
        for (i, (done, mark)) in found.iter().enumerate() {
            let (range, new) = toggle_task(doc, *mark).unwrap();
            assert_eq!(new, if *done { " " } else { "x" });
            let mut edited = doc.to_owned();
            edited.replace_range(range, new);
            assert_eq!(edited.len(), doc.len());
            let mut after = Vec::new();
            marks(&parse(&edited), &mut after);
            let mut wanted = found.clone();
            wanted[i].0 = !done;
            assert_eq!(after, wanted);
        }
        for nowhere in [0, 1, 4, doc.len(), doc.len() + 9] {
            assert_eq!(toggle_task(doc, nowhere), None);
        }
    }

    #[test]
    fn only_safe_html_is_read() {
        let one = |doc: &str| match parse(doc).as_slice() {
            [Block::Paragraph(text)] => text.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            one("H<sub>2</sub>O x<sup>2</sup><br><kbd>Ctrl</kbd>"),
            [
                text("H"),
                styled("2", |s| s.sub = true),
                text("O x"),
                styled("2", |s| s.sup = true),
                Inline::Break,
                styled("Ctrl", |s| s.code = true),
            ]
        );
        // Anything else is text, tag and all.
        assert_eq!(plain(&one("a <iframe src=\"http://x\"></iframe> b")), "a <iframe src=\"http://x\"></iframe> b");
        assert_eq!(plain(&one("a <form><input onclick=x></form>")), "a <form><input onclick=x></form>");
        for block in ["<script>alert(1)</script>\n", "<style>b { color: red }</style>\n", "<object data=x></object>\n"]
        {
            assert_eq!(plain(&one(block)), block.trim_end());
        }
        assert_eq!(plain(&one("<div align=center><b>Title</b></div>\n")), "Title");
        // A tag left open ends with its paragraph.
        let blocks = parse("a <b>b\n\nc\n");
        assert_eq!(blocks[1], Block::Paragraph(vec![text("c")]));
    }

    #[test]
    fn html_headings_and_blocks_as_github_shows_them() {
        // The top of many READMEs written for GitHub.
        let doc = concat!(
            "# Intro

<h1 align=\"center\">
  <img src=\"logo.png\" alt=\"Logo\"><br>
  Shop <b>MVP</b>
</h1>

",
            "<p align=\"center\">First part.</p>
<p align=\"center\">Second part.</p>

<h3>Next</h3>

text
"
        );
        let blocks = parse(doc);
        let [
            Block::Heading { level: 1, .. },
            Block::Heading { level: 1, line: 2, text, anchor },
            Block::Paragraph(first),
            Block::Paragraph(second),
            Block::Heading { level: 3, text: next, .. },
            Block::Paragraph(_),
        ] = blocks.as_slice()
        else {
            panic!("{blocks:#?}")
        };
        assert_eq!(plain(text), "Logo Shop MVP", "the logo's words, then the title");
        assert!(text.contains(&styled("MVP", |s| s.bold = true)));
        assert_eq!(anchor, "shop-mvp");
        assert_eq!(
            (plain(first), plain(second), plain(next)),
            ("First part.".into(), "Second part.".into(), "Next".into())
        );
        // A heading left open ends with its HTML; <hr> is a rule.
        assert!(matches!(
            parse(
                "<h2>Open
"
            )
            .as_slice(),
            [Block::Heading { level: 2, .. }]
        ));
        assert!(matches!(
            parse(
                "<div>a</div>
<hr>
<div>b</div>
"
            )
            .as_slice(),
            [Block::Paragraph(_), Block::Rule, Block::Paragraph(_)]
        ));
    }

    #[test]
    fn details_hold_markdown_and_nest() {
        let doc = "<details open>\n<summary>Sum <code>x</code></summary>\n\n- a list\n\n<details><summary>In</summary>\n\n## Deep\n\n</details>\n\n</details>\n\nafter\n";
        let blocks = parse(doc);
        let Block::Details { open: true, summary, blocks: inner } = &blocks[0] else { panic!("{blocks:?}") };
        assert_eq!(plain(summary), "Sum x");
        assert!(matches!(inner[0], Block::List { .. }), "{inner:?}");
        assert!(matches!(&inner[1], Block::Details { open: false, .. }), "{inner:?}");
        assert!(has_anchor(&blocks, "deep"));
        assert_eq!(blocks[1], Block::Paragraph(vec![text("after")]));
        // Left open, or closed twice: nothing is lost.
        let left = parse("> <details>\n> <summary>S</summary>\n>\n> in\n\nout\n\n</details>\n");
        let Block::Quote(quote) = &left[0] else { panic!("{left:?}") };
        assert!(matches!(quote[0], Block::Details { .. }));
        assert_eq!(left[1], Block::Paragraph(vec![text("out")]));
    }

    #[test]
    fn headings_know_their_lines_and_anchors() {
        let blocks = parse("# One\n\ntext\n\n> ## Two\n\nThree\n=====\n\n<a id=\"Mark\"></a>\n\n");
        assert_eq!(heading_at(&blocks, 0), Some("one"));
        assert_eq!(heading_at(&blocks, 4), Some("two"));
        assert_eq!(heading_at(&blocks, 6), Some("three"));
        assert_eq!(heading_at(&blocks, 2), None);
        assert!(has_anchor(&blocks, "mark") && !has_anchor(&blocks, "nope"));
    }

    #[test]
    fn odd_input_does_not_panic() {
        for odd in [
            "",
            "#",
            "- ",
            "|",
            "|\n|-|",
            "```",
            ">",
            "1.",
            "é - è",
            "[a](",
            "![",
            "*",
            "**",
            "`",
            "<a",
            "<b>x",
            "$",
            "$$",
            "$$x",
            "[^a]",
            "[^a]:",
            "</details>",
            "<details>",
            "<summary>",
            "# <details>x",
            "- <details>\n- b",
            "| <details> |\n|-|\n",
            "> [!NOTE]",
            "- [ ]",
        ] {
            let _ = parse(odd);
        }
    }
}
