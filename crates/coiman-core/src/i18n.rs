//! The interface in other languages.
//!
//! Text in the code stays in English, and is the key: `t!("Open Folder")` looks it up in the
//! chosen language's catalog (`crates/coiman-core/locales/<code>.toml`) and gives the English
//! back when it isn't translated yet. Values go in by name, `t!("Saved {name}", name = path)`,
//! so a translation can put them in its own order. Counts choose a form by the language's own
//! rules: `tn!("{n} file", "{n} files", count)`.
//!
//! A catalog is a TOML table from English to the translation:
//!
//! ```toml
//! "Open Folder" = "Abrir pasta"
//! "{n} files" = { one = "{n} ficheiro", other = "{n} ficheiros" }
//! ```
//!
//! The key of a count is its English plural (`other`) form. A catalog may name another to start
//! from (`_base = "pt-PT"`), and only holds what differs from it.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::{OnceLock, RwLock};

/// A language the interface can be shown in.
pub struct Language {
    /// BCP 47 code, as in settings: `pt-PT`.
    pub code: &'static str,
    /// Its name in itself, as the Settings list shows it.
    pub name: &'static str,
    catalog: &'static str,
}

/// Every language besides English, in the order Settings lists them.
pub const LANGUAGES: &[Language] = &[
    Language { code: "pt-PT", name: "Português (Portugal)", catalog: include_str!("../locales/pt-PT.toml") },
    Language { code: "pt-BR", name: "Português (Brasil)", catalog: include_str!("../locales/pt-BR.toml") },
    Language { code: "es", name: "Español", catalog: include_str!("../locales/es.toml") },
    Language { code: "fr", name: "Français", catalog: include_str!("../locales/fr.toml") },
    Language { code: "de", name: "Deutsch", catalog: include_str!("../locales/de.toml") },
    Language { code: "nl", name: "Nederlands", catalog: include_str!("../locales/nl.toml") },
    Language { code: "it", name: "Italiano", catalog: include_str!("../locales/it.toml") },
    Language { code: "pl", name: "Polski", catalog: include_str!("../locales/pl.toml") },
    Language { code: "cs", name: "Čeština", catalog: include_str!("../locales/cs.toml") },
    Language { code: "uk", name: "Українська", catalog: include_str!("../locales/uk.toml") },
    Language { code: "sv", name: "Svenska", catalog: include_str!("../locales/sv.toml") },
    Language { code: "tr", name: "Türkçe", catalog: include_str!("../locales/tr.toml") },
    Language { code: "id", name: "Bahasa Indonesia", catalog: include_str!("../locales/id.toml") },
    Language { code: "zh-Hans", name: "简体中文", catalog: include_str!("../locales/zh-Hans.toml") },
    Language { code: "ja", name: "日本語", catalog: include_str!("../locales/ja.toml") },
    Language { code: "ko", name: "한국어", catalog: include_str!("../locales/ko.toml") },
    Language { code: "ru", name: "Русский", catalog: include_str!("../locales/ru.toml") },
    Language { code: "hi", name: "हिन्दी", catalog: include_str!("../locales/hi.toml") },
    Language { code: "he", name: "עברית", catalog: include_str!("../locales/he.toml") },
    Language { code: "ar-arz", name: "العربية (مصر)", catalog: include_str!("../locales/ar-arz.toml") },
    Language { code: "ar-ary", name: "العربية (المغرب)", catalog: include_str!("../locales/ar-ary.toml") },
    Language {
        code: "ar-apc", name: "العربية (بلاد الشام)", catalog: include_str!("../locales/ar-apc.toml")
    },
    Language { code: "ur", name: "اردو", catalog: include_str!("../locales/ur.toml") },
];

/// One translated text: a single form, or one per plural category.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    One(&'static str),
    Forms(Vec<(Plural, &'static str)>),
}

/// CLDR plural categories, the ones the languages here use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plural {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

impl Plural {
    fn from_name(name: &str) -> Option<Plural> {
        Some(match name {
            "zero" => Plural::Zero,
            "one" => Plural::One,
            "two" => Plural::Two,
            "few" => Plural::Few,
            "many" => Plural::Many,
            "other" => Plural::Other,
            _ => return None,
        })
    }
}

/// The category a count falls in, by the language's rules (CLDR, for whole numbers).
pub fn plural(code: &str, n: u64) -> Plural {
    match code.split('-').next().unwrap_or(code) {
        // Chinese, Japanese, Korean, Indonesian: one form.
        "zh" | "ja" | "ko" | "id" => Plural::Other,
        // Brazil counts 0 as one; Portugal doesn't. Large round numbers take "many" in both.
        "pt" if code == "pt-BR" && n <= 1 => Plural::One,
        "pt" | "es" | "fr" | "it" if n == 1 => Plural::One,
        "pt" | "es" | "fr" | "it" if n != 0 && n.is_multiple_of(1_000_000) => Plural::Many,
        "fr" if n == 0 => Plural::One,
        "ru" | "uk" => match (n % 10, n % 100) {
            (1, r) if r != 11 => Plural::One,
            (2..=4, r) if !(12..=14).contains(&r) => Plural::Few,
            _ => Plural::Many,
        },
        // As in Russian, but 21 isn't one again.
        "pl" => match (n % 10, n % 100) {
            _ if n == 1 => Plural::One,
            (2..=4, r) if !(12..=14).contains(&r) => Plural::Few,
            _ => Plural::Many,
        },
        "cs" if (2..=4).contains(&n) => Plural::Few,
        "he" if n == 2 => Plural::Two,
        "hi" if n == 0 => Plural::One,
        "ar" => match (n, n % 100) {
            (0, _) => Plural::Zero,
            (1, _) => Plural::One,
            (2, _) => Plural::Two,
            (_, 3..=10) => Plural::Few,
            (_, 11..=99) => Plural::Many,
            _ => Plural::Other,
        },
        _ if n == 1 => Plural::One,
        _ => Plural::Other,
    }
}

type Catalog = HashMap<&'static str, Entry>;

/// Whether a letter is of a script written from the right (Hebrew, Arabic and their relatives).
fn is_from_right(c: char) -> bool {
    matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
}

/// A line takes its direction from its first letter. A translation into Hebrew or Arabic that
/// begins with a name or a `{value}` would so be laid out from the left, its words out of order:
/// it gets a right-to-left mark, which isn't seen, in front.
fn from_its_side(text: &str) -> std::borrow::Cow<'_, str> {
    let leads = |c: char| c == '{' || c.is_alphabetic() || c == '\u{200F}';
    match text.chars().find(|c| leads(*c)) {
        Some(first) if first != '\u{200F}' && !is_from_right(first) && text.chars().any(is_from_right) => {
            format!("\u{200F}{text}").into()
        }
        _ => text.into(),
    }
}

/// Reads a catalog. Its strings live as long as the program: each language is read once.
pub fn parse(text: &'static str) -> Result<(Option<String>, Catalog), String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
    let leak = |s: &str| -> &'static str { Box::leak(s.to_owned().into_boxed_str()) };
    let mut base = None;
    let mut out = Catalog::new();
    for (key, value) in table {
        if key == "_base" {
            base = value.as_str().map(str::to_owned);
            continue;
        }
        let entry = match value {
            toml::Value::String(s) => Entry::One(leak(&from_its_side(&s))),
            toml::Value::Table(forms) => {
                let mut list = Vec::new();
                for (name, form) in forms {
                    let category =
                        Plural::from_name(&name).ok_or_else(|| format!("{key:?}: no plural form {name:?}"))?;
                    let form = form.as_str().ok_or_else(|| format!("{key:?}: {name} isn't text"))?;
                    list.push((category, leak(&from_its_side(form))));
                }
                if !list.iter().any(|(c, _)| *c == Plural::Other) {
                    return Err(format!("{key:?}: no `other` form"));
                }
                Entry::Forms(list)
            }
            _ => return Err(format!("{key:?}: neither text nor forms")),
        };
        out.insert(leak(&key), entry);
    }
    Ok((base, out))
}

fn catalogs() -> &'static HashMap<&'static str, Catalog> {
    static ALL: OnceLock<HashMap<&'static str, Catalog>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut read: HashMap<&'static str, (Option<String>, Catalog)> = HashMap::new();
        for lang in LANGUAGES {
            match parse(lang.catalog) {
                Ok(c) => {
                    read.insert(lang.code, c);
                }
                Err(e) => crate::applog::warn(&format!("the {} translation can't be read: {e}", lang.code)),
            }
        }
        // A catalog holds what differs from its base: the base's entries fill the rest.
        let mut whole = HashMap::new();
        for lang in LANGUAGES {
            let Some((base, own)) = read.get(lang.code) else { continue };
            let mut all = base.as_deref().and_then(|b| read.get(b)).map(|(_, c)| c.clone()).unwrap_or_default();
            all.extend(own.iter().map(|(k, v)| (*k, v.clone())));
            whole.insert(lang.code, all);
        }
        whole
    })
}

static CURRENT: RwLock<&'static str> = RwLock::new("en");

/// Shows the interface in `code` (`en`, `pt-PT`…); `system` or an empty one follows the
/// computer's language. A language without a catalog shows English.
pub fn set_language(code: &str) {
    let wanted = if code.is_empty() || code == "system" { system_language() } else { code.to_owned() };
    let chosen = closest(&wanted).unwrap_or("en");
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = chosen;
}

/// The language the interface is in now.
pub fn language() -> &'static str {
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

/// Text with Turkish's dotted capital and dotless small i as plain ones, one letter for one:
/// `İçe aktar` is found by typing `içe`, which lower case alone doesn't do.
pub fn plain_i(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains(['İ', 'ı']) { text.replace(['İ', 'ı'], "i").into() } else { text.into() }
}

/// Text as a filter compares it: in lower case, in any language.
pub fn folded(text: &str) -> String {
    plain_i(text).to_lowercase()
}

/// Text in capitals, as the interface's language writes them: Turkish has one for each i.
pub fn capitals(text: &str) -> String {
    if language() == "tr" { text.replace('i', "İ").to_uppercase() } else { text.to_uppercase() }
}

/// Languages written from the right: the interface is mirrored for them.
const RIGHT_TO_LEFT: &[&str] = &["ar", "he", "fa", "ur", "yi", "ps", "sd", "ug", "dv"];

/// 0: follow the language, 1: left to right, 2: right to left.
static DIRECTION: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The interface's direction, from settings: "auto" (the language's), "left_to_right" or
/// "right_to_left" (to try the mirrored layout in any language).
pub fn set_direction(setting: &str) {
    let value = match setting {
        "left_to_right" => 1,
        "right_to_left" => 2,
        _ => 0,
    };
    DIRECTION.store(value, std::sync::atomic::Ordering::Relaxed);
}

#[allow(clippy::missing_const_for_thread_local, reason = "it is const: the lint misfires on it")]
mod here {
    thread_local! {
        pub(super) static HERE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    }
}
use here::HERE;

/// For tests: the direction on this thread only, so tests running beside it keep theirs.
#[doc(hidden)]
pub fn set_direction_on_this_thread(right_to_left: Option<bool>) {
    HERE.with(|here| here.set(right_to_left));
}

/// Whether the interface reads from the right, so its layout is mirrored.
pub fn right_to_left() -> bool {
    if let Some(here) = HERE.with(std::cell::Cell::get) {
        return here;
    }
    match DIRECTION.load(std::sync::atomic::Ordering::Relaxed) {
        1 => false,
        2 => true,
        _ => written_from_the_right(language()),
    }
}

/// Whether a language tag (`ar`, `he-IL`) is one written from the right.
pub fn written_from_the_right(tag: &str) -> bool {
    let base = tag.split(['-', '_']).next().unwrap_or(tag);
    RIGHT_TO_LEFT.iter().any(|code| code.eq_ignore_ascii_case(base))
}

/// The catalog that serves a language tag: `pt-PT` itself, `pt_BR.UTF-8` as `pt-BR`, `zh-CN`
/// and `zh-SG` as `zh-Hans`, a bare `pt` as Portugal's, `es-MX` as `es`.
pub fn closest(tag: &str) -> Option<&'static str> {
    let tag = tag.split(['.', '@']).next().unwrap_or("").replace('_', "-");
    let lower = tag.to_ascii_lowercase();
    if lower.is_empty() || lower == "c" || lower == "posix" || lower.starts_with("en") {
        return None;
    }
    if let Some(l) = LANGUAGES.iter().find(|l| l.code.eq_ignore_ascii_case(&tag)) {
        return Some(l.code);
    }
    let mut parts = lower.split('-');
    let first = parts.next().unwrap_or("");
    let rest: Vec<&str> = parts.collect();
    match first {
        "pt" if rest.first() == Some(&"br") => Some("pt-BR"),
        "pt" => Some("pt-PT"),
        // Traditional Chinese isn't here yet: Taiwan, Hong Kong and Macau stay in English.
        "zh" if rest.iter().any(|r| *r == "hant" || *r == "tw" || *r == "hk" || *r == "mo") => None,
        "zh" => Some("zh-Hans"),
        // Morocco's Arabic, and that of Syria, Lebanon, Jordan and Palestine.
        "ary" => Some("ar-ary"),
        "ar" if rest.contains(&"ma") => Some("ar-ary"),
        "apc" | "ajp" => Some("ar-apc"),
        "ar" if rest.iter().any(|r| matches!(*r, "sy" | "lb" | "jo" | "ps")) => Some("ar-apc"),
        // Any other country's: Egypt's, the one understood most widely.
        "ar" | "arz" => Some("ar-arz"),
        // Hebrew's code of old, still in use by some systems.
        "iw" => Some("he"),
        // Indonesian's code of old.
        "in" => Some("id"),
        _ => LANGUAGES.iter().find(|l| l.code == first).map(|l| l.code),
    }
}

/// The computer's language for its interface, as a tag such as `pt-PT` (or `en`).
pub fn system_language() -> String {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(var)
            && !v.is_empty()
            && v != "C"
            && v != "POSIX"
        {
            return v;
        }
    }
    platform_language().unwrap_or_else(|| "en".to_owned())
}

#[cfg(windows)]
fn platform_language() -> Option<String> {
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
    let mut name = [0u16; 85];
    // SAFETY: the buffer is as long as the length given, and Windows writes at most that.
    let len = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
    (len > 1).then(|| String::from_utf16_lossy(&name[..len as usize - 1]))
}

#[cfg(target_os = "macos")]
fn platform_language() -> Option<String> {
    // The first of the languages chosen in System Settings, such as "pt-PT".
    let out = std::process::Command::new("defaults").args(["read", "-g", "AppleLanguages"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.split('"').nth(1).map(str::to_owned)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn platform_language() -> Option<String> {
    None
}

fn lookup(key: &str) -> Option<&'static Entry> {
    let code = language();
    if code == "en" {
        return None;
    }
    catalogs().get(code)?.get(key)
}

/// `text` in the interface's language, or as it is when not translated.
pub fn tr(text: &str) -> &str {
    match lookup(text) {
        Some(Entry::One(s)) => s,
        Some(Entry::Forms(forms)) => forms.iter().find(|(c, _)| *c == Plural::Other).map_or(text, |(_, s)| s),
        None => text,
    }
}

/// `text` translated, with each `{name}` filled in.
pub fn trf(text: &str, args: &[(&str, &dyn Display)]) -> String {
    fill(tr(text), args)
}

/// The form of `one`/`other` (English) for `n`, translated, with `{n}` and each `{name}` filled in.
pub fn trn(one: &str, other: &str, n: u64, args: &[(&str, &dyn Display)]) -> String {
    let form = match lookup(other) {
        Some(Entry::Forms(forms)) => {
            let want = plural(language(), n);
            forms
                .iter()
                .find(|(c, _)| *c == want)
                .or_else(|| forms.iter().find(|(c, _)| *c == Plural::Other))
                .map_or(other, |(_, s)| s)
        }
        Some(Entry::One(s)) => s,
        None if n == 1 => one,
        None => other,
    };
    let mut all: Vec<(&str, &dyn Display)> = vec![("n", &n)];
    all.extend_from_slice(args);
    fill(form, &all)
}

/// Puts each value in place of its `{name}`. `{{` and `}}` are braces.
pub fn fill(text: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            out.push(tail.as_bytes()[0] as char);
            rest = &tail[2..];
            continue;
        }
        if let Some(end) = tail.find('}').filter(|_| tail.starts_with('{'))
            && let Some((_, value)) = args.iter().find(|(name, _)| *name == &tail[1..end])
        {
            out.push_str(&value.to_string());
            rest = &tail[end + 1..];
            continue;
        }
        out.push(tail.as_bytes()[0] as char);
        rest = &tail[1..];
    }
    out.push_str(rest);
    out
}

/// The `{name}`s in a text, sorted, for checking that a translation keeps them all.
pub fn names(text: &str) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    let mut rest = text.replace("{{", "").replace("}}", "");
    while let Some(i) = rest.find('{') {
        let Some(end) = rest[i..].find('}') else { break };
        let name = rest[i + 1..i + end].to_owned();
        if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            out.push(Box::leak(name.into_boxed_str()));
        }
        rest = rest[i + end + 1..].to_owned();
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Interface text in the chosen language: `t!("Open Folder")`, or with values by name,
/// `t!("Saved {name}", name = path)`.
#[macro_export]
macro_rules! t {
    ($text:expr) => {
        $crate::i18n::tr($text)
    };
    ($text:expr, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::trf($text, &[$((stringify!($name), &$value as &dyn ::std::fmt::Display)),+])
    };
}

/// Marks text in a constant table for translation, leaving it as it is: show it with `t!(value)`,
/// which looks the text up when drawn. `scripts/i18n.py` lists it like any `t!` text.
#[macro_export]
macro_rules! tx {
    ($text:literal) => {
        $text
    };
}

/// A count in the chosen language: `tn!("{n} file", "{n} files", count)`, with more values by
/// name after it.
#[macro_export]
macro_rules! tn {
    ($one:expr, $other:expr, $n:expr) => {
        $crate::i18n::trn($one, $other, ($n) as u64, &[])
    };
    ($one:expr, $other:expr, $n:expr, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::trn($one, $other, ($n) as u64, &[$((stringify!($name), &$value as &dyn ::std::fmt::Display)),+])
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_languages_written_from_the_right() {
        assert!(written_from_the_right("ar") && written_from_the_right("he-IL") && written_from_the_right("ur_PK"));
        assert!(!written_from_the_right("pt-PT") && !written_from_the_right("en") && !written_from_the_right("hi"));
    }

    #[test]
    fn every_catalog_reads_and_keeps_the_values() {
        for lang in LANGUAGES {
            let (base, catalog) = parse(lang.catalog).unwrap_or_else(|e| panic!("{}: {e}", lang.code));
            if let Some(base) = base {
                assert!(LANGUAGES.iter().any(|l| l.code == base), "{}: no base {base}", lang.code);
            }
            for (key, entry) in &catalog {
                let want = names(key);
                let forms: Vec<&str> = match entry {
                    Entry::One(s) => vec![s],
                    Entry::Forms(f) => f.iter().map(|(_, s)| *s).collect(),
                };
                for form in forms {
                    let mut got = names(form);
                    // A form for one thing may say "one" in words instead of {n}.
                    if !want.contains(&"n") || got.contains(&"n") || !matches!(entry, Entry::Forms(_)) {
                        assert_eq!(got, want, "{}: {key:?} -> {form:?}", lang.code);
                    } else {
                        got.push("n");
                        got.sort_unstable();
                        assert_eq!(got, want, "{}: {key:?} -> {form:?}", lang.code);
                    }
                }
            }
        }
    }

    #[test]
    fn tags_find_their_catalog() {
        assert_eq!(closest("pt_PT.UTF-8"), Some("pt-PT"));
        assert_eq!(closest("pt-BR"), Some("pt-BR"));
        assert_eq!(closest("pt"), Some("pt-PT"));
        assert_eq!(closest("es-MX"), Some("es"));
        assert_eq!(closest("es_ES.UTF-8"), Some("es"));
        assert_eq!(closest("ar-EG"), Some("ar-arz"));
        assert_eq!(closest("ar"), Some("ar-arz"));
        assert_eq!(closest("ar-MA"), Some("ar-ary"));
        assert_eq!(closest("ary"), Some("ar-ary"));
        assert_eq!(closest("ar_LB.UTF-8"), Some("ar-apc"));
        assert_eq!(closest("ar-PS"), Some("ar-apc"));
        assert_eq!(closest("ar-SA"), Some("ar-arz"));
        assert_eq!(closest("iw_IL"), Some("he"));
        assert_eq!(closest("ja-JP"), Some("ja"));
        assert_eq!(closest("ur-PK"), Some("ur"));
        assert_eq!(closest("fr-CA"), Some("fr"));
        assert_eq!(closest("fr_FR.UTF-8"), Some("fr"));
        assert_eq!(closest("zh-CN"), Some("zh-Hans"));
        assert_eq!(closest("zh-Hans-SG"), Some("zh-Hans"));
        assert_eq!(closest("zh-TW"), None);
        assert_eq!(closest("en-GB"), None);
        assert_eq!(closest("C"), None);
        assert_eq!(closest("de-DE"), Some("de"));
        assert_eq!(closest("de_AT.UTF-8"), Some("de"));
        assert_eq!(closest("tr-TR"), Some("tr"));
        assert_eq!(closest("id-ID"), Some("id"));
        assert_eq!(closest("in_ID"), Some("id"));
        assert_eq!(closest("it-IT"), Some("it"));
        assert_eq!(closest("pl_PL.UTF-8"), Some("pl"));
        assert_eq!(closest("nl-BE"), Some("nl"));
        assert_eq!(closest("uk_UA.UTF-8"), Some("uk"));
        assert_eq!(closest("sv-SE"), Some("sv"));
        assert_eq!(closest("cs-CZ"), Some("cs"));
        assert_eq!(closest("fi-FI"), None);
    }

    #[test]
    fn turkish_is_found_however_its_i_is_typed() {
        for (text, typed) in [("İçe aktar", "içe"), ("Yazı tipi", "yazi"), ("Yazı tipi", "YAZI"), ("Git", "GİT")]
        {
            assert!(folded(text).contains(&folded(typed)), "{typed} in {text}");
        }
        assert_eq!(plain_i("İı").chars().count(), 2);
        assert_eq!(capitals("output"), "OUTPUT");
    }

    #[test]
    fn plurals_follow_each_language() {
        assert_eq!(plural("pt-PT", 0), Plural::Other);
        assert_eq!(plural("pt-BR", 0), Plural::One);
        assert_eq!(plural("pt-PT", 1), Plural::One);
        assert_eq!(plural("es", 2), Plural::Other);
        assert_eq!(plural("es", 1_000_000), Plural::Many);
        assert_eq!(plural("zh-Hans", 1), Plural::Other);
        assert_eq!(plural("fr", 0), Plural::One);
        assert_eq!(plural("fr", 2), Plural::Other);
        assert_eq!(plural("ru", 21), Plural::One);
        assert_eq!(plural("ru", 22), Plural::Few);
        assert_eq!(plural("ru", 12), Plural::Many);
        assert_eq!(plural("he", 2), Plural::Two);
        assert_eq!(plural("he", 20), Plural::Other);
        assert_eq!(plural("hi", 0), Plural::One);
        let arabic = [0, 1, 2, 3, 11, 100, 103].map(|n| plural("ar-arz", n));
        use Plural::{Few, Many, One, Other, Two, Zero};
        assert_eq!(arabic, [Zero, One, Two, Few, Many, Other, Few]);
        assert_eq!(plural("en", 1), Plural::One);
        assert_eq!(plural("id", 1), Plural::Other);
        assert_eq!(["tr", "de"].map(|l| plural(l, 1)), [One, One]);
        assert_eq!(["tr", "de"].map(|l| plural(l, 0)), [Other, Other]);
        assert_eq!([0, 1, 2].map(|n| plural("it", n)), [Other, One, Other]);
        assert_eq!([0, 1, 2].map(|n| plural("nl", n)), [Other, One, Other]);
        assert_eq!([1, 3, 5, 11, 21].map(|n| plural("uk", n)), [One, Few, Many, Many, One]);
        assert_eq!([0, 1, 2].map(|n| plural("sv", n)), [Other, One, Other]);
        assert_eq!([0, 1, 4, 5, 22].map(|n| plural("cs", n)), [Other, One, Few, Other, Other]);
        assert_eq!([0, 1, 2, 5, 12, 21, 22].map(|n| plural("pl", n)), [Many, One, Few, Many, Many, Many, Few]);
    }

    #[test]
    fn a_translation_read_from_the_right_starts_there() {
        // A name first, or a value that may be one: marked. Its own letters first, or none: as it is.
        assert_eq!(from_its_side("Git: דחיפה"), "\u{200F}Git: דחיפה");
        assert_eq!(from_its_side("{name} נשמר"), "\u{200F}{name} נשמר");
        assert_eq!(from_its_side("\u{200F}Git: דחיפה"), "\u{200F}Git: דחיפה");
        for same in ["שמירת {title}", "12 ק", "Cargo Check", "{n} files", ""] {
            assert_eq!(from_its_side(same), same);
        }
    }

    #[test]
    fn values_go_in_by_name() {
        assert_eq!(fill("Saved {name} in {ms} ms", &[("name", &"a.rs"), ("ms", &12)]), "Saved a.rs in 12 ms");
        assert_eq!(fill("{{literal}} {missing}", &[]), "{literal} {missing}");
        assert_eq!(names("{b} and {a}, {a}"), vec!["a", "b"]);
    }

    #[test]
    fn english_is_the_text_itself() {
        // The interface is English unless set: what isn't translated shows as written.
        assert_eq!(tr("Nothing like this is in any catalog"), "Nothing like this is in any catalog");
        assert_eq!(trn("{n} file", "{n} files", 1, &[]), "1 file");
        assert_eq!(trn("{n} file", "{n} files", 3, &[]), "3 files");
    }
}
