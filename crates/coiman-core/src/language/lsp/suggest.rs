//! What an editor does with the problems and suggestions of a language server: which suggestions fit what is typed, and what
//! the text becomes when one is taken.

use lsp_types as lt;
use nucleo::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo::{Config, Matcher, Utf32Str};
use ropey::Rope;

use super::convert;
use crate::language::css;

/// 1 error, 2 warning, 3 information, 4 hint.
pub fn severity(d: &lt::Diagnostic) -> u8 {
    match d.severity {
        Some(lt::DiagnosticSeverity::WARNING) => 2,
        Some(lt::DiagnosticSeverity::INFORMATION) => 3,
        Some(lt::DiagnosticSeverity::HINT) => 4,
        _ => 1,
    }
}

/// rust-analyzer passes on `rustc`'s word as well as its own, which says more: leaves out `rustc`'s then.
pub fn without_repeats(all: &mut Vec<lt::Diagnostic>) {
    let own: Vec<(u32, Option<lt::NumberOrString>)> = all
        .iter()
        .filter(|d| d.source.as_deref() == Some("rust-analyzer") && d.code.is_some())
        .map(|d| (d.range.start.line, d.code.clone()))
        .collect();
    all.retain(|d| d.source.as_deref() != Some("rustc") || !own.contains(&(d.range.start.line, d.code.clone())));
}

/// Whether the server marked it as deprecated.
pub fn deprecated(item: &lt::CompletionItem) -> bool {
    item.deprecated == Some(true)
        || item.tags.as_ref().is_some_and(|tags| tags.contains(&lt::CompletionItemTag::DEPRECATED))
}

/// What is shown beside its name.
pub fn detail(item: &lt::CompletionItem) -> String {
    let of_label = item.label_details.as_ref().and_then(|d| d.description.clone().or_else(|| d.detail.clone()));
    of_label.or_else(|| item.detail.clone()).unwrap_or_default()
}

/// The color that a suggestion for a color stands for, from its documentation or its name.
pub fn color(item: &lt::CompletionItem) -> Option<[u8; 4]> {
    if item.kind != Some(lt::CompletionItemKind::COLOR) {
        return None;
    }
    let documented = serde_json::to_string(&item.documentation).unwrap_or_default();
    let found = css::colors(&documented).into_iter().chain(css::colors(&item.label)).next()?;
    Some(found.color.srgb8())
}

/// The suggestions that fit what is `typed`, by their place in `items` and the best first. Without anything typed, all in the
/// server's order. What fits a word fits its start too, so those that fitted that are enough to look at.
pub fn matching<'a>(items: impl Iterator<Item = &'a lt::CompletionItem>, typed: &str) -> Vec<usize> {
    let sort = |item: &'a lt::CompletionItem| item.sort_text.as_deref().unwrap_or(&item.label);
    if typed.is_empty() {
        let mut all: Vec<(&str, usize)> = items.enumerate().map(|(i, item)| (sort(item), i)).collect();
        all.sort_unstable();
        return all.into_iter().map(|(_, i)| i).collect();
    }
    let typed = typed.to_lowercase();
    // As it is: a `$` at its end is a letter of the name too.
    let pattern = Pattern::new(&typed, CaseMatching::Smart, Normalization::Smart, AtomKind::Fuzzy);
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = Vec::new();
    let mut scored: Vec<(bool, u32, &str, usize)> = items
        .enumerate()
        .filter_map(|(i, item)| {
            let name = item.filter_text.as_deref().unwrap_or(&item.label);
            let score = pattern.score(Utf32Str::new(name, &mut buf), &mut matcher)?;
            let mut lower = name.chars().flat_map(char::to_lowercase);
            let prefix = typed.chars().all(|c| lower.next() == Some(c));
            Some((prefix, score, sort(item), i))
        })
        .collect();
    scored.sort_unstable_by(|a, b| (b.0, b.1, a.2, a.3).cmp(&(a.0, a.1, b.2, b.3)));
    scored.into_iter().map(|s| s.3).collect()
}

/// A suggestion that is taken.
pub struct Take<'a> {
    pub item: &'a lt::CompletionItem,
    /// Where the word starts that it is for, and where the cursor is.
    pub start: usize,
    pub head: usize,
    /// What was typed to take it, which is written behind it.
    pub commit: &'a str,
    /// Whether its places to fill in are understood, and what it changes elsewhere is done.
    pub snippets: bool,
    pub imports: bool,
}

/// What becomes of the text: the changes, all in the text as it was, and what is selected afterwards.
pub struct Taken {
    pub edits: Vec<(usize, usize, String)>,
    pub anchor: usize,
    pub head: usize,
}

pub fn take(rope: &Rope, line_ending: &str, t: &Take) -> Taken {
    let item = t.item;
    let (text, start, end) = match &item.text_edit {
        Some(lt::CompletionTextEdit::Edit(e)) => {
            let (a, b) = convert::chars_of(rope, e.range);
            (e.new_text.clone(), a, b)
        }
        Some(lt::CompletionTextEdit::InsertAndReplace(e)) => {
            let (a, b) = convert::chars_of(rope, e.replace);
            (e.new_text.clone(), a, b)
        }
        None => (item.insert_text.clone().unwrap_or_else(|| item.label.clone()), t.start, t.head),
    };
    // More may have been typed since it was asked for: replace up to the cursor.
    let (start, end) = (start.min(t.head), end.max(t.head));
    let snippet = t.snippets && item.insert_text_format == Some(lt::InsertTextFormat::SNIPPET);
    // The lines of it go on as far in as the line that it is written in, unless the server already saw to that.
    let mut text = text.replace("\r\n", "\n");
    if text.contains('\n') {
        let line = rope.line(rope.char_to_line(start.min(rope.len_chars())));
        let as_is = item.insert_text_mode == Some(lt::InsertTextMode::AS_IS);
        let indent: String =
            if as_is { String::new() } else { line.chars().take_while(|c| *c == ' ' || *c == '\t').collect() };
        text = text.replace('\n', &format!("{line_ending}{indent}"));
    }
    let (mut text, mut selected) = if snippet {
        convert::expand_snippet(&text)
    } else {
        let n = text.chars().count();
        (text, (n, n))
    };
    let mut edits = Vec::new();
    if t.imports {
        edits = elsewhere(rope, line_ending, item);
        edits.retain(|(a, b, _)| *b <= start || *a >= end);
    }
    let base = moved(start, &edits);
    if !t.commit.is_empty() {
        text.push_str(t.commit);
        // It was typed, so the cursor belongs behind it. A snippet keeps its first place to fill in.
        if !snippet {
            let n = text.chars().count();
            selected = (n, n);
        }
    }
    edits.push((start, end, text));
    Taken { edits, anchor: base + selected.0, head: base + selected.1 }
}

/// What a suggestion that was filled in later changes above the line that starts at `line_start`, such as an import. The text
/// there is as the server saw it.
pub fn imports(
    rope: &Rope,
    line_ending: &str,
    item: &lt::CompletionItem,
    line_start: usize,
) -> Vec<(usize, usize, String)> {
    let mut edits = elsewhere(rope, line_ending, item);
    edits.retain(|(_, b, _)| *b <= line_start);
    edits
}

fn elsewhere(rope: &Rope, line_ending: &str, item: &lt::CompletionItem) -> Vec<(usize, usize, String)> {
    let all = item.additional_text_edits.iter().flatten();
    all.map(|e| {
        let (a, b) = convert::chars_of(rope, e.range);
        (a, b, e.new_text.replace("\r\n", "\n").replace('\n', line_ending))
    })
    .collect()
}

/// Where a place is after the edits that end before it.
pub fn moved(pos: usize, edits: &[(usize, usize, String)]) -> usize {
    let before = edits.iter().filter(|(_, b, _)| *b <= pos);
    before.fold(pos as isize, |p, (a, b, t)| p + t.chars().count() as isize - (b - a) as isize).max(0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn item(value: Value) -> lt::CompletionItem {
        serde_json::from_value(value).unwrap()
    }

    fn names(items: &[lt::CompletionItem], typed: &str) -> Vec<String> {
        matching(items.iter(), typed).into_iter().map(|i| items[i].label.clone()).collect()
    }

    fn taken(text: &str, t: &Take) -> (String, usize, usize) {
        let rope = Rope::from_str(text);
        let mut out = take(&rope, "\n", t);
        out.edits.sort_by_key(|e| std::cmp::Reverse(e.0));
        let mut rope = rope;
        for (a, b, new) in out.edits {
            rope.remove(a..b);
            rope.insert(a, &new);
        }
        (rope.to_string(), out.anchor, out.head)
    }

    #[test]
    fn what_starts_as_typed_comes_first() {
        let all: Vec<_> = ["unpush", "push_str", "Push", "pop", "xPuXsh"]
            .iter()
            .map(|l| item(json!({ "label": l, "sortText": l.to_lowercase() })))
            .collect();
        assert_eq!(names(&all, ""), ["pop", "Push", "push_str", "unpush", "xPuXsh"], "the server's order");
        let found = names(&all, "pus");
        assert_eq!(&found[..2], ["Push", "push_str"]);
        assert!(found.contains(&"unpush".to_owned()) && !found.contains(&"pop".to_owned()));
        assert_eq!(names(&all, "PUSH"), names(&all, "push"));
        assert!(names(&all, "zz").is_empty());
        // Another name to look for than the one shown.
        assert_eq!(names(&[item(json!({ "label": "shown", "filterText": "other" }))], "oth"), ["shown"]);
    }

    #[test]
    fn what_fits_a_word_fits_its_start() {
        let all: Vec<_> =
            ["ReadLine", "red", "read$", "lire", "r_e_a_d", "über", "uber"].map(|l| item(json!({ "label": l }))).into();
        for word in ["readline", "read$l", "über", "Uber"] {
            let places = |typed: &str| matching(all.iter(), typed);
            for end in word.char_indices().map(|(i, c)| i + c.len_utf8()) {
                let shorter = places(&word[..end]);
                assert!(places(word).iter().all(|i| shorter.contains(i)), "{word} {end}");
            }
        }
        assert_eq!(names(&all, "read$"), ["read$"]);
    }

    #[test]
    fn what_was_typed_since_is_replaced_and_imports_move_the_cursor() {
        let edit = |start: u32, end: u32| json!({ "start": { "line": 1, "character": start }, "end": { "line": 1, "character": end } });
        let map = item(json!({
            "label": "HashMap",
            "insertTextFormat": 2,
            "textEdit": { "range": edit(8, 10), "newText": "HashMap<$1>$0" },
            "additionalTextEdits": [{ "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 0 } }, "newText": "use é;\n" }],
        }));
        let t = Take { item: &map, start: 13, head: 17, commit: "", snippets: true, imports: true };
        assert_eq!(taken("// 😀\nlet x = Hash;\n", &t), ("use é;\n// 😀\nlet x = HashMap<>;\n".to_owned(), 28, 28));
        let t = Take { imports: false, ..t };
        assert_eq!(taken("// 😀\nlet x = Hash;\n", &t).0, "// 😀\nlet x = HashMap<>;\n");
    }

    #[test]
    fn its_lines_go_as_far_in_as_the_line() {
        let it = json!({ "label": "match", "insertTextFormat": 2, "insertText": "match x {\n\t$1 => $0,\n}" });
        let t = |item: lt::CompletionItem, ending: &str| {
            let t = Take { item: &item, start: 4, head: 6, commit: "", snippets: true, imports: true };
            let all = take(&Rope::from_str("  \t ma"), ending, &t);
            (all.edits[0].2.clone(), all.head)
        };
        assert_eq!(t(item(it.clone()), "\n"), ("match x {\n  \t \t => ,\n  \t }".to_owned(), 19));
        assert_eq!(t(item(it.clone()), "\r\n"), ("match x {\r\n  \t \t => ,\r\n  \t }".to_owned(), 20));
        let mut as_is = it;
        as_is["insertTextMode"] = json!(1);
        assert_eq!(t(item(as_is), "\n"), ("match x {\n\t => ,\n}".to_owned(), 15));
    }

    #[test]
    fn a_commit_character_comes_behind() {
        let plain = item(json!({ "label": "console" }));
        let t = Take { item: &plain, start: 0, head: 4, commit: ".", snippets: true, imports: true };
        assert_eq!(taken("cons", &t), ("console.".to_owned(), 8, 8));
    }

    #[test]
    fn the_servers_own_word_leaves_out_the_compilers() {
        let d = |source: &str, line: u32, code: &str| -> lt::Diagnostic {
            let at = json!({ "line": line, "character": 0 });
            serde_json::from_value(
                json!({ "range": { "start": at, "end": at }, "message": source, "source": source, "code": code }),
            )
            .unwrap()
        };
        let mut all = vec![d("rustc", 1, "E1"), d("rust-analyzer", 1, "E1"), d("rustc", 2, "E1"), d("rustc", 1, "E2")];
        without_repeats(&mut all);
        let left: Vec<_> = all.iter().map(|d| (d.message.as_str(), d.range.start.line)).collect();
        assert_eq!(left, [("rust-analyzer", 1), ("rustc", 2), ("rustc", 1)]);
    }
}
