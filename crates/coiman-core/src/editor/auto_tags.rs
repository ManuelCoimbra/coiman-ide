//! Tags and quotes typed for you in markup, as VS Code's `html.autoClosingTags` and
//! `html.autoCreateQuotes` do: `>` ending a start tag adds its end tag, `</` finishes
//! the innermost open element's, and `=` after an attribute name adds `""`.

use crate::language::html_attributes::VOID;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TagMode {
    #[default]
    Off,
    /// HTML and its templates: void elements take no end tag.
    Html,
    /// XML: every element needs its end tag.
    Xml,
    /// JSX and TSX: tags only where an expression can start, so `Array<string>` isn't one.
    Jsx,
}

impl TagMode {
    pub fn for_extension(extension: &str) -> Self {
        match extension {
            "html" | "htm" | "xhtml" | "vue" | "svelte" | "jinja" | "jinja2" | "j2" | "njk" | "hbs" | "handlebars"
            | "ejs" | "twig" | "liquid" | "php" => Self::Html,
            "xml" | "svg" | "xaml" | "csproj" | "fsproj" | "vbproj" | "props" | "targets" | "plist" | "resx"
            | "xsd" | "xsl" | "xslt" => Self::Xml,
            "jsx" | "tsx" => Self::Jsx,
            _ => Self::Off,
        }
    }
}

/// A tag's name in markup: its char range, and whether it opens, closes or does both.
#[derive(Clone, Debug)]
struct TagName {
    start: usize,
    end: usize,
    name: String,
    close: bool,
    self_closing: bool,
}

/// Every tag name in `text`, skipping comments, CDATA, declarations and the raw text
/// of `<script>` and `<style>`. Attribute values, quoted or in braces, are skipped whole.
fn tag_names(text: &[char], mode: TagMode) -> Vec<TagName> {
    let starts = |at: usize, s: &str| s.chars().enumerate().all(|(k, c)| text.get(at + k) == Some(&c));
    let skip_to = |from: usize, s: &str| (from..text.len()).find(|&k| starts(k, s)).map_or(text.len(), |k| k + s.len());
    let fold = |s: String| if mode == TagMode::Xml { s } else { s.to_lowercase() };
    let mut out: Vec<TagName> = Vec::new();
    let mut i = 0;
    while i < text.len() {
        if text[i] != '<' {
            i += 1;
            continue;
        }
        if starts(i, "<!--") {
            i = skip_to(i + 4, "-->");
            continue;
        }
        if starts(i, "<![CDATA[") {
            i = skip_to(i + 9, "]]>");
            continue;
        }
        if starts(i, "<!") || starts(i, "<?") {
            i = skip_to(i + 2, ">");
            continue;
        }
        let close = text.get(i + 1) == Some(&'/');
        let start = i + 1 + usize::from(close);
        let mut end = start;
        while end < text.len() && name_char(text[end]) {
            end += 1;
        }
        if end == start || !text[start].is_alphabetic() {
            i += 1;
            continue;
        }
        // To the tag's `>`, past quoted and braced values.
        let (mut k, mut quote, mut braces) = (end, None, 0usize);
        while k < text.len() {
            let c = text[k];
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None => match c {
                    '"' | '\'' if braces == 0 => quote = Some(c),
                    '{' => braces += 1,
                    '}' => braces = braces.saturating_sub(1),
                    '>' if braces == 0 => break,
                    _ => {}
                },
            }
            k += 1;
        }
        let self_closing = !close && k > end && text[k - 1] == '/';
        let name = fold(text[start..end].iter().collect());
        let raw = mode == TagMode::Html && !close && !self_closing && matches!(name.as_str(), "script" | "style");
        out.push(TagName { start, end, name: name.clone(), close, self_closing });
        i = k + 1;
        if raw {
            // The raw text runs to the element's end tag, which is still a tag.
            let close_at = (i..text.len()).find(|&j| {
                text[j] == '<'
                    && text.get(j + 1) == Some(&'/')
                    && text[(j + 2).min(text.len())..].iter().take(name.len()).collect::<String>().to_lowercase()
                        == name
            });
            i = close_at.unwrap_or(text.len());
        }
    }
    out
}

/// `matching_tag`, without CM.
pub fn matching_tag_in_rust(mode: TagMode, text: &[char], pos: usize) -> Option<[(usize, usize); 2]> {
    if mode == TagMode::Off {
        return None;
    }
    let tags = tag_names(text, mode);
    let at = tags.iter().position(|t| (t.start..=t.end).contains(&pos))?;
    let tag = &tags[at];
    if tag.self_closing || (!tag.close && mode != TagMode::Xml && VOID.contains(&tag.name.as_str())) {
        return None;
    }
    let same = |t: &&TagName| t.name == tag.name && !t.self_closing;
    let mut depth = 0usize;
    if tag.close {
        for t in tags[..at].iter().rev().filter(same) {
            if t.close {
                depth += 1;
            } else if depth == 0 {
                return Some([(t.start, t.end), (tag.start, tag.end)]);
            } else {
                depth -= 1;
            }
        }
    } else {
        for t in tags[at + 1..].iter().filter(same) {
            if !t.close {
                depth += 1;
            } else if depth == 0 {
                return Some([(tag.start, tag.end), (t.start, t.end)]);
            } else {
                depth -= 1;
            }
        }
    }
    None
}

/// What typing a character becomes: the text to put in its place, and where the
/// cursor goes in it, counted in chars.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typed {
    pub text: String,
    pub cursor: usize,
}

fn name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '-' | ':' | '_' | '.')
}

/// How far a tag goes in a text that starts after its `<`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    /// To its `>`, which is at this byte.
    Closed(usize),
    /// To the end of the text, which is in the tag but in no value.
    Open,
    /// To the end, in a value whose quote is still open: it starts at this byte.
    Quoted(usize),
    /// To the end, in braces, or past a `}` that no `{` opened: it may be no tag at all.
    Braced,
}

/// A `>` in quotes or braces ends no tag: `v-if="a > b"`, `onClick={() => go()}`.
pub(crate) fn reach(body: &str) -> Reach {
    let (mut quote, mut braces) = (None, 0usize);
    for (at, b) in body.bytes().enumerate() {
        match (quote, b) {
            (Some((q, _)), _) if b == q => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') if braces == 0 => quote = Some((b, at + 1)),
            (None, b'{') => braces += 1,
            (None, b'}') if braces == 0 => return Reach::Braced,
            (None, b'}') => braces -= 1,
            (None, b'>') if braces == 0 => return Reach::Closed(at),
            _ => {}
        }
    }
    match quote {
        Some((_, start)) => Reach::Quoted(start),
        None if braces > 0 => Reach::Braced,
        None => Reach::Open,
    }
}

/// What may be tags that the end of `before` is in, as texts after their `<`, the nearest first.
/// One that is far away isn't looked at: a tag is short, and this runs for a typed character.
pub(crate) fn tags_before(before: &str) -> impl Iterator<Item = &str> {
    const FAR: usize = 20_000;
    let starts = before.bytes().enumerate().rev().take(FAR).filter(|(_, b)| *b == b'<');
    starts.map(|(lt, _)| &before[lt + 1..]).take(100)
}

/// The text of the tag the cursor is in, after its `<`, when it is in one and in no value of it.
fn open_tag_body(before: &str) -> Option<&str> {
    // A `<` in a value of the tag is nearer than the tag's own.
    tags_before(before)
        .find(|body| matches!(reach(body), Reach::Open | Reach::Closed(_)))
        .filter(|b| reach(b) == Reach::Open)
}

/// In JSX, whether a `<` at the end of `before` can start an element: after `(`, `=`,
/// `>`, `{`, `,`, `?`, `:`, `&&`, `||`, `return` or the start of a line. After a name
/// it's a type argument or a comparison.
fn jsx_can_start(before: &str) -> bool {
    let code = before.trim_end();
    code.is_empty()
        || code.ends_with(['(', '=', '>', '{', ',', '?', ':', '[', '&', '|'])
        || code.ends_with("return")
        || code.ends_with('\n')
}

/// In JSX, whether the end of `before` is in an element's own text, so that a `<` there is a tag's.
fn in_jsx_text(before: &str) -> bool {
    let Some(mark) = before.rfind(['>', '{', '}']) else { return false };
    // Not the `>` of an arrow.
    let ended = !before[mark..].starts_with('{') && !before[..=mark].ends_with("=>");
    ended && !open_elements(before, TagMode::Jsx).is_empty()
}

fn ends_with_name(text: &str) -> bool {
    text.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '$'))
}

/// Where `wanted`, in lower case, is in `text`, in any case.
fn find_any_case(text: &str, wanted: &str) -> Option<usize> {
    text.as_bytes().windows(wanted.len()).position(|w| w.eq_ignore_ascii_case(wanted.as_bytes()))
}

/// The elements open at the end of `before`, outermost first.
fn open_elements(before: &str, mode: TagMode) -> Vec<&str> {
    let mut open: Vec<&str> = Vec::new();
    let mut at = 0;
    while let Some(lt) = before[at..].find('<') {
        let lt = at + lt;
        let after = &before[lt + 1..];
        at = lt + 1;
        let skipped = [("!--", "-->"), ("![CDATA[", "]]>"), ("!", ">"), ("?", ">")];
        if let Some((start, end)) = skipped.iter().find(|s| after.starts_with(s.0)) {
            let Some(length) = after[start.len()..].find(end) else { break };
            at += start.len() + length + end.len();
            continue;
        }
        if let Some(name) = after.strip_prefix('/') {
            let Some(gt) = name.find('>') else { break };
            if let Some(from) = open.iter().rposition(|n| *n == name[..gt].trim()) {
                open.truncate(from);
            }
            at += gt + 2;
            continue;
        }
        let name = &after[..after.find(|c| !name_char(c)).unwrap_or(after.len())];
        let more = &after[name.len()..];
        // `a < b` compares, `i<n;` too, and in JSX `useState<string>` has a type.
        let is_tag = if name.is_empty() {
            mode == TagMode::Jsx && more.starts_with('>')
        } else {
            name.starts_with(char::is_alphabetic)
                && more.starts_with(|c: char| c.is_whitespace() || matches!(c, '>' | '/'))
        };
        if !is_tag || mode == TagMode::Jsx && ends_with_name(&before[..lt]) {
            continue;
        }
        let Reach::Closed(gt) = reach(after) else { break };
        at += gt + 1;
        let lower = name.to_ascii_lowercase();
        if after[..gt].ends_with('/') || (mode == TagMode::Html && VOID.contains(&lower.as_str())) {
            continue;
        }
        open.push(name);
        // What's in `<script>` and `<style>` isn't markup.
        if mode == TagMode::Html && matches!(lower.as_str(), "script" | "style") {
            let Some(end) = find_any_case(&before[at..], &format!("</{lower}")) else { break };
            open.pop();
            at += end;
        }
    }
    open
}

/// Whether the end of `before` is inside `<script>` or `<style>`, whose text isn't markup.
fn in_raw_text(before: &str, mode: TagMode) -> bool {
    mode == TagMode::Html
        && open_elements(before, mode)
            .last()
            .is_some_and(|n| matches!(n.to_ascii_lowercase().as_str(), "script" | "style"))
}

/// `on_type`, without CM.
pub fn on_type_in_rust(mode: TagMode, c: char, before: &str, after: &str, quotes: bool) -> Option<Typed> {
    if mode == TagMode::Off {
        return None;
    }
    match c {
        '>' => {
            let body = open_tag_body(before)?;
            if body.starts_with(['/', '!', '?']) || body.ends_with('/') {
                return None;
            }
            let lt = before.len() - body.len() - 1;
            let outside = &before[..lt];
            let starts = || jsx_can_start(outside) || !ends_with_name(outside) && in_jsx_text(outside);
            if mode == TagMode::Jsx && !starts() {
                return None;
            }
            let name: String = body.chars().take_while(|c| name_char(*c)).collect();
            // A tag's name ends at a space or the tag's end: `i<n;` in code isn't one.
            if !body[name.len()..].chars().next().is_none_or(char::is_whitespace) {
                return None;
            }
            if in_raw_text(outside, mode) {
                return None;
            }
            // `<>` is a fragment, in JSX only.
            if name.is_empty() && !(mode == TagMode::Jsx && body.is_empty()) {
                return None;
            }
            if !name.is_empty() && !name.starts_with(|c: char| c.is_alphabetic()) {
                return None;
            }
            if mode == TagMode::Html && VOID.contains(&name.to_ascii_lowercase().as_str()) {
                return None;
            }
            let end = format!("</{name}>");
            if after.starts_with(&end) {
                return None;
            }
            Some(Typed { text: format!(">{end}"), cursor: 1 })
        }
        '/' => {
            let before = before.strip_suffix('<')?;
            if mode == TagMode::Jsx && !jsx_can_start(before) && !in_jsx_text(before) {
                return None;
            }
            // In a script that is the script itself.
            let name = open_elements(before, mode).pop()?;
            let text = format!("/{name}>");
            // A `>` already there is the tag's own.
            let text = if after.starts_with('>') { text[..text.len() - 1].to_owned() } else { text };
            let cursor = text.chars().count();
            Some(Typed { text, cursor })
        }
        '=' if quotes && mode != TagMode::Jsx => {
            let body = open_tag_body(before)?;
            // Past the tag's name, right after an attribute's.
            let named = body.contains(char::is_whitespace) && body.ends_with(name_char);
            if !named || body.starts_with(['/', '!', '?']) || after.starts_with(['"', '\'']) {
                return None;
            }
            Some(Typed { text: "=\"\"".to_owned(), cursor: 2 })
        }
        _ => None,
    }
}

// ----- in CM, or else in Rust -------------------------------------------------------
//
// What the app calls. With the feature `cm` it is the code in `crates/coiman-cm/cm/html_tags.cm`, and what
// is above stands in if that fails.

/// Whether `pos` is at a name after a `<` or `</`. If not, no tag has its name there, and
/// the text needn't be read: the cursor is elsewhere most of the time.
fn at_tag_name(text: &[char], pos: usize) -> bool {
    let Some(before) = text.get(..pos) else { return false };
    let start = pos - before.iter().rev().take_while(|c| name_char(**c)).count();
    matches!(text[..start], [.., '<'] | [.., '<', '/'])
}

/// The tag name under char `pos` and its partner's, as char ranges, opening tag first:
/// what VS Code marks when the cursor is in a tag. Elements nest by name; a void HTML
/// element or a self-closing tag has no partner.
pub fn matching_tag(mode: TagMode, text: &[char], pos: usize) -> Option<[(usize, usize); 2]> {
    if mode == TagMode::Off || !at_tag_name(text, pos) {
        return None;
    }
    let in_rust = || matching_tag_in_rust(mode, text, pos);
    #[cfg(feature = "cm")]
    {
        let whole: String = text.iter().collect();
        crate::in_cm::or_in_rust("HTML", coiman_cm::html_matching_tag(mode.into(), &whole, pos), in_rust)
    }
    #[cfg(not(feature = "cm"))]
    in_rust()
}

/// What typing `c` at a cursor between `before` and `after` becomes, if more than `c`.
/// `quotes` turns on `=""`.
pub fn on_type(mode: TagMode, c: char, before: &str, after: &str, quotes: bool) -> Option<Typed> {
    if mode == TagMode::Off || !matches!(c, '>' | '/' | '=') {
        return None;
    }
    let in_rust = || on_type_in_rust(mode, c, before, after, quotes);
    #[cfg(feature = "cm")]
    {
        let found = coiman_cm::html_on_type(mode.into(), c, before, after, quotes);
        let found = found.map(|typed| typed.map(|(text, cursor)| Typed { text, cursor }));
        crate::in_cm::or_in_rust("HTML", found, in_rust)
    }
    #[cfg(not(feature = "cm"))]
    in_rust()
}

#[cfg(feature = "cm")]
impl From<TagMode> for coiman_cm::HtmlMode {
    fn from(mode: TagMode) -> Self {
        match mode {
            TagMode::Off => Self::Off,
            TagMode::Html => Self::Html,
            TagMode::Xml => Self::Xml,
            TagMode::Jsx => Self::Jsx,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn matching_tags_by_name_and_nesting() {
        use super::{TagMode, matching_tag};
        let pair = |mode: TagMode, text: &str, pos: usize| -> Option<(String, String)> {
            let chars: Vec<char> = text.chars().collect();
            let [a, b] = matching_tag(mode, &chars, pos)?;
            let s = |(x, y): (usize, usize)| format!("{x}..{y}={}", chars[x..y].iter().collect::<String>());
            Some((s(a), s(b)))
        };
        let html = "<div class=\"a>b\"><div>x</div><br><img/></DIV>";
        // The outer div, from its start and from its end tag (any case).
        assert_eq!(pair(TagMode::Html, html, 2), Some(("1..4=div".into(), "41..44=DIV".into())));
        assert_eq!(pair(TagMode::Html, html, 42), Some(("1..4=div".into(), "41..44=DIV".into())));
        // The inner one.
        assert_eq!(pair(TagMode::Html, html, 19), Some(("18..21=div".into(), "25..28=div".into())));
        // Void and self-closing tags, and text, have no partner.
        assert_eq!(pair(TagMode::Html, html, 31), None);
        assert_eq!(pair(TagMode::Html, html, 35), None);
        assert_eq!(pair(TagMode::Html, html, 22), None);
        // Comments and script text hold no tags.
        let script = "<p><!-- </p> --><script>if (a < b) { x = '</p>' }</script></p>";
        assert_eq!(pair(TagMode::Html, script, 1).map(|p| p.1), Some("60..61=p".into()));
        // XML is case-sensitive; JSX skips braces in attributes.
        assert_eq!(pair(TagMode::Xml, "<a><A></A></a>", 1).map(|p| p.1), Some("12..13=a".into()));
        assert_eq!(
            pair(TagMode::Jsx, "<Card on={() => a > b}><Card/></Card>", 2).map(|p| p.1),
            Some("32..36=Card".into())
        );
        assert_eq!(pair(TagMode::Off, html, 2), None);
    }

    use super::TagMode::*;
    use super::*;

    fn typed(mode: TagMode, c: char, before: &str, after: &str) -> Option<String> {
        on_type(mode, c, before, after, true).map(|t| {
            let at = t.text.char_indices().nth(t.cursor).map_or(t.text.len(), |(i, _)| i);
            format!("{}|{}", &t.text[..at], &t.text[at..])
        })
    }

    #[test]
    fn a_start_tag_gets_its_end() {
        assert_eq!(typed(Html, '>', "<div class=\"a\"", "").as_deref(), Some(">|</div>"));
        assert_eq!(typed(Html, '>', "<ul>\n  <li", "").as_deref(), Some(">|</li>"));
        assert_eq!(typed(Xml, '>', "<Project", "").as_deref(), Some(">|</Project>"));
        // Void elements, self-closing tags, end tags, comments and doctypes don't.
        for before in ["<br", "<img src=\"a\"", "<div/", "</div", "<!-- x", "<!doctype html", "<?xml version=\"1.0\"?"]
        {
            assert_eq!(typed(Html, '>', before, ""), None, "{before}");
        }
        assert_eq!(typed(Xml, '>', "<br", "").as_deref(), Some(">|</br>"), "XML has no void elements");
        // A `>` inside a quoted value, or with the end tag already there.
        assert_eq!(typed(Html, '>', "<a title=\"x", ""), None);
        assert_eq!(typed(Html, '>', "<p", "</p>"), None);
        // Not in plain text, nor with the mode off.
        assert_eq!(typed(Html, '>', "a ", ""), None);
        // Code in a script: `i<n` is no tag, and nothing there is completed.
        assert_eq!(typed(Html, '>', "<script>for (i=0;i<n;i++) { a ", ""), None);
        assert_eq!(typed(Html, '>', "<script>const t = '<b", ""), None);
        assert_eq!(typed(Html, '/', "<div><script>x = 1;<", "").as_deref(), Some("/script>|"));
        assert_eq!(typed(Off, '>', "<div", ""), None);
    }

    #[test]
    fn jsx_tags_only_where_an_element_can_start() {
        assert_eq!(typed(Jsx, '>', "return <div className=\"a\"", "").as_deref(), Some(">|</div>"));
        assert_eq!(typed(Jsx, '>', "const x = (\n  <Card title={t}", "").as_deref(), Some(">|</Card>"));
        assert_eq!(typed(Jsx, '>', "return <", "").as_deref(), Some(">|</>"), "a fragment");
        assert_eq!(typed(Jsx, '>', "const xs: Array<string", ""), None, "a type argument");
        assert_eq!(typed(Jsx, '>', "useState<number", ""), None);
        assert_eq!(typed(Jsx, '>', "<button onClick={() =", ""), None, "an arrow inside braces");
        assert_eq!(typed(Jsx, '=', "<div className", ""), None, "JSX values are often braces");
    }

    #[test]
    fn a_greater_than_in_a_value_ends_no_tag() {
        assert_eq!(typed(Jsx, '>', "return <button onClick={() => go()}", "").as_deref(), Some(">|</button>"));
        assert_eq!(typed(Jsx, '>', "return <A b={x < y} c={x <y}", "").as_deref(), Some(">|</A>"));
        assert_eq!(typed(Jsx, '/', "return <div><Button onClick={() => go()} /><", "").as_deref(), Some("/div>|"));
        assert_eq!(typed(Html, '>', "<div v-if=\"a > b\"", "").as_deref(), Some(">|</div>"));
        assert_eq!(typed(Html, '=', "<div v-if=\"a > b && a <c\" class", "").as_deref(), Some("=\"|\""));
        assert_eq!(typed(Html, '/', "<ul><li v-if=\"a > b\"/><", "").as_deref(), Some("/ul>|"));
        assert_eq!(typed(Html, '>', "<div>{a ", ""), None);
    }

    #[test]
    fn jsx_text_and_what_only_looks_like_tags() {
        assert_eq!(typed(Jsx, '/', "return <p>hello<", "").as_deref(), Some("/p>|"));
        assert_eq!(typed(Jsx, '>', "return <p>hello {name} <b", "").as_deref(), Some(">|</b>"));
        assert_eq!(typed(Jsx, '/', "if (a < b) { return <div><", "").as_deref(), Some("/div>|"));
        assert_eq!(typed(Jsx, '/', "const [a] = useState<string>('');\nreturn <p></p>;\n<", ""), None);
        assert_eq!(typed(Jsx, '>', "<p>{xs.map((x) => x <b", ""), None);
        assert_eq!(typed(Jsx, '>', "<p>{x <b", ""), None);
        assert_eq!(typed(Jsx, '/', "<p>{x <", ""), None);
    }

    #[test]
    fn slash_finishes_the_innermost_open_element() {
        assert_eq!(typed(Html, '/', "<ul>\n  <li>a</li>\n<", "").as_deref(), Some("/ul>|"));
        assert_eq!(typed(Html, '/', "<div><p>x<br><img src=\"a\"><", "").as_deref(), Some("/p>|"));
        assert_eq!(typed(Html, '/', "<div><!-- <span> --><", "").as_deref(), Some("/div>|"));
        assert_eq!(typed(Html, '/', "<div><script>if (a<b) {}</script><", "").as_deref(), Some("/div>|"));
        assert_eq!(typed(Html, '/', "<p>done</p><", ""), None, "nothing open");
        assert_eq!(typed(Html, '/', "<div><", ">").as_deref(), Some("/div|"), "its `>` is there");
        assert_eq!(typed(Html, '/', "a /", ""), None);
        assert_eq!(typed(Jsx, '/', "return (<Card><", "").as_deref(), Some("/Card>|"));
    }

    #[test]
    fn equals_after_an_attribute_name_gets_quotes() {
        assert_eq!(typed(Html, '=', "<div class", "").as_deref(), Some("=\"|\""));
        assert_eq!(typed(Html, '=', "<input type=\"text\" name", ">").as_deref(), Some("=\"|\""));
        assert_eq!(typed(Html, '=', "<div", ""), None, "the tag's name");
        assert_eq!(typed(Html, '=', "<a href=\"x?y", ""), None, "inside a value");
        assert_eq!(typed(Html, '=', "<div class", "\"a\""), None, "the quote is there");
        assert_eq!(typed(Html, '=', "a = b", ""), None);
        assert_eq!(on_type(Html, '=', "<div class", "", false), None, "quotes turned off");
    }

    #[test]
    fn modes_by_extension() {
        assert_eq!(TagMode::for_extension("html"), Html);
        assert_eq!(TagMode::for_extension("vue"), Html);
        assert_eq!(TagMode::for_extension("svelte"), Html);
        assert_eq!(TagMode::for_extension("csproj"), Xml);
        assert_eq!(TagMode::for_extension("tsx"), Jsx);
        assert_eq!(TagMode::for_extension("ts"), Off);
    }
}
