//! Spelling in comments, in strings that read as sentences, and in written text.
//!
//! English comes with Coiman. Other languages come from what the computer has: Windows' own
//! spell checker, and Hunspell dictionaries (`pt_PT.aff` with `pt_PT.dic`) in Coiman's own
//! `dictionaries` folder or where the system keeps them. Nothing is ever fetched.
//!
//! A word is right when any of the languages chosen knows it, when it's a common word of
//! programming, when it names something in the file's own code, or when the user added it.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::editor::buffer::Buffer;
use crate::language::highlight::Highlighter;
use crate::language::syntax::{self, Lang, Literal};

const ENGLISH: (&str, &str) =
    (include_str!("../../assets/dictionaries/en_US.aff"), include_str!("../../assets/dictionaries/en_US.dic"));
/// Words of programming no dictionary has.
const CODE_WORDS: &str = include_str!("../../assets/dictionaries/code.txt");

/// More than this in a file, and it isn't in a language that was chosen.
const MAX_MISSES: usize = 1000;
const MAX_SUGGESTIONS: usize = 6;
/// Files without a tree are read line by line, up to here.
const MAX_LINES: usize = 20_000;

/// A word no dictionary knows. Columns are in characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Miss {
    pub line: usize,
    pub start: usize,
    pub end: usize,
    pub word: String,
}

// ----- dictionaries -------------------------------------------------------------

trait Engine {
    fn check(&self, word: &str) -> bool;
    fn suggest(&self, word: &str) -> Vec<String>;
}

impl Engine for spellbook::Dictionary {
    fn check(&self, word: &str) -> bool {
        spellbook::Dictionary::check(self, word)
    }

    fn suggest(&self, word: &str) -> Vec<String> {
        let mut out = Vec::new();
        spellbook::Dictionary::suggest(self, word, &mut out);
        out
    }
}

/// Where dictionaries are looked for: Coiman's own folder first.
fn folders() -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = crate::settings::config_dir().map(|d| d.join("dictionaries")).into_iter().collect();
    if cfg!(target_os = "macos") {
        all.extend(std::env::var_os("HOME").map(|h| Path::new(&h).join("Library/Spelling")));
        all.push("/Library/Spelling".into());
    } else if cfg!(unix) {
        all.extend(["/usr/share/hunspell", "/usr/share/myspell", "/usr/share/myspell/dicts"].map(PathBuf::from));
    }
    all
}

/// The dictionaries in `folders`, as (language, path without its ending).
fn files_in(folders: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else { continue };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.extension().is_none_or(|e| e != "dic") || !path.with_extension("aff").is_file() {
                continue;
            }
            let tag = path.file_stem().map(|s| s.to_string_lossy().replace('_', "-")).unwrap_or_default();
            if !found.iter().any(|(t, _)| t.eq_ignore_ascii_case(&tag)) {
                found.push((tag, path.with_extension("")));
            }
        }
    }
    found
}

/// A dictionary file's text, in the encoding its `.aff` names.
fn read(path: &Path, encoding: &str) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let encoding = encoding_rs::Encoding::for_label(encoding.as_bytes()).unwrap_or(encoding_rs::UTF_8);
    Ok(encoding.decode(&bytes).0.into_owned())
}

fn open_file(stem: &Path) -> Result<spellbook::Dictionary, String> {
    let aff = stem.with_extension("aff");
    let head = read(&aff, "latin1")?;
    let set = head.lines().find_map(|l| l.split_once("SET ").filter(|(b, _)| !b.contains(['#', ' '])).map(|l| l.1));
    // Hunspell has names of its own for some of them.
    let set = set.map_or("ISO8859-1", str::trim).replace("ISO8859", "ISO-8859").replace("microsoft-cp", "windows-");
    let dic = read(&stem.with_extension("dic"), &set)?;
    spellbook::Dictionary::new(&read(&aff, &set)?, &dic).map_err(|e| format!("{}: {e}", stem.display()))
}

/// Which of `tags` is for `wanted`: the same, else the same language elsewhere ("pt-PT" for
/// "pt", "en-US" for "en-GB").
fn best<'a>(wanted: &str, tags: impl Iterator<Item = &'a str> + Clone) -> Option<usize> {
    let wanted = wanted.replace('_', "-").to_lowercase();
    let language = |tag: &str| tag.split('-').next().unwrap_or_default().to_lowercase();
    let home = format!("{wanted}-{wanted}");
    let at = |test: &dyn Fn(&str) -> bool| tags.clone().position(test);
    at(&|t| t.eq_ignore_ascii_case(&wanted))
        .or_else(|| at(&|t| t.eq_ignore_ascii_case(&home)))
        .or_else(|| at(&|t| language(t) == language(&wanted)))
}

/// Letters no dictionary here is for.
const NO_SCRIPT: u8 = u8::MAX;

/// The letters a character belongs to, as a number. Words in others aren't a language's.
fn script(c: char) -> u8 {
    match c as u32 {
        0x0000..=0x024F | 0x1E00..=0x1EFF => 0,
        0x0370..=0x03FF | 0x1F00..=0x1FFF => 1,
        0x0400..=0x052F => 2,
        0x0590..=0x05FF => 3,
        0x0600..=0x06FF | 0x0750..=0x077F => 4,
        0x0900..=0x097F => 5,
        _ => NO_SCRIPT,
    }
}

fn script_of(tag: &str) -> u8 {
    match tag.split('-').next().unwrap_or_default().to_lowercase().as_str() {
        "el" => 1,
        "ru" | "uk" | "be" | "bg" | "mk" | "kk" | "mn" => 2,
        "he" | "yi" => 3,
        "ar" | "ur" | "fa" => 4,
        "hi" | "mr" | "ne" => 5,
        // No spaces between words: not checked.
        "zh" | "ja" | "ko" | "th" => NO_SCRIPT,
        _ => 0,
    }
}

/// The languages chosen, ready to look words up in. Stays on the thread that made it, as
/// Windows' checker must.
pub struct Checker {
    engines: Vec<(String, Box<dyn Engine>)>,
    /// Added by the user, or for the project. In lower case.
    own: HashSet<String>,
    common: HashSet<&'static str>,
    known: HashMap<String, bool>,
    /// English without a country: British spelling is right too.
    british: bool,
    /// Languages chosen that nothing here knows, and dictionaries that couldn't be read.
    pub problems: Vec<String>,
}

impl Checker {
    /// `languages` as tags ("en", "pt-PT"); `lists` are files with a word to a line.
    pub fn new(languages: &[String], lists: &[PathBuf]) -> Self {
        Self::with_folders(languages, lists, &folders(), true)
    }

    fn with_folders(languages: &[String], lists: &[PathBuf], folders: &[PathBuf], system: bool) -> Self {
        let files = files_in(folders);
        let mut engines: Vec<(String, Box<dyn Engine>)> = Vec::new();
        let mut problems = Vec::new();
        for wanted in languages {
            let file = best(wanted, files.iter().map(|f| f.0.as_str())).map(|i| &files[i]);
            let opened: Option<(String, Box<dyn Engine>)> = if let Some((tag, stem)) = file {
                match open_file(stem) {
                    Ok(d) => Some((tag.clone(), Box::new(d))),
                    Err(e) => {
                        problems.push(e);
                        continue;
                    }
                }
            } else {
                // Windows may have the English asked for, such as en-GB.
                let bundled = ["en", "en-us"].contains(&wanted.replace('_', "-").to_lowercase().as_str());
                let from_system = if system && !bundled { system_engine(wanted) } else { None };
                from_system.or_else(|| {
                    best(wanted, ["en-US"].into_iter())?;
                    let d = spellbook::Dictionary::new(ENGLISH.0, ENGLISH.1).ok()?;
                    Some(("en-US".to_owned(), Box::new(d) as Box<dyn Engine>))
                })
            };
            match opened {
                Some((tag, engine)) if !engines.iter().any(|(t, _)| *t == tag) => engines.push((tag, engine)),
                Some(_) => {}
                None => problems.push(crate::t!("No dictionary for {language}", language = wanted)),
            }
        }
        let mut own = HashSet::new();
        for list in lists {
            let text = std::fs::read_to_string(list).unwrap_or_default();
            own.extend(text.lines().map(|l| l.trim().to_lowercase()).filter(|l| !l.is_empty() && !l.starts_with('#')));
        }
        let common = CODE_WORDS.split_whitespace().collect();
        let british =
            languages.iter().any(|l| l.eq_ignore_ascii_case("en")) && engines.iter().any(|(t, _)| t == "en-US");
        Self { engines, own, common, known: HashMap::new(), british, problems }
    }

    /// The languages it ended up with.
    pub fn languages(&self) -> Vec<&str> {
        self.engines.iter().map(|(t, _)| t.as_str()).collect()
    }

    /// The dictionaries for a word's letters.
    fn engines_for(&self, word: &str) -> impl Iterator<Item = &dyn Engine> {
        let script = word.chars().next().map_or(NO_SCRIPT, script);
        let ours = self.engines.iter().filter(move |(tag, _)| script != NO_SCRIPT && script_of(tag) == script);
        ours.map(|(_, e)| e.as_ref())
    }

    pub fn is_right(&mut self, word: &str) -> bool {
        if let Some(known) = self.known.get(word) {
            return *known;
        }
        let right = self.look_up(word);
        self.known.insert(word.to_owned(), right);
        right
    }

    fn look_up(&self, word: &str) -> bool {
        let engines: Vec<&dyn Engine> = self.engines_for(word).collect();
        if engines.is_empty() {
            return true;
        }
        let plain = word.replace('\u{2019}', "'");
        let lower = plain.to_lowercase();
        let bare = lower.strip_suffix("'s").unwrap_or(&lower);
        let listed = |w: &str| self.own.contains(w) || self.common.contains(w);
        let stem = plain.strip_suffix("'s").unwrap_or(&plain);
        let knows = |w: &str| engines.iter().any(|e| e.check(w));
        listed(&lower)
            || listed(bare)
            || knows(&plain)
            || stem != plain && knows(stem)
            || self.british && script(lower.chars().next().unwrap_or(' ')) == 0 && american(bare).any(|w| knows(&w))
    }

    /// Words it may have been meant to be, the likeliest first, from each language in turn.
    pub fn suggest(&self, word: &str) -> Vec<String> {
        let plain = word.replace('\u{2019}', "'");
        let lists: Vec<Vec<String>> = self.engines_for(word).map(|e| e.suggest(&plain)).collect();
        let longest = lists.iter().map(Vec::len).max().unwrap_or(0);
        let mut out: Vec<String> = Vec::new();
        for i in 0..longest {
            for s in lists.iter().filter_map(|l| l.get(i)) {
                if !out.contains(s) && out.len() < MAX_SUGGESTIONS {
                    out.push(s.clone());
                }
            }
        }
        out
    }
}

/// What a word spelled the British way may be in America: "colour", "organised", "centre".
fn american(word: &str) -> impl Iterator<Item = String> {
    const ENDINGS: &[&str] = &["", "s", "d", "ed", "ing", "r", "rs"];
    // Each with what may follow it: "colour" takes "ed", "organise" takes "d".
    const PAIRS: &[(&str, &str)] = &[
        ("our", "or"),
        ("ourable", "orable"),
        ("ourful", "orful"),
        ("ourite", "orite"),
        ("ourhood", "orhood"),
        ("ise", "ize"),
        ("isation", "ization"),
        ("isable", "izable"),
        ("yse", "yze"),
        ("lled", "led"),
        ("lling", "ling"),
        ("ller", "ler"),
        ("tre", "ter"),
        ("ogue", "og"),
        ("licence", "license"),
        ("defence", "defense"),
        ("offence", "offense"),
        ("grey", "gray"),
    ];
    let spelled = PAIRS.iter().flat_map(move |(british, american)| {
        ENDINGS.iter().filter_map(move |end| {
            let stem = word.strip_suffix(end)?.strip_suffix(british)?;
            Some(format!("{stem}{american}{end}"))
        })
    });
    // "organising", with its "e" gone.
    let gone = [("ising", "izing"), ("ysing", "yzing"), ("tring", "tering"), ("tred", "tered")];
    spelled.chain(gone.into_iter().filter_map(move |(b, a)| Some(format!("{}{a}", word.strip_suffix(b)?))))
}

/// Adds `word` to a list of one's own, in order.
pub fn add_word(list: &Path, word: &str) -> Result<(), String> {
    let said = |e: std::io::Error| format!("{}: {e}", list.display());
    let old = match std::fs::read_to_string(list) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(said(e)),
    };
    let word = word.replace('\u{2019}', "'");
    let mut lines: Vec<&str> = old.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.iter().any(|l| l.trim().to_lowercase() == word.to_lowercase()) {
        return Ok(());
    }
    lines.push(&word);
    // Notes at the top stay there.
    let notes = lines.iter().take_while(|l| l.starts_with('#')).count();
    lines[notes..].sort_by_key(|l| l.to_lowercase());
    if let Some(dir) = list.parent() {
        std::fs::create_dir_all(dir).map_err(said)?;
    }
    crate::editor::safe_save::write(list, lines.join("\n") + "\n").map_err(|e| format!("{}: {e}", list.display()))
}

#[cfg(not(windows))]
fn system_engine(_language: &str) -> Option<(String, Box<dyn Engine>)> {
    None
}

#[cfg(windows)]
fn system_engine(language: &str) -> Option<(String, Box<dyn Engine>)> {
    system::open(language).map(|(tag, e)| (tag, Box::new(e) as Box<dyn Engine>))
}

/// Windows' own spell checker, with the languages installed for typing.
#[cfg(windows)]
mod system {
    use windows::Win32::Globalization::{ISpellChecker, ISpellCheckerFactory, SpellCheckerFactory};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, IEnumString,
    };
    use windows::core::{HSTRING, PWSTR};

    pub struct Native(ISpellChecker);

    fn texts(list: &IEnumString) -> Vec<String> {
        let mut out = Vec::new();
        loop {
            let mut one = [PWSTR::null()];
            let mut got = 0;
            // SAFETY: `one` has room for the one text asked for, and `got` outlives the call.
            let result = unsafe { list.Next(&mut one, Some(&raw mut got)) };
            if result.is_err() || got == 0 || one[0].is_null() {
                return out;
            }
            // SAFETY: Windows gave a text ending in zero, ours to free once read.
            unsafe {
                out.extend(one[0].to_string().ok());
                CoTaskMemFree(Some(one[0].0.cast_const().cast()));
            }
        }
    }

    pub fn open(language: &str) -> Option<(String, Native)> {
        // SAFETY: plain COM calls. The thread stays in COM for as long as it lives; one already
        // set up another way answers with an error, and works as it is.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let factory: ISpellCheckerFactory =
                CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER).ok()?;
            let tags = texts(&factory.SupportedLanguages().ok()?);
            let tag = tags.get(super::best(language, tags.iter().map(String::as_str))?)?.clone();
            let checker = factory.CreateSpellChecker(&HSTRING::from(tag.as_str())).ok()?;
            Some((tag, Native(checker)))
        }
    }

    impl super::Engine for Native {
        fn check(&self, word: &str) -> bool {
            // SAFETY: plain COM calls on a live object, on the thread that made it.
            unsafe {
                let Ok(errors) = self.0.Check(&HSTRING::from(word)) else { return true };
                let mut first = None;
                let _ = errors.Next(&raw mut first);
                first.is_none()
            }
        }

        fn suggest(&self, word: &str) -> Vec<String> {
            // SAFETY: as above.
            unsafe { self.0.Suggest(&HSTRING::from(word)) }.map(|list| texts(&list)).unwrap_or_default()
        }
    }
}

// ----- finding the words ----------------------------------------------------------

/// Files that are written text from start to end.
fn is_text(extension: &str) -> bool {
    matches!(extension, "" | "txt" | "text" | "rst" | "adoc" | "asciidoc" | "org")
}

/// The misspelled words of a file of this type.
pub fn check(extension: &str, text: &str, checker: &mut Checker) -> Vec<Miss> {
    let extension = extension.to_lowercase();
    let mut names = HashSet::new();
    let parts: Vec<(Range<usize>, Literal)> = if matches!(extension.as_str(), "md" | "markdown" | "mdx") {
        markdown(text).into_iter().map(|r| (r, Literal::Written)).collect()
    } else if is_text(&extension) {
        vec![(0..text.len(), Literal::Written)]
    } else {
        let parts = match Lang::from_extension(&extension) {
            Some(lang) => syntax::literals(lang, text),
            None => by_line(&extension, text),
        };
        names = names_outside(text, &parts);
        joined(text, parts)
    };
    let mut found: Vec<Range<usize>> = Vec::new();
    'parts: for (range, kind) in parts {
        let piece = &text[range.clone()];
        let words = words(piece);
        // A string of a word or two is a key or a name.
        if kind == Literal::String && words.len() < 3 {
            continue;
        }
        for word in words {
            let w = &piece[word.clone()];
            if !names.contains(&w.to_lowercase()) && !checker.is_right(w) {
                found.push(range.start + word.start..range.start + word.end);
                if found.len() >= MAX_MISSES {
                    break 'parts;
                }
            }
        }
    }
    places(text, found)
}

/// Byte ranges as lines and columns.
fn places(text: &str, mut found: Vec<Range<usize>>) -> Vec<Miss> {
    found.sort_by_key(|r| r.start);
    found.dedup();
    let mut out = Vec::with_capacity(found.len());
    let (mut line, mut line_start) = (0, 0);
    for r in found {
        let between = &text[line_start..r.start];
        line += between.matches('\n').count();
        line_start += between.rfind('\n').map_or(0, |i| i + 1);
        let start = text[line_start..r.start].chars().count();
        let word = text[r].to_owned();
        out.push(Miss { line, start, end: start + word.chars().count(), word });
    }
    out
}

/// The written parts of a Markdown text: not its code, addresses or HTML.
fn markdown(text: &str) -> Vec<Range<usize>> {
    use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_MATH
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let mut skip = 0;
    let mut out = Vec::new();
    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::MetadataBlock(_) | Tag::HtmlBlock) => skip += 1,
            Event::End(TagEnd::CodeBlock | TagEnd::MetadataBlock(_) | TagEnd::HtmlBlock) => skip -= 1,
            Event::Text(_) if skip == 0 => out.push(range),
            _ => {}
        }
    }
    out
}

/// Comments and strings of a language without a tree, as its colors tell them.
fn by_line(extension: &str, text: &str) -> Vec<(Range<usize>, Literal)> {
    let mut starts = vec![0];
    starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
    let bytes = |line: usize, from: usize, to: usize| {
        let row = &text[starts[line]..starts.get(line + 1).copied().unwrap_or(text.len())];
        let at = |col: usize| row.char_indices().nth(col).map_or(row.len(), |(i, _)| i);
        starts[line] + at(from)..starts[line] + at(to)
    };
    let mut out = Vec::new();
    if crate::language::light_syntax::colors(extension) {
        use crate::language::light_syntax::{Kind, tokens};
        let found = tokens(extension, text).into_iter().filter(|t| t.line < starts.len());
        for t in found {
            let literal = match t.kind {
                Kind::Comment => Literal::Written,
                Kind::Text => Literal::String,
                _ => continue,
            };
            out.push((bytes(t.line, t.start, t.end), literal));
        }
        return out;
    }
    let mut highlighter = Highlighter::new(extension, true);
    if !highlighter.is_active() {
        return out;
    }
    let buf = Buffer::new(text);
    for line in 0..buf.len_lines().min(starts.len()).min(MAX_LINES) {
        for (from, to) in highlighter.literals(&buf, line) {
            let range = bytes(line, from, to);
            let quoted = text[range.clone()].starts_with(['"', '\'', '`']);
            out.push((range, if quoted { Literal::String } else { Literal::Written }));
        }
    }
    out
}

/// The names the file's code uses, in lower case: a comment may speak of them.
fn names_outside(text: &str, parts: &[(Range<usize>, Literal)]) -> HashSet<String> {
    let mut names = HashSet::new();
    let mut add = |code: &str| {
        for name in code.split(|c: char| !c.is_alphanumeric()) {
            if name.len() > 2 {
                names.insert(name.to_lowercase());
            }
        }
    };
    let mut at = 0;
    for (range, _) in parts {
        if range.start > at {
            add(&text[at..range.start]);
        }
        at = at.max(range.end);
    }
    add(&text[at.min(text.len())..]);
    names
}

/// Comments with only space between them are one text: a line each, as a rule.
fn joined(text: &str, parts: Vec<(Range<usize>, Literal)>) -> Vec<(Range<usize>, Literal)> {
    let mut out: Vec<(Range<usize>, Literal)> = Vec::with_capacity(parts.len());
    for (range, kind) in parts {
        if let Some((last, Literal::Written)) = out.last_mut()
            && kind == Literal::Written
            && text.get(last.end..range.start).is_some_and(|gap| gap.trim().is_empty())
        {
            last.end = last.end.max(range.end);
        } else {
            out.push((range, kind));
        }
    }
    out
}

/// The plain words of `text`. Names, paths, addresses, numbers and what is in `backticks`
/// or between ``` fences aren't words.
fn words(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut at = 0;
    let (mut fenced, mut in_code, mut name_next) = (false, false, false);
    // Whether nothing but marks came yet on this line, and whether the one before had words.
    let (mut line_opens, mut line_empty) = (true, true);
    let between = |c: char| c.is_whitespace() || matches!(c, '\u{2014}' | '\u{2013}' | '\u{2026}');
    for chunk in text.split(between).filter(|c| !c.is_empty()) {
        let start = chunk.as_ptr() as usize - text.as_ptr() as usize;
        let newlines = text[at..start].matches('\n').count();
        at = start + chunk.len();
        if newlines > 0 {
            // Backticks don't reach over an empty line.
            in_code &= newlines == 1 && !line_empty;
            (line_opens, line_empty) = (true, true);
        }
        let opens_line = std::mem::take(&mut line_opens);
        if chunk.trim_start_matches(['/', '*', '#', '!']).starts_with("```") {
            fenced ^= chunk.matches("```").count() == 1;
            in_code = false;
            continue;
        }
        let inner = chunk.trim_matches(|c: char| !c.is_alphanumeric());
        // A comment's own marks, alone.
        line_opens = opens_line && inner.is_empty() && !chunk.contains('`');
        line_empty &= line_opens;
        let ticks = chunk.matches('`').count();
        let was_code = in_code;
        in_code ^= ticks % 2 == 1;
        if fenced || was_code || ticks > 0 || inner.is_empty() {
            continue;
        }
        let from = inner.as_ptr() as usize - chunk.as_ptr() as usize;
        let (before, after) = (&chunk[..from], &chunk[from + inner.len()..]);
        // `@param name`: the next word is a name.
        let tag = before.ends_with(['@', '\\']);
        let names = tag && matches!(inner, "param" | "tparam" | "arg" | "property" | "see" | "throws" | "author");
        if std::mem::replace(&mut name_next, names) || tag {
            continue;
        }
        // What may stand right before a word: quotes and brackets, and a comment's own mark
        // at the start of its line. Right after one, nothing that calls, assigns or indexes.
        let opener = |c: char| matches!(c, '"' | '\'' | '(' | '[' | '*' | '¿' | '¡' | '«' | '“' | '‘' | '„' | '!');
        let marker = |c: char| opener(c) || matches!(c, '/' | '#' | ';' | '%') || before.starts_with("--") && c == '-';
        let opens = before.chars().all(|c| if opens_line { marker(c) } else { opener(c) });
        let closes = !after.starts_with(['(', '_', '=', '/', '\\', '<', '>', '[', '@', '$', '+', '%', '#'])
            && !after.starts_with("::");
        let plain = inner.chars().all(|c| c.is_alphabetic() || is_mark(c) || matches!(c, '\'' | '\u{2019}' | '-'));
        if !opens || !closes || !plain {
            continue;
        }
        let mut part_at = start + from;
        for part in inner.split('-') {
            let range = part_at..part_at + part.len();
            part_at = range.end + 1;
            // Not initials, nor names like `fooBar`.
            if part.chars().count() > 2 && !part.chars().skip(1).any(char::is_uppercase) {
                out.push(range);
            }
        }
    }
    out
}

/// Vowel signs and accents written as characters of their own, as in Hindi.
fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x0591..=0x05C7 | 0x064B..=0x065F | 0x0900..=0x0903 | 0x093A..=0x094F)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn english() -> Checker {
        Checker::with_folders(&["en".to_owned()], &[], &[], false)
    }

    fn wrong(extension: &str, text: &str) -> Vec<String> {
        check(extension, text, &mut english()).into_iter().map(|m| m.word).collect()
    }

    #[test]
    fn comments_and_sentences_are_checked_and_code_is_not() {
        let text = "// Recieves the mesage.\nfn recv_mesg(qwertz: u8) {\n    let key = \"asdfgh\";\n    \
                    println!(\"could not opne the file {qwertz}\");\n    /* the qwertz, see `foobarx` and src/xyzzy.rs */\n}\n";
        assert_eq!(wrong("rs", text), ["Recieves", "mesage", "opne"]);
        let at = check("rs", text, &mut english());
        assert_eq!((at[2].line, at[2].start, at[2].end), (3, 24, 28));
        // A language with no tree, only colors.
        assert_eq!(wrong("rb", "# a wrnog word\nqwertz = 'zxcvb'\n"), ["wrnog"]);
        assert_eq!(wrong("py", "def f():\n    \"\"\"Opens the flie and reads it.\"\"\"\n"), ["flie"]);
        assert_eq!(wrong("html", "<p class=\"qwertz\">A shrot text</p>"), ["shrot"]);
        // Colored by words: sentences in strings count too, and a key does not.
        assert_eq!(
            wrong("cm", "// a wrnog word\nlet key = \"qwertz\"\nprint(\"the flie is open\")\n"),
            ["wrnog", "flie"]
        );
    }

    #[test]
    fn written_text_is_checked_without_its_code() {
        let text = "---\ntitle: qwertz\n---\n# A hedding\n\nSome `qwertz` and *emphsis*, [a lnik](https://qwertz.example).\n\n\
                    ```sh\nqwertz --flag\n```\n\nMail me@qwertz.example or run qwertz() at 10ms.\n";
        assert_eq!(wrong("md", text), ["hedding", "emphsis", "lnik"]);
        assert_eq!(wrong("txt", "It's the user\u{2019}s well-knwon fooBar, HTTPX, and don't.\n"), ["knwon"]);
        // Words in letters no chosen language uses aren't its.
        assert_eq!(wrong("txt", "привет 你好 שלום hello"), Vec::<String>::new());
    }

    #[test]
    fn names_that_only_look_like_words() {
        let names = [
            "@qwertz",
            "#qwertz",
            "$qwertz",
            "--qwertz",
            "qwertz=1",
            "qwertz::new",
            "C:\\qwertz",
            ".qwertz",
            "<qwertz>",
        ];
        for name in names {
            assert_eq!(wrong("txt", &format!("see {name} here")), Vec::<String>::new(), "{name}");
        }
        assert_eq!(wrong("txt", "(qwertz) \"qwertz\" qwertz, qwertz."), ["qwertz"; 4]);
        assert_eq!(wrong("java", "/**\n * @param qwertz the valeu\n */\nclass A {}\n"), ["valeu"]);
        // Code in documentation, and backticks over two lines of it.
        let docs =
            "/// Adds `a\n/// qwertz` up.\n///\n/// ```\n/// qwertz zxcvb\n/// ```\n/// And thne ends.\nfn add() {}\n";
        assert_eq!(wrong("rs", docs), ["thne"]);
        // A comment's mark may touch its first word.
        assert_eq!(wrong("py", "#wrnog\nx = 1\n"), ["wrnog"]);
    }

    #[test]
    fn suggestions_and_words_of_ones_own() {
        assert_eq!(english().suggest("recieves")[0], "receives");
        let dir = std::env::temp_dir().join(format!("coiman-spelling-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let list = dir.join("words.txt");
        for word in ["qwertz", "Asdfgh", "QWERTZ"] {
            add_word(&list, word).unwrap();
        }
        assert_eq!(std::fs::read_to_string(&list).unwrap(), "Asdfgh\nqwertz\n");
        let mut own = Checker::with_folders(&["en".to_owned()], std::slice::from_ref(&list), &[], false);
        assert!(own.is_right("Qwertz") && own.is_right("qwertz's") && !own.is_right("qwertzu"));

        // A dictionary in a folder, not in UTF-8, beside English.
        std::fs::write(dir.join("pt_PT.aff"), "SET ISO8859-1\n").unwrap();
        std::fs::write(dir.join("pt_PT.dic"), b"2\ncora\xe7\xe3o\nficheiro\n").unwrap();
        let both = ["en".to_owned(), "pt".to_owned(), "xx".to_owned()];
        let mut two = Checker::with_folders(&both, &[], std::slice::from_ref(&dir), false);
        assert_eq!(two.languages(), ["en-US", "pt-PT"]);
        assert_eq!(two.problems, ["No dictionary for xx"]);
        assert!(two.is_right("coração") && two.is_right("heart") && !two.is_right("coracao"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_closest_dictionary_is_taken() {
        let tags = ["fr-BE", "fr-FR", "pt-BR", "pt-PT"];
        let find = |w| best(w, tags.into_iter()).map(|i| tags[i]);
        assert_eq!(find("fr"), Some("fr-FR"));
        assert_eq!(find("pt_pt"), Some("pt-PT"));
        assert_eq!(find("pt-AO"), Some("pt-BR"));
        assert_eq!(find("de"), None);
    }

    #[test]
    fn english_without_a_country_is_british_too() {
        let british = "colour colours coloured colouring favourite neighbourhood organise organised organising \
                       organisation analyse analysing cancelled labelling modeller centre centred licence catalogue grey greyed";
        assert_eq!(wrong("txt", british), Vec::<String>::new());
        assert_eq!(wrong("txt", "another's colur fourmat organice"), ["colur", "fourmat", "organice"]);
        let mut american = Checker::with_folders(&["en-US".to_owned()], &[], &[], false);
        assert!(!american.is_right("colour") && american.is_right("color"));
    }

    /// Only on a Windows with another language installed for typing.
    #[cfg(windows)]
    #[test]
    fn windows_own_checker_when_it_has_the_language() {
        let mut checker = Checker::with_folders(&["pt-PT".to_owned()], &[], &[], true);
        if checker.languages() != ["pt-PT"] {
            return;
        }
        assert!(checker.is_right("ficheiro") && !checker.is_right("ficheroi"));
        assert!(checker.suggest("gravdo").contains(&"gravado".to_owned()));
    }
}
